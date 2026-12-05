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
checks a longer prompt for the larger model or window. Above 8K, the gate
exercises an increasingly large actual prompt within the playback deadline.
The worker enforces the model's trained context and the configured token
budget separately. On failure the app still
keeps the previous preference and attempts to restore the previous working
worker; the app never persists the unverified selection. Durable turn receipts
carry the actual model, worker, runtime and context. The late-turn overflow
investigation and qualification criteria for larger windows are in the
[context study](CONTEXT_WINDOW_STUDY.md).

The Auto/Manual setting is kept for each model. Auto is the conservative 4K
preset. Manual lets the player apply and test 4K to 32K in 1K increments with
the larger-context companions. The slider ceiling is an application limit;
the worker can refuse a size for the actual model, live memory or inference
time. Rebuild and approve the companions from this source to use values
above 8K; the older binaries still enforce their own limit. On restart, if
the requested window can no longer be verified, the
same model can try 4K; the UI retains the requested value and reports the
effective one. Saved history and drafts are independent of these settings.

## Local verification: original 8K model setup build

Windows candidate source `b43f1304c02f3ce30de9f53b749bb38503a70066`.
Standalone ZIP SHA-256
`5e0f948560dc1108dd1b7d2b42106e863450a1a495022062c68839e4ee2a6f7f`.
The 500-file local Steam layout and standalone extraction have identical
application and configurable worker binaries.

Passed: 150 core tests (one historical ignore), 66 runtime tests (one
symlink-privilege ignore), six scoped desktop acquisition tests, the opt-in
live WinHTTP publisher check for a starting range and a one-byte resumed
range, 31 scoped desktop model lifecycle tests (ten opt-in/privilege ignores),
TypeScript and Chromium Settings checks, 45 package tests and 21
reproducibility tests. Both configurable worker binaries ran real Gemma JSON
generation on this Windows system during native qualification. Those native
probes did not establish story quality or sustained 8K performance.

Both packaged layouts accepted consent and completed the last 4,096 bytes of
a seeded, interrupted publisher transfer over WinHTTP. The app checked the
whole 2,489,757,856-byte file and activated Gemma at 4K on Intel Vulkan. This
is a real resume plus full verification, not a fresh download from zero.

On standalone, the app also accepted 8K on the bundled model and refused a
16K request without changing it. Both synthetic profiles reopened with
Gemma, restored and sent the pre-install draft, and retained the next draft
through another clean quit and Library resume. Switching back restored the
per-model context choice: 8K on standalone and 4K in the Steam layout.
Removing Gemma left exactly two distinct committed turns and two model-authored
replies attributed to their actual Qwen and Gemma profiles in each database.
An earlier observation checked the composer while the story was still
opening; SQLite already held the draft. The corrected runs waited for
story hydration and used the same profiles.

These were direct launches of the two local packages with renderer traffic
restricted to the application and local IPC. They do not qualify a fresh
full-weight download, the native file-picker journey, a live Steam
installation or Steam-client Offline Mode, or the low-memory hardware matrix.

## Larger-context verification

Larger-context Windows candidate source `6ca9e85dbea55c40a4c59de945b2e7eafaf4f0fe`.
Standalone ZIP SHA-256
`ee223191ce9cd096eb5f220776b3aa1569634ec97812a98ebc8ca573b5a07eee`.
The local Steam layout has the same app and configurable worker binaries.
The configured workers accept requests up to 512 KiB and protect the same
reply and cancellation limits. The legacy worker remains unchanged.

Targeted checks passed: 157 core tests, 24 archive tests, 68 runtime
tests, the desktop workload test, and TypeScript and Chromium Settings
regressions. One case each in the core, archive and runtime runs was
intentionally ignored. The widened Core case forwarded a 165,647-byte 32K
repair request, committed and reopened it; the 4K and 8K cases retained
their earlier prompt/schema digests and timing-normalized receipt digests.
Both configured native backends completed short structured requests with
32K windows on this PC. Those short requests do not qualify a full 32K turn.
The unfiltered Core test build still hits the pre-existing non-exhaustive
`CoverageRead::VerifiedActor` match in `context_compiler_verified.rs:107`.

The standalone Windows player accepted and saved a **12,288-token** window
for the bundled Qwen on CPU. It started at 4K and used the normal Manual
slider and **Apply and test** to qualify the larger setting. A 32K request
then failed the live check with `ModelVerificationTooSlow`; 12K stayed saved
and active. The app also rejected a request above the 32K application
ceiling. After clean quit, the same profile reopened with 12K and restored
the multiline draft through Library. The saved story still contained one
distinct committed turn.
