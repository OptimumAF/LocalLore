"""Offline package fixtures, including the actual player guides. No network or build tools."""
from contextlib import redirect_stderr, redirect_stdout
import hashlib
import io
import json
from pathlib import Path
import runpy
import stat
import sys
import tempfile
import unittest
from unittest.mock import patch
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

checker = runpy.run_path(str(Path(__file__).with_name("desktop-package-links.py")))
GUIDE, TERMS, MANIFEST, PORTABLE = (checker[key] for key in ("GUIDE", "TERMS", "MANIFEST", "PORTABLE"))


def package(edition, changes=None):
    members = {GUIDE: b"[web](https://example.invalid/) ![image](help/pic.png) [here](#topic)",
               TERMS: b"[license](LICENSE) [details](help/terms.md)", "LICENSE": b"fixture",
               "help/terms.md": b"[guide](../Quick%20start.md?edition=a#intro)", "help/pic.png": b"fixture",
               "NOTICES/example/LICENSE.md": b"[unaltered third-party notice](upstream.md)"}
    if edition == "standalone":
        members[PORTABLE] = b""
    members.update(changes or {})
    records = {name: {"bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}
               for name, data in members.items()}
    return members | {MANIFEST: json.dumps({"edition": edition, "files": records}).encode()}


class PackageLinks(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    def fixture(self, files, zipped):
        if zipped:
            path = self.root / "sample.zip"
            with ZipFile(path, "w") as target:
                for name, data in files.items():
                    target.writestr(name, data)
            return path
        path = Path(tempfile.mkdtemp(dir=self.root))
        for name, data in files.items():
            member = path / name
            member.parent.mkdir(exist_ok=True, parents=True)
            member.write_bytes(data)
        return path

    def cli(self, edition, path):
        output = io.StringIO()
        with patch.object(sys, "argv", ["checker", "--" + edition, str(path)]), \
                redirect_stdout(output), redirect_stderr(output):
            code = checker["main"]()
        return code, output.getvalue()

    def test_shipping_guides_do_not_depend_on_repository_only_files(self):
        root = Path(__file__).resolve().parents[1]
        terms = (root / TERMS).read_bytes()
        guide = (root / "docs/steam/QUICK_START.md").read_bytes()
        for document in (terms, guide):
            self.assertIn(b"avery@optimumaf.com", document)
        self.assertNotIn(b"SECURITY.md", terms)
        docs = {GUIDE: guide, TERMS: terms, "LICENSE-APACHE-2.0.txt": b"fixture"}
        for edition, zipped in (("standalone", True), ("standalone", False), ("steam", False)):
            with self.subTest(edition=edition, zipped=zipped):
                code, result = self.cli(edition, self.fixture(package(edition, docs), zipped))
                self.assertEqual(code, 0, result)

    def test_both_shapes_and_editions(self):
        for edition in ("standalone", "steam"):
            for zipped in (True, False):
                with self.subTest(edition=edition, zipped=zipped):
                    good = package(edition)
                    code, result = self.cli(edition, self.fixture(good, zipped))
                    self.assertEqual(code, 0, result)
                    self.assertIn("5 local, 1 external", result)
                    missing = package(edition, {TERMS: b"[one](CONTRIBUTING.md)\n[two](CONTRIBUTING.md)\n"
                                                        b"[three](SECURITY.md)"})
                    path = self.fixture(missing, zipped)
                    # Adjacent checkout files cannot satisfy a package link.
                    (self.root / "SECURITY.md").write_bytes(b"not included")
                    code, result = self.cli(edition, path)
                    self.assertEqual(code, 1, result)
                    self.assertEqual(result.count("missing CONTRIBUTING.md"), 2)
                    self.assertIn(f"{TERMS}:3: missing SECURITY.md", result)

    def test_edition_specific_and_nested_links(self):
        for edition, expected in (("steam", 1), ("standalone", 0)):
            files = package(edition, {GUIDE: f"[marker]({PORTABLE})".encode()})
            self.assertEqual(self.cli(edition, self.fixture(files, True))[0], expected)
        for raw in ("../missing", "../license", "../../LICENSE", "%2e%2e/%2e%2e/root",
                    "../%2fhost", "../%5cfile", "../%252e%252e/file", "//host/file",
                    "C:/tmp/file", "file:///example", "\\\\host\\dir", "bad%0", "NUL"):
            with self.subTest(raw=raw):
                files = package("steam", {"help/terms.md": f"[x]({raw})".encode()})
                self.assertEqual(self.cli("steam", self.fixture(files, True))[0], 1)

    def test_unsupported_syntax_and_malformed_pages_hold(self):
        for raw in (b"[test][ref]", b"<a href='private'>", b"[unknown](a", b"\xff", b"x" * 262145):
            code, _ = self.cli("steam", self.fixture(package("steam", {GUIDE: raw}), True))
            self.assertIn(code, (1, 2))

    def test_malformed_url_holds_without_contact(self):
        valid = b"[site](<https://example.invalid/doc%20name?q=%2F#%41>)"
        files = package("steam", {GUIDE: valid})
        self.assertEqual(self.cli("steam", self.fixture(files, True))[0], 0)
        for url in ("https://[broken", "https://example.invalid:bad", "https://example.invalid:65536",
                    "https://example.invalid:", "https://bad host/", "https://%00/",
                    "https://example.invalid/%ZZ", "https://example.invalid/?q=%0",
                    "https://example.invalid/#%", "https://example.invalid/path here"):
            with self.subTest(url=url):
                files = package("steam", {GUIDE: f"[site](<{url}>)".encode()})
                code, result = self.cli("steam", self.fixture(files, True))
                self.assertEqual(code, 1, result)
                self.assertIn(f"{GUIDE}:1:", result)

    def test_unreadable_inventory_holds(self):
        for raw in (b"null", b"[]", b'{"edition":"steam","files":{"LICENSE":null}}'):
            for zipped in (True, False):
                path = self.fixture(package("steam") | {MANIFEST: raw}, zipped)
                self.assertEqual(self.cli("steam", path)[0], 2)

        path = self.root / "broken.zip"
        with ZipFile(path, "w", compression=ZIP_DEFLATED) as archive:
            archive.writestr(MANIFEST, package("steam")[MANIFEST])
        data = bytearray(path.read_bytes())
        # First local header, no extra fields. Reserve the invalid DEFLATE block type.
        data[30 + len(MANIFEST.encode())] |= 0b110
        path.write_bytes(data)
        code, result = self.cli("steam", path)
        self.assertEqual(code, 2, result)
        self.assertIn("HOLD", result)

    def test_marker_matches_edition_and_exact_spelling(self):
        alias = PORTABLE.swapcase()
        for zipped in (True, False):
            for edition in ("standalone", "steam"):
                with self.subTest(edition=edition, zipped=zipped):
                    invalid = package(edition, {alias: b""})
                    self.assertEqual(self.cli(edition, self.fixture(invalid, zipped))[0], 2)
        root = self.fixture(package("steam"), False)
        for name in (PORTABLE, alias):
            marker = root / name
            marker.write_bytes(b"")
            self.assertEqual(self.cli("steam", root)[0], 2)
            marker.unlink()
        self.assertEqual(self.cli("steam", root)[0], 0)

        root = self.fixture(package("standalone"), False)
        (root / PORTABLE).unlink()
        (root / alias).write_bytes(b"")
        self.assertEqual(self.cli("standalone", root)[0], 2)
        with self.assertRaises(ValueError):
            checker["check_marker"]([PORTABLE, alias], "standalone")

    def test_inventory_and_member_checks(self):
        for zipped in (True, False):
            files = package("steam")
            files[TERMS] += b"x"
            self.assertEqual(self.cli("steam", self.fixture(files, zipped))[0], 2)
            path = self.fixture(package("steam"), zipped)
            self.assertEqual(self.cli("standalone", path)[0], 2)
            if zipped:
                for name in ("../escape", "/absolute", "link"):
                    entry = ZipInfo(name)
                    if name == "link":
                        entry.create_system = 3
                        entry.external_attr = (stat.S_IFLNK | 0o777) << 16
                    with ZipFile(self.fixture(package("steam"), True), "a") as archive:
                        archive.writestr(entry, "unsafe")
                    self.assertEqual(self.cli("steam", path)[0], 2)
            else:
                (path / "LICENSE").unlink()
                self.assertEqual(self.cli("steam", path)[0], 2)

    def test_linked_ancestor_rejected_before_page_read(self):
        root = self.fixture(package("steam"), False)
        real_stat = Path.lstat
        inspected = []

        def simulate_link(path):
            if path == root / "help":
                return type("Link", (), {"st_mode": stat.S_IFLNK})()
            inspected.append(path)
            return real_stat(path)

        with patch.object(Path, "lstat", simulate_link):
            self.assertEqual(self.cli("steam", root)[0], 2)
        self.assertNotIn(root / "help/terms.md", inspected)

    def test_unsafe_inventory_never_becomes_a_read_path(self):
        for name in ("../bad.md", "C:/foo.md", "share\\page.md", "Player Data/private.md", "LICENSE."):
            with self.subTest(name=name), self.assertRaises(ValueError):
                checker["inventory"](package("steam", {name: b"injected"})[MANIFEST], "steam")


if __name__ == "__main__":
    unittest.main()
