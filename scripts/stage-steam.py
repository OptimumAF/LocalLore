#!/usr/bin/env python3
"""Verify a LocalLore standalone ZIP or stage it for SteamPipe. No login or upload."""
import argparse
from contextlib import contextmanager
import hashlib
import json
import re
import runpy
import shutil
import stat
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
    directories = {}
    for entry in entries:
        name = entry.filename
        parts = name.split("/")
        win = PureWindowsPath(name)
        if (entry.orig_filename != name or entry.is_dir() or win.is_absolute() or win.drive
                or "\\" in name or any(not part or part in {".", ".."}
                    or part.endswith((".", " ")) or re.search(r'[<>:"|?*\x00-\x1f]', part)
                    or re.match(r"^(CON|PRN|AUX|NUL|(?:COM|LPT)[1-9¹²³])(?:\.|$)", part, re.I)
                    for part in parts)
                or (entry.create_system == 3
                    and stat.S_IFMT(entry.external_attr >> 16) not in (0, stat.S_IFREG))):
            raise ValueError(f"invalid Windows member: {name!r}")
        folded = name.casefold()
        if folded in seen:
            raise ValueError(f"duplicate Windows member: {name}")
        seen.add(folded)
        for i in range(1, len(parts)):
            directory = "/".join(parts[:i])
            if directories.setdefault(directory.casefold(), directory) != directory:
                raise ValueError(f"case-conflicting Windows directory: {directory}")
    if seen & directories.keys():
        raise ValueError("Windows member is both a file and a directory")
    return entries


def archive_record(archive, entry):
    with archive.open(entry) as reader:
        return {"bytes": entry.file_size, "sha256": hashlib.file_digest(reader, "sha256").hexdigest()}


def validate_release_archive(archive, build, names):
    """Check the frozen base and the assembly inputs before any extraction."""
    package = runpy.run_path(str(Path(__file__).with_name("desktop-package.py")))
    if build.get("kind") != package["RELEASE_KIND"]:
        raise ValueError("Expected release package")
    base = set(build["files"]) | {"build-manifest.json"}
    if PORTABLE not in base or sum(archive.getinfo(k).file_size for k in base) > 256 * 1024**2:
        raise ValueError("Invalid release base")
    # The base verifier checks the measured Cargo profiles, executable binding,
    # worker pin and component notices. Recheck these after model assembly.
    package["validate_files"]({k: archive.read(k) for k in base}, require_license_audit=True)
    model = runpy.run_path(str(Path(__file__).with_name("stage-default-model.py")))
    inputs = build["source_inputs_sha256"]
    expected = {
        MODEL: model["MODEL_HASH"],
        "runtime/models/" + model["LICENSE"]: model["LICENSE_HASH"],
        "runtime/models/" + model["NOTICE"]: digest(model["NOTICES"] / model["NOTICE"]),
        "Quick start.md": inputs["docs/steam/QUICK_START.md"],
        "Stories/The Last Seat Under Saturn.locallore-title": build["featured_title_sha256"],
        "Stories/When the River Runs Backwards.locallore-title": build["shelf_title_sha256"][0],
    }
    for name, source in package["QWEN_DOCS"].items():
        if expected[name] != inputs[source]:
            raise ValueError(f"Release input mismatch: {name}")
    if names != base | expected.keys() | {EDITION_MANIFEST}:
        raise ValueError("Unexpected release files")
    return expected


def validate_content(archive, *, content=None, verified_extraction=None, expected_source=None, require_release=False,
                     vulkan_worker_sha256=None, configurable_workers=None):
    entries = safe_members(archive)
    build = read_json(archive, "build-manifest.json")
    edition = read_json(archive, EDITION_MANIFEST)
    model = read_json(archive, "runtime/profile-v1.json")
    base = build.get("files")
    names = {e.filename for e in entries}
    inventory = edition.get("files")
    commit = build.get("source_commit")
    if not isinstance(commit, str) or not re.fullmatch("[0-9a-f]{40}", commit):
        raise ValueError("invalid package source commit")
    if expected_source is not None and commit != expected_source:
        raise ValueError("source commit mismatch")
    if (edition.get("edition") != "standalone" or edition.get("model_weights_included") is not True
            or not isinstance(base, dict) or not isinstance(inventory, dict)
            or edition.get("source_commit") != commit or set(inventory) != names - {EDITION_MANIFEST}):
        raise ValueError("invalid standalone distribution manifest")
    if "LICENSE" not in names or archive.getinfo("LICENSE").file_size > 65536:
        raise ValueError("missing or oversized first-party license")
    companions = POLYFORM_COMPANIONS if b"PolyForm Noncommercial License" in archive.read("LICENSE") else set()
    required = FIXED | MODEL_FILES | companions
    if not required <= names:
        raise ValueError("expected standalone program, portable marker and licensed default model")
    if not set(base) <= names or build["dev_harness"] or build["target"] != "x86_64-pc-windows-msvc":
        raise ValueError("expected complete Windows x64 player package")
    release_pins = validate_release_archive(archive, build, names) if require_release else {}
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
    portable = archive.getinfo(PORTABLE)
    if (portable.file_size != 0 or archive_record(archive, portable) != inventory[PORTABLE]
            or (PORTABLE in base and base[PORTABLE] != inventory[PORTABLE])):
        raise ValueError("invalid portable marker")
    featured = build.get("featured_title_sha256")
    shelf = build.get("shelf_title_sha256", [])
    if not isinstance(shelf, list) or any(not isinstance(s, str) or not re.fullmatch("[0-9a-f]{64}", s)
                                        for s in ([featured] if featured else []) + shelf):
        raise ValueError("invalid embedded shelf")
    roster = set(([featured] if featured else []) + shelf)
    allowed = required | vulkan.MEMBERS | configurable.MEMBERS | {"Quick start.md"}
    titles = []
    files = {PORTABLE: inventory[PORTABLE],
             EDITION_MANIFEST: archive_record(archive, archive.getinfo(EDITION_MANIFEST))}
    for e in entries:
        name = e.filename
        if name in (PORTABLE, EDITION_MANIFEST):
            continue
        title = re.fullmatch(r"Stories/[^/]+\.locallore-title", name)
        audited = name in base and name.startswith(("NOTICES/", "SOURCES/"))
        if not (name in allowed or title or audited):
            raise ValueError(f"unexpected depot content: {name}")
        if content is None:
            actual = archive_record(archive, e)
        else:
            destination = content / name
            destination.parent.mkdir(exist_ok=True, parents=True)
            if verified_extraction is None:
                with archive.open(e) as reader, destination.open("xb") as writer:
                    shutil.copyfileobj(reader, writer, 1024 * 1024)
            else:
                source = verified_extraction / name
                if source.resolve(strict=True) != source or not source.is_file():
                    raise ValueError(f"expected regular file in frozen extraction: {name}")
                if archive_record(archive, e) != inventory[name]:
                    raise ValueError(f"frozen ZIP manifest mismatch: {name}")
                destination.hardlink_to(source)
            actual = {"bytes": destination.stat().st_size, "sha256": digest(destination)}
        if name in release_pins and actual["sha256"] != release_pins[name]:
            raise ValueError(f"Release input mismatch: {name}")
        if actual != inventory[name] or (name in base and actual != base[name]):
            raise ValueError(f"program manifest mismatch: {name}")
        if name == MODEL and (actual["bytes"] != model["model_bytes"] or actual["sha256"] != model["model_sha256"]):
            raise ValueError("model differs from pinned CPU profile")
        if title:
            titles.append(actual["sha256"])
        files[name] = actual
    if not roster or len(titles) != len(roster) or set(titles) != roster:
        raise ValueError("title files do not match the embedded shelf")
    return commit, dict(sorted(files.items()))


def verify_extraction(root, files, *, allow_player_data=False):
    if allow_player_data:
        # Do not traverse a linked ancestor of the supplied installation.
        root = root.absolute()
        for parent in reversed(root.parents):
            info = parent.lstat()
            if (not stat.S_ISDIR(info.st_mode)
                    or getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT):
                raise ValueError("expected an ordinary installation directory and ancestors")
    directories = {parent.as_posix() for name in files for parent in Path(name).parents}
    remaining = set(files)
    pending = [root]
    while pending:
        path = pending.pop()
        name = path.relative_to(root).as_posix()
        info = path.lstat()
        if (stat.S_ISLNK(info.st_mode)
                or getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT):
            raise ValueError(f"linked extraction member: {name}")
        if allow_player_data and name == "Player Data" and stat.S_ISDIR(info.st_mode):
            # Portable saves and settings are private. Do not enumerate or hash them.
            continue
        if name in directories and stat.S_ISDIR(info.st_mode):
            pending.extend(path.iterdir())
        elif name not in remaining or not stat.S_ISREG(info.st_mode):
            raise ValueError(f"unexpected extraction member: {name}")
        else:
            expected = files[name]
            if info.st_size != expected["bytes"] or digest(path) != expected["sha256"]:
                raise ValueError(f"extraction member differs from ZIP: {name}")
            remaining.remove(name)
    if remaining:
        raise ValueError(f"missing extraction member: {min(remaining)}")


@contextmanager
def approved_zip(package, expected):
    with package.open("rb") as source:
        sha = hashlib.file_digest(source, "sha256").hexdigest()
        if sha != expected.lower():
            raise ValueError("ZIP hash mismatch")
        source.seek(0)
        with zipfile.ZipFile(source) as archive:
            yield sha, archive


def verify_standalone(args):
    if not re.fullmatch("[0-9a-fA-F]{40}", args.source_commit):
        raise ValueError("supply the full expected source commit")
    with approved_zip(args.package, args.sha256) as (sha, archive):
        commit, files = validate_content(
            archive, expected_source=args.source_commit.lower(), require_release=getattr(args, 'require_release', False),
            vulkan_worker_sha256=args.vulkan_worker_sha256, configurable_workers=configurable.approvals(args))
    if args.verified_extraction is not None:
        verify_extraction(args.verified_extraction, files)
    played_installation = getattr(args, "played_installation", None)
    if played_installation is not None:
        verify_extraction(played_installation, files, allow_player_data=True)
    receipt = {"format": "locallore-standalone-verify-v1", "edition": "standalone",
               "source_commit": commit, "sha256": sha, "files": len(files),
               "uncompressed_bytes": sum(file["bytes"] for file in files.values()),
               "extraction_verified": args.verified_extraction is not None}
    if getattr(args, "require_release", False):
        receipt["release_profile_verified"] = True
    if played_installation is not None:
        receipt["played_installation_payload_verified"] = True
    print(json.dumps(receipt, sort_keys=True))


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


def finish_stage(pending, output):
    # A scanner can hold the completed directory beyond the old 4.2 s window.
    # Retry just the Windows move, with at most 29.15 s of scheduled waiting.
    retries = 32
    for attempt in range(retries + 1):
        if output.exists() or output.is_symlink():
            raise ValueError("output exists; choose a new directory")
        try:
            pending.rename(output)
            return
        except OSError as exc:
            if getattr(exc, "winerror", None) != 32 or attempt == retries:
                raise
            time.sleep(min(0.15 * (attempt + 1), 1.0))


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
    with approved_zip(args.package, args.sha256) as (sha, archive), \
            tempfile.TemporaryDirectory(dir=output.parent) as scratch:
        pending = Path(scratch) / "stage"
        pending.mkdir()
        commit, files = validate_content(archive, content=pending / "content", verified_extraction=extraction,
                                         require_release=getattr(args, 'require_release', False),
                                         vulkan_worker_sha256=vulkan_sha, configurable_workers=configurable_workers)
        del files[PORTABLE], files[EDITION_MANIFEST]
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
        if getattr(args, "require_release", False):
            manifest["release_profile_verified"] = True
        if vulkan_sha is not None:
            manifest[vulkan.MANIFEST_KEY] = vulkan_sha
        (pending / "depot-manifest.json").write_text(json.dumps(manifest, sort_keys=True, indent=2) + "\n",
                                                     encoding="utf-8")
        finish_stage(pending, output)
    print(f"{commit} | {len(files)} depot files | {manifest['installed_bytes']:,} bytes | {output}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path)
    parser.add_argument("output", type=Path, nargs="?", help="new depot directory (staging only)")
    parser.add_argument("--sha256", required=True)
    parser.add_argument("--verify-standalone", action="store_true", help="check the exact ZIP without staging")
    parser.add_argument("--require-release", action="store_true",
                        help="require production Cargo profile evidence for the packaged executable")
    parser.add_argument("--source-commit", help="expected full source commit for standalone verification")
    parser.add_argument("--vulkan-worker-sha256", help="Independently reviewed lowercase SHA-256 of the packaged Vulkan worker")
    configurable.add_arguments(parser)
    parser.add_argument("--app-id", type=int)
    parser.add_argument("--depot-id", type=int)
    extraction = parser.add_mutually_exclusive_group()
    extraction.add_argument("--verified-extraction", type=Path,
                        help="check a frozen extraction, or hard-link its payload when staging")
    extraction.add_argument("--played-installation", type=Path,
                            help="verify a standalone installation without reading its Player Data directory")
    parser.add_argument("--webview-installer", type=Path)
    parser.add_argument("--webview-sha256")
    args = parser.parse_args()
    if args.verify_standalone:
        if not args.source_commit or any(value is not None for value in
                (args.output, args.app_id, args.depot_id, args.webview_installer, args.webview_sha256)):
            parser.error("standalone verification requires --source-commit and no staging options")
    elif args.output is None or args.source_commit is not None or args.played_installation is not None:
        parser.error("staging requires an output directory and no --source-commit or --played-installation")
    try:
        (verify_standalone if args.verify_standalone else stage)(args)
    except (KeyError, ValueError, OSError, zipfile.BadZipFile) as exc:
        action = "verify standalone ZIP" if args.verify_standalone else "stage Steam depot"
        parser.exit(1, f"Cannot {action}: {exc}\n")
