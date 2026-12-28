#!/usr/bin/env python3
"""Provision the pinned local-inference payload into a release staging directory."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import tempfile


ROOT = Path(__file__).resolve().parents[1]
NOTICES = ROOT / "licenses" / "model-delivery" / "Qwen3-0.6B-GGUF"
MODEL = "Qwen3-0.6B-Q8_0.gguf"
LICENSE = "LICENSE-Qwen.txt"
NOTICE = "Qwen-model-notice.txt"
MODEL_HASH = "9465e63a22add5354d9bb4b99e90117043c7124007664907259bd16d043bb031"
MODEL_BYTES = 639446688
LICENSE_HASH = "5de36594c10839788a8c589443a8ef9d8b8d17c65a1b5807206ae037fc36c6bd"


def digest(file):
    with file.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def verify(models):
    files = {MODEL: MODEL_HASH, LICENSE: LICENSE_HASH, NOTICE: digest(NOTICES / NOTICE)}
    if set(path.name for path in models.iterdir()) != set(files):
        raise ValueError("The packaged model directory must contain the GGUF and its two notices.")
    if (models / MODEL).stat().st_size != MODEL_BYTES:
        raise ValueError("The model size differs from the approved Qwen3-0.6B Q8_0 file.")
    for name, expected in files.items():
        path = models / name
        if not path.is_file() or path.is_symlink() or digest(path) != expected:
            raise ValueError(f"Model payload verification failed for {name}.")
    return files


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path, help="Extracted Windows package root")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--model", type=Path, help="Path to the exact publisher GGUF")
    mode.add_argument("--verify-only", action="store_true")
    args = parser.parse_args()
    root = args.output.resolve(strict=True)
    if root.is_relative_to(ROOT):
        parser.error("Stage release model payloads outside the source checkout.")
    if not (root / "runtime" / "locallore-llama-worker.exe").is_file():
        parser.error("Select the extracted game directory containing the runtime worker.")
    dest = root / "runtime" / "models"
    if args.model and not dest.exists():
        with tempfile.TemporaryDirectory(prefix=".model-stage-", dir=root / "runtime") as stage:
            payload = Path(stage) / "models"
            payload.mkdir()
            shutil.copyfile(args.model, payload / MODEL)
            for name in [LICENSE, NOTICE]:
                shutil.copyfile(NOTICES / name, payload / name)
            verified = verify(payload)
            payload.rename(dest)
    else:
        verified = verify(dest)
    print(json.dumps(verified, indent=2))


if __name__ == "__main__":
    main()
