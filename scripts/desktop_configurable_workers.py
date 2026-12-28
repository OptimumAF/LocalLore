"""Artifact approvals for the optional Windows model runtime, separate from legacy."""

import hashlib
import json
import re
import stat
import zipfile
from pathlib import Path


BACKENDS = ("cpu", "vulkan")
MAX_BYTES = 64 * 1024 * 1024
WORKERS = {backend: f"runtime/locallore-model-worker-{backend}.exe" for backend in BACKENDS}
MEMBERS = set(WORKERS.values())
MANIFEST_KEYS = {backend: f"configurable_{backend}_sha256" for backend in BACKENDS}


def add_arguments(parser, *, build=False):
    for backend in BACKENDS:
        if build:
            parser.add_argument(f"--configurable-{backend}-worker", type=Path,
                                help=f"Reviewed Windows configurable {backend.upper()} worker artifact")
        parser.add_argument(f"--configurable-{backend}-sha256",
                            help=f"Independently reviewed lowercase SHA-256 of the configurable {backend.upper()} worker")


def approvals(args):
    return {backend: digest for backend in BACKENDS
            if (digest := getattr(args, f"configurable_{backend}_sha256", None)) is not None}


def manifest_fields(approved):
    approved = approved or {}
    if approved.keys() - set(BACKENDS) or ("vulkan" in approved and "cpu" not in approved):
        raise ValueError("Configurable Vulkan requires an approved configurable CPU worker")
    fields = {}
    for backend, digest in approved.items():
        if not isinstance(digest, str) or not re.fullmatch(r"[0-9a-f]{64}", digest):
            raise ValueError(f"Configurable {backend} worker requires an independently approved lowercase SHA-256")
        fields[MANIFEST_KEYS[backend]] = digest
    return fields


def paths_for_build(args, approved):
    manifest_fields(approved)
    paths = {}
    for backend in BACKENDS:
        path = getattr(args, f"configurable_{backend}_worker", None)
        if (path is not None) != (backend in approved):
            raise ValueError(f"Supply --configurable-{backend}-worker and --configurable-{backend}-sha256 together")
        if path is not None:
            paths[backend] = path.absolute()
    return paths


def read_artifacts(paths, approved, read):
    files = {}
    for backend, path in paths.items():
        name = WORKERS[backend]
        data = read(path, MAX_BYTES)
        validate_worker(name, data, approved[backend])
        files[name] = data
    return files


def validate_worker(name, data, approved):
    if len(data) > MAX_BYTES or not data.startswith(b"MZ") or hashlib.sha256(data).hexdigest() != approved:
        raise ValueError(f"Unapproved configurable worker: {name}")


def validate_inventory(name, data, approved, inventory):
    record = inventory.get(name)
    if (not isinstance(record, dict) or type(record.get("bytes")) is not int
            or record != {"bytes": len(data), "sha256": approved}):
        raise ValueError(f"Configurable worker inventory mismatch: {name}")


def validate_zip_member(entry):
    mode = stat.S_IFMT(entry.external_attr >> 16)
    if (entry.file_size > MAX_BYTES or mode not in (0, stat.S_IFREG)
            or entry.extra or entry.flag_bits & 1
            or entry.compress_type not in {zipfile.ZIP_STORED, zipfile.ZIP_DEFLATED}):
        raise ValueError(f"Invalid configurable worker ZIP member: {entry.filename}")


def validate_layout(names, manifest, approved):
    fields = manifest_fields(approved)
    # An explicit null field is malformed, even on a legacy-only package.
    actual = {key: manifest[key] for key in MANIFEST_KEYS.values() if key in manifest}
    members = {WORKERS[backend] for backend in (approved or {})}
    if actual != fields or MEMBERS.intersection(names) != members:
        raise ValueError("Configurable workers, manifest entries and independently approved SHA-256 values must agree")


def read_manifest(data):
    def unique_fields(pairs):
        fields = dict(pairs)
        if len(fields) != len(pairs):
            raise ValueError("Duplicate manifest field")
        return fields

    record = json.loads(data, object_pairs_hook=unique_fields)
    if not isinstance(record, dict):
        raise ValueError("Expected a manifest object")
    return record
