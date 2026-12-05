# Play a local story

Extract your Windows candidate to a writable folder and open **LocalLore Desktop.exe**. Keep the runtime folder and the default model beside it. In **Discover**, choose a title, read the opening and select **Start**. The audience below the composer identifies who will hear you. Try an honest question or a solution of your own, then choose **Send** when local dialogue is ready. You can write while it starts. A weak reply can be edited or revisited on a fork. Use **Library → Continue** to return, and open a character's memory to see an earlier exchange. When a recent reply links to an exchange, **Read linked exchange** is beside the composer. From the draft field, use Shift+Tab to reach it. Press Escape while focused on the source exchange or choose **Return to reading position** to go back.

When someone offers to inspect something, you can name the part you care about and say what you want to find out. After their reply, open the source link beneath it to read the agreement behind the check. You can act on a partial observation, ask for another opinion, or change your mind.

**Quit and pick up tomorrow.** Let the current reply finish, leave your next question in the composer, then close the game. For Steam Offline Mode, wait until Steam shows **Play** for LocalLore before exiting or restarting Steam. When you reopen it, choose the same profile and **Library → Continue**. If the game reports that its worker stopped but the window stayed open, choose **Retry close**. If the window still stays open, include the exact notice and whether you closed Steam first in your support report.

**Find a play style.** In Discover, choose **Play style** to browse Narrative, Progression, or Relationships. Use **Title source** to limit Discover to titles included with LocalLore or titles you added to My Titles. Search can narrow either selection. Choose **Title order → Title A–Z** to alphabetize the current results. In Library, search for *progression* to find authored skill or stat gains, or *relationships* for witness decisions, trust or promises. The play style appears on the title, the Studio publishing preview and an imported title’s preview. With multiple titles in Library, **Title order → Title A–Z** lists editions of the same name newest first. Your most recent episode stays under Continue.

**Separate players on one PC.** To open a separate library and reader, add `--player-profile=guest` in Steam’s game launch options, or pass it to the standalone executable. Choose a short name using letters, digits, hyphens or underscores. Removing the option reopens your usual saves. Each profile has its own settings and can use the bundled model.

**Local model.** The bundled CPU profile is Qwen3-0.6B-Q8_0, 639,446,688 bytes. If Lantern Quay reports **Local dialogue stopped**, choose **Restart local dialogue**, then **Retry turn**. Your draft stays in the composer. Manual recovery remains available in Settings. If local dialogue stops, choose **Refresh status**. If the model needs attention and is still resident, choose **Unload model**, then **Load model**. To import a replacement, choose the model file, wait for its hash check, load it and return to the draft. The pinned publisher file has SHA-256 9465e63a22add5354d9bb4b99e90117043c7124007664907259bd16d043bb031. If the model worker is missing, restore the original runtime directory and try again. A blank reader or failure to launch on a new PC may require Microsoft WebView2 Evergreen; the worker requires the compatible Visual C++ x64 runtime including OpenMP. [Qwen pinned download](https://huggingface.co/Qwen/Qwen3-0.6B-GGUF/resolve/23749fefcc72300e3a2ad315e1317431b06b590a/Qwen3-0.6B-Q8_0.gguf?download=true) · [WebView2](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) · [Visual C++ runtime](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist)

**Hardware acceleration (Windows).** In **Settings → Local model**, leave **Hardware acceleration** on **Auto** to check Vulkan with the loaded model, or choose **CPU only** to skip the check. The first Auto check can take longer than a CPU-only load. Settings shows the backend in use after verification. Choose **Retry acceleration** after changing hardware or drivers. If Vulkan stops during generation, the game can retry the same pending work once on CPU. If the selected local file cannot load and the installation has the bundled model, choose **Use included model**. Everything runs locally.

## Create and share a story

1. **Author.** Open **Create**, choose **Story**, and expand **Start with an example** for an editable template. In the **Relationship example**, *The Last Carbon Copy*, Sal can file a corrected heading while keeping a source unnamed. Remi can vouch for how the heading was printed. The signed original stays in the copy room. To write your own opening, start with the blank form and give each person a reason to care, something they can act on, and a limit to what they know or can do. Leave the player's method open.
2. **Playtest.** Choose **Save draft → Preview → Playtest from the opening**. Try an approach you did not write into the story. See who can act, what someone else can witness, and whether a later scene reflects the result. Use **Back to Create** to revise the draft, then try a different approach. [Creator playtest checklist](../community/CREATOR_QUALITY_CHECKLIST.md)
3. **Preview and publish.** In **Public listing and credits**, add accurate **Content advisories** and list your contributors and asset sources. Check permission to distribute every piece of text, artwork or other material in the title. Choose **Preview** again and check the opening and **Publishing and sharing** details as a reader would see them. **Publish** adds the title to **My Titles** on this device. [Content and rights rules](../community/CONTENT_AND_RIGHTS_RULES.md)
4. **Share or update.** From title details choose **Export title file**. A recipient uses **Library → Import title file** to preview the `.locallore-title` edition, then starts at its authored opening. Use **Revise this title in Studio** to prepare an update. Keep the earlier edition, tell readers what changed, and verify the new opening and an older campaign in a separate profile before sending the update. An existing episode keeps the content it started with. A recipient needs a player version that supports the exported title format. [Edition and format compatibility](#studio-title-import-limits)

For a broken title, inaccurate advisory or rights concern, open **Prepare a title report** from title details and review the edition, reason and description. Share only what you choose. Use the reporting guide for the applicable channel. The in-game preview stays on your device. A title already distributed through Workshop can be reported on its Steam item page. [Reporting guide](../community/REPORTING_AND_REMOVAL.md)

## Transfer an ongoing adventure privately

A **played adventure** includes player dialogue, private character knowledge and branches. On title details, choose the episode to open on import and use **Export saved adventure**. Acknowledge the Story Lab spoiler prompt, then choose **Review saved adventure**. Accept the private export checkbox when you are ready and choose the destination. Unsent drafts stay in Player Data. This file includes the other timelines, even when you choose one as the starting branch. The recipient uses **Settings → Save archives → Choose archive file…**, previews it and confirms the private import. Keep a private backup of a running campaign before changing program files. The portable copy uses the entire Player Data folder. Free local publication and manual sharing are available. [Workshop #557](https://github.com/OptimumAF/LocalLore/issues/557) · [Creator commerce #558](https://github.com/OptimumAF/LocalLore/issues/558)

**Read a record outside the game.** For a compatible story session, Story Lab’s **Inspection snapshots → Privacy scope** offers counts-only diagnostics or a private player-visible record. Preview the snapshot, check the scope, and save the folder to inspect its manifest and JSON files. Use the title or adventure transfer above when someone wants to play. [Snapshot contents and supported views](../desktop/D03_NATIVE_EXPORT.md)

**Continue a campaign in Play.** Use Story Lab to inspect Lantern Quay campaigns started in Play. Choose **Library → Continue** to write the next turn in Play.

**Get help.** Report the Windows edition, source/ZIP hash, title version and smallest steps someone can repeat, using invented text. Do not post Player Data, adventure archives, credentials or complete transcripts publicly. Use [issues for product bugs](https://github.com/OptimumAF/LocalLore/issues) and [private vulnerability reporting](https://github.com/OptimumAF/LocalLore/security).

## Build the Windows player

Use a Windows x64 Visual Studio C++/Windows SDK build environment, Git, Python 3.14.9, Rust 1.93.1 and Node 24.22.1 with npm 11.19.1. Check out the exact release-candidate source commit. First-time dependency provisioning uses the internet. The package builder then builds Rust offline from the locks and embeds the frontend. For the release profile use the reviewed worker matching SHA-256 b5dd124e484c67c9dda5aebb2cdff1878ccefd0fba99aba4788e00a166f68434 from the same frozen artifact, or reproduce it using the pinned llama.cpp source and recipe. An arbitrary worker build does not satisfy this package profile. [Pinned Windows inputs and commands](../desktop/D09_BUILD_AND_PACKAGE.md) · [Pinned worker reproduction](../desktop/D09_WORKER_REPRODUCIBILITY_2026-10-23.md) · [Worker adoption](../desktop/D09_WORKER_ADOPTION_2026-10-23.md)

Clone the public repository with `git clone https://github.com/OptimumAF/LocalLore.git`. Public main includes the reviewed native Windows player, renderer and background player. For an exact rebuild, select the public revision named in the candidate's release notes using `git switch --detach <commit>`. A handoff can also name an internal build commit. When the two differ, the handoff identifies the corresponding public tree and any documentation-only difference. Check [Releases](https://github.com/OptimumAF/LocalLore/releases) for downloads and [#551](https://github.com/OptimumAF/LocalLore/issues/551) for private test availability.

For a private review, open the public clone and run `git bundle verify "$bundle"`, where `$bundle` is the absolute path supplied in the handoff. Run `git bundle list-heads "$bundle"` and compare its full hash with the release notes. Fetch the specific review branch using `git fetch "$bundle" refs/heads/<review-branch>`, then `git switch --detach FETCH_HEAD` and `git rev-parse HEAD`. An incremental bundle needs the public base commit named by the verification output. Fetch it from the project remote before retrying. Keeping the checkout detached preserves your development branch.

Use empty build and output directories outside your checkout. Set TEMP, TMP and build caches to a volume with sufficient space. In the commands below set `$python`, `$node`, `$npmCli` and `$worker` to the absolute paths of Python 3.14.9, Node, its npm-cli.js and the approved worker. The first line restores standard executable discovery in the current PowerShell session. Set $gguf to the pinned publisher file, $targetDir to a Cargo build directory, $outputDir to a new base package path and $standaloneZip to the desired final ZIP. The [player guide](QUICK_START.md) is shipped inside the release package.

```powershell
$env:PATHEXT = '.COM;.EXE;.BAT;.CMD;' + $env:PATHEXT
& $python --version  # Python 3.14.9
& $node $npmCli --prefix apps/desktop ci --ignore-scripts --no-audit --no-fund
cargo +1.93.1 fetch --locked
$env:LOCALLORE_FEATURED_TITLE = (Resolve-Path 'content/stories/the-last-seat-under-saturn.locallore-title').Path
$river = (Resolve-Path 'content/stories/when-the-river-runs-backwards.locallore-title').Path
$env:LOCALLORE_SHELF_TITLES = ConvertTo-Json -InputObject @($river) -Compress
& $python -X utf8 scripts/desktop-package.py build --play-build --archive-only --node $node --npm-cli $npmCli --worker $worker --target-dir $targetDir --output $outputDir
& $python -X utf8 scripts/assemble-free-windows.py --base ([IO.Path]::ChangeExtension($outputDir, '.zip')) --model $gguf --output $standaloneZip
```

Check the assembled package against its documented hash before transferring it. Contributor builds need neither Steam nor an App ID. The standalone ZIP keeps local inference, private saves, Studio and manual import. The Steam-specific layout is applied only after the same player binary is built. To contribute, read [AGENTS.md](../../AGENTS.md), inspect the active issue and claims, keep changes focused, link the stable task ID and submit reproducible evidence for owner review. Do not commit weights or private titles, sessions or captures.

For a candidate with Vulkan hardware acceleration, build and approve the separate worker before packaging. See [Windows Vulkan build and verification](../desktop/WINDOWS_VULKAN.md) for the exact flags and measured hardware coverage.
# Studio title import limits

Library’s **Import title file** previews a `.locallore-title` before you add it. The 512 KiB file contains the authored beginning. To move an ongoing branch, use the private adventure export in Settings and its separate import preview.

| Studio field | Accepted limit |
| --- | --- |
| Description | 240 characters, 480 UTF-8 bytes |
| Opening, world and a speaker's opening | 400 characters, 512 bytes each |
| Speaker persona | 280 characters, 512 bytes |
| Scene image label | 40 characters, 120 bytes |
| Scene images | Four embedded WebP images up to 600 × 600 pixels, with 240,000 bytes total across their **encoded data URLs** |
| Practical object affordance | 1–4 words, 32 characters, 80 bytes |
| Keyword note | 240 characters and 240 bytes |
| Stat name | 20 characters, 80 bytes |
| Ending hint / epilogue | 160 / 400 characters and 320 / 512 bytes |

The character and byte limits both apply. Use one line per text field with single spaces between words. A secondary speaker at a place already defined by another speaker can leave their opening empty. Correct the named field and select the file again. Existing episodes retain their original starting content when you import a revised edition.

**Return to an earlier edition.** Library shows an edition suffix and opening excerpt on each imported title. Choose its title card to start fresh. Use Continue on the named campaign to keep its earlier opening, dialogue and branch. A private adventure carries the saved exchanges and witnesses. Draft text, selection and personal notes live in the original local profile.

**Check a downloaded Workshop title.** Under Library, expand Downloaded Workshop titles and choose Check downloads. Preview a completed download before adding the edition. Once imported, the campaign keeps a local snapshot. A missing or invalid file has its own item-level message. Use **Prepare a report for item** on that row to preview its Workshop ID and the import message, even when the title cannot open. Open an imported title's details to prepare a report with the edition, category and your description. Review the text before sharing it through the applicable support channel.

**Revise a Studio title.** On its details choose **Revise this title in Studio**. This carries the original public title identifier and creator credit into the next numbered edition. **Edit a copy in Studio** gives your adaptation a fresh title identifier and an empty credit. The optional public credit is supplied by the author. Matching names, credits, or identifiers grant no authority to replace a file or change a saved campaign. Library keeps independent content-addressed editions, even when two authors declare the same edition number. Older title files retain their original content identifiers and start points.

**Publish under a consistent creator ID.** In Studio, open **Public listing and credits** and choose **Use my Studio creator ID** when you want to link a title with your other work. It creates a random, shareable identifier for this Studio profile. You can transfer that public identifier to another device by copying it into the field. Reader search and title details use the ID independently of the display credit. It is self-declared and carries no publishing, moderation or payment authority. Revisions retain it. **Edit a copy in Studio** clears it. Each blank title starts with the field empty.

Legacy and edition-only files retain format versions 1 and 2. An explicitly linked title exports as version 3. Readers predating that format will reject it before adding a story. The manual, bundled and private staging paths understand format 3. Catalog publication metadata is separate from story dialogue, private player identity and file locations.
