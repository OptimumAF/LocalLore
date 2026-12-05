"""Opt-in, Windows-only #665 comparison. Does not download or run the desktop app."""
import argparse
import ctypes
from ctypes import wintypes
import hashlib
import json
import os
from pathlib import Path
import queue
import runpy
import subprocess
import threading
import time


HERE = Path(__file__).resolve().parent
MODEL_INSPECTOR = HERE.parent / "spike" / "llama" / "inspect_model.py"
SCENE = "At the quiet quay, Mira is waiting under the bell. Rain taps the boards, and a wet rope holds the ferry steady. "
PROMPT = (
    SCENE * 16
    + "\nWrite one character's original spoken reply to a traveller who wants to know whether the ferry can leave. "
    "Write around 100 words of first-person dialogue as Mira. She can see the rope and rain, "
    "but she has not heard from the ferryman. Be concrete about what she can observe."
)
REPLY_LIMIT = 32768


class ProcessMemory(ctypes.Structure):
    _fields_ = [
        ("size", wintypes.DWORD), ("page_faults", wintypes.DWORD),
        *((name, ctypes.c_size_t) for name in (
            "peak_working_set", "working_set", "peak_paged_pool", "paged_pool",
            "peak_nonpaged_pool", "nonpaged_pool", "pagefile", "peak_pagefile", "private_bytes",
        )),
    ]


def peak_working_set(process):
    info = ProcessMemory()
    info.size = ctypes.sizeof(info)
    call = ctypes.WinDLL("psapi").GetProcessMemoryInfo
    call.argtypes = (wintypes.HANDLE, ctypes.POINTER(ProcessMemory), wintypes.DWORD)
    call.restype = wintypes.BOOL
    return info.peak_working_set if call(int(process._handle), ctypes.byref(info), info.size) else None


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def inspect_model(model, directory, inspect):
    path = directory / model["filename"]
    if path.stat().st_size != model["bytes"] or sha(path) != model["sha256"]:
        raise ValueError("model digest or length mismatch")
    metadata = inspect(path)
    values = metadata["metadata"]
    if (values["general.architecture"] != model["architecture"]
            or values["chat_template_sha256"] != model["template_sha256"]):
        raise ValueError("architecture or chat template mismatch")
    return path, metadata


class Worker:
    def __init__(self, process):
        self.process = process
        self.next_id = 0
        self.responses = queue.Queue(maxsize=2)
        self.reader = threading.Thread(target=self.read_replies, daemon=True)
        self.reader.start()

    def read_replies(self):
        while True:
            line = self.process.stdout.readline(REPLY_LIMIT + 1)
            if not line or len(line) > REPLY_LIMIT or not line.endswith(b"\n"):
                self.responses.put(None)
                return
            self.responses.put(line)

    def call(self, operation, generation=None):
        self.next_id += 1
        request = {"version": 1, "id": self.next_id, "op": operation}
        if generation is not None:
            request["generation"] = generation
        began = time.perf_counter()
        self.process.stdin.write(json.dumps(request, ensure_ascii=False).encode() + b"\n")
        self.process.stdin.flush()
        line = self.responses.get(timeout=66)
        if line is None:
            raise ValueError("worker closed or returned an invalid frame")
        result = json.loads(line)
        if (result.get("version"), result.get("id")) != (1, self.next_id):
            raise ValueError("invalid worker response identity")
        result["elapsed_ms"] = round((time.perf_counter() - began) * 1000, 3)
        return result


def measure(executable, model, adapter, thinking, cases):
    env = {
        k: v for k, v in os.environ.items()
        if not k.upper().startswith(("LLAMA_", "GGML_", "HF_", "HUGGINGFACE_", "VK_"))
    }
    if adapter is not None:
        env["GGML_VK_VISIBLE_DEVICES"] = str(adapter)
    command = [str(executable), "--model", str(model)]
    if thinking:
        command.append("--thinking")
    row = {"adapter_index": adapter, "thinking": thinking, "samples": []}
    with subprocess.Popen(
        command, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL, creationflags=subprocess.CREATE_NO_WINDOW,
    ) as process:
        try:
            worker = Worker(process)
            load = worker.call("load")
            row["load_ms"] = load["elapsed_ms"]
            if load["status"] != "completed":
                row["error"] = load["error"]
            else:
                row["device"] = json.loads(load["text"]) if adapter is not None else {"device": "CPU"}
                for test in cases:
                    generation = {key: test[key] for key in ("role", "prompt", "schema", "max_tokens")}
                    result = worker.call("generate", generation)
                    metrics = result["metrics"]
                    metrics["decode_tokens_per_second"] = (
                        round(1000 * metrics["output_tokens"] / metrics["decode_ms"], 3)
                        if metrics["output_tokens"] and metrics["decode_ms"] > 0 else None
                    )
                    # Worker returns only final content. No hidden reasoning or raw model prompt is recorded.
                    result["case"] = test["id"]
                    row["samples"].append(result)
            row["peak_worker_working_set_bytes"] = peak_working_set(process)
            worker.call("shutdown")
            row["exit"] = process.wait(timeout=5)
        except (queue.Empty, OSError, ValueError, subprocess.TimeoutExpired) as error:
            row["error"] = type(error).__name__
        finally:
            if process.poll() is None:
                process.kill()
                process.wait(timeout=5)
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--models", type=Path, required=True)
    parser.add_argument("--worker", type=Path, required=True)
    parser.add_argument("--adapter", type=int, choices=range(8), help="Explicit Vulkan enumeration index; omitted for CPU")
    parser.add_argument("--model", action="append", help="Run only these pinned model IDs")
    parser.add_argument("--story-cases", action="store_true")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    expected_worker = "locallore-dialogue-eval-" + ("cpu" if args.adapter is None else "vulkan") + ".exe"
    if os.name != "nt" or args.worker.name != expected_worker:
        parser.error(f"Expected the Windows evaluation worker {expected_worker}")
    manifest = json.loads((HERE / "models.json").read_text(encoding="utf-8"))
    inspect = runpy.run_path(str(MODEL_INSPECTOR))["inspect"]
    cases = [
        {"id": f"decode-{attempt}", "role": "narrator", "prompt": PROMPT, "schema": None, "max_tokens": 128}
        for attempt in ("cold", "warm")
    ]
    if args.story_cases:
        cases.extend(json.loads((HERE / "story-cases.json").read_text(encoding="utf-8")))
    models = [model for model in manifest["models"] if not args.model or model["id"] in args.model]
    if not models or (args.model and len(models) != len(set(args.model))):
        parser.error("unknown pinned model ID")
    # One record is persisted at a time; a later device failure cannot erase completed measurements.
    with args.output.open("x", encoding="utf-8", newline="\n") as output:
        worker_digest = sha(args.worker)
        for model in models:
            try:
                model_path, metadata = inspect_model(model, args.models, inspect)
            except (KeyError, OSError, ValueError) as error:
                print(f"{model['id']}: {error}", flush=True)
                output.write(json.dumps({"model": model["id"], "error": str(error)}) + "\n")
                output.flush()
                continue
            for thinking in model["thinking_modes"]:
                selected = cases if not thinking else [
                    {**test, "max_tokens": 350} for test in cases if test["schema"] is None
                ]
                row = measure(args.worker.resolve(), model_path.resolve(), args.adapter, thinking, selected)
                row.update(
                    model=model["id"], model_sha256=model["sha256"], worker_sha256=worker_digest,
                    runtime_revision=manifest["runtime_revision"], gguf=metadata,
                )
                output.write(json.dumps(row, ensure_ascii=False) + "\n")
                output.flush()
                rates = [sample["metrics"]["decode_tokens_per_second"] for sample in row["samples"][:2]]
                print(f"{model['id']} thinking={thinking}: {rates or row.get('error')}", flush=True)


if __name__ == "__main__":
    main()
