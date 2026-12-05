#!/usr/bin/env python3
"""Stage a reviewed LocalLore standalone ZIP for SteamPipe. No login or upload."""
import argparse
import hashlib
import json
import re
import shutil
import sys
import tempfile
import time
import zipfile
from pathlib import Path, PureWindowsPath

sys.path.insert(0, str(Path(__file__).resolve().parent))
import desktop_configurable_workers as configurable
import desktop_vulkan_worker as vulkan

EXE = "LocalLore Desktop.exe"
MODEL = "runtime/models/Qwen3-0.6B-Q8_0.gguf"
MODEL_FILES = {MODEL, "runtime/models/LICENSE-Qwen.txt", "runtime/models/Qwen-model-notice.txt"}
PORTABLE = "LocalLore.portable"
EDITION_MANIFEST = "distribution-manifest.json"
POLYFORM_COMPANIONS = {"LICENSE-APACHE-2.0.txt", "COMMERCIAL_AND_CREATOR_TERMS.md"}
FIXED = {"LICENSE", EXE, "runtime/profile-v1.json", "runtime/locallore-llama-worker.exe",
         "README.txt", "build-manifest.json", PORTABLE}


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def read_json(archive, name):
    if archive.getinfo(name).file_size > 2 * 1024 * 1024:
        raise ValueError(f"oversized metadata: {name}")
    return configurable.read_manifest(archive.read(name))


def safe_members(archive):
    entries = archive.infolist()
    if len(entries) > 2048 or sum(e.file_size for e in entries) > 2 * 1024**3:
        raise ValueError("unexpected release size")
    seen = set()
    for entry in entries:
        name = entry.filename
        parts = name.split("/")
        win = PureWindowsPath(name)
        if (entry.orig_filename != name or entry.is_dir() or win.is_absolute() or win.drive
                or "\\" in name or any(not part or part in {".", ".."}
                    or part.endswith((".", " ")) or re.search(r'[<>:"|?*\x00-\x1f]', part)
                    or re.match(r"^(CON|PRN|AUX|NUL|(?:COM|LPT)[1-9])(?:\.|$)", part, re.I)
                    for part in parts)):
            raise ValueError(f"invalid Windows member: {name!r}")
        folded = name.casefold()
        if folded in seen:
            raise ValueError(f"duplicate Windows member: {name}")
        seen.add(folded)
    return entries


def copy_content(archive, content, verified_extraction=None, *, vulkan_worker_sha256=None,
                 configurable_workers=None):
    entries = safe_members(archive)
    build = read_json(archive, "build-manifest.json")
    edition = read_json(archive, EDITION_MANIFEST)
    model = read_json(archive, "runtime/profile-v1.json")
    base = build.get("files")
    names = {e.filename for e in entries}
    inventory = edition.get("files")
    if (edition.get("edition") != "standalone" or edition.get("model_weights_included") is not True
            or not isinstance(base, dict) or not isinstance(inventory, dict)
            or edition.get("source_commit") != build["source_commit"] or set(inventory) != names - {EDITION_MANIFEST}):
        raise ValueError("invalid standalone distribution manifest")
    if "LICENSE" not in names or archive.getinfo("LICENSE").file_size > 65536:
        raise ValueError("missing or oversized first-party license")
    companions = POLYFORM_COMPANIONS if b"PolyForm Noncommercial License" in archive.read("LICENSE") else set()
    required = FIXED | MODEL_FILES | companions
    if not required <= names:
        raise ValueError("expected standalone program, portable marker and licensed default model")
    if not set(base) <= names or build["dev_harness"] or build["target"] != "x86_64-pc-windows-msvc":
        raise ValueError("expected complete Windows x64 player package")
    vulkan.validate_layout(base, build, vulkan_worker_sha256)
    vulkan.validate_layout(names, edition, vulkan_worker_sha256)
    configurable.validate_layout(base, build, configurable_workers)
    configurable.validate_layout(names, edition, configurable_workers)
    for backend, approved in (configurable_workers or {}).items():
        name = configurable.WORKERS[backend]
        entry = archive.getinfo(name)
        configurable.validate_zip_member(entry)
        # Check even when the copy will hard-link a verified extraction.
        data = archive.read(entry)
        configurable.validate_worker(name, data, approved)
        configurable.validate_inventory(name, data, approved, base)
        configurable.validate_inventory(name, data, approved, inventory)
    if vulkan_worker_sha256 is not None:
        if (archive.getinfo(vulkan.WORKER).file_size > vulkan.MAX_BYTES
                or archive.getinfo(vulkan.CHECKSUM).file_size != vulkan.DIGEST_BYTES):
            raise ValueError("Invalid Vulkan worker or checksum size")
        worker, checksum = archive.read(vulkan.WORKER), archive.read(vulkan.CHECKSUM)
        vulkan.validate_payload(worker, checksum, vulkan_worker_sha256)
        for name, data in ((vulkan.WORKER, worker), (vulkan.CHECKSUM, checksum)):
            expected = {"bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}
            if base[name] != expected or inventory[name] != expected:
                raise ValueError(f"Vulkan worker inventory mismatch: {name}")
    if (archive.read(PORTABLE) != b"" or inventory[PORTABLE] != {"bytes": 0, "sha256": hashlib.sha256(b"").hexdigest()}
            or not re.fullmatch("[0-9a-f]{40}", build["source_commit"])):
        raise ValueError("invalid package identity")
    roster = {s for s in [build.get("featured_title_sha256"), *build.get("shelf_title_sha256", [])] if s}
    allowed = required | vulkan.MEMBERS | configurable.MEMBERS | {"Quick start.md"}
    titles = []
    files = {}
    for e in entries:
        name = e.filename
        if name in (PORTABLE, EDITION_MANIFEST):
            continue
        title = re.fullmatch(r"Stories/[^/]+\.locallore-title", name)
        audited = name in base and name.startswith(("NOTICES/", "SOURCES/"))
        if not (name in allowed or title or audited):
            raise ValueError(f"unexpected depot content: {name}")
        destination = content / name
        destination.parent.mkdir(exist_ok=True, parents=True)
        with archive.open(e) as reader:
            if verified_extraction is None:
                with destination.open("xb") as writer:
                    shutil.copyfileobj(reader, writer, 1024 * 1024)
            else:
                source = verified_extraction / name
                if source.resolve(strict=True) != source or not source.is_file():
                    raise ValueError(f"expected regular file in frozen extraction: {name}")
                archived_hash = hashlib.file_digest(reader, "sha256").hexdigest()
                if archived_hash != inventory[name]["sha256"]:
                    raise ValueError(f"frozen ZIP manifest mismatch: {name}")
                destination.hardlink_to(source)
        actual = {"bytes": destination.stat().st_size, "sha256": digest(destination)}
        if actual != inventory[name] or (name in base and actual != base[name]):
            raise ValueError(f"program manifest mismatch: {name}")
        if name == MODEL and (actual["bytes"] != model["model_bytes"] or actual["sha256"] != model["model_sha256"]):
            raise ValueError("model differs from pinned CPU profile")
        if title:
            titles.append(actual["sha256"])
        files[name] = actual
    if not roster or len(titles) != len(roster) or set(titles) != roster:
        raise ValueError("title files do not match the embedded shelf")
    return build["source_commit"], dict(sorted(files.items()))


def write_scripts(directory, app_id, depot_id, has_webview):
    directory.mkdir()
    extension = ".vdf" if app_id else ".vdf.in"
    app = str(app_id or "@APP_ID@")
    depot = str(depot_id or "@DEPOT_ID@")
    (directory / ("depot-windows" + extension)).write_text(
        f'"DepotBuildConfig"\n{{\n  "DepotID" "{depot}"\n  "FileMapping"\n  {{\n'
        '    "LocalPath" "*"\n    "DepotPath" "."\n    "Recursive" "1"\n  }\n'
        + ('  "InstallScript" "install-webview.vdf"\n' if has_webview else '') + '}\n', encoding="utf-8")
    for name, preview in [("preview", "1"), ("build", "0")]:
        (directory / (name + extension)).write_text(
            f'"AppBuild"\n{{\n  "AppID" "{app}"\n  "Desc" "LocalLore Windows candidate"\n'
            f'  "Preview" "{preview}"\n  "ContentRoot" "../content"\n  "BuildOutput" "../output"\n'
            f'  "Depots"\n  {{\n    "{depot}" "depot-windows.vdf"\n  }}\n}}\n', encoding="utf-8")


def webview_prerequisite(content, installer, expected):
    # The release operator supplies the approved Microsoft Evergreen x64 offline
    # installer and its independently reviewed digest. Never fetch it during staging.
    destination = content / "prerequisites/MicrosoftEdgeWebView2RuntimeInstallerX64.exe"
    destination.parent.mkdir()
    shutil.copyfile(installer, destination)
    observed = digest(destination)
    if observed != expected.lower():
        raise ValueError("WebView2 installer differs from approved digest")
    script = content / "install-webview.vdf"
    script.write_text(
        '"InstallScript"\n{\n  "Run Process"\n  {\n    "LocalLoreWebView2Evergreen"\n    {\n'
        '      "Process 1" "%INSTALLDIR%\\\\prerequisites\\\\MicrosoftEdgeWebView2RuntimeInstallerX64.exe"\n'
        '      "Command 1" "/silent /install"\n      "AsCurrentUser" "1"\n'
        '      "HasRunKey" "HKEY_CURRENT_USER\\\\Software\\\\LocalLore\\\\Prerequisites"\n'
        '      "NoCleanUp" "1"\n    }\n  }\n}\n', encoding="utf-8")
    return {path.relative_to(content).as_posix(): {"bytes": path.stat().st_size, "sha256": digest(path)}
            for path in (destination, script)}


def stage(args):
    output = args.output.absolute()
    if output.exists():
        raise ValueError("output exists; choose a new directory")
    output.parent.mkdir(exist_ok=True, parents=True)
    if bool(args.app_id is not None) != bool(args.depot_id is not None):
        raise ValueError("supply the assigned app ID and depot ID together")
    if any(i is not None and not 0 < i < 2**32 for i in (args.app_id, args.depot_id)):
        raise ValueError("IDs must be positive uint32 values")
    if bool(args.webview_installer) != bool(args.webview_sha256):
        raise ValueError("supply the approved WebView2 x64 offline installer and digest together")
    extraction = args.verified_extraction
    if extraction is not None:
        extraction = extraction.resolve(strict=True)
        if not extraction.is_dir():
            raise ValueError("expected a frozen standalone extraction directory")
    vulkan_sha = args.vulkan_worker_sha256
    configurable_workers = configurable.approvals(args)
    configurable_fields = configurable.manifest_fields(configurable_workers)
    with args.package.open("rb") as source, tempfile.TemporaryDirectory(dir=output.parent) as scratch:
        sha = hashlib.file_digest(source, "sha256").hexdigest()
        if sha != args.sha256.lower():
            raise ValueError("ZIP hash mismatch")
        source.seek(0)
        pending = Path(scratch) / "stage"
        pending.mkdir()
        with zipfile.ZipFile(source) as archive:
            commit, files = copy_content(archive, pending / "content", extraction, vulkan_worker_sha256=vulkan_sha,
                                         configurable_workers=configurable_workers)
        if args.webview_installer:
            files.update(webview_prerequisite(pending / "content", args.webview_installer, args.webview_sha256))
        edition_file = pending / "content" / EDITION_MANIFEST
        edition = {"edition": "steam", "source_commit": commit, "model_weights_included": True, "files": files,
                   **configurable_fields}
        if vulkan_sha is not None:
            edition[vulkan.MANIFEST_KEY] = vulkan_sha
        edition_file.write_text(json.dumps(edition, sort_keys=True, indent=2) + "\n", encoding="utf-8")
        files[EDITION_MANIFEST] = {"bytes": edition_file.stat().st_size, "sha256": digest(edition_file)}
        write_scripts(pending / "scripts", args.app_id, args.depot_id, bool(args.webview_installer))
        (pending / "output").mkdir()
        manifest = {"format": "locallore-steam-depot-stage-v1", "source_commit": commit,
                    "standalone_sha256": sha, "app_id": args.app_id, "depot_id": args.depot_id,
                    "launch": {"executable": EXE, "arguments": "", "os": "windows", "architecture": "64"},
                    "webview_evergreen_installer_in_depot": bool(args.webview_installer),
                    "installed_bytes": sum(f["bytes"] for f in files.values()), "files": files,
                    **configurable_fields}
        if vulkan_sha is not None:
            manifest[vulkan.MANIFEST_KEY] = vulkan_sha
        (pending / "depot-manifest.json").write_text(json.dumps(manifest, sort_keys=True, indent=2) + "\n",
                                                     encoding="utf-8")
        # Match desktop-package's bounded retry for a scanner or indexer
        # temporarily holding the freshly staged payload open on Windows.
        for attempt in range(8):
            try:
                pending.rename(output)
                break
            except OSError as exc:
                if getattr(exc, "winerror", None) != 32 or attempt == 7:
                    raise
                time.sleep(0.15 * (attempt + 1))
    print(f"{commit} | {len(files)} depot files | {manifest['installed_bytes']:,} bytes | {output}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--sha256", required=True)
    parser.add_argument("--vulkan-worker-sha256", help="Independently reviewed lowercase SHA-256 of the packaged Vulkan worker")
    configurable.add_arguments(parser)
    parser.add_argument("--app-id", type=int)
    parser.add_argument("--depot-id", type=int)
    parser.add_argument("--verified-extraction", type=Path,
                        help="hard-link verified files from a frozen same-volume extraction; keep both trees read-only")
    parser.add_argument("--webview-installer", type=Path)
    parser.add_argument("--webview-sha256")
    try:
        stage(parser.parse_args())
    except (KeyError, ValueError, OSError, zipfile.BadZipFile) as exc:
        parser.exit(1, f"Cannot stage Steam depot: {exc}\n")
