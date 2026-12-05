# Verified optional dialogue setup (#665/#666)

This Windows candidate adds an opt-in Gemma 3 4B Instruct Q4_K_M preview and
hardware-checked context settings. Bundled Qwen3-0.6B at 4K remains the first
play and offline default. The installer uses the exact publisher revision,
content length, SHA-256 and embedded chat template pinned in the model
evaluation. Gemma's notice and terms appear before consent. No Gemma weights
are bundled or hosted by LocalLore. The preview is not a general story-quality
qualification.

## Build and operate

Build the pinned llama.cpp CPU and (optionally) Vulkan companions described by
`native/llama-worker/build.ps1 -ConfiguredWorker` (`-Vulkan` for the Vulkan build).
Keep the already approved, separate legacy CPU worker in the package. Add the
reviewed companion file and its digest to `desktop-package.py build` with
`--configurable-cpu-worker` and `--configurable-cpu-sha256`. For an approved
Vulkan companion add `--configurable-vulkan-worker` and
`--configurable-vulkan-sha256`. Pass the same digest flags to `verify`,
`assemble-free-windows.py`, and `stage-steam.py`. The application executable
contains the approved pins. Neither a renderer nor an edited checksum file can
admit a different executable.

The app's consented WinHTTP route is common to Windows Steam and standalone
because no optional model DLC/depot has been provisioned. It verifies exact
HTTP ranges, resumes an isolated partial, and only makes a file selectable
after verifying the complete contents. Manual import uses the same artifact
pin. Story files, prompts and settings are not sent to the publisher. Real
Steam installation or disclosure requires the owner's normal release process.

## Selection and context checks

On selection, the app tries an isolated worker using the current hardware
preference, verifies a structured result and visible dialogue, and also
checks a longer prompt for the larger model or window. Actual tokenizer and
configured-window limits are enforced by the worker. On failure the app still
keeps the previous preference and attempts to restore the previous working
worker; the app never persists the unverified selection. Durable turn receipts
carry the actual model, worker, runtime and context. The late-turn overflow
investigation and rationale for 8K rather than 16K are in the
[context study](CONTEXT_WINDOW_STUDY.md).

The Auto/Manual setting is kept for each model. Auto is the conservative 4K
preset. Manual lets the player apply and test 4K to 8K in 1K increments, up to
the supported worker profile. It is a maximum window, not a request to fill the
context. On restart, if the requested window can no longer be verified, the
same model can try 4K; the UI retains the requested value and reports the
effective one. Saved history and drafts are independent of these settings.
