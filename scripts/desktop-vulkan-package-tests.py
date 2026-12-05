"""Synthetic Windows packaging/staging tests; never execute a worker or load a model."""

import argparse
import json
import os
from pathlib import Path
import runpy
import subprocess
import tempfile
import unittest
from unittest.mock import patch
from zipfile import ZipFile

import desktop_vulkan_worker as vulkan


SCRIPTS = Path(__file__).resolve().parent
PACKAGE = runpy.run_path(str(SCRIPTS / "desktop-package.py"))["build"].__globals__
ASSEMBLE = runpy.run_path(str(SCRIPTS / "assemble-free-windows.py"))["assemble"]
STEAM = runpy.run_path(str(SCRIPTS / "stage-steam.py"))["stage"]
GUI = runpy.run_path(str(SCRIPTS / "desktop_package_fixture.py"))["gui_executable_header"]
CPU = b"MZ synthetic pinned CPU worker"
GPU = b"MZ synthetic approved Vulkan worker"
SHA = PACKAGE["sha"]
APPROVED = SHA(GPU)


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

    def seal(self, files, approved):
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
        cpu_pin = "b5dd124e484c67c9dda5aebb2cdff1878ccefd0fba99aba4788e00a166f68434"
        script.write_text(original.replace(cpu_pin, SHA(CPU)))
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


if __name__ == "__main__":
    unittest.main()
