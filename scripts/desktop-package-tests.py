#!/usr/bin/env python3
"""Adversarial package format checks; synthetic bytes, no app/model execution."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import struct
import tempfile
import unittest
from unittest.mock import patch
import zipfile
from zlib import crc32

from runpy import run_path

gui_executable_header = run_path(str(Path(__file__).with_name("desktop_package_fixture.py")))["gui_executable_header"]

spec = importlib.util.spec_from_file_location("desktop_package", Path(__file__).with_name("desktop-package.py"))
package = importlib.util.module_from_spec(spec)
spec.loader.exec_module(package)


class PackageTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.directory = Path(self.temp.name)
        self.worker = b"MZ synthetic worker, never executed"
        self.pin = patch.object(package, "WORKER_SHA", package.sha(self.worker))
        self.pin.start()
        self.addCleanup(self.pin.stop)

    def files(self):
        files = {"LocalLore Desktop.exe": gui_executable_header(),
                 "runtime/locallore-llama-worker.exe": self.worker,
                 "runtime/profile-v1.json": package.encode({"runtime_commit": package.RUNTIME_COMMIT, "downloads": False}),
                 "LICENSE": b"synthetic license", "README.txt": b"synthetic readme"}
        return self.seal(files)

    def seal(self, files):
        files["build-manifest.json"] = package.encode({
            "kind": "unsigned-windows-x64-developer-folder-v1", "source_commit": "test",
            "model_weights_included": False, "dev_harness": False,
            "files": {n: {"sha256": package.sha(b), "bytes": len(b)}
                      for n, b in files.items() if n != "build-manifest.json"}})
        return files

    def archive(self, files):
        path = self.directory / "package.zip"
        with zipfile.ZipFile(path, "w") as archive:
            for name, value in files.items():
                archive.writestr(name, value)
        return path

    def test_closed_inventory_round_trip(self):
        result = package.inspect_archive(self.archive(self.files()))
        self.assertEqual(result["members"], 6)
        self.assertEqual(result["source_commit"], "test")

    def test_missing_tampered_and_unapproved_worker_fail(self):
        for name in ["LICENSE", "LocalLore Desktop.exe", "runtime/locallore-llama-worker.exe"]:
            with self.subTest(name=name):
                files = self.files()
                del files[name]
                with self.assertRaises(ValueError):
                    package.validate_files(files)
        files = self.files()
        files["README.txt"] += b" tampered"
        with self.assertRaisesRegex(ValueError, "inventory"):
            package.validate_files(files)
        files = self.files()
        files["runtime/locallore-llama-worker.exe"] += b" changed"
        self.seal(files)  # Self-consistent external manifest cannot replace pinned worker.
        with self.assertRaisesRegex(ValueError, "UnapprovedWorker"):
            package.validate_files(files)

    def test_extra_weights_save_symbols_and_traversal_fail_even_when_resealed(self):
        for name in ["model.gguf", "story.db", "app.pdb", "runtime/extra.dll",
                     "NOTICES/../model.gguf", "NOTICES/C:/private.txt", "NOTICES\\escape.txt"]:
            with self.subTest(name=name):
                files = self.files()
                files[name] = b"unexpected"
                self.seal(files)
                with self.assertRaisesRegex(ValueError, "Unexpected package member"):
                    package.validate_files(files)

    def test_windows_member_aliases_fail_even_when_resealed(self):
        for names in [
            ("NOTICES/License.txt", "NOTICES/license.txt"),
            ("NOTICES/license.txt", "NOTICES/license.txt."),
            ("NOTICES/Scope /license.txt",),
            ("NOTICES/NUL.txt",),
            ("NOTICES/Scope", "NOTICES/scope/license.txt"),
        ]:
            with self.subTest(names=names):
                files = self.files()
                files.update({name: b"synthetic notice" for name in names})
                with self.assertRaisesRegex(ValueError, "Windows package member"):
                    package.inspect_archive(self.archive(self.seal(files)))

    def test_distinct_windows_notice_paths_are_allowed(self):
        files = self.files()
        files.update({
            "NOTICES/Scope": b"synthetic notice",
            "NOTICES/Scope extra/license.txt": b"synthetic nested notice",
            "NOTICES/Scope extra/NOTICE.txt": b"synthetic sibling notice",
        })
        result = package.inspect_archive(self.archive(self.seal(files)))
        self.assertEqual(result["members"], 9)

    def test_duplicate_zip_member_and_symlink_fail(self):
        path = self.archive(self.files())
        with zipfile.ZipFile(path, "a") as archive:
            import warnings
            with warnings.catch_warnings():
                warnings.simplefilter("ignore", UserWarning)
                archive.writestr("README.txt", b"duplicate")
        with self.assertRaisesRegex(ValueError, "Duplicate"):
            package.inspect_archive(path)
        path.unlink()
        path = self.archive(self.files())
        with zipfile.ZipFile(path, "a") as archive:
            info = zipfile.ZipInfo("NOTICES/link")
            info.external_attr = 0o120777 << 16
            archive.writestr(info, "../private")
        with self.assertRaisesRegex(ValueError, "member type"):
            package.inspect_archive(path)

    def test_raw_zip_member_name_must_match_canonical_name(self):
        canonical = "NOTICES/notice.txt"
        for placeholder, raw_name in [
            ("NOTICES/notice.txt-junk", b"NOTICES/notice.txt\x00junk"),
            ("NOTICESXnotice.txt", b"NOTICES\\notice.txt"),
        ]:
            with self.subTest(raw_name=raw_name):
                files = self.files()
                files[canonical] = b"synthetic notice"
                self.seal(files)
                files[placeholder] = files.pop(canonical)
                path = self.archive(files)
                encoded_placeholder = placeholder.encode("ascii")
                raw_zip = path.read_bytes()
                self.assertEqual(len(encoded_placeholder), len(raw_name))
                self.assertEqual(raw_zip.count(encoded_placeholder), 2)
                path.write_bytes(raw_zip.replace(encoded_placeholder, raw_name))
                with self.assertRaisesRegex(ValueError, "Noncanonical ZIP member name"):
                    package.inspect_archive(path)

    def test_local_and_central_alternate_names_are_refused(self):
        canonical = "NOTICES/notice.txt"
        for header, raw_name, alternate in [
            ("local", canonical, "../outside.txt"),
            ("central", "../outside.txt", canonical),
        ]:
            with self.subTest(header=header):
                files = self.files()
                files[canonical] = b"synthetic notice"
                self.seal(files)
                notice = files.pop(canonical)
                path = self.archive(files)
                unicode_path = struct.pack("<BI", 1, crc32(raw_name.encode("ascii"))) + alternate.encode("utf-8")
                extra = struct.pack("<HH", 0x7075, len(unicode_path)) + unicode_path
                info = zipfile.ZipInfo(raw_name)
                with zipfile.ZipFile(path, "a") as archive:
                    if header == "local":
                        info.extra = extra
                    archive.writestr(info, notice)
                    info.extra = extra if header == "central" else b""
                with self.assertRaisesRegex(ValueError, "Unexpected ZIP member extra field"):
                    package.inspect_archive(path)

    def test_unlisted_zip_bytes_are_rejected_even_with_intact_members(self):
        files = self.files()
        path = self.archive(files)
        original = path.read_bytes()
        extra = b"synthetic private save"
        with zipfile.ZipFile(path) as archive:
            directory = archive.start_dir
        gap = bytearray(original[:directory] + extra + original[directory:])
        struct.pack_into("<I", gap, len(gap) - 6, directory + len(extra))
        for kind, data in [
            ("preamble", extra + original),
            ("trailing", original + extra),
            ("gap before directory", gap),
        ]:
            with self.subTest(kind=kind):
                path.write_bytes(data)
                with zipfile.ZipFile(path) as readable:
                    self.assertEqual({name: readable.read(name) for name in readable.namelist()}, files)
                with self.assertRaisesRegex(ValueError, "ZIP layout"):
                    package.inspect_archive(path)

    def test_zip_comments_are_outside_the_approved_inventory(self):
        for kind in ("archive", "member"):
            with self.subTest(kind=kind):
                path = self.directory / "commented.zip"
                with zipfile.ZipFile(path, "w") as archive:
                    if kind == "archive":
                        archive.comment = b"synthetic private save"
                    for name, value in self.files().items():
                        info = zipfile.ZipInfo(name)
                        if name == "LICENSE" and kind == "member":
                            info.comment = b"synthetic private save"
                        archive.writestr(info, value)
                with self.assertRaisesRegex(ValueError, "ZIP comment"):
                    package.inspect_archive(path)

    def test_local_payload_and_directory_count_must_agree_with_inventory(self):
        path = self.archive(self.files())
        original = path.read_bytes()
        # ZipFile relies on the directory for the member size and on its byte
        # extent for the number of records. Both mismatches otherwise read.
        for field in (18, len(original) - 12):
            with self.subTest(field=field):
                data = bytearray(original)
                data[field] ^= 1
                path.write_bytes(data)
                with zipfile.ZipFile(path) as archive:
                    self.assertIsNone(archive.testzip())
                with self.assertRaisesRegex(ValueError, "ZIP layout"):
                    package.inspect_archive(path)

    def test_counting_unlisted_bytes_as_compressed_payload_still_fails(self):
        files = self.files()
        path = self.directory / "compressed.zip"
        with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED) as archive:
            for name, value in files.items():
                archive.writestr(name, value)
        package.inspect_archive(path)
        with zipfile.ZipFile(path) as archive:
            directory = archive.start_dir
            last = archive.infolist()[-1]
        raw = bytearray(path.read_bytes())
        central = raw.rindex(b"PK\x01\x02")
        extra = b"synthetic private save"
        for field in (last.header_offset + 18, central + 20):
            struct.pack_into("<I", raw, field, last.compress_size + len(extra))
        struct.pack_into("<I", raw, len(raw) - 6, directory + len(extra))
        raw[directory:directory] = extra
        path.write_bytes(raw)
        with zipfile.ZipFile(path) as archive:
            self.assertEqual(archive.read(last.filename), files[last.filename])
        with self.assertRaisesRegex(ValueError, "ZIP deflate stream"):
            package.inspect_archive(path)

    def test_report_hash_covers_the_bytes_actually_inspected(self):
        path = self.archive(self.files())
        original = path.read_bytes()
        validate_files = package.validate_files

        def validate_then_replace(files, **kwargs):
            validate_files(files, **kwargs)
            path.write_bytes(b"replacement after payload validation")

        with patch.object(package, "validate_files", side_effect=validate_then_replace):
            result = package.inspect_archive(path)
        self.assertEqual(result["sha256"], package.sha(original))
        self.assertEqual(result["bytes"], len(original))

    def test_unapproved_compression_and_metadata_budget_fail(self):
        path = self.directory / "package.zip"
        with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_LZMA) as archive:
            archive.writestr("README.txt", "tiny")
        with self.assertRaisesRegex(ValueError, "member type"):
            package.inspect_archive(path)
        files = self.files()
        files["runtime/profile-v1.json"] = b" " * 32769
        self.seal(files)
        with self.assertRaisesRegex(ValueError, "Metadata budget"):
            package.validate_files(files)

    def test_development_and_model_policy_flags_are_not_accepted(self):
        for field in ["dev_harness", "model_weights_included"]:
            files = self.files()
            manifest = json.loads(files["build-manifest.json"])
            manifest[field] = True
            files["build-manifest.json"] = package.encode(manifest)
            with self.assertRaisesRegex(ValueError, "policy"):
                package.validate_files(files)

    def test_profile_download_change_and_non_native_app_fail(self):
        files = self.files()
        files["runtime/profile-v1.json"] = package.encode({"runtime_commit": package.RUNTIME_COMMIT, "downloads": True})
        self.seal(files)
        with self.assertRaisesRegex(ValueError, "profile"):
            package.validate_files(files)
        files = self.files()
        files["LocalLore Desktop.exe"] = b"not a PE application"
        self.seal(files)
        with self.assertRaisesRegex(ValueError, "executable"):
            package.validate_files(files)

    def test_notice_binary_and_size_budget_fail(self):
        files = self.files()
        files["NOTICES/hidden.txt"] = b"MZ\0binary"
        self.seal(files)
        with self.assertRaisesRegex(ValueError, "notice"):
            package.validate_files(files)
        files["NOTICES/hidden.txt"] = b"a" * (1024 * 1024 + 1)
        self.seal(files)
        with self.assertRaisesRegex(ValueError, "notice"):
            package.validate_files(files)

    def test_worker_rejection_precedes_build_and_output_creation(self):
        worker = self.directory / "worker.exe"
        worker.write_bytes(b"MZ unapproved")
        args = argparse.Namespace(target_dir=self.directory / "target", output=self.directory / "output",
                                  worker=worker, node=self.directory / "node.exe", npm_cli=self.directory / "npm-cli.js")
        with patch.object(package.sys, "platform", "win32"), patch.object(package, "run") as run:
            with self.assertRaisesRegex(ValueError, "UnapprovedWorker"):
                package.build(args)
            run.assert_not_called()
        self.assertFalse(args.output.exists())

    def test_existing_output_is_preserved_without_reading_or_building(self):
        output = self.directory / "output"
        output.mkdir()
        sentinel = output / "keep.txt"
        sentinel.write_text("keep")
        args = argparse.Namespace(target_dir=self.directory / "target", output=output,
                                  worker=self.directory / "missing", node=Path("node"), npm_cli=Path("npm"))
        with patch.object(package.sys, "platform", "win32"), patch.object(package, "run") as run:
            with self.assertRaisesRegex(ValueError, "already exists"):
                package.build(args)
            run.assert_not_called()
        self.assertEqual(sentinel.read_text(), "keep")

    def test_build_override_cannot_silently_replace_normal_build_inputs(self):
        args = argparse.Namespace(target_dir=self.directory / "target", output=self.directory / "output",
                                  worker=self.directory / "missing", node=Path("node"), npm_cli=Path("npm"))
        with patch.object(package.sys, "platform", "win32"), patch.dict(os.environ, {"TAURI_CONFIG": "override"}), patch.object(package, "run") as run:
            with self.assertRaisesRegex(ValueError, "Remove build override"):
                package.build(args)
            run.assert_not_called()

    def test_workflow_keeps_runtime_fixture_before_all_target_checks(self):
        # Regression for the standalone runtime missing from the root workspace.
        # Text policy guard, not a YAML parser or proof GitHub executed the job.
        workflow = (package.ROOT / ".github/workflows/desktop.yml").read_text()
        fixture = workflow.index("--features development-worker,engine-adapter --bin protocol-fixture --locked")
        test = workflow.index("test --manifest-path crates/locallore-local-runtime/Cargo.toml --all-targets --features development-worker,engine-adapter --locked")
        clippy = workflow.index("clippy --manifest-path crates/locallore-local-runtime/Cargo.toml --all-targets --features development-worker,engine-adapter --locked -- -D warnings")
        self.assertLess(fixture, test)
        self.assertLess(test, clippy)
        for marker in ["persist-credentials: false", "package-manager-cache: false", "contents: read", "--no-audit --no-fund"]:
            self.assertIn(marker, workflow)
        for marker in ["pull_request_target", "self-hosted", "secrets.", "upload-artifact", "write-all", "contents: write", "npm run harness", "--features scene-probe"]:
            self.assertNotIn(marker, workflow)


def load_tests(loader, tests, _pattern):
    # Keep the existing CI entrypoint for package, license and staging policy.
    for name in ("desktop-license-tests.py", "desktop-vulkan-package-tests.py"):
        spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(name))
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        tests.addTests(loader.loadTestsFromModule(module))
    return tests


if __name__ == "__main__":
    unittest.main()
