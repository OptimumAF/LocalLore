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

The Intel worker produced valid replies and completed clean shutdown. The comparison favors CPU here. The RTX path exercised a memory refusal; NVIDIA acceleration, AMD acceleration, a physical no-GPU system, and a larger approved optional model remain unqualified. Packaged saved-scene comparison and Steam-client Offline Mode require separate runs with the approved hardware and build.
