"""Opt-in smoke test for a real configured Windows companion and local GGUF."""

import argparse
import json
import subprocess
from threading import Timer


REQUEST_FRAME_BYTES = 524_288


def run(args):
    command = [args.worker, "--model", args.model, "--context", str(args.context)]
    for invalid in ("4095", "32769", "+8192", "08193", " 8193", "4096foo", "4294971392"):
        refused = subprocess.run(
            [*command[:-1], invalid], capture_output=True, timeout=3, check=False
        )
        assert refused.returncode == 2 and not refused.stdout
    for valid in ("4096", "8192", "8193", "10000", "32767", "32768"):
        accepted = subprocess.run(
            [*command[:-1], valid],
            input=b'{"version":1,"id":1,"op":"shutdown"}\n',
            capture_output=True,
            timeout=5,
            check=True,
        )
        assert json.loads(accepted.stdout)["status"] == "completed"

    # Exact +1 refuses the entire frame and closes the worker, even with LF.
    oversized = b'{"version":1,"id":1,"op":"status"}'.ljust(REQUEST_FRAME_BYTES + 1)
    refused = subprocess.run(
        command, input=oversized + b"\n", capture_output=True, timeout=5, check=True
    )
    assert not refused.stdout

    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as worker:
        next_id = 0

        def call(op, *, frame_bytes=None, **fields):
            nonlocal next_id
            next_id += 1
            frame = {"version": 1, "id": next_id, "op": op, **fields}
            wire = json.dumps(frame).encode()
            if frame_bytes is not None:
                assert len(wire) <= frame_bytes
                wire = wire.ljust(frame_bytes)
            # Bound both write and read even if the worker never completes a frame.
            watchdog = Timer(70, worker.kill)
            watchdog.start()
            try:
                worker.stdin.write(wire + b"\n")
                worker.stdin.flush()
                reply_line = worker.stdout.readline(32770)
                assert reply_line.endswith(b"\n") and len(reply_line) <= 32769
                reply = json.loads(reply_line)
            finally:
                watchdog.cancel()
            assert reply["version"] == 1 and reply["id"] == next_id
            return reply

        try:
            assert call("status", frame_bytes=REQUEST_FRAME_BYTES)["status"] == "completed"
            load = call("load")
            result = {"load": load, "context": args.context}
            if args.expect_unsupported:
                print(json.dumps(result), flush=True)
                assert load["error"] == "context_unsupported"
                assert load["metrics"]["model_loads"] == 0
                assert call("shutdown")["status"] == "completed"
                assert worker.wait(timeout=3) == 0
                return
            if load["status"] != "completed":
                print(json.dumps(result), flush=True)
                assert args.observe_memory_refusal
                assert load["error"] in ("host_memory", "offload_memory")
                return
            if args.vulkan:
                device = json.loads(load["text"])
                assert device["device"] and 0 < device["free_bytes"] <= device["total_bytes"]
            else:
                assert not load["text"]

            request = {
                "role": "director",
                "prompt": 'Reply with the JSON object {"answer":"ready"}.',
                "schema": {
                    "type": "object",
                    "properties": {"answer": {"const": "ready"}},
                    "required": ["answer"],
                    "additionalProperties": False,
                },
                "max_tokens": 24,
            }
            # Escape-heavy structured input clears the old 64 KiB frame cap.
            # It must reach tokenization and overflow before context allocation.
            overlong = dict(request, prompt=' oak\n"\\' * 32768)
            wide_reply = call("generate", generation=overlong)
            assert wide_reply["error"] == "context_limit"
            assert wide_reply["metrics"]["contexts_created"] == 0

            expected = {"answer": "ready"}
            if args.long_prompt:
                request["prompt"] += " oak" * 4200
            elif args.reference_words is not None:
                request["prompt"] = (
                    "The key to Stair Nine is hidden in the lantern. Remember this location.\n"
                    + " oak" * args.reference_words
                    + "\nWhere is the key to Stair Nine hidden? Return only JSON, with the location as answer."
                )
                request["schema"]["properties"]["answer"] = {
                    "enum": ["basin", "closet", "lantern", "trunk"]
                }
                expected = {"answer": "lantern"}
            reply = call("generate", generation=request)
            result["generation"] = reply
            print(json.dumps(result), flush=True)
            if args.expect_overflow:
                assert reply["error"] == "context_limit"
                assert reply["metrics"]["contexts_created"] == 0
            else:
                assert reply["status"] == "completed"
                assert json.loads(reply["text"]) == expected
                assert reply["metrics"]["contexts_created"] == 1
                assert 0 < reply["metrics"]["input_tokens"] + 24 <= args.context
                if args.long_prompt:
                    assert reply["metrics"]["input_tokens"] > 4096
                if args.reference_words is not None:
                    assert reply["metrics"]["input_tokens"] > 8192
            assert call("unload")["status"] == "completed"
            assert call("shutdown")["status"] == "completed"
            assert worker.wait(timeout=3) == 0
        finally:
            if worker.poll() is None:
                worker.kill()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("worker")
    parser.add_argument("model")
    parser.add_argument("context", type=int)
    parser.add_argument("--vulkan", action="store_true")
    prompt = parser.add_mutually_exclusive_group()
    prompt.add_argument("--long-prompt", action="store_true")
    prompt.add_argument("--reference-words", type=int)
    parser.add_argument("--expect-overflow", action="store_true")
    parser.add_argument("--expect-unsupported", action="store_true")
    parser.add_argument("--observe-memory-refusal", action="store_true")
    args = parser.parse_args()
    if args.reference_words is not None and not 8193 <= args.reference_words <= 32768:
        parser.error("--reference-words must be between 8193 and 32768")
    run(args)
