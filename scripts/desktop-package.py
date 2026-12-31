#!/usr/bin/env python3
"""Build/inspect an unsigned Windows developer folder. Never starts the app/worker.

Provision locked dependencies first. The CPU worker pin is fixed; the optional
Vulkan worker requires an independently reviewed local build and SHA-256.
No model downloads, installer, updater, signing, or release publication.
"""
from __future__ import annotations

import argparse
import hashlib
from io import BytesIO
from itertools import pairwise
import json
from ntpath import isreserved
import os
from pathlib import Path
import re
import stat
import struct
import subprocess
import sys
import time
import uuid
import zipfile
import zlib

# The pinned Windows embeddable Python can omit the script directory.
sys.path.insert(0, str(Path(__file__).resolve().parent))
import desktop_configurable_workers as configurable
import desktop_vulkan_worker as vulkan

ROOT = Path(__file__).resolve().parents[1]
WORKER_SHA = "b5dd124e484c67c9dda5aebb2cdff1878ccefd0fba99aba4788e00a166f68434"
NODE_VERSION = "v24.22.1"
NPM_VERSION = "11.19.1"
RUNTIME_COMMIT = "620d2225cc436ab0b001e3200e590e3b286ef9ab"
PROJECT_LICENSE_FILES = {"LICENSE", "LICENSE-APACHE-2.0.txt", "COMMERCIAL_AND_CREATOR_TERMS.md"}
SOURCE_PATHS = ["apps/desktop", "crates", "native/llama-worker", "Cargo.toml",
                "Cargo.lock", "rust-toolchain.toml", *sorted(PROJECT_LICENSE_FILES), "licenses/desktop",
                ".gitattributes", "scripts/desktop_vulkan_worker.py",
                "scripts/desktop_configurable_workers.py"]


def windows_readme(*, vulkan_worker: bool, optional_models: bool) -> str:
    backend = "It runs on your CPU."
    if vulkan_worker:
        backend = "It can run on your CPU or use Vulkan hardware acceleration."
    optional_note = ""
    if optional_models:
        optional_note = (
            "Optional model weights are separate from the free Windows ZIP and Steam depot.\n"
            "If you approve a download in Settings, the game uses the publisher's HTTPS link.\n\n"
        )
    return rf"""LocalLore for Windows x64 (unsigned review build)

Before you start
Steam lists Windows 11 24H2 (64-bit), a dual-core x86-64 CPU with AVX2,
4 GB RAM (4096 MB) and 2 GB of free space (2048 MB). Use a keyboard and mouse.
The bundled CPU model needs no dedicated GPU. This review build still needs
a clean install test on a PC at the listed minimum.

For the standalone game, extract the entire ZIP to a writable folder and open
LocalLore Desktop.exe. For a Steam copy, install online and choose Play.
In Discover, pick a story, start its opening and type what you want to say
or do. Library → Continue returns to your saved episode.

Keeping your progress
If LocalLore.portable is beside the executable, your campaigns, preferences
and drafts live in the Player Data folder beside it. Deleting that folder or
its parent deletes those local saves. Before updating, quit LocalLore and copy
Player Data somewhere outside the installation. Extract the new ZIP to a fresh
writable folder and copy your backed-up Player Data into it before first launch.
Keep the backup until you have resumed your episode.

This update keeps a separate library in Library-v2. The previous version
continues from your earlier saves. Return to this version to continue newer
stories. Changes stay in the version where you made them. Back up the entire
profile folder, including Library-v2, after closing the game. If the earlier
version crashed and the update cannot open your library, open the earlier
version and quit it normally before retrying the update.

Steam uses %LOCALAPPDATA%\org.locallore.desktop.spike for your player data.
Quit LocalLore before backing up that directory. To transfer a played campaign,
use Settings → Save archives. Sharing an exported title starts its recipient at
the authored opening.

Local dialogue
The free Windows ZIP and Steam depot include Qwen3-0.6B Q8_0 in runtime/models/.
{backend}
Keep the runtime folder with the game.
Developer packages built without weights require the pinned GGUF for local
dialogue. See runtime/profile-v1.json for its identity. Bundled weights include
the publisher license in runtime/models/LICENSE-Qwen.txt.

{optional_note}Startup help
If no window opens, install or repair Microsoft Edge WebView2 Evergreen Runtime
(x64). If the dialogue worker fails, check the runtime folder and the Microsoft
Visual C++ 2022 x64 Redistributable including OpenMP. See Quick start.md in
the full game package for Microsoft links. On a managed PC, ask your administrator.
If files are missing, verify the installation in Steam or extract the entire
ZIP to a fresh folder. Keep the original folder and your saved progress.

If a local reply stops after your turn is saved, choose Retry local reply to
continue the same turn. If the model cannot load, open Tools and choose
Play with story rules only.

The model is experimental; supported English single actions and literal dialogue
have bounded guards. Narrative quality and offline qualification remain pending.
Stories, submitted drafts and selected exports are plaintext private data. OS
backups/clipboard/synced folders and compromised devices are outside app privacy.
Clean-profile launch, update/uninstall retention, network-denied journeys and
installer/prerequisite behavior require separate qualification. No app or worker
was started by the packaging script. First-party terms and the Required Notice are in
LICENSE. See COMMERCIAL_AND_CREATOR_TERMS.md for the owner-approved additional
permissions and LICENSE-APACHE-2.0.txt for prior covered versions. Component
notices and exact build provenance are in NOTICES and build-manifest.json.
The MPL-selected upstream source archives are included in SOURCES/MPL/*.crate
(standard gzip-compressed tar archives). NOTICES/MPL-sources.json identifies
their exact versions/checksums and MPL-2.0 terms. They are public source code,
not models or saves; the app does not extract or execute them. The scoped
material inventory remains pending independent review and distribution approval.
"""


def sha(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def ordinary(path: Path, cap: int) -> bytes:
    # Refuse reparse points in every ancestor, including Windows junctions.
    for part in [path, *path.parents]:
        info = part.lstat()
        if stat.S_ISLNK(info.st_mode) or getattr(info, "st_file_attributes", 0) & 0x400:
            raise ValueError(f"Reparse input: {part.name}")
    info = path.stat()
    if not stat.S_ISREG(info.st_mode) or info.st_size > cap:
        raise ValueError(f"Invalid input size/type: {path.name}")
    return path.read_bytes()


def validate_worker(path: Path) -> bytes:
    data = ordinary(path, 16 * 1024 * 1024)
    if not data.startswith(b"MZ") or sha(data) != WORKER_SHA:
        raise ValueError("UnapprovedWorker")
    return data


def run(args: list[str], *, cwd: Path = ROOT, env: dict | None = None) -> str:
    result = subprocess.run(args, cwd=cwd, env=env, check=False,
                            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
                            stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                            text=True, encoding="utf-8", errors="replace")
    print(result.stdout, end="", flush=True)
    result.check_returncode()
    return result.stdout.strip()


def encode(value: object) -> bytes:
    return (json.dumps(value, indent=2, sort_keys=True, ensure_ascii=False) + "\n").encode()


def source_inventory() -> tuple[str, dict[str, str]]:
    dirty = run(["git", "status", "--porcelain", "--untracked-files=all", "--", *SOURCE_PATHS])
    if dirty:
        raise ValueError("Build inputs must be committed and clean")
    commit = run(["git", "rev-parse", "HEAD"])
    listed = subprocess.check_output(["git", "ls-files", "-z", "--", *SOURCE_PATHS],
                                     cwd=ROOT).decode("utf-8")
    files = {name: sha(ordinary(ROOT / name, 4 * 1024 * 1024))
             for name in listed.split("\0") if name}
    return commit, files


LICENSE_SCOPE = "windows-x64-normal-developer-folder-component-notices-v1"
CATALOG_PATH = "licenses/desktop/catalog-v1.json"


def relative_name(value: str) -> str:
    if not isinstance(value, str) or any(
        part in {"", ".", ".."} or not re.fullmatch(r"[A-Za-z0-9_. +()-]+", part)
        for part in value.split("/")
    ):
        raise ValueError("Invalid license material path")
    return value


def license_catalog() -> tuple[dict, str]:
    raw = ordinary(ROOT / CATALOG_PATH, 2 * 1024 * 1024)
    catalog = json.loads(raw)
    if (not isinstance(catalog, dict) or
            catalog.get("schema") != "locallore-desktop-license-catalog-v1" or
            catalog.get("scope") != LICENSE_SCOPE or
            catalog.get("target") != "x86_64-pc-windows-msvc" or
            catalog.get("worker_sha256") != WORKER_SHA or
            catalog.get("runtime_commit") != RUNTIME_COMMIT or
            catalog.get("review_complete") is not False or
            catalog.get("distribution_approved") is not False):
        raise ValueError("Unsupported license catalog")
    if not 1 <= len(catalog.get("packages", [])) <= 512:
        raise ValueError("License catalog package budget")
    if not 0 <= len(catalog.get("mpl_sources", [])) <= 5:
        raise ValueError("License source archive count")
    if not 0 < catalog.get("source_archives_byte_cap", 0) <= 262144:
        raise ValueError("License source archive budget")
    if not 0 < catalog.get("source_archives_each_byte_cap", 0) <= 131072:
        raise ValueError("License source archive budget")
    if (len(catalog.get("frontend", [])) > 16 or len(catalog.get("additional_notices", [])) > 64 or
            len(catalog.get("verified_cached_inputs", [])) > 16 or
            not isinstance(catalog.get("remaining_gaps"), list) or
            len(catalog["remaining_gaps"]) > 16 or
            any(not isinstance(s, str) or len(s) > 512 for s in catalog["remaining_gaps"])):
        raise ValueError("License catalog component budget")
    try:
        expected_license_materials(catalog)  # Validate identities/paths before reading sources.
    except (KeyError, TypeError, AttributeError) as error:
        raise ValueError("Malformed license catalog") from error
    return catalog, sha(raw)


def package_identity(package: dict, checksum: str | None) -> dict:
    return {"name": package["name"], "version": package["version"],
            "source": package["source"], "checksum": checksum,
            "license": package["license"]}


def notice_inventory(catalog: dict) -> list[dict]:
    return [{"name": p["name"], "version": p["version"], "license": p["license"],
             "checksum": p["checksum"], "local_source": p["source"] is None,
             "notice_files": [notice["output"] for notice in p["notices"]]}
            for p in catalog["packages"]]


def mpl_source_index(catalog: dict) -> bytes:
    return encode({"schema": "locallore-desktop-mpl-source-index-v1", "license": "MPL-2.0",
                   "license_member": "NOTICES/MPL-2.0.txt",
                   "format": "Original upstream .crate gzip-compressed tar source archives; no extraction by this app.",
                   "sources": catalog["mpl_sources"]})


def expected_license_materials(catalog: dict) -> dict[str, dict]:
    result = {}

    def add(record):
        name = relative_name(record["output"])
        if name in {"NOTICES/rust-inventory.json", "NOTICES/MPL-sources.json", "NOTICES/license-audit.json"}:
            raise ValueError("Reserved generated license material")
        digest, size = record["sha256"], record["bytes"]
        if not re.fullmatch(r"[0-9a-f]{64}", digest) or not 0 < size <= 1024 * 1024:
            raise ValueError("Invalid license material identity")
        if name not in PROJECT_LICENSE_FILES and not name.startswith(("NOTICES/", "SOURCES/MPL/")):
            raise ValueError("Invalid license output namespace")
        value = {"sha256": digest, "bytes": size}
        if name in result and result[name] != value:
            raise ValueError("Conflicting license material identity")
        result[name] = value

    identities, sources = set(), set()
    combined_obligations = {
        "BSD-3-Clause AND MIT": ({"BSD-3-Clause"}, {"MIT"}),
        "Apache-2.0 AND MIT": ({"Apache-2.0"}, {"MIT"}),
        "(MIT OR Apache-2.0) AND Unicode-3.0": ({"MIT", "Apache-2.0"}, {"Unicode-3.0"}),
    }
    for package in catalog["packages"]:
        identity = (package["name"], package["version"], package["source"])
        if identity in identities or not package.get("notices") or len(package["notices"]) > 32:
            raise ValueError("Duplicate or uncovered license package")
        identities.add(identity)
        if package["source"] is not None and not re.fullmatch(r"[0-9a-f]{64}", package["checksum"] or ""):
            raise ValueError("Invalid license crate checksum")
        if " AND " in package["license"]:
            terms = {term for notice in package["notices"] for term in notice.get("license_terms", [])}
            groups = combined_obligations.get(package["license"])
            if groups is None or any(not terms.intersection(group) for group in groups):
                raise ValueError("Incomplete or unreviewed AND license coverage")
        # The catalog preserves every reviewed license text, including all AND
        # operands; no heuristic chooses one side of a combined expression.
        for notice in package["notices"]:
            if notice["output"].startswith("SOURCES/"):
                raise ValueError("Invalid license notice namespace")
            add(notice)
    for notice in catalog["additional_notices"] + catalog["frontend"]:
        root_license = notice.get("origin") == "project" and notice["output"] == notice.get("path") and notice["output"] in PROJECT_LICENSE_FILES
        if not root_license and not notice["output"].startswith("NOTICES/"):
            raise ValueError("Invalid component notice namespace")
        add(notice)
    archive_bytes = 0
    for archive in catalog["mpl_sources"]:
        package = next((p for p in catalog["packages"] if
                        (p["name"], p["version"]) == (archive["name"], archive["version"])), None)
        output = f"SOURCES/MPL/{archive['name']}-{archive['version']}.crate"
        if (package is None or package["license"] != "MPL-2.0" or
                archive["sha256"] != package["checksum"] or archive["output"] != output or
                output in sources or archive["bytes"] > catalog["source_archives_each_byte_cap"]):
            raise ValueError("Invalid MPL source archive identity")
        sources.add(output)
        archive_bytes += archive["bytes"]
        add(archive)
    mpl = {(p["name"], p["version"]) for p in catalog["packages"] if p["license"] == "MPL-2.0"}
    if mpl != {(p["name"], p["version"]) for p in catalog["mpl_sources"]} or archive_bytes > catalog["source_archives_byte_cap"]:
        raise ValueError("Incomplete or oversized MPL source coverage")
    if mpl and "NOTICES/MPL-2.0.txt" not in result:
        raise ValueError("Missing MPL source license text")
    inventory = encode(notice_inventory(catalog))
    result["NOTICES/rust-inventory.json"] = {"sha256": sha(inventory), "bytes": len(inventory)}
    index = mpl_source_index(catalog)
    result["NOTICES/MPL-sources.json"] = {"sha256": sha(index), "bytes": len(index)}
    if len(result) > 1024 or sum(item["bytes"] for item in result.values()) > 16 * 1024 * 1024:
        raise ValueError("License material aggregate budget")
    return result


def scope_audit(catalog: dict, catalog_sha256: str) -> dict:
    materials = expected_license_materials(catalog)
    return {"schema": "locallore-desktop-license-scope-audit-v1", "scope": LICENSE_SCOPE,
            "catalog_sha256": catalog_sha256, "target": catalog["target"],
            "worker_sha256": catalog["worker_sha256"], "runtime_commit": catalog["runtime_commit"],
            "runtime_profile_sha256": catalog["runtime_profile_sha256"],
            "selected_graph_sha256": catalog["selected_graph_sha256"],
            "registry_packages": catalog["registry_count"], "local_packages": catalog["local_count"],
            "frontend_packages": len(catalog["frontend"]),
            "required_material_members": len(materials),
            "required_materials_sha256": sha(encode(materials)),
            "source_archives": len(catalog["mpl_sources"]),
            "source_archive_bytes": sum(p["bytes"] for p in catalog["mpl_sources"]),
            "coverage_complete": True, "review_complete": False,
            "distribution_approved": False, "remaining_gaps": catalog["remaining_gaps"],
            "coverage_meaning": "All exact catalog material bytes included; not legal or release approval.",
            "rust_inventory_format": 2}


def collect_license_materials(meta: dict) -> tuple[dict[str, bytes], list[dict], dict]:
    """Collect only the exact reviewed normal Windows graph; no fetching/extraction."""
    try:
        import tomllib
    except ModuleNotFoundError as error:
        raise ValueError("Use the pinned Python 3.14.9 package tool") from error
    catalog, catalog_digest = license_catalog()
    workspace = Path(meta["workspace_root"]).resolve()
    if workspace not in {ROOT.resolve(), (ROOT / "apps/desktop/src-tauri").resolve()}:
        raise ValueError("Unexpected license lock owner")
    lock = tomllib.loads(ordinary(workspace / "Cargo.lock", 2 * 1024 * 1024).decode())
    checksums = {(p["name"], p["version"], p.get("source")): p.get("checksum") for p in lock["package"]}
    nodes = {node["id"]: node for node in meta["resolve"]["nodes"]}
    selected, pending = set(), [meta["resolve"]["root"]]
    while pending:
        current = pending.pop()
        if current in selected:
            continue
        if current not in nodes or len(selected) >= 512:
            raise ValueError("Invalid or oversized license graph")
        selected.add(current)
        pending.extend(dep["pkg"] for dep in nodes[current]["deps"])
    try:
        packages = sorted((p for p in meta["packages"] if p["id"] in selected),
                          key=lambda p: (p["name"], p["version"]))
        actual = [package_identity(p, checksums.get((p["name"], p["version"], p["source"]))) for p in packages]
    except (KeyError, TypeError) as error:
        raise ValueError("Malformed license dependency graph") from error
    expected = [package_identity(p, p["checksum"]) for p in catalog["packages"]]
    if (actual != expected or sha(encode(actual)) != catalog["selected_graph_sha256"] or
            sum(p["source"] is not None for p in actual) != catalog["registry_count"] or
            sum(p["source"] is None for p in actual) != catalog["local_count"]):
        raise ValueError("Unreviewed license dependency graph/version/checksum/expression")
    directories = {(p["name"], p["version"]): Path(p["manifest_path"]).parent for p in packages}
    if sha(ordinary(ROOT / "apps/desktop/package-lock.json", 2 * 1024 * 1024)) != catalog["frontend_lock_sha256"]:
        raise ValueError("Unreviewed frontend dependency lock")
    files = {}

    def put(record, data):
        if sha(data) != record["sha256"] or len(data) != record["bytes"]:
            raise ValueError("Changed or missing required license material")
        if record["output"] in files and files[record["output"]] != data:
            raise ValueError("Conflicting collected license material")
        files[record["output"]] = data

    def notice(record, directory=None):
        relative = relative_name(record["path"])
        if record["origin"] == "crate" and directory is not None:
            source = directory / relative
        elif record["origin"] == "resource" and relative.startswith("texts/"):
            source = ROOT / "licenses/desktop" / relative
        elif record["origin"] == "project" and relative in PROJECT_LICENSE_FILES | {"native/llama-worker/NOTICE"}:
            source = ROOT / relative
        else:
            raise ValueError("Unreviewed license material origin")
        put(record, ordinary(source, 1024 * 1024))

    for package in catalog["packages"]:
        for record in package["notices"]:
            notice(record, directories[(package["name"], package["version"])])
    for record in catalog["additional_notices"]:
        notice(record)
    for record in catalog["frontend"]:
        # This explicit provisioned dependency junction is resolved, as in the
        # original packager. No other reparse input is accepted by ordinary().
        directory = (ROOT / "apps/desktop/node_modules" / record["name"]).resolve()
        package = json.loads(ordinary(directory / "package.json", 65536))
        if (package.get("name"), package.get("version"), package.get("license")) != (
                record["name"], record["version"], record["license"]):
            raise ValueError("Unreviewed frontend license identity")
        put(record, ordinary(directory / "LICENSE", 65536))
    for record in catalog["verified_cached_inputs"]:
        source = directories[(record["name"], record["version"])] / relative_name(record["path"])
        data = ordinary(source, 16 * 1024 * 1024)
        if len(data) != record["bytes"] or sha(data) != record["sha256"]:
            raise ValueError("Changed embedded native input")
    for record in catalog["mpl_sources"]:
        directory = directories[(record["name"], record["version"])]
        archive = directory.parents[2] / "cache" / directory.parent.name / f"{record['name']}-{record['version']}.crate"
        put(record, ordinary(archive, catalog["source_archives_each_byte_cap"]))
    inventory = notice_inventory(catalog)
    files["NOTICES/rust-inventory.json"] = encode(inventory)
    files["NOTICES/MPL-sources.json"] = mpl_source_index(catalog)
    report = scope_audit(catalog, catalog_digest)
    files["NOTICES/license-audit.json"] = encode(report)
    return files, inventory, report


def rust_notices(env: dict) -> tuple[dict[str, bytes], list[dict], dict]:
    raw = subprocess.check_output([
        "cargo", "+1.93.1", "metadata", "--manifest-path", "apps/desktop/src-tauri/Cargo.toml",
        "--locked", "--offline", "--no-default-features", "--format-version", "1",
        "--filter-platform", "x86_64-pc-windows-msvc"], cwd=ROOT, env=env)
    return collect_license_materials(json.loads(raw))


def validate_scope_audit(files: dict[str, bytes], manifest: dict, *, required: bool = False) -> str:
    report = manifest.get("license_scope_audit")
    if manifest.get("license_audit_complete", False) is not False:
        raise ValueError("License review/approval remains pending")
    if report is None:
        if required or "NOTICES/license-audit.json" in files or any(p.startswith("SOURCES/") for p in files):
            raise ValueError("Missing scoped license audit")
        return "legacy_unreviewed"
    catalog, digest = license_catalog()
    if report != scope_audit(catalog, digest) or files.get("NOTICES/license-audit.json") != encode(report):
        raise ValueError("Untrusted scoped license audit")
    if sha(files["runtime/profile-v1.json"]) != catalog["runtime_profile_sha256"]:
        raise ValueError("Unreviewed scoped runtime profile")
    materials = expected_license_materials(catalog)
    permitted = set(materials) | {"NOTICES/license-audit.json"}
    if any(name.startswith(("NOTICES/", "SOURCES/")) and name not in permitted for name in files):
        raise ValueError("Unreviewed audited package material")
    for name, expected in materials.items():
        if name not in files or {"sha256": sha(files[name]), "bytes": len(files[name])} != expected:
            raise ValueError("Missing or changed audited license material")
    return "catalog_materials_verified_review_pending"


def require_gui_executable(data: bytes) -> None:
    if len(data) < 64 or data[:2] != b"MZ":
        raise ValueError("Invalid native executable")
    header = int.from_bytes(data[60:64], "little")
    optional = header + 24
    if header < 64 or optional > len(data) or data[header:header + 4] != b"PE\0\0":
        raise ValueError("Invalid native executable")
    optional_size = int.from_bytes(data[header + 20:header + 22], "little")
    if (optional_size < 70 or optional + optional_size > len(data)
            or data[optional:optional + 2] not in {b"\x0b\x01", b"\x0b\x02"}):
        raise ValueError("Invalid native executable")
    if int.from_bytes(data[optional + 68:optional + 70], "little") != 2:
        raise ValueError("LocalLore Desktop.exe must use the Windows GUI subsystem")


def validate_files(files: dict[str, bytes], *, require_license_audit: bool = False,
                   vulkan_worker_sha256: str | None = None, configurable_workers=None) -> None:
    fixed = {"LocalLore Desktop.exe", "runtime/locallore-llama-worker.exe",
             "runtime/profile-v1.json", "LICENSE", "README.txt", "build-manifest.json"}
    fixed.update(PROJECT_LICENSE_FILES & files.keys())
    if "LocalLore.portable" in files:
        if files["LocalLore.portable"] != b"":
            raise ValueError("Invalid portable marker")
        fixed.add("LocalLore.portable")
    if not fixed.issubset(files):
        raise ValueError("Missing package member")
    base_bytes = sum(len(data) for name, data in files.items() if name not in configurable.MEMBERS)
    if len(files) > 2048 or base_bytes > 256 * 1024 * 1024:
        raise ValueError("Package budget")
    source_catalog = license_catalog()[0] if any(p.startswith("SOURCES/") for p in files) else None
    source_names = {p["output"] for p in source_catalog["mpl_sources"]} if source_catalog else set()
    allowed = fixed | vulkan.MEMBERS | configurable.MEMBERS | source_names
    source_total = 0
    for name, data in files.items():
        parts = name.split("/")
        if (name not in allowed and not name.startswith("NOTICES/")) or any(
            p in {"", ".", ".."} or not re.fullmatch(r"[A-Za-z0-9_. +()-]+", p)
            for p in parts
        ):
            raise ValueError("Unexpected package member")
        if any(isreserved(part) for part in parts):
            raise ValueError("Reserved Windows package member")
        if name.startswith("NOTICES/") and (len(data) > 1024 * 1024 or b"\0" in data):
            raise ValueError("Invalid notice")
        if name in source_names:
            source_total += len(data)
            if len(data) > source_catalog["source_archives_each_byte_cap"] or source_total > source_catalog["source_archives_byte_cap"]:
                raise ValueError("MPL source archive budget")
    # Component order puts a file directly before any member that uses it as a directory.
    windows_members = sorted(tuple(name.lower().split("/")) for name in files)
    for parent, child in pairwise(windows_members):
        if child[:len(parent)] == parent:
            raise ValueError("Conflicting Windows package member")
    for name, cap in {"build-manifest.json": 2 * 1024 * 1024,
                      "runtime/profile-v1.json": 32768, "README.txt": 65536, "LICENSE": 65536}.items():
        if len(files[name]) > cap:
            raise ValueError("Metadata budget")
    if sha(files["runtime/locallore-llama-worker.exe"]) != WORKER_SHA:
        raise ValueError("UnapprovedWorker")
    require_gui_executable(files["LocalLore Desktop.exe"])
    profile = json.loads(files["runtime/profile-v1.json"])
    if profile.get("runtime_commit") != RUNTIME_COMMIT or profile.get("downloads") is not False:
        raise ValueError("Unexpected runtime profile")
    manifest = configurable.read_manifest(files["build-manifest.json"])
    if manifest.get("kind") != "unsigned-windows-x64-developer-folder-v1":
        raise ValueError("Unexpected package kind")
    if manifest.get("model_weights_included") is not False or manifest.get("dev_harness") is not False:
        raise ValueError("Unexpected package policy")
    vulkan.validate_layout(files, manifest, vulkan_worker_sha256)
    if vulkan_worker_sha256 is not None:
        vulkan.validate_payload(files[vulkan.WORKER], files[vulkan.CHECKSUM], vulkan_worker_sha256)
    configurable.validate_layout(files, manifest, configurable_workers)
    actual = {name: {"sha256": sha(data), "bytes": len(data)}
              for name, data in files.items() if name != "build-manifest.json"}
    if manifest.get("files") != actual:
        raise ValueError("Package inventory mismatch")
    for backend, approved in (configurable_workers or {}).items():
        name = configurable.WORKERS[backend]
        configurable.validate_worker(name, files[name], approved)
        configurable.validate_inventory(name, files[name], approved, manifest["files"])
    validate_scope_audit(files, manifest, required=require_license_audit)


def validate_zip_layout(raw: bytes, archive: zipfile.ZipFile, entries: list[zipfile.ZipInfo]) -> None:
    # Our seekable writer emits one contiguous single-disk ZIP, with no ZIP64
    # extensions or data descriptors. ZipFile also accepts self-extractors and
    # gaps, which could carry private data absent from the inventory.
    if archive.comment or any(e.comment for e in entries):
        raise ValueError("Unexpected ZIP comment")
    offset = 0
    directory_size = 0
    for entry in sorted(entries, key=lambda item: item.header_offset):
        if entry.header_offset != offset:
            raise ValueError("Unexpected ZIP layout")
        header = raw[offset:offset + 30]
        if len(header) != 30 or not header.startswith(b"PK\x03\x04"):
            raise zipfile.BadZipFile("Invalid local ZIP member header")
        if header[28:] != b"\0\0":
            raise ValueError("Unexpected ZIP member extra field")
        # Approved paths are ASCII. ZipFile additionally checks both names
        # against each other when reading the member below.
        name_size = len(entry.filename.encode("ascii"))
        if (entry.flag_bits & 8 or
                struct.unpack_from("<HH", header, 6) != (entry.flag_bits, entry.compress_type) or
                struct.unpack_from("<IIIH", header, 14) != (
                    entry.CRC, entry.compress_size, entry.file_size, name_size
                ) or
                (entry.compress_type == zipfile.ZIP_STORED and entry.compress_size != entry.file_size)):
            raise ValueError("Unexpected ZIP layout")
        offset += 30 + name_size
        if entry.compress_type == zipfile.ZIP_DEFLATED:
            # ZipFile checks CRC but stops at the declared plain size. A
            # producer could count trailing bytes as part of the compressed
            # member. Bound expansion by the already admitted plain size.
            frame = memoryview(raw)[offset:offset + entry.compress_size]
            decoder = zlib.decompressobj(-zlib.MAX_WBITS)
            try:
                size = len(decoder.decompress(frame, entry.file_size + 1))
            except zlib.error as exc:
                raise ValueError("Invalid ZIP deflate stream") from exc
            if size != entry.file_size or not decoder.eof or decoder.unused_data:
                raise ValueError("Unexpected ZIP deflate stream")
        offset += entry.compress_size
        directory_size += 46 + name_size
    end = struct.pack("<4s4H2IH", b"PK\x05\x06", 0, 0, len(entries), len(entries), directory_size, offset, 0)
    if offset != archive.start_dir or len(raw) != offset + directory_size + len(end) or not raw.endswith(end):
        raise ValueError("Unexpected ZIP layout")


def read_archive(path: Path, *, vulkan_worker_sha256: str | None = None, configurable_workers=None) -> tuple[dict, dict[str, bytes]]:
    configurable_fields = configurable.manifest_fields(configurable_workers)
    worker_budget = len(configurable_fields) * configurable.MAX_BYTES
    byte_limit = 260 * 1024 * 1024 + worker_budget
    with path.open("rb") as archive_file:
        if os.fstat(archive_file.fileno()).st_size > byte_limit:
            raise ValueError("Archive byte budget")
        archive_bytes = archive_file.read(byte_limit + 1)
    if len(archive_bytes) > byte_limit:
        raise ValueError("Archive byte budget")
    with BytesIO(archive_bytes) as source, zipfile.ZipFile(source) as archive:
        entries = archive.infolist()
        base_bytes = sum(e.file_size for e in entries if e.filename not in configurable.MEMBERS)
        if len(entries) > 2048 or base_bytes > 256 * 1024 * 1024:
            raise ValueError("Archive budget")
        if any(e.extra for e in entries):
            raise ValueError("Unexpected ZIP member extra field")
        if any(e.orig_filename != e.filename or "\\" in e.orig_filename for e in entries):
            raise ValueError("Noncanonical ZIP member name")
        if len({e.filename for e in entries}) != len(entries):
            raise ValueError("Duplicate package member")
        if any(stat.S_ISLNK(e.external_attr >> 16) or e.flag_bits & 1 or
               e.compress_type not in {zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED} for e in entries):
            raise ValueError("Invalid archive member type")
        for entry in entries:
            if entry.filename in configurable.MEMBERS:
                configurable.validate_zip_member(entry)
        validate_zip_layout(archive_bytes, archive, entries)
        files = {e.filename: archive.read(e) for e in entries}
    validate_files(files, vulkan_worker_sha256=vulkan_worker_sha256, configurable_workers=configurable_workers)
    manifest = json.loads(files["build-manifest.json"])
    report = {"sha256": sha(archive_bytes), "bytes": len(archive_bytes),
              "members": len(files), "worker_sha256": WORKER_SHA,
              "source_commit": manifest["source_commit"],
              "license_scope_status": validate_scope_audit(files, manifest), **configurable_fields}
    if vulkan_worker_sha256 is not None:
        report[vulkan.MANIFEST_KEY] = vulkan_worker_sha256
    return report, files


def inspect_archive(path: Path, *, vulkan_worker_sha256: str | None = None, configurable_workers=None) -> dict:
    return read_archive(path, vulkan_worker_sha256=vulkan_worker_sha256, configurable_workers=configurable_workers)[0]


def build(args: argparse.Namespace) -> None:
    if sys.platform != "win32":
        raise ValueError("Only Windows x64 developer builds are supported")
    target, output = args.target_dir.absolute(), args.output.absolute()
    if target.resolve().is_relative_to(ROOT) or output.resolve().is_relative_to(ROOT):
        raise ValueError("Target and output must be outside the source checkout")
    archive = output.with_suffix(".zip")
    if output.exists() or archive.exists():
        raise ValueError("Output already exists; choose a new destination")
    for key in ["TAURI_CONFIG", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "RUSTC_WRAPPER",
                "RUSTC_WORKSPACE_WRAPPER", "CARGO_BUILD_RUSTFLAGS", "CARGO_BUILD_TARGET"]:
        if os.environ.get(key):
            raise ValueError(f"Remove build override: {key}")
    worker = validate_worker(args.worker.absolute())  # Before build or output creation.
    vulkan_path, vulkan_sha = args.vulkan_worker, args.vulkan_worker_sha256
    if (vulkan_path is None) != (vulkan_sha is None):
        raise ValueError("Supply --vulkan-worker and --vulkan-worker-sha256 together")
    companion = {}
    if vulkan_path is not None:
        checksum = vulkan.checksum_bytes(vulkan_sha)
        vulkan_worker = ordinary(vulkan_path.absolute(), vulkan.MAX_BYTES)
        vulkan.validate_worker(vulkan_worker, vulkan_sha)
        companion = {vulkan.WORKER: vulkan_worker, vulkan.CHECKSUM: checksum}
    configurable_approvals = configurable.approvals(args)
    configurable_paths = configurable.paths_for_build(args, configurable_approvals)
    configurable_files = configurable.read_artifacts(configurable_paths, configurable_approvals, ordinary)
    commit, inputs = source_inventory()
    env = os.environ.copy()
    env.pop("LOCALLORE_VULKAN_WORKER_SHA256", None)
    for backend in configurable.BACKENDS:
        env.pop(f"LOCALLORE_CONFIGURABLE_{backend.upper()}_SHA256", None)
    cargo_home = (ROOT / (env.get("CARGO_HOME") or Path.home() / ".cargo")).resolve()
    env.update({"PATH": str(args.node.absolute().parent) + os.pathsep + env["PATH"],
                "CARGO_PROFILE_DEV_DEBUG": "0", "CARGO_PROFILE_TEST_DEBUG": "0",
                "CARGO_INCREMENTAL": "0", "PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD": "1",
                "CARGO_HOME": str(cargo_home),
                "CARGO_ENCODED_RUSTFLAGS": "\x1f".join((
                    f"--remap-path-prefix={ROOT}=/locallore-source",
                    f"--remap-path-prefix={cargo_home / 'registry' / 'src'}=/locallore-registry",
                )),
                "CARGO_TARGET_DIR": str(target)})
    # This script is not a dependency provisioner: npm dependencies and Cargo cache
    # must already be available. All subprocesses have argv vectors, never a shell.
    node = run([str(args.node), "--version"], env=env)
    npm = run([str(args.node), str(args.npm_cli), "--version"], env=env)
    if (node, npm) != (NODE_VERSION, NPM_VERSION):
        raise ValueError("Use pinned Node 24.22.1 / npm 11.19.1")
    rust = run(["rustc", "+1.93.1", "-vV"], env=env)
    if "host: x86_64-pc-windows-msvc" not in rust:
        raise ValueError("Use the Windows x64 MSVC Rust host toolchain")
    frontend_task = "build" if args.play_build else "check"
    definition = env.get("LOCALLORE_FEATURED_TITLE")
    featured_hash = sha(ordinary(Path(definition), 512 * 1024)) if definition else None
    shelf_paths = json.loads(env.get("LOCALLORE_SHELF_TITLES") or "[]")
    if not isinstance(shelf_paths, list) or len(shelf_paths) > 8 or not all(isinstance(p, str) and p for p in shelf_paths):
        raise ValueError("Invalid bundled title list")

    def shelf_hashes():
        return [sha(ordinary(Path(p), 512 * 1024)) for p in shelf_paths]

    shelf_inputs = shelf_hashes()
    run([str(args.node), str(args.npm_cli), "--prefix", "apps/desktop", "run", frontend_task], env=env)
    if shelf_inputs != shelf_hashes():
        raise ValueError("Bundled title changed during build")
    if args.play_build:
        run([str(args.node), "node_modules/typescript/bin/tsc", "--noEmit"], cwd=ROOT / "apps/desktop", env=env)
    if definition and sha(ordinary(Path(definition), 512 * 1024)) != featured_hash:
        raise ValueError("Featured title changed during build")
    run(["git", "diff", "--exit-code", "--", "apps/desktop/ui/host.generated.ts"], env=env)
    # Use only the approved artifact digests for compile-time runtime admission.
    rust_env = {**env}
    if vulkan_sha is not None:
        rust_env["LOCALLORE_VULKAN_WORKER_SHA256"] = vulkan_sha
    for backend, approved in configurable_approvals.items():
        rust_env[f"LOCALLORE_CONFIGURABLE_{backend.upper()}_SHA256"] = approved
    run(["cargo", "+1.93.1", "rustc", "--manifest-path", "apps/desktop/src-tauri/Cargo.toml",
          "--bin", "locallore-desktop-spike", "--locked", "--offline", "--no-default-features",
          "--target-dir", str(target), "--", "-C", "link-arg=/Brepro"], env=rust_env)
    # Detect source changes during the build; this is source provenance, not publisher authentication.
    after_commit, after_inputs = source_inventory()
    if (commit, inputs) != (after_commit, after_inputs):
        raise ValueError("Build inputs changed during build")
    readme = windows_readme(vulkan_worker=bool(companion), optional_models=bool(configurable_files))
    files = {"LocalLore Desktop.exe": ordinary(target / "debug/locallore-desktop-spike.exe", 128 * 1024 * 1024),
             "runtime/locallore-llama-worker.exe": worker,
             "runtime/profile-v1.json": ordinary(ROOT / "native/llama-worker/profile-v1.json", 32768),
             "LICENSE": ordinary(ROOT / "LICENSE", 32768), "README.txt": readme.encode(),
             "NOTICES/llama-worker.txt": ordinary(ROOT / "native/llama-worker/NOTICE", 32768),
             "NOTICES/frontend-bundle.txt": ordinary(ROOT / "apps/desktop/dist/app.js.LEGAL.txt", 65536),
             **companion, **configurable_files}
    if args.play_build:
        files["LocalLore.portable"] = b""
    notices, _rust_inventory, license_report = rust_notices(env)
    for name, data in notices.items():
        if name in files and files[name] != data:
            raise ValueError("Generated notice differs from reviewed catalog")
        files[name] = data
    manifest = {"kind": "unsigned-windows-x64-developer-folder-v1", "source_commit": commit,
                "packager_sha256": sha(ordinary(Path(__file__).resolve(), 1024 * 1024)),
                "source_inputs_sha256": inputs, "node": node, "npm": npm,
                "frontend_task": frontend_task, "featured_title_sha256": featured_hash,
                "shelf_title_sha256": shelf_inputs,
                "node_options": env.get("NODE_OPTIONS", ""),
                "rust": rust,
                "cargo_profile": "dev; debug=0; incremental=0; no-default-features; final-link=/Brepro",
                "source_path_mapping": "all-rustc; source-root=/locallore-source; registry-src=/locallore-registry",
                "target": "x86_64-pc-windows-msvc", "dev_harness": False,
                "model_weights_included": False, "worker_sha256": WORKER_SHA,
                "runtime_commit": RUNTIME_COMMIT, "installer_qualified": False,
                "license_audit_complete": False,
                "license_scope_audit": license_report,
                "license_limit": "Exact scoped catalog materials and five MPL source archives included; independent review and distribution approval remain pending.",
                "files": {name: {"sha256": sha(data), "bytes": len(data)}
                          for name, data in files.items()}}
    if companion:
        manifest[vulkan.MANIFEST_KEY] = vulkan_sha
        manifest["license_limit"] += " The Vulkan companion is outside the existing CPU-focused scope audit."
    if configurable_files:
        manifest.update(configurable.manifest_fields(configurable_approvals))
        manifest["license_limit"] += " Configurable workers are outside the existing CPU-focused scope audit."
    files["build-manifest.json"] = encode(manifest)
    validate_files(files, require_license_audit=True, vulkan_worker_sha256=vulkan_sha,
                   configurable_workers=configurable_approvals)
    output.parent.mkdir(parents=True, exist_ok=True)
    if not args.archive_only:
        staging = output.parent / f".{output.name}.staging-{uuid.uuid4()}"
        staging.mkdir()
        for name, data in files.items():
            destination = staging / name
            destination.parent.mkdir(parents=True, exist_ok=True)
            with destination.open("xb") as handle:
                handle.write(data)
        # A virus scanner or indexer can briefly hold a handle after staging closes.
        for attempt in range(8):
            try:
                os.rename(staging, output)  # Windows rename refuses to overwrite.
                break
            except OSError as exc:
                if getattr(exc, "winerror", None) != 32 or attempt == 7:
                    raise
                time.sleep(0.15 * (attempt + 1))
    with zipfile.ZipFile(archive, "x", compression=zipfile.ZIP_DEFLATED) as package:
        for name, data in sorted(files.items()):
            info = zipfile.ZipInfo(name, date_time=(2026, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o100644 << 16
            package.writestr(info, data)
    print(json.dumps(inspect_archive(archive, vulkan_worker_sha256=vulkan_sha,
                                    configurable_workers=configurable_approvals), indent=2))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    create = commands.add_parser("build")
    create.add_argument("--archive-only", action="store_true", help="Write and verify the ZIP without creating an additional extracted copy")
    create.add_argument("--play-build", action="store_true", help="Build the portable game and type-check its UI for hands-on play")
    for field in ["node", "npm-cli", "target-dir", "worker", "output"]:
        create.add_argument("--" + field, type=Path, required=True)
    create.add_argument("--vulkan-worker", type=Path, help="Optional reviewed local Windows Vulkan worker")
    create.add_argument("--vulkan-worker-sha256", help="Independently reviewed lowercase SHA-256 of the Vulkan worker")
    configurable.add_arguments(create, build=True)
    verify = commands.add_parser("verify")
    verify.add_argument("archive", type=Path)
    verify.add_argument("--vulkan-worker-sha256", help="Independently reviewed lowercase SHA-256 of the Vulkan worker")
    configurable.add_arguments(verify)
    args = parser.parse_args()
    if args.command == "build":
        build(args)
    else:
        print(json.dumps(inspect_archive(args.archive, vulkan_worker_sha256=args.vulkan_worker_sha256,
                                        configurable_workers=configurable.approvals(args)), indent=2))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError, subprocess.CalledProcessError, zipfile.BadZipFile) as error:
        sys.exit(f"Package failed: {error}")
