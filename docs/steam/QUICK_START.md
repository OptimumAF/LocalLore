# LocalLore for Windows

## Check your PC

Check the [Steam listing](https://store.steampowered.com/app/5780070/LocalLore/) for the current Windows requirements.

- **Windows 11 24H2 (64-bit)** and **4 GB RAM** (4096 MB). Check **Settings → System → About** for your version, processor and memory.
- **Dual-core x86-64 processor with AVX2**. Check the processor manufacturer's specifications for AVX2. The included CPU model needs no dedicated graphics card.
- **2 GB of free space** (2048 MB). Leave extra room for backups. You'll also need a keyboard and mouse.

## Open the game

**Standalone ZIP.** Extract the whole ZIP to a writable folder and open **LocalLore Desktop.exe**. Keep the runtime folder beside it. You can play without a Steam account.

**Steam.** Install online and let Steam finish setting up the Visual C++ runtime. Select **Play** in your Steam library. If no window opens, check the WebView2 instructions below. To find the game folder, choose **Properties → Installed Files → Browse**.

## Your first turn

In Discover choose **The Last Seat Under Saturn → Story details → Start story**.

A child has drawn Saturn with a bite missing. Ten minutes before the next show, Cleo needs to decide what the family can be promised. Ask her a question in your own words. Open **With** to talk to Bo or choose who else hears the exchange. You can refuse work, propose a check, or ask what a witness could actually see.

**Local dialogue.** This edition includes the Qwen3-0.6B Q8_0 CPU model (639,446,688 bytes). You can type while it loads. When **Local dialogue ready** appears, choose **Send**. The bundled model works without an API key.

- **Loading stopped.** Choose **Retry local dialogue** or **Start local dialogue** in the composer. If the model cannot load, choose **Tools → Play with story rules only**.
- **Your turn was saved but the reply stopped.** Choose **Retry local reply** to continue the same turn. Your wording stays in the draft. If the retry still fails, **Use the story’s response** finishes the saved turn with an authored reply.
- **Model settings.** In Settings you can unload the model, turn off startup loading or manually choose a verified copy of the same GGUF.

**Playing offline.** Dialogue runs on your PC with the included model. When Windows is online, the WebView2 reader can also open external connections. For Steam play away from a connection, install the game and play a first turn while online. Close LocalLore before switching Steam to Offline Mode.

**Return.** Open **Library → Continue** for the current episode, or choose a named fork in your library. Click a portrait for the character's memories. Using a keyboard, tab to **Skip to reply** at the start of the reader and press Enter to return to the draft. Enter adds a new line there. Ctrl+Enter sends it. **Changes** opens the source of an action. A finding may establish what happened at one seat while leaving another seat untested.

**If the profile is already open**, return to that game. After closing it, allow saving to finish before starting again. If LocalLore cannot open the save folder, check free space and write access. Standalone players should extract the whole ZIP to a writable folder. Keep your original Player Data folder and its lock file intact. If the error persists, report which startup message you saw without attaching your saves.

**Before switching versions**, quit LocalLore and back up the whole profile outside the installation. On Steam, copy %LOCALAPPDATA%\org.locallore.desktop.spike. For the standalone game, copy Player Data. Include Library-v2 and .Library-v2-created if present. Keep all files together.

**Which saves will I see?** The first version that uses **Library-v2** copies your original library once. Progress in the original library stays separate. Versions that use Library-v2 share the same saves in that profile. Switching versions does not undo changes. An older version may be unable to read newer saves.

If the first copy fails after a crash, keep your backup. If you know which version last saved the original library, open that same version and quit normally before retrying. Otherwise, ask for help before switching. Don’t move individual databases. Steam’s file verification repairs game files and cannot restore your saves.

**Keep your story.** On standalone Windows the folder **Player Data** next to the executable contains your campaigns. Extract to a writable location. Quit before replacing program files and keep a backup of Player Data. Steam uses per-user application data outside its installation.

## Move or share a story

Before sending either file, check that you have permission to share the text and artwork, including the cover. Bundled stories have their own notices.

- **Start fresh.** Open title details and choose **Export title file**. The recipient starts at the opening without your playthrough. The file can reveal private character knowledge and include artwork. Check the story for anything you want to keep private before sharing.
- **Keep your progress.** A saved adventure is a private snapshot of all timelines, including accepted dialogue and hidden facts. It can also include artwork, custom timeline names and your character’s name, appearance and portrait. Unsent drafts stay in the original profile. Pending replies do not transfer. Later changes do not sync.

To move your progress between devices or profiles, follow these steps.

1. Open title details. If you have several episodes, choose which one opens on import. Select **Export saved adventure**.
2. If Story Lab shows a warning, select **I understand; reveal spoilers**. Choose **Review saved adventure**.
3. Check the preview. Tick the box only when you want to export the whole story. Select **Choose folder and save adventure** and pick a private folder.
4. On the receiving device or profile, open **Settings → Save archives → Choose archive file…** and review the file before importing.

## Startup help

- **No window opens.** Install or repair Microsoft Edge [WebView2 Evergreen Runtime](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) (x64).
- **The game opens but local dialogue cannot start.** Check that the runtime folder is intact. Install or repair the Microsoft [Visual C++ x64 Redistributable](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist) for Visual Studio 2022, including OpenMP. On a managed PC, ask your administrator to provide the missing runtime.
- **Missing game files.** In Steam use **Properties → Installed Files → Verify integrity of game files**. For the standalone ZIP, close the game and extract the complete package to a new writable folder. Keep the original folder and your **Player Data** backup.

## Get help

For player support, email **avery@optimumaf.com**. Describe what happened and the steps that led to it. Omit private details and send no attachments.

If available, include the error message and the source commit from `distribution-manifest.json` (or `build-manifest.json` for an unbundled developer build). Remove personal details and file paths first. Keep saves, private dialogue, complete reports and model files out of public issues.
