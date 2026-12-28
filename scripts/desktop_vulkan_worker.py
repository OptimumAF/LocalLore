"""Shared Windows package checks for the optional, independently approved worker."""

import hashlib
import re


WORKER = "runtime/locallore-llama-worker-vulkan.exe"
CHECKSUM = "runtime/vulkan-worker.sha256"
MEMBERS = {WORKER, CHECKSUM}
MAX_BYTES = 64 * 1024 * 1024
DIGEST_BYTES = 65
MANIFEST_KEY = "vulkan_worker_sha256"


def checksum_bytes(approved: str) -> bytes:
    if not re.fullmatch(r"[0-9a-f]{64}", approved):
        raise ValueError("Vulkan worker requires an independently approved lowercase SHA-256")
    return (approved + "\n").encode("ascii")


def validate_worker(worker: bytes, approved: str) -> None:
    checksum_bytes(approved)
    if (len(worker) > MAX_BYTES or not worker.startswith(b"MZ")
            or hashlib.sha256(worker).hexdigest() != approved):
        raise ValueError("UnapprovedVulkanWorker")


def validate_layout(names, manifest: dict, approved: str | None) -> None:
    present = MEMBERS.intersection(names)
    if not present and approved is None and MANIFEST_KEY not in manifest:
        return
    if present != MEMBERS or approved is None:
        raise ValueError("Vulkan worker, checksum and independently approved SHA-256 must be supplied together")
    if manifest.get(MANIFEST_KEY) != approved:
        raise ValueError("Vulkan worker manifest does not match approved SHA-256")
    checksum_bytes(approved)


def validate_payload(worker: bytes, checksum: bytes, approved: str) -> None:
    if checksum != checksum_bytes(approved):
        raise ValueError("Vulkan worker checksum sidecar does not match approved SHA-256")
    validate_worker(worker, approved)
