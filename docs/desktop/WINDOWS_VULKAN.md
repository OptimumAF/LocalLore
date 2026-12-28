# Windows Vulkan worker (#667)

The Steam and standalone Windows packages use the same application and model worker layout. The existing pinned CPU worker remains required. Background CLI/MCP play continues to use that CPU worker. The Vulkan companion uses the installed Windows Vulkan loader and driver. The application does not install either.

## Build and stage

Use the pinned llama.cpp revision `620d2225cc436ab0b001e3200e590e3b286ef9ab`, already required by the CPU recipe. The Vulkan build was exercised with the LunarG Vulkan SDK `1.4.363.1` (headers, import library, glslc and SPIRV-Headers CMake package), MSVC `19.34.31937.0`, Windows SDK `10.0.19041.0`, and CMake `3.22.1`. The build uses an SDK on the developer machine; no SDK installer or Vulkan loader DLL belongs in the player package.

```powershell
$env:VULKAN_SDK = $sdk
$env:CMAKE_PREFIX_PATH = $sdk
& ./native/llama-worker/build.ps1 -SourceDir $llamaSource -BuildDir $vulkanBuild -CmakePath $cmake -Vulkan
```

Use a separate, empty build directory. The output is `locallore-llama-worker-vulkan.exe`. Review the candidate and calculate its lowercase SHA-256. Add `--vulkan-worker $vulkanWorker --vulkan-worker-sha256 $vulkanSha` to `desktop-package.py build`. Add `--vulkan-worker-sha256 $vulkanSha` to package verification, `assemble-free-windows.py` and `stage-steam.py`. The packager validates and embeds the reviewed digest in the application; the sidecar is for package inspection. An independently approved digest is still required by the verifier. Use the existing [Windows player build instructions](../steam/PLAY_AND_CREATE.md#build-the-windows-player) for the pinned CPU artifact, bundled stories and model.

## What Auto checks

Auto compares a fixed local synthetic scene on CPU and Vulkan. The isolated worker enumerates Vulkan devices via llama.cpp/ggml and fits weights, graph buffers and KV memory for the fixed 4,096-token context, using a partial offload when the full model does not fit. Shared-memory devices also have to leave headroom in available system RAM and commit. A device must actually hold model weights and produce both a constrained reply and a nonempty dialogue reply. Auto chooses Vulkan only if the scene's combined time and dialogue decode time per token each beat CPU by at least 10%. This check is a selection heuristic; it does not qualify a hardware vendor or measure first playable reply in a saved game. The app stores the preference in the local player profile and holds a rejected Vulkan selection on CPU for the run, unless the player retries.

The same approved Qwen GGUF is used across backends. Receipts distinguish `qwen3-0.6b-q8-vulkan-v1` and `qwen3-0.6b-q8-cpu-v1` and carry the actual worker and model hashes. When the worker fails before commit, the pending turn can restart once with the CPU profile. An authored reply requested after an existing commit is retried as reply generation only. Optional model approval and delivery are tracked in #665/#666.

## Observed worker results

Windows build `26300`, Intel Core Ultra 7 270K Plus, approximately 63.5 GiB visible RAM, Vulkan loader `1.4.357`. The bundled Qwen3-0.6B Q8_0 model digest matched `9465e63a22add5354d9bb4b99e90117043c7124007664907259bd16d043bb031`. These are isolated worker measurements on the fixed probe, not packaged story-play benchmarks:

| Worker/device | Load | Constrained reply | Dialogue reply | Dialogue decode |
| --- | ---: | ---: | ---: | ---: |
| Pinned CPU worker, four threads | 249 ms | 1,840 ms | 2,374 ms | 20.3 ms/token |
| Vulkan automatic candidate, Intel Graphics `101.6129`, shared memory | 9,474 ms | 9,082 ms | 1,911 ms | 27.4 ms/token |
| Vulkan Intel-only repeat | 1,198 ms | 1,082 ms | 1,517 ms | 25.4 ms/token |
| Vulkan RTX 3080 only, driver `621.40`, 10 GiB, under 1 GiB device memory free during qualification | `offload_memory` | — | — | — |

The Intel worker produced valid replies and completed clean shutdown. The RTX path exercised a memory refusal. An earlier package (`d9ed9eed`) selected Intel Vulkan on one Library relaunch; it verified the active device and worker provenance but did not generate a new story reply in that run. Auto can choose differently with load, driver caches and available memory.

The machine also had an Ollama Qwen2.5 3B file (1,929,903,008 bytes, SHA-256 `5ee4f07cdb9beadbbb293e85803c569b01bd37ed059d2715faa7bb405f31caa6`). The isolated CPU worker loaded that file, but a real dialogue request returned `unsupported_template`. It is not a compatible optional model for this worker; it was not packaged.

## Packaged play, 2026-12-04

Tested source `543a0c01150296e5b97bc0f21ad98d886408a69d`, standalone ZIP SHA-256 `47bd265416356123b50233a469d67aebd3f513ba2d66fd38bfd7ed8b55efcc0c`. The 498-file locally staged Steam layout and standalone extraction matched at the application and both worker executables. The Vulkan worker SHA-256 was `8494cb5afcf64feb7adaa1c03005e8ab41661b474fdb560c4373795fd10a05c5`.

Opened the same *The Last Seat Under Saturn* scene in two clean local profiles, sent the same two short lines per profile, left a multiline draft, quit, and reopened through Library. Each database had two distinct committed turn IDs at expected revisions 0 and 3, head revision 6, and two stored local-model responses with CPU profile provenance. Both layouts quit cleanly and restored exactly two responses and the multiline draft. The focus-safe packaged stdio command also loaded the pinned CPU worker and acknowledged shutdown.

| Layout and selection | Ready after opening | Send → first usable reply | Second reply | Ready on Library relaunch |
| --- | ---: | ---: | ---: | ---: |
| Standalone, Auto chose CPU | 16.44 s | 5.51 s | 1.36 s | 14.92 s |
| Local Steam layout, forced CPU | 0.54 s to switch after initial Auto check | 5.00 s | 1.37 s | 0.52 s |

Readiness starts at the first model-status observation in the test WebView. The renderer was limited to local application and IPC traffic in the isolated test desktop. This was a direct launch from the staged Steam layout; it does not qualify Steam installation, account entitlement or Steam-client Offline Mode. The recorded story timings compare the CPU actually selected in both runs, not GPU story throughput.

Verification also included 11 native framing checks per worker, 65 runtime/adapter tests (one privilege-dependent check ignored), seven focused Host policy tests covering a single commit and CPU provenance after synthetic acceleration failure, the Chromium hardware settings and model-controller regressions, and the 41 packaging, 20 reproducibility and 18 license-tool tests. The wider Rust test build still encounters pre-existing non-exhaustive `CoverageRead::VerifiedActor` matches in the core coverage and desktop memory-inspection test sources.

The final package's owned-worker interruption run did not inject a fault because Auto chose CPU. Recovery was exercised by the synthetic Host and abrupt-worker-exit adapter tests. Release qualification still needs a packaged interruption while Vulkan is active, a compatible larger approved model, an RTX 3080 run with sufficient VRAM, a physical no-compatible-GPU system, any available AMD hardware, a sustained saved-scene GPU/CPU comparison, and a real Steam-client Offline Mode run. The local measurements do not establish vendor support.

## Merge-readiness recheck

Integrated upstream `main` at `2c5465721db26712e43b9be4f10e63dbe5e7aa34` and rebuilt source `1cdb83901f0f9fef6d5dd4742f9efae1ea6751d4`. Standalone ZIP SHA-256: `6c2a1b9abcfc7ea13f3975949edbb31fb4649a42887f822837fc3b0850f97f21`. The standalone and 498-file local Steam layout again had identical application and worker binaries. Both layouts completed the two-turn journey, shut down and restored both replies and the multiline draft. Read-only database checks again found two distinct commits and two CPU-provenance local-model replies in each. Auto selected CPU in the packaged runs; the local Steam layout also verified that CPU-only mode persisted. Packaged stdio loaded the pinned CPU worker and acknowledged shutdown.

In a separate RTX 3080-only worker run, `nvidia-smi` reported 1,236 MiB free before startup and Vulkan reported 7,585,846,063 bytes available to that process. The isolated worker loaded the bundled Qwen, decoded 22 tokens and shut down. This verifies one real RTX inference on driver `621.40`; it does not establish faster packaged play or exercise live Vulkan recovery.

The integrated branch passed 108 core library tests, seven focused Host policy tests, the normal and development-harness desktop binary checks, the frontend build and TypeScript check, the Chromium settings test, 41 package tests and 20 reproducibility tests. `cargo check --locked --offline -p locallore-desktop-spike --tests` still fails on the unchanged `CoverageRead::VerifiedActor` match in `apps/desktop/src-tauri/src/memory_inspection_commands/tests.rs:342`. The branch was not merged upstream.
