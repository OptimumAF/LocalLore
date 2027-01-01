# Private Workshop publisher

This opt-in Windows x64 developer tool uses the official Steamworks SDK 1.65 for LocalLore App 5780070. Build it separately from the game and keep the vendor archive, headers, import library and DLL in private development storage. The release and Studio player do not invoke it. Use it only for an authorized isolated Steam session entitled to this app.

## Build and inspect a reviewed stage

Run from the checkout in the x64 MSVC build environment. Put the build on D: and pass the directory containing the SDK's `public` and `redistributable_bin` directories.

```powershell
cmake -S native/steam-workshop-publisher -B D:/Dev/WorkshopPublisher/build -G Ninja -DCMAKE_BUILD_TYPE=Release -DSTEAMWORKS_SDK_DIR=D:/Dev/PrivateSteamSDK/sdk
cmake --build D:/Dev/WorkshopPublisher/build
& D:/Dev/WorkshopPublisher/build/locallore-workshop-publisher.exe --probe
```

Publish a new title locally from Studio and inspect that exact portable title in a fresh profile. Use its reviewed digest with [the normal private staging tool](../../docs/steam/WINDOWS_DEPOT.md). Use `--app-id 5780070` and a fresh D: stage. Review the title and listing description in the generated VDF. Use the exact title and single-line description, with description lines joined by spaces. The probe and stage check do not initialize Steam.

```powershell
# Create only
& $publisher --check-stage $stage $reviewedSha256 $title $description

# Update only, with the exact decimal item ID as a string
& $publisher --check-stage $stage $reviewedSha256 $title $description $publishedFileId
```

The offline and authenticated commands share a check before Steam initialization. The request in `publisher-request.txt` binds the title digest, app, exact create or update target, title, description and hashes of the VDF and manifest. Creation takes no item argument. Updates require the matching positive decimal ID. An existing operation journal blocks reuse. The request detects inconsistent inputs. Keep the entire stage under trusted control since anyone able to replace the stage could also rewrite the request. Prepare older stages again in a fresh directory from the reviewed export. Preserve prior receipts and resolve any interrupted operation before retrying.

This check requires one ordinary `content/story.locallore-title` file in the D: stage. The publisher holds the input file open and rechecks that the content directory has only that file before submission. Keep the stage owned by the publishing tool throughout the operation.

## Offline regression check

Use two screened Studio exports of the same title, in increasing edition order. Choose a second edition below 1,000,000 to leave room for a synthetic follow-up. Pass a fresh D: folder for evidence. The check runs only `--check-stage`. Its journals, item IDs, identity changes and linked ending metadata are synthetic.

```powershell
python -B native/steam-workshop-publisher/check_stage.py $publisher $firstExport $laterExport $freshEvidenceDirectory
```

## Choose the update source

Use `--previous-stage` with the last completed stage for this item. Check the app, item, Studio title ID and public creator ID against the original publication before reviewing the next edition. Both Studio IDs must stay the same, including an absent creator ID. Keep the original title, VDF, manifest, request and completed journal together. The staging helper compares the previous request with those files and requires a successful journal for that exact operation. If either record is missing, resolve the earlier submission before continuing.

A legacy SteamCMD creation stage can supply a returned item ID through its completed VDF. For a new SteamCMD-only preparation, use `--vdf-only`. A manually chosen `--item-id` creates a VDF without an SDK request. An ID already present in that VDF before submission cannot establish a successful SDK update. Prepare fresh update stages with the current helper and keep all prior receipts.

## Apply in the isolated entitled client

Use Valve's developer app ID setup for the isolated tool's working directory. Review the Workshop terms and confirm the listing fields match the same exported title. Supply the expected account's Steam ID locally, without credentials in the command or report.

```powershell
& $publisher --apply-private-isolated $stage $reviewedSha256 $title $description $expectedSteamId
```

For an update, export the next numbered edition of the same Studio title. Run the staging helper with `--app-id 5780070 --previous-stage PREVIOUS_DIRECTORY` and the new editionâ€™s reviewed SHA-256. Keep the prior stage intact. The helper takes the item ID from the completed journal for that exact app and export. Read `published_file_id` in the new stageâ€™s `item-manifest.json` and supply it after `$expectedSteamId` as the final apply argument. The publisher independently verifies the app, private visibility and authenticated owner before submitting an update. A synthetic journal tests staging only.

The tool creates a one-use `publisher-journal.jsonl` alongside the staged content. Its first record binds the app, reviewed title digest and requested item. The staging helper only uses the journal after a successful submission and verified private ownership. Inspect it after interruption. When creation could have happened, check the Workshop account before another create attempt. Once an ID is recorded, retain it and inspect the actual private item before preparing an update. If Steam requests agreement acceptance, handle it explicitly in the isolated session. An accepted update cannot be cancelled through the Workshop API. The tool reports transferred bytes while waiting and records whether Valve verified the private item.

[Valve Workshop implementation guide](https://partner.steamgames.com/doc/features/workshop/implementation)
