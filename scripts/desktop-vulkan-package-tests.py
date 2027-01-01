"""Synthetic Windows packaging/staging tests; never execute a worker or load a model."""

import argparse
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
from zipfile import ZipFile

import desktop_configurable_workers as configurable
import desktop_vulkan_worker as vulkan


SCRIPTS = Path(__file__).resolve().parent
PACKAGE = runpy.run_path(str(SCRIPTS / "desktop-package.py"))["build"].__globals__
ASSEMBLE = runpy.run_path(str(SCRIPTS / "assemble-free-windows.py"))["assemble"]
STAGING = runpy.run_path(str(SCRIPTS / "stage-steam.py"))
STEAM = STAGING["stage"]
GUI = runpy.run_path(str(SCRIPTS / "desktop_package_fixture.py"))["gui_executable_header"]
CPU = b"MZ synthetic pinned CPU worker"
GPU = b"MZ synthetic approved Vulkan worker"
SHA = PACKAGE["sha"]
LEGACY_CPU_PIN = PACKAGE["WORKER_SHA"]
APPROVED = SHA(GPU)
CONFIG_BYTES = {"cpu": b"MZ synthetic configurable CPU", "vulkan": b"MZ synthetic configurable Vulkan"}
CONFIG_APPROVALS = {backend: SHA(data) for backend, data in CONFIG_BYTES.items()}


class VulkanPackageTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name).resolve()
        pin = patch.dict(PACKAGE, WORKER_SHA=SHA(CPU))
        pin.start()
        self.addCleanup(pin.stop)

    def archive(self, path, files):
        with ZipFile(path, "w") as archive:
            for name, data in files.items():
                archive.writestr(name, data)
        return path

    def seal(self, files, approved, configurable_workers=None):
        manifest = {
            "kind": "unsigned-windows-x64-developer-folder-v1", "source_commit": "a" * 40,
            "target": "x86_64-pc-windows-msvc", "dev_harness": False, "model_weights_included": False,
            "frontend_task": "build", "featured_title_sha256": self.title_hash("TITLE"),
            "shelf_title_sha256": [self.title_hash("SHELF_TITLE")],
            "files": {name: {"bytes": len(data), "sha256": SHA(data)}
                      for name, data in files.items() if name != "build-manifest.json"},
        }
        if approved is not None:
            manifest[vulkan.MANIFEST_KEY] = approved
        manifest.update(configurable.manifest_fields(configurable_workers))
        files["build-manifest.json"] = PACKAGE["encode"](manifest)
        return files

    def title_hash(self, name):
        return SHA(ASSEMBLE.__globals__[name].read_bytes())

    def files(self, *, cpu_only=False):
        model = {"model_bytes": 5, "model_sha256": SHA(b"model"), "downloads": False,
                 "runtime_commit": PACKAGE["RUNTIME_COMMIT"]}
        files = {"LocalLore Desktop.exe": GUI(), "runtime/locallore-llama-worker.exe": CPU,
                 "runtime/profile-v1.json": PACKAGE["encode"](model),
                 "LocalLore.portable": b"", "LICENSE": b"test", "README.txt": b"test"}
        if not cpu_only:
            files.update({vulkan.WORKER: GPU, vulkan.CHECKSUM: vulkan.checksum_bytes(APPROVED)})
        return self.seal(files, None if cpu_only else APPROVED)

    def standalone(self):
        model = self.root / "default.gguf"
        model.write_bytes(b"model")
        profile = runpy.run_path(str(SCRIPTS / "stage-default-model.py"))
        profile.update(MODEL_BYTES=5, MODEL_HASH=SHA(b"model"))
        base = self.archive(self.root / "base.zip", self.files(cpu_only=True))
        standalone = self.root / "standalone.zip"
        with patch.object(runpy, "run_path", side_effect=[PACKAGE, profile]):
            ASSEMBLE(base, model, standalone)
        return standalone

    def test_steam_release_gate_rejects_developer_profile(self):
        package = self.standalone()
        output = self.root / "release-stage"
        for options in (["--verify-standalone", "--source-commit", "a" * 40], [str(output)]):
            with self.subTest(options=options):
                result = subprocess.run(
                    [sys.executable, "-B", str(SCRIPTS / "stage-steam.py"), str(package), *options,
                     "--require-release", "--sha256", SHA(package.read_bytes())],
                    capture_output=True, text=True, timeout=30)
                self.assertEqual(result.returncode, 1, result.stderr)
                self.assertIn("release", result.stderr.lower())
                self.assertNotIn("Traceback", result.stderr)
                self.assertFalse(output.exists())

    def test_steam_release_gate_checks_worker_bytes_even_when_reinventoried(self):
        with ZipFile(self.standalone()) as archive:
            payload = {key: archive.read(key) for key in archive.namelist()}
        worker = "runtime/locallore-llama-worker.exe"
        payload[worker] = b"unreviewed worker"
        for name in ("build-manifest.json", "distribution-manifest.json"):
            doc = json.loads(payload[name])
            if name == "build-manifest.json":
                doc.update(kind=PACKAGE["RELEASE_KIND"], worker_sha256=PACKAGE["WORKER_SHA"])
            for key, data in payload.items():
                if key in doc["files"]:
                    doc["files"][key] = {"bytes": len(data), "sha256": SHA(data)}
            payload[name] = PACKAGE["encode"](doc)
        with ZipFile(self.archive(self.root / "swapped.zip", payload)) as archive:
            with self.assertRaisesRegex(ValueError, "UnapprovedWorker"):
                STAGING["validate_content"](archive, require_release=True)

    def test_assemble_checks_copied_documents_against_the_release_base(self):
        profile = runpy.run_path(str(SCRIPTS / "stage-default-model.py"))
        profile.update(MODEL_BYTES=5, MODEL_HASH=SHA(b"model"))
        model = self.root / "test.gguf"
        model.write_bytes(b"model")
        files = self.files(cpu_only=True)
        build = json.loads(files["build-manifest.json"])
        paths = {"Quick start.md": "docs/steam/QUICK_START.md", **PACKAGE["QWEN_DOCS"]}
        hashes = {source: SHA((SCRIPTS.parent / source).read_bytes()) for source in paths.values()}
        for source in [None, *hashes]:
            inputs = hashes if source is None else hashes | {source: "0" * 64}
            build.update(kind=PACKAGE["RELEASE_KIND"], source_inputs_sha256=inputs)
            base = files | {"build-manifest.json": PACKAGE["encode"](build)}
            validation = PACKAGE | {"read_archive": lambda *a, **kw: (None, base)}
            with self.subTest(source=source), patch.object(runpy, "run_path", side_effect=[validation, profile]):
                if source is None:
                    ASSEMBLE(None, model, self.root / "good.zip")
                else:
                    with self.assertRaisesRegex(ValueError, "Release input mismatch"):
                        ASSEMBLE(None, model, self.root / "bad.zip")

    def test_release_assembly_rechecks_pinned_extras_after_base_validation(self):
        # Isolate the assembly boundary. The native base has its own profile tests.
        path = self.standalone()
        with ZipFile(path) as archive:
            payload = {key: archive.read(key) for key in archive.namelist()}
        model = runpy.run_path(str(SCRIPTS / "stage-default-model.py"))
        model["MODEL_HASH"] = SHA(payload[STAGING["MODEL"]])
        guide = "Quick start.md"
        build = json.loads(payload["build-manifest.json"])
        build.update(kind=PACKAGE["RELEASE_KIND"], source_inputs_sha256={
            "docs/steam/QUICK_START.md": SHA(payload[guide]),
            **{source: SHA(payload[name]) for name, source in PACKAGE["QWEN_DOCS"].items()}})
        payload["build-manifest.json"] = PACKAGE["encode"](build)

        def verify(members):
            distribution = json.loads(members["distribution-manifest.json"])
            for name in distribution["files"]:
                distribution["files"][name] = {"bytes": len(members[name]), "sha256": SHA(members[name])}
            members["distribution-manifest.json"] = PACKAGE["encode"](distribution)
            with ZipFile(self.archive(self.root / "assembled.zip", members)) as archive, \
                    patch.dict(PACKAGE, validate_files=lambda *a, **kw: None), \
                    patch.object(runpy, "run_path", side_effect=[PACKAGE, model]):
                STAGING["validate_content"](archive, require_release=True)

        verify(payload.copy())
        for source in PACKAGE["QWEN_DOCS"].values():
            changed = build | {"source_inputs_sha256": build["source_inputs_sha256"] | {source: "0" * 64}}
            with self.subTest(source=source), self.assertRaisesRegex(ValueError, "Release input mismatch"):
                verify(payload | {"build-manifest.json": PACKAGE["encode"](changed)})
        for name in (guide, STAGING["MODEL"], "runtime/models/LICENSE-Qwen.txt",
                     "runtime/models/Qwen-model-notice.txt"):
            with self.subTest(name=name), self.assertRaisesRegex(ValueError, "Release input mismatch"):
                verify(payload | {name: b"different"})

    def test_standalone_verification_outputs_receipt_without_staging(self):
        package = self.standalone()
        before = package.read_bytes()
        initial_paths = set(self.root.iterdir())
        command = [sys.executable, "-B", str(SCRIPTS / "stage-steam.py"), str(package), "--verify-standalone",
                   "--source-commit", "a" * 40, "--sha256", SHA(before)]
        result = subprocess.run(command, capture_output=True, text=True, timeout=30)
        self.assertEqual(result.returncode, 0, result.stderr)
        with ZipFile(package) as archive:
            self.assertEqual(json.loads(result.stdout), {"format": "locallore-standalone-verify-v1",
                "edition": "standalone", "source_commit": "a" * 40, "sha256": SHA(before),
                "files": len(archive.infolist()), "uncompressed_bytes": sum(e.file_size for e in archive.infolist()),
                "extraction_verified": False})
        self.assertEqual(package.read_bytes(), before)
        self.assertEqual(set(self.root.iterdir()), initial_paths)
        for option, error in (("--sha256", "ZIP hash mismatch"), ("--source-commit", "source commit mismatch")):
            bad = command.copy()
            index = bad.index(option) + 1
            bad[index] = "b" * len(bad[index])
            result = subprocess.run(bad, capture_output=True, text=True, timeout=30)
            self.assertEqual(result.returncode, 1)
            self.assertIn(error, result.stderr)
            self.assertFalse(result.stdout)

    def test_standalone_verification_rejects_altered_or_unapproved_members(self):
        with ZipFile(self.standalone()) as archive:
            original = {name: archive.read(name) for name in archive.namelist()}
        model = STAGING["MODEL"]
        for name, replacement, sealed, error in (
            ("LocalLore Desktop.exe", b"tampered", False, "program manifest mismatch"),
            (model, b"altered model", True, "model differs from pinned CPU profile"),
            ("Player Data/profile.json", b"private", True, "unexpected depot content"),
            ("runtime/Profile-v1.json", b"duplicate", True, "duplicate Windows member"),
            ("Runtime/models/extra", b"case alias", True, "case-conflicting Windows directory"),
            ("LocalLore.portable", b"changed marker", False, "invalid portable marker"),
            ("runtime/models/LICENSE-Qwen.txt", None, True, "licensed default model"),
            ("Stories/The Last Seat Under Saturn.locallore-title", b"changed title", True, "embedded shelf"),
        ):
            with self.subTest(name=name):
                files = original.copy()
                if replacement is None:
                    del files[name]
                else:
                    files[name] = replacement
                if sealed:
                    edition = json.loads(files[STAGING["EDITION_MANIFEST"]])
                    edition["files"] = {path: {"bytes": len(data), "sha256": SHA(data)}
                        for path, data in files.items() if path != STAGING["EDITION_MANIFEST"]}
                    files[STAGING["EDITION_MANIFEST"]] = PACKAGE["encode"](edition)
                with ZipFile(self.archive(self.root / "changed.zip", files)) as archive:
                    with self.assertRaisesRegex(ValueError, error):
                        STAGING["validate_content"](archive, expected_source="a" * 40)

    def test_standalone_verification_compares_a_clean_extraction(self):
        package = self.standalone()
        extraction = self.root / "extracted"
        with ZipFile(package) as archive:
            archive.extractall(extraction)
            _, files = STAGING["validate_content"](archive)
            receipt = archive.read(STAGING["EDITION_MANIFEST"])
        verify = STAGING["verify_extraction"]
        verify(extraction, files)
        manifest = extraction / STAGING["EDITION_MANIFEST"]
        manifest.write_bytes(b" " + receipt[1:])
        with self.assertRaisesRegex(ValueError, "extraction member differs from ZIP: distribution-manifest.json"):
            verify(extraction, files)
        manifest.unlink()
        with self.assertRaisesRegex(ValueError, "missing extraction member: distribution-manifest.json"):
            verify(extraction, files)
        manifest.write_bytes(receipt)
        (extraction / "Player Data").mkdir()
        with self.assertRaisesRegex(ValueError, "unexpected extraction member: Player Data"):
            verify(extraction, files)

    def test_native_archive_requires_independent_approval_and_exposes_digest(self):
        path = self.archive(self.root / "base.zip", self.files())
        verify = PACKAGE["inspect_archive"]
        with self.assertRaisesRegex(ValueError, "approved SHA-256"):
            verify(path)
        with self.assertRaisesRegex(ValueError, "approved SHA-256"):
            verify(path, vulkan_worker_sha256="0" * 64)
        self.assertEqual(verify(path, vulkan_worker_sha256=APPROVED)[vulkan.MANIFEST_KEY], APPROVED)
        legacy = self.archive(self.root / "legacy.zip", self.files(cpu_only=True))
        self.assertNotIn(vulkan.MANIFEST_KEY, verify(legacy))
        with self.assertRaisesRegex(ValueError, "supplied together"):
            verify(legacy, vulkan_worker_sha256=APPROVED)

    def test_native_archive_rejects_partial_or_resealed_unapproved_pair(self):
        for name, replacement, error in (
            (vulkan.WORKER, None, "supplied together"),
            (vulkan.CHECKSUM, None, "supplied together"),
            (vulkan.CHECKSUM, APPROVED.encode() + b"\r\n", "checksum sidecar"),
            (vulkan.WORKER, GPU + b"changed", "UnapprovedVulkanWorker"),
            ("runtime/vulkan-1.dll", b"no loader shipped", "Unexpected package member"),
        ):
            with self.subTest(name=name, replacement=replacement):
                files = self.files()
                if replacement is None:
                    del files[name]
                else:
                    files[name] = replacement
                with self.assertRaisesRegex(ValueError, error):
                    PACKAGE["validate_files"](self.seal(files, APPROVED), vulkan_worker_sha256=APPROVED)

    def test_build_passes_only_the_verified_digest_to_rust(self):
        source = self.root / "approved.exe"
        source.write_bytes(GPU)
        for expected in (None, APPROVED, "0" * 64):
            with self.subTest(expected=expected):
                seen = []

                def run(argv, *, env):
                    seen.append(env.get("LOCALLORE_VULKAN_WORKER_SHA256"))
                    if argv[-1] == "--version":
                        return PACKAGE["NPM_VERSION"] if len(argv) == 3 else PACKAGE["NODE_VERSION"]
                    if argv[-1] == "-vV":
                        return "host: x86_64-pc-windows-msvc"
                    if argv[:3] == ["cargo", "+1.93.1", "rustc"]:
                        raise RuntimeError("reached Rust build")

                args = argparse.Namespace(worker=self.root / "cpu.exe",
                    vulkan_worker=source if expected else None, vulkan_worker_sha256=expected,
                    node=self.root / "node.exe", npm_cli=self.root / "npm.js", play_build=False,
                    output=self.root / "output", target_dir=self.root / "target")
                with patch.object(os.sys, "platform", "win32"), \
                     patch.dict(os.environ, {"PATH": os.defpath, "CARGO_HOME": str(self.root),
                                             "LOCALLORE_VULKAN_WORKER_SHA256": "ambient"}, clear=True), \
                     patch.dict(PACKAGE, run=run, validate_worker=lambda _: CPU,
                                source_inventory=lambda: ("a" * 40, {})):
                    if expected == "0" * 64:
                        with self.assertRaisesRegex(ValueError, "UnapprovedVulkanWorker"):
                            PACKAGE["build"](args)
                        self.assertFalse(seen)
                    else:
                        with self.assertRaisesRegex(RuntimeError, "reached Rust build"):
                            PACKAGE["build"](args)
                        self.assertEqual(seen[-1], expected)
                        self.assertTrue(all(value is None for value in seen[:-1]))

    @staticmethod
    def blocked_move(code):
        error = PermissionError("synthetic rename failure")
        error.winerror = code
        return error

    def test_final_depot_move_can_outlast_a_short_sharing_lock(self):
        package = self.standalone()
        original = package.read_bytes()
        output = self.root / "depot"
        args = argparse.Namespace(package=package, output=output, sha256=SHA(original),
            vulkan_worker_sha256=None, verified_extraction=None,
            app_id=None, depot_id=None, webview_installer=None, webview_sha256=None)
        move = Path.rename
        attempts = []

        def scanner(pending, destination):
            self.assertEqual(destination, output)
            self.assertFalse(output.exists())
            attempts.append((pending, (pending / "depot-manifest.json").read_bytes()))
            if len(attempts) <= 8:
                raise self.blocked_move(32)
            return move(pending, destination)

        with patch.object(Path, "rename", scanner), patch.object(STAGING["time"], "sleep") as delay:
            STEAM(args)
        self.assertEqual(len(attempts), 9)
        self.assertEqual(len(set(attempts)), 1)
        self.assertEqual(delay.call_count, 8)
        self.assertEqual(package.read_bytes(), original)
        self.assertEqual((output / "depot-manifest.json").read_bytes(), attempts[0][1])
        for name, record in json.loads(attempts[0][1])["files"].items():
            self.assertEqual(SHA((output / "content" / name).read_bytes()), record["sha256"])

    def test_final_depot_move_bounds_sharing_delays_and_rejects_other_errors(self):
        for code in (32, 5, 183):
            with self.subTest(code=code):
                error = self.blocked_move(code)
                output = self.root / "depot"
                with patch.object(Path, "rename", side_effect=error) as move, \
                        patch.object(STAGING["time"], "sleep") as delay:
                    with self.assertRaises(OSError) as stopped:
                        STAGING["finish_stage"](self.root / "pending", output)
                self.assertIs(stopped.exception, error)
                self.assertFalse(output.exists())
                if code == 32:
                    self.assertGreater(delay.call_count, 7)
                    self.assertLessEqual(sum(call.args[0] for call in delay.call_args_list), 30)
                    self.assertEqual(move.call_count, delay.call_count + 1)
                else:
                    delay.assert_not_called()
                    move.assert_called_once()

    def test_final_depot_move_refuses_an_output_created_during_backoff(self):
        output = self.root / "depot"
        with patch.object(Path, "rename", side_effect=self.blocked_move(32)) as move, \
                patch.object(STAGING["time"], "sleep", side_effect=lambda _: output.mkdir()):
            with self.assertRaisesRegex(ValueError, "output exists"):
                STAGING["finish_stage"](self.root / "pending", output)
        move.assert_called_once()
        self.assertEqual(list(output.iterdir()), [])

    def test_standalone_and_steam_share_exact_optional_payload(self):
        model = self.root / "test.gguf"
        model.write_bytes(b"model")
        profile = runpy.run_path(str(SCRIPTS / "stage-default-model.py"))
        profile.update(MODEL_BYTES=5, MODEL_HASH=SHA(b"model"))
        for approved in (APPROVED, None):
            with self.subTest(approved=approved):
                base = self.archive(self.root / "base.zip", self.files(cpu_only=approved is None))
                standalone = self.root / "standalone.zip"
                with patch.object(runpy, "run_path", side_effect=[PACKAGE, profile]):
                    ASSEMBLE(base, model, standalone, vulkan_worker_sha256=approved)
                output = self.root / ("cpu" if approved is None else "vulkan")
                args = argparse.Namespace(package=standalone, output=output, sha256=SHA(standalone.read_bytes()),
                    vulkan_worker_sha256=None, verified_extraction=None,
                    app_id=None, depot_id=None, webview_installer=None, webview_sha256=None)
                if approved is not None:
                    with self.assertRaisesRegex(ValueError, "approved SHA-256"):
                        STEAM(args)
                    self.assertFalse(output.exists())
                args.vulkan_worker_sha256 = approved
                STEAM(args)
                with ZipFile(standalone) as archive:
                    manifests = [json.loads(archive.read("distribution-manifest.json")),
                        json.loads((output / "content/distribution-manifest.json").read_bytes()),
                        json.loads((output / "depot-manifest.json").read_bytes())]
                    for manifest in manifests:
                        self.assertEqual(manifest.get(vulkan.MANIFEST_KEY), approved)
                        self.assertEqual(vulkan.MEMBERS.intersection(manifest["files"]),
                                         vulkan.MEMBERS if approved else set())
                    if approved:
                        for name in vulkan.MEMBERS:
                            self.assertEqual((output / "content" / name).read_bytes(), archive.read(name))
                            self.assertTrue(all(m["files"][name] == manifests[0]["files"][name] for m in manifests))

    def test_node_stages_and_clears_both_copies_without_touching_models(self):
        script = self.root / "stage-runtime.mjs"
        original = (PACKAGE["ROOT"] / "apps/desktop/stage-runtime.mjs").read_text()
        script.write_text(original.replace(LEGACY_CPU_PIN, SHA(CPU)))
        cpu, gpu = self.root / "cpu.exe", self.root / "vulkan.exe"
        cpu.write_bytes(CPU)
        gpu.write_bytes(GPU)
        target = self.root / "build target"
        env = {**os.environ, "LOCALLORE_D04_WORKER_SOURCE": str(cpu),
               "LOCALLORE_D04_TARGET_DIR": str(target), "LOCALLORE_D04_VULKAN_WORKER_SOURCE": str(gpu),
               "LOCALLORE_D04_VULKAN_WORKER_SHA256": APPROVED}
        dirs = (self.root / "src-tauri/runtime", target / "debug/runtime")
        for directory in dirs:
            (directory / "models").mkdir(parents=True)
            (directory / "models/keep").write_bytes(b"test model sentinel")

        def stage():
            return subprocess.run(["node", str(script)], env=env, capture_output=True, text=True, timeout=30)

        result = stage()
        self.assertEqual(result.returncode, 0, result.stderr)
        gpu.write_bytes(GPU + b"altered")
        self.assertIn("UnapprovedVulkanWorker", stage().stderr)
        for directory in dirs:
            self.assertEqual((directory / Path(vulkan.WORKER).name).read_bytes(), GPU)
            self.assertEqual((directory / Path(vulkan.CHECKSUM).name).read_bytes(), vulkan.checksum_bytes(APPROVED))
        del env["LOCALLORE_D04_VULKAN_WORKER_SHA256"]
        self.assertNotEqual(stage().returncode, 0)
        del env["LOCALLORE_D04_VULKAN_WORKER_SOURCE"]
        result = stage()
        self.assertEqual(result.returncode, 0, result.stderr)
        for directory in dirs:
            self.assertFalse(any((directory / Path(name).name).exists() for name in vulkan.MEMBERS))
            self.assertEqual((directory / "locallore-llama-worker.exe").read_bytes(), CPU)
            self.assertEqual((directory / "models/keep").read_bytes(), b"test model sentinel")

    def test_steam_rejects_resealed_worker_and_changed_frozen_extraction(self):
        model = self.root / "test.gguf"
        model.write_bytes(b"model")
        profile = runpy.run_path(str(SCRIPTS / "stage-default-model.py"))
        profile.update(MODEL_BYTES=5, MODEL_HASH=SHA(b"model"))
        base = self.archive(self.root / "base.zip", self.files())
        standalone = self.root / "standalone.zip"
        with patch.object(runpy, "run_path", side_effect=[PACKAGE, profile]):
            ASSEMBLE(base, model, standalone, vulkan_worker_sha256=APPROVED)
        frozen = self.root / "frozen"
        with ZipFile(standalone) as archive:
            files = {name: archive.read(name) for name in archive.namelist()}
            archive.extractall(frozen)
        changed = GPU + b"changed"
        (frozen / vulkan.WORKER).write_bytes(changed)
        output = self.root / "steam"
        args = argparse.Namespace(package=standalone, output=output, sha256=SHA(standalone.read_bytes()),
            vulkan_worker_sha256=APPROVED, verified_extraction=frozen,
            app_id=None, depot_id=None, webview_installer=None, webview_sha256=None)
        with self.assertRaisesRegex(ValueError, "program manifest mismatch"):
            STEAM(args)
        self.assertFalse(output.exists())
        (frozen / vulkan.WORKER).write_bytes(GPU)
        STEAM(args)
        self.assertTrue((output / "content" / vulkan.WORKER).samefile(frozen / vulkan.WORKER))

        files[vulkan.WORKER] = changed
        files[vulkan.CHECKSUM] = vulkan.checksum_bytes(SHA(changed))
        for name in ("build-manifest.json", "distribution-manifest.json"):
            manifest = json.loads(files[name])
            manifest[vulkan.MANIFEST_KEY] = SHA(changed)
            for updated in (*vulkan.MEMBERS, "build-manifest.json"):
                if updated in manifest["files"]:
                    data = files[updated]
                    manifest["files"][updated] = {"bytes": len(data), "sha256": SHA(data)}
            files[name] = PACKAGE["encode"](manifest)
        args.package = self.archive(self.root / "resealed.zip", files)
        args.sha256 = SHA(args.package.read_bytes())
        args.output = self.root / "refused"
        args.verified_extraction = None
        with self.assertRaisesRegex(ValueError, "does not match approved SHA-256"):
            STEAM(args)
        self.assertFalse(args.output.exists())

    def test_configurable_release_workers_match_across_all_manifests(self):
        model = self.root / "default.gguf"
        model.write_bytes(b"model")
        profile = runpy.run_path(str(SCRIPTS / "stage-default-model.py"))
        profile.update(MODEL_BYTES=5, MODEL_HASH=SHA(b"model"))
        for approved in ({"cpu": CONFIG_APPROVALS["cpu"]}, CONFIG_APPROVALS):
            with self.subTest(approved=approved):
                files = self.files()
                for backend in approved:
                    files[configurable.WORKERS[backend]] = CONFIG_BYTES[backend]
                base = self.archive(self.root / "base.zip", self.seal(files, APPROVED, approved))
                verify = PACKAGE["inspect_archive"]
                with self.assertRaisesRegex(ValueError, "Configurable workers"):
                    verify(base, vulkan_worker_sha256=APPROVED)
                fields = configurable.manifest_fields(approved)
                report = verify(base, vulkan_worker_sha256=APPROVED, configurable_workers=approved)
                self.assertEqual({key: report[key] for key in fields}, fields)
                standalone = self.root / "standalone.zip"
                with patch.object(runpy, "run_path", side_effect=[PACKAGE, profile]):
                    ASSEMBLE(base, model, standalone, vulkan_worker_sha256=APPROVED, configurable_workers=approved)
                output = self.root / f"depot-{len(approved)}"
                args = argparse.Namespace(package=standalone, output=output, sha256=SHA(standalone.read_bytes()),
                    vulkan_worker_sha256=APPROVED, verified_extraction=None, app_id=None, depot_id=None,
                    webview_installer=None, webview_sha256=None)
                with self.assertRaisesRegex(ValueError, "Configurable workers"):
                    STEAM(args)
                self.assertFalse(output.exists())
                for key, value in fields.items():
                    setattr(args, key, value)
                STEAM(args)
                with ZipFile(standalone) as archive:
                    manifests = [json.loads(archive.read("build-manifest.json")),
                        json.loads(archive.read("distribution-manifest.json")),
                        json.loads((output / "content/distribution-manifest.json").read_bytes()),
                        json.loads((output / "depot-manifest.json").read_bytes())]
                    for manifest in manifests:
                        self.assertEqual({key: manifest[key] for key in fields}, fields)
                        self.assertEqual(configurable.MEMBERS.intersection(manifest["files"]),
                                         {configurable.WORKERS[backend] for backend in approved})
                    for backend in approved:
                        name = configurable.WORKERS[backend]
                        self.assertEqual(archive.read(name), CONFIG_BYTES[backend])
                        self.assertEqual((output / "content" / name).read_bytes(), CONFIG_BYTES[backend])
                    model_names = {name for name in archive.namelist() if name.endswith(".gguf")}
                    self.assertEqual(model_names, {"runtime/models/Qwen3-0.6B-Q8_0.gguf"})

                if len(approved) == 2:
                    args.output = self.root / "refused"
                    with ZipFile(standalone) as archive:
                        released = {name: archive.read(name) for name in archive.namelist()}
                    name = configurable.WORKERS["vulkan"]
                    for key, replacement, error in (
                        ("distribution-manifest.json", b"{}", "invalid standalone distribution manifest"),
                        (name, CONFIG_BYTES["vulkan"] + b"tampered", "Unapproved configurable worker"),
                    ):
                        args.package = self.archive(self.root / "changed.zip", {**released, key: replacement})
                        args.sha256 = SHA(args.package.read_bytes())
                        with self.assertRaisesRegex(ValueError, error):
                            STEAM(args)
                        self.assertFalse(args.output.exists())
                    optional_weight = "runtime/models/optional.gguf"
                    released[optional_weight] = b"excluded"
                    distribution = json.loads(released["distribution-manifest.json"])
                    distribution["files"][optional_weight] = {"bytes": 8, "sha256": SHA(b"excluded")}
                    released["distribution-manifest.json"] = PACKAGE["encode"](distribution)
                    args.package = self.archive(self.root / "optional-weight.zip", released)
                    args.sha256 = SHA(args.package.read_bytes())
                    with self.assertRaisesRegex(ValueError, "unexpected depot content"):
                        STEAM(args)
                    self.assertFalse(args.output.exists())

    def test_configurable_archive_rejects_malformed_fields_and_missing_workers(self):
        files = self.files(cpu_only=True)
        cpu = configurable.WORKERS["cpu"]
        approval = {"cpu": CONFIG_APPROVALS["cpu"]}
        validate = PACKAGE["validate_files"]
        with self.assertRaisesRegex(ValueError, "Configurable workers"):
            validate(self.seal(files, None, approval), configurable_workers=approval)
        files[cpu] = CONFIG_BYTES["cpu"]
        for approved in ({"vulkan": CONFIG_APPROVALS["vulkan"]}, {"cpu": ""},
                         {"cpu": "A" * 64}, {"cpu": 123}):
            with self.subTest(approved=approved), self.assertRaises(ValueError):
                validate(self.seal(files, None, approval), configurable_workers=approved)
        self.seal(files, None, approval)
        field = configurable.MANIFEST_KEYS["cpu"]
        files["build-manifest.json"] = b'{"' + field.encode() + b'": null,' + files["build-manifest.json"][1:]
        with self.assertRaisesRegex(ValueError, "Duplicate manifest field"):
            validate(files, configurable_workers=approval)
        files[cpu] = b"not a Windows executable"
        wrong_kind = {"cpu": SHA(files[cpu])}
        with self.assertRaisesRegex(ValueError, "Unapproved configurable worker"):
            validate(self.seal(files, None, wrong_kind), configurable_workers=wrong_kind)

    def test_configurable_build_pins_explicit_verified_workers_only(self):
        paths = {}
        for backend, data in CONFIG_BYTES.items():
            paths[backend] = self.root / f"{backend}.exe"
            paths[backend].write_bytes(data)
        for approved, supplied, valid in (
            ({}, {}, True),
            ({"cpu": CONFIG_APPROVALS["cpu"]}, {"cpu": paths["cpu"]}, True),
            (CONFIG_APPROVALS, paths, True),
            ({"cpu": "0" * 64}, {"cpu": paths["cpu"]}, False),
            ({}, {"cpu": paths["cpu"]}, False),
            ({"cpu": CONFIG_APPROVALS["cpu"]}, {}, False),
            ({"vulkan": CONFIG_APPROVALS["vulkan"]}, {"vulkan": paths["vulkan"]}, False),
        ):
            with self.subTest(approved=approved, supplied=supplied):
                seen = []

                def run(argv, *, env):
                    seen.append({backend: env.get(f"LOCALLORE_CONFIGURABLE_{backend.upper()}_SHA256")
                                 for backend in configurable.BACKENDS})
                    if argv[-1] == "--version":
                        return PACKAGE["NPM_VERSION"] if len(argv) == 3 else PACKAGE["NODE_VERSION"]
                    if argv[-1] == "-vV":
                        return "host: x86_64-pc-windows-msvc"
                    if argv[:3] == ["cargo", "+1.93.1", "rustc"]:
                        raise RuntimeError("reached Rust build")

                args = argparse.Namespace(worker=self.root / "legacy.exe",
                    vulkan_worker=None, vulkan_worker_sha256=None,
                    node=self.root / "node.exe", npm_cli=self.root / "npm.js", play_build=False,
                    output=self.root / "output", target_dir=self.root / "target",
                    **{f"configurable_{backend}_worker": path for backend, path in supplied.items()},
                    **{configurable.MANIFEST_KEYS[backend]: digest for backend, digest in approved.items()})
                with patch.object(os.sys, "platform", "win32"), \
                     patch.dict(os.environ, {"PATH": os.defpath, "CARGO_HOME": str(self.root),
                         "LOCALLORE_CONFIGURABLE_CPU_SHA256": "ambient",
                         "LOCALLORE_CONFIGURABLE_VULKAN_SHA256": "ambient"}, clear=True), \
                     patch.dict(PACKAGE, run=run, validate_worker=lambda _: CPU,
                                source_inventory=lambda: ("a" * 40, {})):
                    if valid:
                        with self.assertRaisesRegex(RuntimeError, "reached Rust build"):
                            PACKAGE["build"](args)
                        self.assertEqual(seen[-1], {backend: approved.get(backend) for backend in configurable.BACKENDS})
                        self.assertTrue(all(all(pin is None for pin in env.values()) for env in seen[:-1]))
                    else:
                        with self.assertRaises(ValueError):
                            PACKAGE["build"](args)
                        self.assertFalse(seen)

    def test_node_configurable_workers_stage_and_clear_independently(self):
        script = self.root / "stage-runtime.mjs"
        original = (PACKAGE["ROOT"] / "apps/desktop/stage-runtime.mjs").read_text()
        script.write_text(original.replace(LEGACY_CPU_PIN, SHA(CPU)))
        cpu = self.root / "legacy.exe"
        cpu.write_bytes(CPU)
        target = self.root / "target"
        env = {**os.environ, "LOCALLORE_D04_WORKER_SOURCE": str(cpu), "LOCALLORE_D04_TARGET_DIR": str(target),
               "LOCALLORE_CONFIGURABLE_VULKAN_SHA256": "ambient"}
        for backend, data in CONFIG_BYTES.items():
            path = self.root / f"{backend}.exe"
            path.write_bytes(data)
            env[f"LOCALLORE_D04_CONFIGURABLE_{backend.upper()}_SOURCE"] = str(path)
            env[f"LOCALLORE_D04_CONFIGURABLE_{backend.upper()}_SHA256"] = CONFIG_APPROVALS[backend]

        def stage():
            return subprocess.run(["node", str(script)], env=env, capture_output=True, text=True, timeout=30)

        result = stage()
        self.assertEqual(result.returncode, 0, result.stderr)
        destinations = (self.root / "src-tauri/runtime", target / "debug/runtime")
        for destination in destinations:
            for backend, data in CONFIG_BYTES.items():
                self.assertEqual((destination / Path(configurable.WORKERS[backend]).name).read_bytes(), data)
        del env["LOCALLORE_D04_CONFIGURABLE_CPU_SHA256"]
        self.assertNotEqual(stage().returncode, 0)
        del env["LOCALLORE_D04_CONFIGURABLE_CPU_SOURCE"]
        self.assertIn("Configurable Vulkan requires", stage().stderr)
        del env["LOCALLORE_D04_CONFIGURABLE_VULKAN_SOURCE"], env["LOCALLORE_D04_CONFIGURABLE_VULKAN_SHA256"]
        result = stage()
        self.assertEqual(result.returncode, 0, result.stderr)
        for destination in destinations:
            self.assertTrue(all(not (destination / Path(name).name).exists() for name in configurable.MEMBERS))


if __name__ == "__main__":
    unittest.main()
