"""Opt-in smoke test for a real configured Windows companion and local GGUF."""

import argparse
import json
import subprocess


def run(args):
    command = [args.worker, "--model", args.model, "--context", str(args.context)]
    for invalid in ("4095", "8193", "+8192", "4096foo"):
        refused = subprocess.run(
            [*command[:-1], invalid], capture_output=True, timeout=3, check=False
        )
        assert refused.returncode == 2 and not refused.stdout

    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as worker:
        next_id = 0

        def call(op, **fields):
            nonlocal next_id
            next_id += 1
            frame = {"version": 1, "id": next_id, "op": op, **fields}
            worker.stdin.write(json.dumps(frame).encode() + b"\n")
            worker.stdin.flush()
            reply = json.loads(worker.stdout.readline(32770))
            assert reply["version"] == 1 and reply["id"] == next_id
            return reply

        try:
            load = call("load")
            result = {"load": load, "context": args.context}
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
            # This actual frame exceeds legacy 32 KiB but fits the configured
            # wire cap. Tokenization rejects it without creating a context.
            overlong = dict(request, prompt=" oak" * 8192)
            wide_reply = call("generate", generation=overlong)
            assert wide_reply["error"] == "context_limit"
            assert wide_reply["metrics"]["contexts_created"] == 0

            if args.long_prompt:
                request["prompt"] += " oak" * 4200
            reply = call("generate", generation=request)
            result["generation"] = reply
            print(json.dumps(result), flush=True)
            if args.expect_overflow:
                assert reply["error"] == "context_limit"
                assert reply["metrics"]["contexts_created"] == 0
            else:
                assert reply["status"] == "completed"
                assert json.loads(reply["text"]) == {"answer": "ready"}
                assert reply["metrics"]["contexts_created"] == 1
                assert 0 < reply["metrics"]["input_tokens"] + 24 <= args.context
                if args.long_prompt:
                    assert reply["metrics"]["input_tokens"] > 4096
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
    parser.add_argument("--long-prompt", action="store_true")
    parser.add_argument("--expect-overflow", action="store_true")
    parser.add_argument("--observe-memory-refusal", action="store_true")
    run(parser.parse_args())
