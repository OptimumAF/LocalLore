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

    def test_developer_archive_cannot_satisfy_release_verification(self):
        files = self.files()
        with self.assertRaisesRegex(ValueError, "Expected release"):
            package.inspect_archive(self.archive(files), require_release=True)
        manifest = json.loads(files["build-manifest.json"])
        manifest["cargo_profile"] = package.RELEASE_PROFILE
        files["build-manifest.json"] = package.encode(manifest)
        with self.assertRaisesRegex(ValueError, "Mixed developer"):
            package.validate_files(files)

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


class ReleasePackageTests(unittest.TestCase):
    def setUp(self):
        self.exe = gui_executable_header()
        self.path = Path("target/release/locallore-desktop-spike.exe")
        self.messages = []
        for name in sorted(package.RELEASE_LIBS | {package.PLAYER_BIN}):
            player = name == package.PLAYER_BIN
            self.messages.append({
                "reason": "compiler-artifact", "executable": str(self.path) if player else None,
                "target": {"name": name, "kind": ["bin" if player else "lib"]},
                "features": {"tauri": ["wry", "custom-protocol"],
                             package.RUNTIME_LIB: ["engine-adapter"]}.get(name, []),
                "profile": {"opt_level": "3", "debug_assertions": False, "debuginfo": 0, "test": False},
            })
        self.messages.append({"reason": "build-finished", "success": True})

    def targets(self):
        return package.release_targets("\n".join(map(json.dumps, self.messages)), self.path)

    def manifest(self):
        inputs = {k: "1" * 64 for k in package.RELEASE_INPUTS} | package.RELEASE_TITLES
        return {
            "kind": package.RELEASE_KIND, "cargo_profile": package.RELEASE_PROFILE,
            "node": package.NODE_VERSION, "npm": package.NPM_VERSION, "rust": "rustc 1.93.1 (fixture)",
            "source_commit": "a" * 40, "frontend_task": "build", "target": "x86_64-pc-windows-msvc",
            "worker_sha256": package.WORKER_SHA, "runtime_commit": package.RUNTIME_COMMIT,
            "dev_harness": False, "model_weights_included": False, "installer_qualified": False,
            "license_audit_complete": False, "source_inputs_sha256": inputs,
            "featured_title_sha256": inputs[package.FEATURED], "shelf_title_sha256": [inputs[package.SHELF]],
            "packager_sha256": inputs["scripts/desktop-package.py"],
            "release_evidence": {"targets": self.targets(), "executable_sha256": package.sha(self.exe)},
        }

    def test_release_requires_external_content_and_distribution_sources(self):
        required = {
            "content/stories/portable-artwork.json", "content/stories/windows-listings.json",
            "fixtures/bracken_harbor.json", "fixtures/lantern_quay.json", "fixtures/eval/reference-v1.json",
            "licenses/model-delivery/Gemma-3-4B-Instruct-GGUF/Notice.txt",
            "prompts/initial-world-v1.txt", "prompts/initial-world-v1.schema.json",
            "licenses/model-delivery/Qwen3-0.6B-GGUF/LICENSE-Qwen.txt",
            "licenses/model-delivery/Qwen3-0.6B-GGUF/Qwen-model-notice.txt",
        }
        for path in sorted(required):
            manifest = self.manifest()
            del manifest["source_inputs_sha256"][path]
            with self.subTest(path=path), self.assertRaisesRegex(ValueError, "source or title"):
                package.validate_package_profile(manifest, self.exe, True, require_release=True)

    def test_release_measures_committed_bytes_even_if_git_reports_clean(self):
        name = "fixtures/lantern_quay.json"
        row = b"100644 blob ce013625030ba8dba906f756967f9e9ca394464a\tfixtures/lantern_quay.json\0"
        with patch.object(package, "RELEASE_INPUTS", [name]), \
                patch.object(package, "run", side_effect=["", "a" * 40] * 3 + ["dirty"]), \
                patch.object(package.subprocess, "check_output") as tree, \
                patch.object(package, "ordinary") as read:
            tree.return_value = row
            read.return_value = b"hello\n"
            self.assertEqual(package.source_inventory(release=True)[1], {name: package.sha(b"hello\n")})
            self.assertIn(name, tree.call_args.args[0])
            read.return_value = b"hello\r\n"
            with self.assertRaisesRegex(ValueError, "differs from Git"):
                package.source_inventory(release=True)
            tree.return_value = b""
            with self.assertRaisesRegex(ValueError, "Missing committed"):
                package.source_inventory(release=True)
            with self.assertRaisesRegex(ValueError, "committed and clean"):
                package.source_inventory(release=True)

    def test_release_rejects_and_preserves_previous_frontend_files(self):
        with tempfile.TemporaryDirectory() as root:
            dist = Path(root) / "dist"
            package.check_release_dist(dist)
            dist.mkdir()
            package.check_release_dist(dist)
            stale = dist / ".previous"
            stale.write_bytes(b"keep")
            with self.assertRaisesRegex(ValueError, "empty desktop dist"):
                package.check_release_dist(dist)
            with self.assertRaisesRegex(ValueError, "empty desktop dist"):
                package.check_release_dist(stale)
            self.assertEqual(stale.read_bytes(), b"keep")

    def test_release_checks_each_artifact_and_never_records_paths(self):
        targets = self.targets()
        self.assertEqual(set(targets), package.RELEASE_LIBS | {package.PLAYER_BIN})
        self.assertNotIn("target/release", json.dumps(targets))
        for name, item in targets.items():
            for field, bad in (("debug_assertions", True), ("debuginfo", 1), ("opt_level", "0"),
                               ("test", True), ("features", sorted(item["features"] + ["devtools"]))):
                with self.subTest(target=name, field=field), self.assertRaises(ValueError):
                    package.validate_release_targets(targets | {name: item | {field: bad}})
        for name, features in [(package.PLAYER_BIN, ["dev-harness"]), ("tauri", ["wry"]),
                               ("locallore_local_runtime", []),
                               ("locallore_local_runtime", ["development-worker", "engine-adapter"]),
                               ("locallore_local_runtime", ["engine-adapter", "scene-probe"])]:
            with self.assertRaises(ValueError):
                package.validate_release_targets(targets | {name: targets[name] | {"features": features}})

    def test_missing_duplicate_wrong_path_or_failed_artifact_fails(self):
        original = self.messages
        for invalid in (original[1:], original[:1] + original, original[:-1],
                        original[:-1] + [{"reason": "build-finished", "success": False}]):
            self.messages = invalid
            with self.assertRaises(ValueError):
                self.targets()
        self.messages = original
        self.path = Path("target/debug/locallore-desktop-spike.exe")
        with self.assertRaisesRegex(ValueError, "executable"):
            self.targets()

    def test_release_evidence_binds_the_binary_and_both_editions(self):
        manifest = self.manifest()
        package.validate_package_profile(manifest, self.exe, True, require_release=True)
        for field, bad in (("kind", package.DEV_KIND), ("cargo_profile", package.DEV_PROFILE),
                           ("release_evidence", {}), ("dev_harness", True), ("source_commit", "x"),
                           ("worker_sha256", "0" * 64), (package.vulkan.MANIFEST_KEY, "0" * 64),
                           ("shelf_title_sha256", []), ("featured_title_sha256", "0" * 64),
                           ("source_inputs_sha256", {}), ("license_audit_complete", True)):
            with self.subTest(field=field), self.assertRaises(ValueError):
                package.validate_package_profile(manifest | {field: bad}, self.exe, True, require_release=True)
        for exe, portable in [(self.exe + b"changed", True), (self.exe, False)]:
            with self.assertRaises(ValueError):
                package.validate_package_profile(manifest, exe, portable)
        manifest["source_inputs_sha256"][package.SHELF] = "0" * 64
        manifest["shelf_title_sha256"] = ["0" * 64]
        with self.assertRaisesRegex(ValueError, "title mismatch"):
            package.validate_package_profile(manifest, self.exe, True)

    def test_release_refuses_non_x64_even_with_resealed_executable(self):
        manifest = self.manifest()
        exe = bytearray(self.exe)
        struct.pack_into("<H", exe, 68, 0x14c)
        exe = bytes(exe)
        manifest["release_evidence"]["executable_sha256"] = package.sha(exe)
        with self.assertRaisesRegex(ValueError, "x64"):
            package.validate_package_profile(manifest, exe, True)

    def test_build_requires_play_mode_and_rejects_release_overrides_before_reading_inputs(self):
        with tempfile.TemporaryDirectory() as temp, patch.object(package.sys, "platform", "win32"):
            args = argparse.Namespace(target_dir=Path(temp) / "target", output=Path(temp) / "output",
                                      release=True, play_build=False)
            with patch.dict(os.environ, {}, clear=True), self.assertRaisesRegex(ValueError, "--play-build"):
                package.build(args)
            args.play_build = True
            for var in ("CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS", "CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS",
                        "RUSTC", "CARGO_BUILD_RUSTC_WRAPPER", "LINK", "LIBSQLITE3_FLAGS", "SQLITE_MAX_COLUMN",
                        "HOST_CC", "TARGET_CFLAGS", "CFLAGS_x86_64_pc_windows_msvc", "CC_x86_64-pc-windows-msvc"):
                with patch.dict(os.environ, {var: "1", "CARGO_HOME": temp}, clear=True), \
                        patch.object(package, "ROOT", Path(temp) / "src"), self.assertRaisesRegex(ValueError, "(?i)" + var):
                    package.build(args)

    def test_release_checks_cargo_home_and_parent_configs_and_keeps_sdk_setup(self):
        with tempfile.TemporaryDirectory() as t:
            base = Path(t)
            home = base / "cargo"
            root = base / "sources/game"
            env = {"CARGO_BUILD_JOBS": "8", "CARGO_NET_OFFLINE": "true", "LIB": "sdk", "INCLUDE": "sdk"}
            package.check_release_environment(root, home, env)
            for i, directory in enumerate((home, root / ".cargo", root.parent / ".cargo")):
                with self.subTest(directory=directory):
                    directory.mkdir(parents=True, exist_ok=True)
                    file = directory / ("config" if i % 2 else "config.toml")
                    file.write_text("[build]\\nrustc-wrapper = 'unexpected'\\n")
                    with self.assertRaisesRegex(ValueError, "Cargo configuration"):
                        package.check_release_environment(root, home, env)
                    file.unlink()

    def test_release_readme_keeps_recovery_and_privacy_guidance(self):
        text = package.windows_readme(vulkan_worker=False, optional_models=False, release=True)
        self.assertNotIn("review build", text)
        for required in ("Library-v2", "plain text", "WebView2", "Visual C++", "LICENSE"):
            self.assertIn(required, text)
        for guide in (text, (Path(__file__).resolve().parents[1] / "docs/steam/QUICK_START.md").read_text(encoding="utf-8")):
            wording = " ".join(guide.replace("**", "").split())
            for phrase in ("copies your original library once", "Versions that use Library-v2 share the same saves", ".Library-v2-created", "last saved the original library"):
                self.assertIn(phrase, wording)
            self.assertNotIn("Changes stay in the version where you made them", wording)
            self.assertIn("For player support, email avery@optimumaf.com.", wording)
            self.assertIn("Omit private details and send no attachments.", wording)
            self.assertNotIn("Ask for a private contact", wording)
            for phrase in (
                "permission to share the text and artwork, including the cover",
                "private character knowledge",
                "without your playthrough",
                "private snapshot of all timelines",
                "accepted dialogue and hidden facts",
                "Unsent drafts stay in the original profile",
                "custom timeline names and your character’s name, appearance and portrait",
                "Pending replies do not transfer",
                "Later changes do not sync",
            ):
                self.assertIn(phrase, wording, guide[:40])
            self.assertNotIn("Unsent drafts remain in Player Data", wording)
            self.assertNotIn("Unsent drafts stay in Player Data", wording)
            steps = [
                "Export title file",
                "Export saved adventure",
                "I understand; reveal spoilers",
                "Review saved adventure",
                "Choose folder and save adventure",
                "Settings → Save archives",
                "Choose archive file…",
            ]
            positions = [wording.index(step) for step in steps]
            self.assertEqual(positions, sorted(positions))


def load_tests(loader, tests, _pattern):
    # Keep the existing CI entrypoint for package, license and staging policy.
    for name in (
        "desktop-license-tests.py",
        "desktop-vulkan-package-tests.py",
        "desktop-package-links-tests.py",
    ):
        spec = importlib.util.spec_from_file_location(name, Path(__file__).with_name(name))
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        tests.addTests(loader.loadTestsFromModule(module))
    return tests


if __name__ == "__main__":
    unittest.main()
