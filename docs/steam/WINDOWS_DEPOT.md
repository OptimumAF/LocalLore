# Windows depot and private branch

Build the standalone player from the reviewed source, approved worker, reviewed Studio titles and pinned Qwen GGUF. Start with the [Windows build recipe](../desktop/D09_BUILD_AND_PACKAGE.md). The depot stage consumes the frozen player ZIP, including the default model and its notices. The verifier uses the binary build manifest for program files, the CPU profile for weights and the embedded shelf digests for titles. Source control contains no model weights, partner SDK, credentials or player files.

## Build a production candidate

Use a clean checkout at the intended commit with an empty or absent `apps/desktop/dist` directory. Preserve earlier outputs in their original worktrees. Follow the Windows recipe above to provision the locked dependencies. Keep the recipe's `$taskPython` (3.14.9), `$taskNode` and `$taskNpm` paths in the same PowerShell session. Set `$worker` to the approved CPU executable, `$model` to the pinned GGUF and `$outputRoot` to a fresh, empty absolute directory outside the checkout. Use separate paths for the release build and retain the earlier development outputs. Keep credentials separate. The worker, model and both bundled story files must match the reviewed hashes.

```powershell
$ErrorActionPreference = 'Stop'
$python = $taskPython
$node = $taskNode
$npmCli = $taskNpm
$target = Join-Path $outputRoot 'release-target'
$base = Join-Path $outputRoot 'base'
$zip = Join-Path $outputRoot 'standalone.zip'
$depot = Join-Path $outputRoot 'depot'
function Invoke-PackageStep {
    & $python -B @args
    if ($LASTEXITCODE) { throw "Package step failed with exit $LASTEXITCODE" }
}
$baseZip = [IO.Path]::ChangeExtension($base, ".zip")
$commit = git rev-parse HEAD
if ($LASTEXITCODE -or !$commit) { throw 'Cannot identify source' }
$env:LOCALLORE_FEATURED_TITLE = (Resolve-Path 'content/stories/the-last-seat-under-saturn.locallore-title').Path
$river = (Resolve-Path 'content/stories/when-the-river-runs-backwards.locallore-title').Path
$env:LOCALLORE_SHELF_TITLES = ConvertTo-Json -InputObject @($river) -Compress
Invoke-PackageStep scripts/desktop-package.py build --release --play-build --archive-only `
    --node $node --npm-cli $npmCli --worker $worker --target-dir $target --output $base
Invoke-PackageStep scripts/desktop-package.py verify $baseZip --require-release
Invoke-PackageStep scripts/assemble-free-windows.py --base $baseZip --model $model --output $zip
$sha = (Get-FileHash -Algorithm SHA256 -LiteralPath $zip).Hash
Invoke-PackageStep scripts/stage-steam.py $zip --verify-standalone --require-release `
    --sha256 $sha --source-commit $commit
```

Record the source commit, tree, ZIP hash and the build manifest. The packager checks release source bytes against Git before and after compilation. This includes embedded story seeds, listings, export artwork, authoring prompts, evaluation data and model notices. Assembly and Steam staging compare the copied Qwen documents and quick start with the base manifest. Inspect older evidence with its original tools. Rebuild any package missing these source hashes before qualifying it. Retain the private MSVC linker map from the target directory’s `link-maps` folder beside the internal evidence. Do not include it in the depot. The release profile uses optimized Cargo artifacts with debug assertions disabled. Verification checks the application and WebView libraries for developer features and binds the recorded evidence to the executable digest. This check assumes a trusted build. It cannot authenticate the producer or confer distribution rights. The package is unsigned. Keep development packages separate for regression testing.

## Check the offline player documents

After standalone verification, check the frozen ZIP from the reviewed checkout. A fresh standalone extraction also works.

```powershell
& $python -I -B scripts/desktop-package-links.py --standalone $zip
if ($LASTEXITCODE) { throw 'Hold standalone delivery' }
```

Use frozen, already verified packages. Keep player profiles out of this rehearsal. The checker reads the edition inventory and verifies first-party Markdown sizes and hashes. It compares ZIP membership or checks each listed file in a fresh directory. Only listed files can satisfy a link. The standalone root needs exactly one portable marker with the canonical name. Steam content must have none, including case variants. It never extracts, follows link targets on disk or contacts a website. Run the small synthetic fixtures with `python -I -B scripts/desktop-package-links-tests.py`.

Exit 1 identifies broken references or unsupported markup. Exit 2 means a package or input check failed. Hold either result and correct approved sources before rebuilding. Exit 0 covers exact-case relative file destinations in inline links and images. Use percent escapes for spaces or wrap a path in angle brackets. Fragment anchors, third-party notices and upstream source trees, online availability, private contact and license approval require separate review. A local pass leaves installed Steam qualification pending.

## Stage the frozen ZIP

Use the reviewed commit and SHA-256 from the build record. Verify those values independently before staging. Set `$appId` and `$depotId` to the confirmed Steam app and Windows content depot IDs for this mapping. Pass them only to staging. For an unassigned template, remove both ID options and their values. Use a fresh `$depot` path on each attempt.

```powershell
Invoke-PackageStep scripts/stage-steam.py $zip --verify-standalone --require-release `
    --sha256 $sha --source-commit $commit
Invoke-PackageStep scripts/stage-steam.py $zip $depot --require-release `
    --sha256 $sha --app-id $appId --depot-id $depotId
& $python -I -B scripts/desktop-package-links.py --steam (Join-Path $depot 'content')
if ($LASTEXITCODE) { throw 'Hold Steam delivery' }
```

Use the Steam link check only after staging succeeds to a fresh output. Check that exact content folder or a ZIP rooted at its files.

Both checks reject developer packages when requested. Confirm that the verification receipt and the staged depot manifest each contain `release_profile_verified: true`. A missing field means the check is unconfirmed. For a historical development build, omit `--require-release` and keep its evidence separate. Preserve the entire frozen stage, including the depot manifest. Record its SHA-256 and compare the installed files with it after any authorized upload.

On Windows a scanner may still have the finished directory open. If the final rename encounters a sharing violation (WinError 32), staging retries that move for up to 30 seconds of scheduled waiting. Leave the ZIP and any verified extraction frozen during this time. If the command fails, close the program holding the folder and run the same command with a fresh output path. Use the depot only after the command succeeds and you check its manifest.

Use the independently communicated candidate hash for review. Without assigned IDs the script produces scripts ending in .vdf.in. When the owner provides the real application and Windows depot IDs, repeat to a fresh output with --app-id and --depot-id. The result contains content/ for the depot, scripts/preview.vdf for a SteamPipe file-mapping preview, scripts/build.vdf for an authorized upload, an empty output/ for the SteamPipe cache, and depot-manifest.json outside the depot. Neither VDF sets a build live. Both point only to the content directory. The original build-manifest.json inside content identifies the standalone build that supplied the executable. The depot manifest is authoritative for the installed Steam file set.

**Saves and updates.** Steam installs the same executable without the LocalLore.portable marker. Its per-user data directory is %LOCALAPPDATA%\org.locallore.desktop.spike. The worker, bundled model and Studio titles belong to the installation. Branches, preferences and manually imported models belong to the player. Keep the application identifier stable across depot updates. Configure Steam Cloud off. A portable user keeps Player Data beside their own executable or uses an explicit adventure export to move a campaign.

**Partner settings.** In Installation → General, enter LocalLore Desktop.exe as the default Windows 64-bit launch option with no arguments. Use the generated launch values in the manifest. Configure the Windows content depot for all supported languages, and include it in the developer-comp and applicable test packages. Have the partner choose a restricted branch or restricted playtest distribution. Use the SDK ContentBuilder steamcmd with an authorized build account; run the preview VDF and inspect its manifest/output first. Upload, branch assignment, publication of partner settings, and granting access each require the corresponding owner authority. Verify the Steam build ID, actual depot manifest IDs and client app_status before comparing a client install to the staged hashes. Public Steam does not expose LocalLore's IDs, assigned partner permissions or branch. [SteamPipe](https://partner.steamgames.com/doc/sdk/uploading) · [Branches](https://partner.steamgames.com/doc/store/application/branches)

**Prerequisites.** In the app-admin Redistributables tab select the compatible Microsoft Visual C++ x64 runtime for the worker, including OpenMP. WebView2 Evergreen is a separate prerequisite. For the missing-runtime case, supply the approved Microsoft-signed Evergreen **x64 standalone offline installer** to --webview-installer, together with its independently recorded --webview-sha256. Validate its Authenticode signer and terms before staging. That option emits a per-user install script in the depot and marks it using the depot InstallScript key. Steam signs the script during its build. Leaving the optional installer out requires an existing Evergreen installation or a separate qualified deployment. The input installer is never downloaded or executed by staging. Check the actual standard-account behavior and any VC++ elevation prompt on a clean image. [Common Redistributables](https://partner.steamgames.com/doc/features/common_redist) · [Valve install scripts](https://partner.steamgames.com/doc/sdk/installscripts) · [Microsoft Evergreen deployment](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution)

**Private Workshop test item.** First import the reviewed Studio export into a fresh catalog and inspect its authored opening, cast, media and permissions. Use `python scripts/stage-workshop.py TITLE.locallore-title OUTPUT --sha256 REVIEWED_TITLE_SHA` to place only that title in an isolated item content folder. With an assigned --app-id and optional existing --item-id, the file workshop-item.vdf describes private test creation or update. Its contentfolder uses an absolute path; regenerate after moving the stage. The script never uploads, and it never needs a campaign, credentials or account. When authorized, the build operator can test the VDF via SteamCMD's workshop_build_item; retain the published file ID returned in the VDF for updates. In-app end users need ISteamUGC. Partner-enabled test visibility and access to a second client must be arranged independently before testing subscription. [Valve's Workshop testing workflow](https://partner.steamgames.com/doc/features/workshop/implementation)

## Acceptance on the test branch

Use a supported clean Windows x64 machine with a standard Steam player account that owns the test package. Observe extraction separately if qualifying the standalone ZIP. For Steam, install from Library and record download bytes and first launch time. Start with prerequisites missing, note the recovery steps, then send an original line as soon as local dialogue is ready. Check the saved model provenance. Quit all LocalLore processes, enter Steam Offline Mode after first setup, disconnect the guest, resume a named pending decision, inspect a private memory, export and restart. Reconnect to update the private branch. Verify an existing branch, cast, knowledge, progression and draft. Remove the app through Steam, reinstall, and resume. Use disposable data and keep a separate backup.

For traffic observation, obtain a known positive sample from an owned test connection with the network observer. Identify the native app, each renderer/network-service PID and inference worker. Record observer coverage and endpoints for a turn without uploading the transcript. A disconnected successful session and a calibrated observation establish different things. A WebView inspector trace alone leaves native traffic unmeasured.

**Creator sharing.** Standalone title export/import is available independent of Steam. A partner Workshop exercise needs the app's consumer/publisher IDs, configured Workshop settings and two permitted test users. The creator exports a screened title without campaign data, then creates an item, supplies content and preview via ISteamUGC and submits after consenting to the agreement. On a second client, query or discover the item, subscribe, wait for the matching app's download-complete callback, and use GetItemInstallInfo to locate the content before validating/importing. Exercise compatibility across a replacement, rename, malicious/malformed pack rejection, rollback and unsubscription while an older campaign remains playable. Verify that the actual community item details and report workflow lead to a moderator's review. No such adapter or hosted journey has been qualified by staged VDFs. [Workshop implementation](https://partner.steamgames.com/doc/features/workshop/implementation)

In Library, **Downloaded Workshop titles** lists the local cache and displays the published Studio edition when the file declares one. A preview must still match the content identity from the last scan. If Steam replaces or removes the file before preview, check the download in Steam and choose **Check downloads** again. Imported campaigns retain their existing editions.

For an existing Workshop item, preserve its previous staged directory including the VDF returned by SteamCMD. Create the next numbered Studio edition with **Revise this title in Studio**. Pass `--app-id APP_ID --previous-stage PREVIOUS_DIRECTORY` alongside the new title and digest. Staging checks the earlier title bytes, public Studio identity, edition order, app and returned item ID. The new VDF targets the same item privately. A stage with no returned ID cannot be used this way. Checking local files does not authenticate an account or establish ownership of an item. For older titles without public Studio IDs, a publisher can still supply a separately verified item ID manually.
