# Which Windows build am I testing?

| Channel | Source commit and tree | Delivery identity | Current decision |
| --- | --- | --- | --- |
| Steam, approved | `5d9e7c2fd0c367f5054c319af9c992e8ca8c83a4` · `ab21017277f522116e64f9d7c5f8128db383fc70` | App 5780070, depot 5780071, build 27130185, GID 8790973679603873638 | Keep the approved version as the Steam reference. No customer install verified. |
| Steam, restricted update | `7ca8092658c9219035876fd4c2b6d30cd5a1a5f9` · `30bae6429f7ecd4f37571132babd8f7b3574bbc8` | Build 27699243 · [Delivery evidence](https://github.com/OptimumAF/LocalLore/issues/730#issuecomment-8106605876) | Verified on a developer PC. The approved build remains the default. |
| GitHub, private draft | Same commit and tree as the approved build | 663,002,837 bytes · SHA-256 `758c8df2236a69b75746a78abf5dc24589b57379fc82812d143ca106e2b5dfa1` | Maintainers only. An anonymous request returned 404. This cannot serve as an invitation for a player. |
| Windows, restricted standalone pilot | `d4bb9344c378fa97fd7f8f7c680c14bf8181f721` · `4af9b553e2f52aa66226eb35a0f732d91b818a7f` | 665,369,351 bytes · SHA-256 `1accc7de3b5f648c66da8c75e6992d6afb941b1770ed4a068ffeea19613cd95d` | Private ZIP selected. External delivery is pending the rights and access checks. [Tester instructions](Windows-welcome.md) and [restricted handoff](Windows-recovery.md). |

## December 27 standalone review

The Windows package from [`aeaf3dd9c`](https://github.com/OptimumAF/LocalLore/commit/aeaf3dd9c19e391a733d13e85eb69bcf49611cf5) is a local review copy. The Steam and pilot channels above remain unchanged. The ZIP is 667,257,895 bytes with SHA-256 `003c8d269d30caa9826ff2bc399c53cd355373366fe085e0d48306cc6034d91a`. The [local depot record](https://github.com/OptimumAF/LocalLore/issues/730#issuecomment-8110808035) has no Valve Build ID.

On the developer PC, the packaged reader [recovered an interrupted turn](https://github.com/OptimumAF/LocalLore/issues/561#issuecomment-8110807303) and [kept a helper’s decision after restart](https://github.com/OptimumAF/LocalLore/issues/554#issuecomment-8110808726). The release operator still needs to verify distribution rights, the support route and a clean customer install on the chosen payload. Follow the [reporting guide](../community/REPORTING_AND_REMOVAL.md) to prepare a reply or listing report without exposing a private draft.

## December 26 Windows checks

[Steam](https://store.steampowered.com/app/5780070/LocalLore/) lists the free Windows game as Coming Soon. Visitors can sign in to add it to their wishlist. The [review ZIP instructions](Windows-welcome.md) and [River invitation](Windows-river.md) describe the restricted pilot. Recheck the file, instructions and footage together before changing the pilot.

For Build 27699243, the [delivery check](https://github.com/OptimumAF/LocalLore/issues/730#issuecomment-8106605876) matched all 496 depot files in the preview, independent download and client update. Both stories saved local replies on the developer PC and continued after shutdown in Steam Offline Mode. The separate standalone ZIP from `7ca809265` has SHA-256 `d57c7c19b0dd7076fc583548ac960ba2db8732e65eac0a2c5ae04ed95130a2d4`. A copied River save retained a private agreement across restart in that edition.

The two standalone builds have identical story and model files. We rehashed all 489 files in each build manifest. Only the Windows executable differs. The newer executable has SHA-256 `2226ff20cf99ed448706296429770ef27fe0d6dd26c9ef3addea51913dd7cb8c`. The manifests record different source revisions and input hashes. Their notice inventories match. Both still need independent review and distribution approval.

## What the approved edition and pilot share

The two story files (*The Last Seat Under Saturn* and *When the River Runs Backwards*), llama.cpp worker, CPU profile, Qwen3-0.6B Q8_0 weights and model notice match the approved source’s portable edition byte for byte. The 639,446,688-byte model runs locally. No download or API key is required. Both editions are Windows x64, keyboard and mouse. Include WebView2 Evergreen and the x64 Visual C++ runtime in setup checks. The [tested Steam environment](https://github.com/OptimumAF/LocalLore/issues/561#issuecomment-7395408450) was Windows 11 Enterprise LTSC 24H2 with two virtual CPUs and 4 GiB. That observation sets no universal hardware minimum.

The owner [cleared the bundled stories](https://github.com/OptimumAF/LocalLore/issues/552) for Steam and public source. Preserve the PolyForm terms, earlier Apache grant, separate Qwen rights, worker notices and dependency sources. Confirm standalone redistribution for the exact payload and review updated dependencies before outside delivery. Compare the AI disclosure to actual play. Live local text and constrained model selections can be mistaken. Some replies use authored wording. WebView2 can make network connections while online. Preparing a report is local and sending one requires separate action. Do not advertise automatic moderation, live support, cloud saves, voice acting, public Workshop, GPU performance or paid titles.

## Changes that need their own evidence

The restricted standalone pilot changes the executable, reader, native story interpretation and dependencies. It adds counted gesture recall and adjusts reader layout at enlarged text sizes. The manifest covers 496 entries. Including the manifest, the ZIP has 497 files. Compared with the approved portable payload, 137 indexed paths differ. The extracted ZIP occupies 725,563,535 bytes before Windows allocation overhead or player data. Executable SHA-256 `793b8411700069585fd771897e0af3a7a4ec1ca2ca9cfe5b693179bbf75b81dc`. Studio title files carry the opening and edition. A played adventure, private records and unsent draft require separate care. See [sharing and recovery](PLAY_AND_CREATE.md).

- [Steam reference](https://github.com/OptimumAF/LocalLore/issues/561#issuecomment-7395408450) covers the entitled guest update, native recovery message, one first reply and a network-disconnected cold resume. [Repair and reinstall](https://github.com/OptimumAF/LocalLore/issues/561#issuecomment-7394612616) were exercised on 27126301. No customer result is inferred from those runs.
- [Standalone evidence](https://github.com/OptimumAF/LocalLore/issues/730) covers packaged game sessions behind the production reader, receipts, restart, recovery and title transfer. The headless reader exercises a new host process with matching assets. It does not establish a Windows shell install, a Steam update, or the absence of network traffic from the whole machine.
- Before replacing 27130185, confirm the selected build and depot against the delivery record. Repeat affected checks for any new payload. Verify minimum hardware on a clean install, interrupted update and retry, repair, reinstall, save recovery and Offline Mode on the intended build. Record the hardware and participant outcomes. Confirm any required changes to Valve review, media, notices and disclosures. Obtain an exact channel decision and verify the live customer path. [Publication gate](https://github.com/OptimumAF/LocalLore/issues/729) · [Launch checks](https://github.com/OptimumAF/LocalLore/issues/736)

Do not substitute the pilot for the approved Steam package. Keep the previous binaries and their matching pre-update saves together, even when the two editions display the same story titles.

## Verify a standalone handoff locally

Take the expected ZIP SHA-256 and full source commit from the independently recorded artifact decision. Set `$zip`, `$expectedSha` and `$expectedCommit`, then run this command in PowerShell from the source checkout.

```powershell
python -B scripts/stage-steam.py $zip --verify-standalone --sha256 $expectedSha --source-commit $expectedCommit
```

The command checks the archive's identity and every payload member against its manifests, including the bundled story roster, model profile, portable marker and required notices. It prints a JSON result on success. For an approved optional worker, pass the same worker digest options used to assemble that ZIP. To verify an existing untouched extraction as well, pass `--verified-extraction $frozenFolder`. An extraction with extra files or directories, including player data, fails the check. The verification reads these files in place and requires no Steam client or staging directory.
