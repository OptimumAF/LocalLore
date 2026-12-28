# Contributing

Thank you for helping build LocalLore. Check the [roadmap and status ticket #3](https://github.com/OptimumAF/LocalLore/issues/3) and accepted PRs for current capabilities and verified development instructions. Do not interpret an open ticket as implemented functionality.

## Pick a small, useful change

Browse the [good first issues](https://github.com/OptimumAF/LocalLore/issues?q=is%3Aissue%20is%3Aopen%20label%3A%22good%20first%20issue%22) for a bounded change. Look for a clear scope and a way to verify the result before claiming it. Use invented examples and public source when sharing evidence.

Read the [README](README.md), [governance policy](GOVERNANCE.md), [agent instructions](AGENTS.md), and [ticket workflow](docs/ISSUE_WORKFLOW.md). Check the relevant milestone ticket and recent claims before editing. Reference the ticket and stable task ID in your claim, along with the branch and files you plan to change. For substantial work, open a proposal and use the [ADR template](docs/adr/0000-template.md) to describe options, risks, and verification. The [code of conduct](CODE_OF_CONDUCT.md) explains participation and how to raise concerns.

Community reviews and reproducible device measurements are useful even without code contributions.

Use a fork and a feature branch. Do not request administrator access to make a normal contribution. No contributor gets merge or release rights automatically. The owner makes final upstream decisions.

## Build and try the Windows player

Use the [Windows source build guide](docs/steam/PLAY_AND_CREATE.md#build-the-windows-player) for the pinned tools, worker, model and package commands. Run them from the repository root in an x64 Visual Studio developer shell with the Windows SDK active. When starting from a plain Windows PowerShell process, restore standard executable discovery **before** initializing Visual Studio. Otherwise a restricted `PATHEXT` can leave the SDK libraries out of `LIB` and cause `LNK1181` for `kernel32.lib`. Substitute your installed Visual Studio edition and SDK version in this example.

```powershell
$env:PATHEXT = '.COM;.EXE;.BAT;.CMD;' + $env:PATHEXT
$vsInstall = 'C:\Program Files\Microsoft Visual Studio\2022\Community'
$sdkVersion = '10.0.19041.0'
Import-Module "$vsInstall\Common7\Tools\Microsoft.VisualStudio.DevShell.dll"
Enter-VsDevShell -VsInstallPath $vsInstall -SkipAutomaticLocation -Arch amd64 -HostArch amd64 -DevCmdArguments "-winsdk=$sdkVersion"
$sdkLibrary = $env:LIB -split ';' | Where-Object {
    $_ -and (Test-Path -LiteralPath (Join-Path $_ 'kernel32.lib'))
} | Select-Object -First 1
if (-not $sdkLibrary) { throw 'Activate an installed x64 Windows SDK before building.' }
```

Extract the standalone ZIP and open **LocalLore Desktop.exe**, or use the terminal smoke test below with the pinned Node on `PATH` and [full Chromium installed for this checkout](docs/steam/BACKGROUND_PLAYER.md). The build leaves the matching renderer in `apps/desktop/dist`. Run from the same checkout, set `$installation` to your extracted directory and give the background player a separate profile directory on the physical D: drive.

```powershell
$installation = 'D:\LocalLore contributor\Portable player'
$env:LOCALLORE_AGENT_ROOT = 'D:\LocalLore contributor\Background profiles'
$env:LOCALLORE_AGENT_EXE = Join-Path $installation 'LocalLore Desktop.exe'
$env:LOCALLORE_AGENT_DIST = Join-Path (Get-Location) 'apps\desktop\dist'
node.exe apps/desktop/player.mjs contributor start
node.exe apps/desktop/player.mjs contributor discover
node.exe --% apps/desktop/player.mjs contributor title "{\"title\":\"The Last Seat Under Saturn\"}"
node.exe apps/desktop/player.mjs contributor begin
node.exe --% apps/desktop/player.mjs contributor send "{\"text\":\"Cleo, did Bo put the rehearsal card on the brass rail?\"}"
node.exe apps/desktop/player.mjs contributor stop
```

The `--%` examples preserve the escaped JSON quotes when Windows PowerShell passes them to Node. Check the Send result for the saved turn ID and voice provenance. If Send reports a saved turn with a pending reply, follow the recovery steps for that turn. [Background player guide](docs/steam/BACKGROUND_PLAYER.md)

## Pull-request expectations

Explain the problem and solution, reference ticket numbers and stable task IDs, include tests and exact results, and describe risks and limitations. Post verification and a PR link on each affected ticket; update user-facing docs and migration notes where needed. Use `Refs #N (Mxx.yy)` for partial milestone work so the PR does not auto-close the whole milestone. A screenshot is useful for UI work but not proof of persistence or inference correctness. Clearly distinguish fake-provider, emulator, desktop, and physical-device results.

Keep changes narrowly scoped. Shared event schemas, migrations, runtime APIs, and security promises need design review before parallel implementations depend on them. Do not add a cloud dependency, hosted telemetry, heavyweight framework, or model weight file merely to make a demo easier.

## Licensing and provenance

Only submit material you have the right to contribute. By submitting a contribution you keep your copyright and grant the project owner (Avery Fernandez) a perpetual, worldwide, irrevocable, royalty-free license to use, modify, distribute, sublicense and relicense it, including commercially and under other terms, and you license it to everyone else under the repository license ([PolyForm Noncommercial 1.0.0](LICENSE)). You confirm the contribution is yours to give. If you cannot agree, do not submit it. Identify copied/adapted material and preserve required notices. Third-party assets, weights, and datasets need independent license review. Do not copy proprietary prompts, paid stories, copyrighted character packs without permission, or another product's code.

AI assistance is allowed. You are responsible for understanding, testing, licensing, and maintaining your submission. State material AI assistance in the PR and never use an AI review score as a substitute for evidence or human approval. Do not upload real player data to a hosted coding or evaluation service.

## Privacy-safe reporting

Use synthetic minimal examples by default. Never attach private saves, raw personal chats, model access tokens, device serials, signing keys, or full diagnostic archives. A safe benchmark report records the device model and memory tier without unique identifiers. Follow `SECURITY.md` for vulnerabilities; do not file exploit details publicly when private reporting is available.

## Definition of ready for owner review

The task is scoped; acceptance criteria are addressed; relevant tests were run; remaining gaps are stated; affected docs and ticket evidence are updated; dependency/license impacts are disclosed; and the branch does not include unrelated generated files. Passing checks permits review, not automatic merge. Do not check a ticket task as done until accepted and verified; close a milestone only after its full exit gate is accepted.
