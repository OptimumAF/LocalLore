# Windows dialogue model comparison (#665)

This is an opt-in evaluation on the local Windows development PC. It uses the same llama.cpp revision, native worker protocol, constrained generation, and durable story Host as LocalLore. The comparison executables are separate from the shipping worker and do not enable these models in a player's installation. Optional model delivery is tracked in [#666](https://github.com/OptimumAF/LocalLore/issues/666).

## Run the comparison

Place the exact GGUF files from [`models.json`](../../benchmarks/dialogue665/models.json) in a folder outside the checkout. The runner verifies their sizes, full SHA-256 digests, architecture and embedded chat templates before inference. Keep model files and raw local run directories out of Git. See [artifact and license provenance](DIALOGUE_MODEL_PROVENANCE_665.md) before evaluating a candidate for redistribution.

Build both workers from the same pinned llama.cpp checkout with the [Windows worker build prerequisites](WINDOWS_VULKAN.md). Use different build directories so the CPU build does not link Vulkan.

```powershell
& ./native/llama-worker/build.ps1 -SourceDir $llama -BuildDir $cpu -CmakePath $cmake -DialogueEvaluation
& ./native/llama-worker/build.ps1 -SourceDir $llama -BuildDir $vulkan -CmakePath $cmake -DialogueEvaluation -Vulkan

python benchmarks/dialogue665/measure.py --models $models --worker "$cpu/locallore-dialogue-eval-cpu.exe" --story-cases --output $cpuResults
python benchmarks/dialogue665/measure.py --models $models --worker "$vulkan/locallore-dialogue-eval-vulkan.exe" --adapter 0 --story-cases --output $gpuResults
```

GPU indices refer to llama.cpp's Vulkan enumeration on the current machine. The report records the actual device returned by the isolated worker. A refused offload has no decode rate and must not be recorded as a CPU result. Use `--model` to repeat individual models. Outputs use exclusive creation and contain synthetic final replies; the Castor thinking run records only token/time counters and does not save the reasoning text.

The comparable throughput workload is the same narrative prompt and sampling configuration on each backend, with four CPU threads, 4,096 context tokens and a cap of 128 generated tokens. The first and second calls use separate contexts on the same loaded worker. **Decode tokens/s** is generated tokens divided by decode time; it excludes load, context setup and prefill. Worker load plus first call is a process-cold time to the first complete reply; it does not imply a cold OS file or shader cache. Peak working set is a Windows process lifetime high-water mark, not peak dedicated VRAM. The thinking subtest repeats the two timed prompts with a separate 350-token cap; its decode rate includes thinking tokens.

## Durable story check

The seven [synthetic role prompts](../../benchmarks/dialogue665/story-cases.json) test witness wording, observer boundaries, memory after a gap, Neri's constrained observation, an improvised Studio action, continuation and a structured proposal. They do not test engine authority or retrieval isolation by themselves.

Run the separate Host lane on the same built-in `gift-agency` story for each model to check actual preparation, validation, commits, and reopening of a fresh synthetic database:

```powershell
cargo run --release --offline --locked --manifest-path crates/locallore-eval/Cargo.toml --features dialogue-model-eval --bin locallore-dialogue-eval -- $newRun gift-agency $modelId $gguf $worker $approvedWorkerSha
```

Use a different output directory for every invocation. The fixture, starting state and checks are identical; the selected model is the variable. Score model-authored replies separately from grounded fallback. The Host's reopen and retry checks exercise the durable application backend; they do not exercise the Windows Library UI.
