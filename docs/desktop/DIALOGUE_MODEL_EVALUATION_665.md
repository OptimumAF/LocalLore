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

The comparable throughput workload is the same narrative prompt and sampling configuration on each backend, with four CPU threads, 4,096 context tokens and a cap of 128 generated tokens. The first and second calls use separate contexts on the same loaded worker. **Decode tokens/s** is generated tokens divided by decode time; it excludes load, context setup and prefill. Worker load plus first call is a process-cold time to the first terminal response; it does not imply a cold OS file or shader cache. The cap can truncate a reply, so a fast terminal response does not establish usefulness. Peak working set is the Windows process lifetime high-water mark, not peak dedicated VRAM. The thinking subtest repeats the two timed prompts with a separate 350-token cap; its decode rate includes thinking tokens.

## Durable story check

The seven [synthetic role prompts](../../benchmarks/dialogue665/story-cases.json) test witness wording, observer boundaries, memory after a gap, Neri's constrained observation, an improvised Studio action, continuation and a structured proposal. They do not test engine authority or retrieval isolation by themselves.

Run the separate Host lane on the same built-in `gift-agency` story for each model to check actual preparation, validation, commits, and reopening of a fresh synthetic database:

```powershell
cargo run --release --offline --locked --manifest-path crates/locallore-eval/Cargo.toml --features dialogue-model-eval --bin locallore-dialogue-eval -- $newRun gift-agency $modelId $gguf $worker $approvedWorkerSha
```

Use a different output directory for every invocation. The fixture, starting state and checks are identical; the selected model is the variable. Score model-authored replies separately from grounded fallback. The Host's reopen and retry checks exercise the durable application backend; they do not exercise the Windows Library UI.

### Observed Host results

- Bundled Qwen control, CPU: the `gift-agency` cohort verified three commits, refusal to spend the potion again without inference, and a provider-free reopen and exact retry. All three committed replies used grounded fallback, so zero were credited to the model.
- Qwen3.5-4B, CPU: the model independently proposed a valid potion gift, and the engine committed one transfer to Mira with no healing effect. The model-authored narration was “You hand the bottle to Mira. It passes from your grip into hers.” Director and narrator took 42.7 and 10.0 seconds respectively. The next dialogue's director timed out after 60 seconds; no additional commit occurred. The saved gift receipt reopened, and its exact retry was idempotent without the provider. The cohort failed its dialogue checks and did not run the remaining two turns.
- `loan-promise`, CPU: both Qwen profiles correctly rejected the prohibited handoff without starting inference. Both failed the following movement because the worker reported `InvalidRequest`; both remained at revision 32 in the quay. Neither reached the old-promise question or key return. Direct worker promise samples are a separate check and do not establish that this durable memory journey passed.
- Castor v1a, CPU: the gift director timed out. The Host cancelled the turn and did not reach the rest of the story. The direct worker produced the correct potion proposal in the shorter structured fixture.
- Castor v1c, CPU: the gift director timed out at 60.0 seconds and no turn committed.
- Gemma 3 4B, CPU: the director completed in 54.7 seconds; the narrator was cancelled at the 60-second turn limit. No turn committed.
- Gemma 3 4B, RTX 3080: passed all 69 `gift-agency` checks. Three turns committed with model-authored narration; attempting to give the spent potion was refused without inference. The gift's director and narrator took 6.16 and 8.12 seconds. The database reopened with the same canon and receipts, and the exact provider-free retry passed. The two later replies noticeably reused “The air hangs heavy” and the pond image. This was the headless Host, and its result did not set overall quality acceptance.

The [4K versus 8K follow-up](CONTEXT_WINDOW_STUDY.md) measured the actual
formatted `loan-promise` input and confirmed the worker rejection was a
context-budget overflow. Its raw replay does not change the original
durable-run result.

## Measured workstation

Windows build 26300, Intel Core Ultra 7 270K Plus, 63.5 GiB visible system RAM, and NVIDIA GeForce RTX 3080 10 GiB with driver `621.40`. The worker builds used llama.cpp `620d2225cc436ab0b001e3200e590e3b286ef9ab`, MSVC `19.34.31937.0`, CMake `3.22.1`, and Vulkan SDK `1.4.363.1` for the Vulkan build. CPU worker SHA-256: `e5bdcc799c01798be358b581b8845be869003cf7d69a4aba1031793acc5de242`; Vulkan worker SHA-256: `5d631514975d8b4de65565c049898eb154bfd98efdc2885bc5ec50c4ad1b3801`.

Other desktop activity remained in place. The RTX reported roughly 1.6 GiB free to the worker in the Qwen runs and 7.1 GiB on the non-thinking Castor v1a load; memory budget and partial offload can vary. No dedicated VRAM peak, physical 8/16 GiB machine, or sustained thermal rating was measured.

A separate spot check of the unchanged packaged CPU worker completed both control prompts at 12.15 and 14.94 tok/s while other benchmark jobs were active. The worker build and workload differed, so those numbers are not pooled with the comparison table.

| Model | Device | Decode tok/s first / warm | Complete reply seconds first / warm | Peak worker RAM |
| --- | --- | ---: | ---: | ---: |
| Qwen3-0.6B Q8_0 | CPU | 47.02 / 52.27 | 4.28 / 3.61 | 1.12 GiB |
| Qwen3-0.6B Q8_0 | RTX 3080 | 27.76 / 27.68 | 7.45 / 6.19 | 2.08 GiB |
| Qwen3.5-4B Q4_K_M | CPU | 7.09 / 6.50 | 32.62 / 30.87 | 4.68 GiB |
| Qwen3.5-4B Q4_K_M | RTX 3080 | 6.70 / 5.73 | 36.83 / 25.60 | 4.66 GiB |
| Castor E4B v1a Q4_K_M | CPU | 6.31 / 5.36 | 32.93 / 34.74 | 5.07 GiB |
| Castor E4B v1a Q4_K_M | RTX 3080 | 4.74 / 5.23 | 56.13 / 25.06 | 6.80 GiB |
| Castor E4B v1c Q4_K_M | CPU | 10.93 / 5.79 | 22.24 / 29.91 | 5.07 GiB |
| Castor E4B v1c Q4_K_M | RTX 3080 | 8.18 / 8.78 | 23.59 / 16.49 | 4.74 GiB |
| Gemma 3 4B Instruct Q4_K_M | CPU | 8.23 / 7.38 | 26.13 / 24.85 | 4.41 GiB |
| Gemma 3 4B Instruct Q4_K_M | RTX 3080 | 11.20 / 11.11 | 16.10 / 12.68 | 4.24 GiB |

Castor v1a's first CPU thinking run decoded all 350 allowed tokens at **9.26 tok/s** and spent **37.78 seconds** decoding without completing the thinking channel. The terminal response was `incomplete_thinking` after 50.81 seconds including load and prefill; the warm run reached the 60-second operation deadline. On the RTX 3080, the two samples used all 350 tokens at **6.28 / 6.48 tok/s**, spent **55.76 / 54.02 seconds** decoding, and returned `incomplete_thinking` after **59.02 / 54.49 seconds** including cold load on the first sample. None of the four runs produced a player-visible answer.

## What the models wrote

[Read all 35 replies side by side, plus the accepted story turns and fallbacks.](DIALOGUE_STORY_READOUT_665.md)

In the short CPU probes, the bundled control's structured output was JSON but addressed the transfer to `miras`, an invalid actor. Its continuation also lit a lantern that was explicitly unlit and assigned a decision to the player. Qwen3.5-4B gave the exact potion command and grounded Neri's observation in the local waterline, but gave Sable an invented promise despite the out-of-earshot instruction. Castor v1a recalled the blanket, bench and tide bell after the scene gap and gave the exact potion command; it also invented a promise for Sable about keeping secrets. These are observed outputs on the fixed synthetic prompts, not claims about the model's general behavior.

Castor v1c proposed using the scarf as a paperweight while leaving lasting effects for the system to confirm. It correctly distinguished Neri's gauge reading from the runner's guess, but invented a different promise for Sable. Gemma 3 gave Sable a deflection rather than the witnessed details, and both its raw potion command and Castor v1c's were correct. Gemma 3 then incorrectly said the unseen bridge was gone and described a flame in the explicitly unlit lantern. All five completed the seven CPU story prompts at the worker level. Those completions do not count as committed or accepted story turns.

The local GGUF headers confirmed the manifest's architecture and template hashes. The tokenizer records were GPT-2/Qwen2 with 151,936 tokens for the control, GPT-2/Qwen3.5 with 248,320 for Qwen3.5-4B, Gemma 4 with 262,144 for both Castors, and `llama`/`default` with 262,144 for Gemma 3. These different tokenizers also mean that identical token rates need not render identical amounts of text.

## Why decode speed and reply speed differ

CPU decoded faster in three of the five warm samples, but the RTX delivered the whole response sooner in four. Larger-model prefill (processing the input prompt) was faster on the RTX in all four cases. All four larger-model comparisons produced the same output token count on both backends.

| Model | Prefill s, CPU / RTX | Decode s, CPU / RTX | Warm reply s, CPU / RTX |
| --- | ---: | ---: | ---: |
| Qwen3-0.6B | 2.01 / 3.33 | 1.51 / 2.75 | 3.61 / 6.19 |
| Qwen3.5-4B | 11.09 / 3.04 | 19.70 / 22.34 | 30.87 / 25.60 |
| Castor v1a | 10.82 / 0.12 | 23.86 / 24.46 | 34.74 / 25.06 |
| Castor v1c | 8.26 / 2.16 | 21.59 / 14.23 | 29.91 / 16.49 |
| Gemma 3 | 7.38 / 0.95 | 17.36 / 11.52 | 24.85 / 12.68 |

The Vulkan worker can split the model between CPU and GPU to fit the live memory budget. For four models (both Qwens, Castor v1c and Gemma 3), it saw about 1.61 GiB free at load. That budget alone was smaller than the weight files for Qwen3.5, Castor v1c and Gemma 3, even before allowing for context and compute buffers. We did not record the actual layer split or attribute time to transfers, paging, or dispatch. For the small bundled model, low per-token work makes GPU dispatch overhead a plausible factor, but it was not isolated. Castor v1a had about 7.11 GiB reported free and its warm decode difference was only 5.36 versus 5.23 tok/s. These two-sample Vulkan results do not establish a CUDA result or an idle-card peak.

## Recommendation

Keep bundled Qwen3-0.6B as the only distributed model for now. All larger files generated text, but none completed `gift-agency` on CPU. Gemma 3 is the strongest next GPU playtest candidate: it was the fastest larger model in the RTX comparison and passed the durable gift fixture on that device. Its false bridge claim, repeated wording, normal player compatibility and distribution terms still need separate review; keep it import-only for this evaluation. Qwen3.5-4B has the clearest potential redistribution path, but its CPU dialogue timeout and invented unwitnessed promise still block a pack recommendation. Hold both Castor variants for publisher lineage and terms.

The evaluator and evidence are ready for review. Qualification still needs the candidate in normal packaged story play, successful durable witnessed/late-follow-up journeys, the Library UI resume, and real 8/16 GiB CPU and sustained play checks. Fallback is evidence that the engine can retain safe state; it is not credited to a candidate.

Verification: 11 model-free protocol checks per native worker, 65 local runtime tests (one symlink-privilege case ignored), 13 targeted Host evaluation tests, the release evaluation CLI build, and the normal desktop build and binary check. All four candidate downloads passed complete size/SHA-256 verification before use; no weights are included in this branch.

The full default-feature evaluation suite did not pass: 141 library tests passed and one cancellation test failed to observe its provider poll within five seconds. The same test passed in isolation and in the targeted feature run. See the [test failure and rerun](https://github.com/OptimumAF/LocalLore/issues/665#issuecomment-7429385190).
