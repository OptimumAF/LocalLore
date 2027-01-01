"""Build the standalone free edition from a verified native play-build ZIP."""
import argparse
import hashlib
from io import BytesIO
import json
import shutil
from pathlib import Path
import runpy
import sys
import tempfile
from zipfile import ZIP_DEFLATED, ZIP_STORED, ZipFile, ZipInfo

sys.path.insert(0, str(Path(__file__).resolve().parent))
import desktop_configurable_workers as configurable
import desktop_vulkan_worker as vulkan


ROOT = Path(__file__).resolve().parents[1]
TITLE = ROOT / "content/stories/the-last-seat-under-saturn.locallore-title"
SHELF_TITLE = ROOT / "content/stories/when-the-river-runs-backwards.locallore-title"
GUIDE = ROOT / "docs/steam/QUICK_START.md"


def member(target, name, stream, compress=ZIP_DEFLATED):
    info = ZipInfo(name, date_time=(2026, 1, 1, 0, 0, 0))
    info.compress_type = compress
    info.create_system = 3
    info.external_attr = 0o100644 << 16
    digest = hashlib.sha256()
    size = 0
    with target.open(info, "w") as dest:
        while block := stream.read(1024 * 1024):
            dest.write(block)
            digest.update(block)
            size += len(block)
    return {"sha256": digest.hexdigest(), "bytes": size}


def assemble(base, model, output, *, vulkan_worker_sha256=None, configurable_workers=None):
    validation = runpy.run_path(str(ROOT / "scripts/desktop-package.py"))
    # Copy the verified snapshot instead of reopening a replaceable base path.
    _, base_files = validation["read_archive"](base, vulkan_worker_sha256=vulkan_worker_sha256,
                                                configurable_workers=configurable_workers)
    profile = runpy.run_path(str(ROOT / "scripts/stage-default-model.py"))
    title_files = {
        "Stories/The Last Seat Under Saturn.locallore-title": TITLE,
        "Stories/When the River Runs Backwards.locallore-title": SHELF_TITLE,
    }
    title_hashes = {name: profile["digest"](path) for name, path in title_files.items()}
    extras = {"Quick start.md": GUIDE, **title_files}
    prefix = "runtime/models/"
    extras[prefix + profile["MODEL"]] = model
    for name in (profile["LICENSE"], profile["NOTICE"]):
        extras[prefix + name] = profile["NOTICES"] / name
    manifest = json.loads(base_files["build-manifest.json"])
    if ("LocalLore.portable" not in base_files or manifest["frontend_task"] != "build"
            or manifest["featured_title_sha256"] != title_hashes["Stories/The Last Seat Under Saturn.locallore-title"]
            or manifest["shelf_title_sha256"] != [title_hashes["Stories/When the River Runs Backwards.locallore-title"]]):
        raise ValueError("Build the portable game with Saturn featured and River on the reviewed shelf.")
    with ZipFile(output, "w") as target:
        files = {}
        for name in sorted(base_files):
            files[name] = member(target, name, BytesIO(base_files.pop(name)))
        for name, path in sorted(extras.items()):
            if name in files:
                raise ValueError(f"Duplicate release member: {name}")
            with path.open("rb") as stream:
                compression = ZIP_STORED if path == model else ZIP_DEFLATED
                files[name] = member(target, name, stream, compression)
        if (files[prefix + profile["MODEL"]] != {"sha256": profile["MODEL_HASH"], "bytes": profile["MODEL_BYTES"]}
                or files[prefix + profile["LICENSE"]]["sha256"] != profile["LICENSE_HASH"]):
            raise ValueError("The bundled model or publisher license differs from the reviewed revision.")
        if any(files[name]["sha256"] != expected for name, expected in title_hashes.items()):
            raise ValueError("A bundled title changed during packaging.")
        if manifest.get("kind") == validation["RELEASE_KIND"]:
            sources = {"Quick start.md": "docs/steam/QUICK_START.md", **validation["QWEN_DOCS"]}
            for name, source in sources.items():
                if files[name]["sha256"] != manifest["source_inputs_sha256"][source]:
                    raise ValueError(f"Release input mismatch: {name}")
        receipt = {"edition": "standalone", "source_commit": manifest["source_commit"],
                   "model_weights_included": True, "files": files,
                   **configurable.manifest_fields(configurable_workers)}
        if vulkan_worker_sha256 is not None:
            receipt[vulkan.MANIFEST_KEY] = vulkan_worker_sha256
        reader = BytesIO(json.dumps(receipt, indent=2, sort_keys=True).encode("utf-8"))
        member(target, "distribution-manifest.json", reader)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("base", "model", "output"):
        p.add_argument("--" + name, type=Path, required=True)
    p.add_argument("--vulkan-worker-sha256", help="Independently reviewed lowercase SHA-256 of the packaged Vulkan worker")
    configurable.add_arguments(p)
    args = p.parse_args()
    output = args.output.resolve()
    if output.is_relative_to(ROOT) or output.exists():
        p.error("Choose a new ZIP outside the checkout.")
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=output.parent, suffix=".partial", delete=False) as f:
        temporary = Path(f.name)
    try:
        assemble(args.base, args.model, temporary, vulkan_worker_sha256=args.vulkan_worker_sha256,
                 configurable_workers=configurable.approvals(args))
        with ZipFile(temporary) as archive:
            if archive.testzip() is not None:
                raise ValueError("ZIP integrity check failed.")
        # Scanners can hold a completed ZIP without permitting a rename. Publish
        # from the verified bytes using exclusive creation to preserve prior builds.
        with temporary.open("rb") as source, output.open("xb") as destination:
            try:
                shutil.copyfileobj(source, destination, length=1024 * 1024)
            except OSError:
                destination.close()
                output.unlink()
                raise
    finally:
        temporary.unlink(missing_ok=True)
    with output.open("rb") as stream:
        print(hashlib.file_digest(stream, "sha256").hexdigest(), output)


if __name__ == "__main__":
    main()
