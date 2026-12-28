# Your first evening in LocalLore

**Extract the whole Windows ZIP to a writable folder and open LocalLore Desktop.exe.** Pick a cover in Discover, choose an opening and start the story. Speak or act by typing into the box at the bottom. The text just above or below the draft identifies who can hear you. You choose what to try.

## Before you start

This handoff is for invited testers who already have the private download. No public download is required. Check the invitation for the access deadline and the person to contact. If anything is missing, ask the sender privately. Do not follow a reposted link or forward yours.

- Use 64-bit Windows 11, a keyboard and mouse, and allow 2 GB free for the ZIP, extracted game and saves. The earlier Steam reference machine ran Windows 11 24H2 with two virtual CPUs and 4 GiB RAM. This separate build has no verified minimum hardware claim.
- The ZIP is **665,369,351 bytes**. Before extraction, open the folder containing just this download in PowerShell and run `(Get-FileHash -Algorithm SHA256 -LiteralPath '.\LocalLore-d4bb9344c.zip').Hash.ToLowerInvariant()`. If you renamed it, use your filename. If the link has expired, ask the sender for access again. Keep your existing game folder and Player Data. Stop if the full result differs from `1accc7de3b5f648c66da8c75e6992d6afb941b1770ed4a068ffeea19613cd95d`.
- The first local reply can take longer. Type while the included Qwen model starts and wait for **Local dialogue ready**. Use **Send** once. Enter adds a line. If the game says your turn is saved, use **Retry local reply** on that turn. **Use the story’s response** is an alternative if the voice cannot finish.
- No reader window? Check [WebView2 Evergreen](https://developer.microsoft.com/en-us/microsoft-edge/webview2/). If the worker cannot start, keep the runtime folder intact and check [Microsoft’s x64 Visual C++ runtime](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist). On managed PCs ask the administrator.

## Come back tomorrow

Wait for the reply. Leave a draft, quit normally, then reopen and choose **Library → Continue**. In **Settings → Reading**, adjust text size. Use **Skip to reply** to reach the composer by keyboard.

The standalone game keeps **Player Data** beside the executable. With the game closed, copy that entire folder to private storage before updating or removing anything. Extract an update into its own folder and copy the backup there before starting. Check your original episode and draft. Never open your only copy in a different build. To remove this copy after backing up, remove only its extracted folder. Your local play does not depend on keeping access to the download.

For help, reply privately to the sender with the game version, Windows version and what you saw. For a [public bug report](https://github.com/OptimumAF/LocalLore/issues), use fictional examples. Keep your draft, archives and screenshots private. The [optional check-in](../community/FIRST_PLAY_CHECK_IN.md) stays outside the game. Skipping it changes nothing.
