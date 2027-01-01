# Steam Workshop subscription client

This opt-in Windows x64 command-line helper reads the local Steam subscription state for LocalLore (App ID 5780070). It can inspect an installed item's readiness or request a download for an item already subscribed in Steam. It has no catalog or save database access.

## Build

Use CMake with the Visual Studio x64 generator and the official Steamworks SDK 1.65 extracted to a local directory. Configuration verifies the selected Steamworks interface headers, import library, and redistributable DLL. Keep the SDK outside the source tree. The normal desktop and standalone builds do not use this target.

```powershell
cmake -S native/steam-workshop-client -B D:/Dev/_Temp/locallore-workshop-client -G "Visual Studio 17 2022" -A x64 "-DSTEAMWORKS_SDK_DIR=D:/path/to/verified/sdk"
cmake --build D:/Dev/_Temp/locallore-workshop-client --config Release
```

## Commands

Run authenticated commands only in an isolated, already-authenticated Steam environment with entitlement to LocalLore and its private Workshop. Launch in the LocalLore Steam app context and pass the expected SteamID64 of that environment. The helper checks both values after Steam initialization. It never starts Steam, signs in, subscribes, or publishes.

```text
locallore-steam-workshop-client.exe probe
locallore-steam-workshop-client.exe list-subscribed --account STEAMID64
locallore-steam-workshop-client.exe inspect --account STEAMID64 ITEM_ID
locallore-steam-workshop-client.exe resolve-installed --account STEAMID64 ITEM_ID
locallore-steam-workshop-client.exe download --account STEAMID64 ITEM_ID --wait-seconds 30
```

Every command writes one JSON object with `version`, `appId`, and `status`. The exit value is 0 for success, 2 for an invalid invocation, and 1 for an unavailable or failed operation. The offline `probe` checks download event filtering and uses a synthetic install lookup to exercise state changes without initializing Steam.

- `list-subscribed` lists up to 100 decimal published item IDs and reports if the result was truncated.
- `inspect` shows readiness and progress for a known subscription without marking it used.
- `resolve-installed` also asks Steam to confirm the install and mark the item used. It checks readiness before and after the lookup. A change to an unsupported or stale state returns `install_not_ready` instead of size and update time.
- `download` requests normal-priority delivery and waits up to 120 seconds. Only the completion event for the expected app and item ends the wait. A timeout leaves the Steam download active. Inspect readiness before opening local content.

An `installed` flag describes files on disk. `currentInstall` also requires a subscribed, locally enabled, nonlegacy item with no outstanding update, pending download or active transfer. Check `disabledLocally` if an installed item stops being current. A download callback reports the transfer result. The game still validates the actual title before opening it.

The output omits account identifiers and local filesystem paths. Hosted subscription, download, update, and unsubscribe acceptance still requires an entitled Steam trial. LocalLore opens cached stories through its separately validated title import, and campaign saves remain local.
