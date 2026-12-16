# Which Windows build am I testing?

| Channel | Source commit and tree | Delivery identity | Current decision |
| --- | --- | --- | --- |
| Steam, approved | `5d9e7c2fd0c367f5054c319af9c992e8ca8c83a4` · `ab21017277f522116e64f9d7c5f8128db383fc70` | App 5780070, depot 5780071, build 27130185, GID 8790973679603873638 | Keep the approved version as the Steam reference. No customer install verified. |
| GitHub, private draft | Same commit and tree as above | 663,002,837 bytes · SHA-256 `758c8df2236a69b75746a78abf5dc24589b57379fc82812d143ca106e2b5dfa1` | Maintainers only. An anonymous request returned 404. This cannot serve as an invitation for a player. |
| Windows, proposed standalone pilot | `4ebed32fdcebaae9d99dba30f55660e0f88ec41b` · `50caac4f31693e5cfed29cda2a53aeecb17d9104` | 663,958,237 bytes · SHA-256 `aaed41e6f53beb8ce655c95a2f8200dcdd6ebc7aa1eb85ed6e46a3aca0aa2a35` | Internal play and recovery rehearsal only. [Tester instructions](Windows-welcome.md) and [restricted handoff](Windows-recovery.md). |

## What carries over

The two story files (*The Last Seat Under Saturn* and *When the River Runs Backwards*), llama.cpp worker, CPU profile, Qwen3-0.6B Q8_0 weights and model notice match the approved source’s portable edition byte for byte. The 639,446,688-byte model runs locally. No download or API key is required. Both editions are Windows x64, keyboard and mouse. Include WebView2 Evergreen and the x64 Visual C++ runtime in setup checks. The [tested Steam environment](https://github.com/OptimumAF/LocalLore/issues/561#issuecomment-7395408450) was Windows 11 Enterprise LTSC 24H2 with two virtual CPUs and 4 GiB. That observation sets no universal hardware minimum.

The owner [cleared the bundled stories](https://github.com/OptimumAF/LocalLore/issues/552) for Steam and public source. Preserve the PolyForm terms, earlier Apache grant, separate Qwen rights, worker notices and dependency sources. Confirm standalone redistribution for the exact payload and review updated dependencies before outside delivery. Compare the AI disclosure to actual play. Live local text and constrained model selections can be mistaken. Some replies use authored wording. WebView2 can make network connections while online. Preparing a report is local and sending one requires separate action. Do not advertise automatic moderation, live support, cloud saves, voice acting, public Workshop, GPU performance or paid titles.

## Changes that need their own evidence

The successor changes the executable, reader, native story interpretation and dependencies. It adds counted gesture recall and adjusts reader layout at enlarged text sizes. The manifest covers 496 entries. The extracted ZIP occupies 720,770,152 bytes before Windows allocation overhead or player data. Executable SHA-256 `6d4785c2f79454a278f4304dab13f83c75c75effa5e1d93d1fe26365386fa905`. Studio title files carry the opening and edition. A played adventure, private records and unsent draft require separate care. See [sharing and recovery](PLAY_AND_CREATE.md).

- [Steam reference](https://github.com/OptimumAF/LocalLore/issues/561#issuecomment-7395408450) covers the entitled guest update, native recovery message, one first reply and a network-disconnected cold resume. [Repair and reinstall](https://github.com/OptimumAF/LocalLore/issues/561#issuecomment-7394612616) were exercised on 27126301. No customer result is inferred from those runs.
- [Standalone evidence](https://github.com/OptimumAF/LocalLore/issues/730) covers packaged game sessions behind the production reader, receipts, restart, recovery and title transfer. The headless reader exercises a new host process with matching assets. It does not establish a Windows shell install, a Steam update, or the absence of network traffic from the whole machine.
- Before replacing 27130185, stage and verify an identified Steam depot. Retest clean minimum setup, interruption and retry, update, repair, reinstall and Offline Mode under that Build ID. Check actual hardware and participant outcomes. Confirm any required changes to Valve review, media, notices and disclosures. Obtain an exact channel decision and verify the live customer path. [Publication gate](https://github.com/OptimumAF/LocalLore/issues/729) · [Launch checks](https://github.com/OptimumAF/LocalLore/issues/736)

Do not substitute the pilot for the approved Steam package. Keep the previous binaries and their matching pre-update saves together, even when the two editions display the same story titles.

## Verify a standalone handoff locally

Take the expected ZIP SHA-256 and full source commit from the independently recorded artifact decision. Set `$zip`, `$expectedSha` and `$expectedCommit`, then run this command in PowerShell from the source checkout.

```powershell
python -B scripts/stage-steam.py $zip --verify-standalone --sha256 $expectedSha --source-commit $expectedCommit
```

The command checks the archive's identity and every payload member against its manifests, including the bundled story roster, model profile, portable marker and required notices. It prints a JSON result on success. For an approved optional worker, pass the same worker digest options used to assemble that ZIP. To verify an existing untouched extraction as well, pass `--verified-extraction $frozenFolder`. An extraction with extra files or directories, including player data, fails the check. The verification reads these files in place and requires no Steam client or staging directory.
