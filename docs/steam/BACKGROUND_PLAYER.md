# Play from a terminal

From the repository root, start a named session and ask what the reader is showing. LocalLore opens a private headless Chromium reader and runs its native host and bundled Qwen worker in the background. The desktop, clipboard and Steam client are available to the person using the machine.

~~~powershell
node apps/desktop/player.mjs evening start
node apps/desktop/player.mjs evening discover
node apps/desktop/player.mjs evening title '{"title":"The Last Seat Under Saturn"}'
node apps/desktop/player.mjs evening begin
node apps/desktop/player.mjs evening send '{"text":"Cleo, what do you know about the drawing before you go to the back row?"}'
node apps/desktop/player.mjs evening stop
~~~

On the prepared Windows PC the candidate binding is in D:\Dev\LocalLore-Agent\candidate.json. On another checkout, use the Node version and locked desktop dependencies in the [build guide](PLAY_AND_CREATE.md), install full pinned Chromium with `npx playwright install --no-shell chromium`, and provide the executable and compiled renderer explicitly on the first line. Use a package supporting the native player transport and its matching renderer directory.

~~~powershell
node apps/desktop/player.mjs evening start '{"exe":"D:/Games/LocalLore/LocalLore Desktop.exe","dist":"D:/Games/LocalLore/Agent renderer"}'
~~~

The CLI uses a Windows named pipe and a per-session secret. Each session has its own directory in D:\Dev\LocalLore-Agent\agent-profiles. Set LOCALLORE_AGENT_ROOT to use another physical D: directory. Stop calls the identified session, closes Chromium and sends EOF to the native host so its worker exits. It preserves the profile for the next start. A second reader can play concurrently using another name. Keep saved profiles, diagnostic JSON and screenshots private.

### If the host refuses a profile

Use a different session name for each player. If the host reports “Agent profile is already in use”, reconnect to that session or stop only its own player before reopening it. Leave the lock and databases intact. Direct adapter callers must pass an absolute directory immediately under `agent-profiles`. A rejected start does not need a reset.

## Read the turn the player saw

A successful Send returns the saved turn ID, the exact rendered response, attributed speech, source-linked engine changes, witness IDs per event and the stored voice provenance. The saved reply can be local_model or authored_fallback. The native receipts say what was accepted. A pending result means the reader retained a question, an error or a clarification. Inspect the offered choices. Use send with a choice value containing the actual displayed label, or revise the draft. Use a reply’s `end` as the next Send’s `after` value. This is the canonical end of the accepted turn. If part of the turn happened off-screen, `visibleEnd` identifies its last visible event and `canForkAfter` is false. The reply includes only the events and details allowed by the native player view. After an interrupted request, inspect the existing history before resending.

~~~powershell
node apps/desktop/player.mjs evening draft '{"text":"I have a different idea.\nMay I ask the child first?"}'
node apps/desktop/player.mjs evening stop
node apps/desktop/player.mjs evening start
node apps/desktop/player.mjs evening library
node apps/desktop/player.mjs evening resume
node apps/desktop/player.mjs evening send
~~~

From an open episode, `library`, `discover`, `studio` and `resume` use the reader’s Back button before opening the destination. Wait for the current Send to finish first. To resume an older edition or branch, run `library` followed by `inspect`. Copy the full **Resume** or **Continue** button name into the `label` argument of `resume`. Without a label the player chooses the single featured Continue button.

Use view for visible controls and draft details, inspect for the accessibility tree, and audience to choose a speaker and any additional listeners present in the scene. Travel, profiles, memories, timelines and Studio use the ordinary reader controls. Use click with an exact button name, details to open a disclosure, fill for a labeled text field, toggle for a checkbox and select for a list. An optional zero-based index disambiguates repeated controls.

Open the relevant episode before inspecting a saved turn. Pass the completed Send’s `turnId` as the `turn` argument to `record`. It reads turns from the current reader’s native history window or cited exchanges. An earlier or hidden turn can be outside that view. If the turn shows a **Read** link, pass its numeric `visibleEnd` as the `end` argument to `source` to open the linked exchange. Replace the example values below with those from your turn. In Windows PowerShell, `--%` preserves the JSON quotation marks.

```powershell
node --% apps/desktop/player.mjs evening record {\"turn\":\"saved-turn-id\"}
node --% apps/desktop/player.mjs evening source {\"end\":42}
```

Use `viewport` and `layout` to inspect the private renderer at desktop or phone dimensions. capture stores a PNG under the session. Pass video:true to start to retain that session's rendered play as a WebM after stop.

If the first action is committed but its voice needs recovery, Send returns `pending: true`, `committed: true` and the saved turn ID. Choose the displayed **Retry local reply** or **Use the story’s response** with the same send command’s `choice` argument. The game resumes that turn. Compare its ID with the original receipt.

With a pending voice, run the following command in the same session. The first response and the recovered response identify the same saved turn. The returned `voice` records the wording source, and the speaker and witnesses are in the event receipt.

~~~powershell
node apps/desktop/player.mjs evening send '{"choice":"Retry local reply"}'
~~~

### Lantern Quay

With Qwen and one listener present, you can ask about their current view. A description of public scenery does not count as a discovery or a measurement.

Some private questions use a scoped authored reply. The accepted turn retains the player’s words and audience while allowing Qwen to select one of the listener’s safe answers. The **Turn options** record distinguishes a local-model selection from an authored fallback. The chosen dialogue stays on that turn after more messages or a cold resume. An explicit conditional question such as “If you borrowed it, what would that tell us?” uses ordinary dialogue. It leaves custody and goal progress unchanged. A separate question addressed to a character after an opening future-plan sentence stays in that same conversation. A clue about where to look is not an inventory change or a discovery of the hidden object. A performed potion handover followed by a question to Mira can keep both the gift scene and her answer on the same accepted turn.

Use `begin`, `resume`, `draft`, `view`, and `send` in Lantern Quay. `send` activates the ordinary **Send** button and returns the saved turn ID, visible response, addressed characters, witnesses and accepted changes. A scoped reply reports `model_selected` or `grounded_fallback`. Other native narration identifies its profile and fallback flag when available. Use the returned `end` as `after` before sending the next turn. A clarification retains the draft and returns a pending result. Studio-style voice recovery has its own displayed options.

~~~powershell
node apps/desktop/player.mjs evening draft '{"text":"I give the potion to Mira."}'
node apps/desktop/player.mjs evening click '{"name":"Send"}'
node apps/desktop/player.mjs evening view
~~~

When a helper checks whether to start an agreed job, the same turn can include a visible gesture. Open the turn record to distinguish **Visible demonstration** from **Role carried out**. The witness can describe a movement without knowing what you meant or whether it worked. A proposed movement alone gives them no firsthand account. Ask the same listener what they saw before and after trying the idea. If the listener asks what you want to change about an object, you can explain your aim without demonstrating anything. A **Discussion only** entry points back to the proposal and keeps it open for a later attempt.

Check the difference between **Duty on hold** and **Task called off** in a private conversation. After a pause, a clear cue can release the same helper’s task. After cancellation, the same words can start a conversation about a replacement. They do not renew the agreement. Propose the replacement in your own words and follow its new source through **Role carried out** and **Work account**.

You can ask the same listener about a goal you just stated, including after reopening. The conversation can recall what you wanted without marking it done. A listener who missed that statement cannot supply it from your Library card. When you suggest how to help someone reach that goal, a reply about what you could do leaves their choice and any handoff open.

## Creator files

Use a new session for each fresh catalog. The session's exchange directory stands in for an operating-system picker. Put the title to import there as story.locallore-title. Start the authored opening through Discover or Library after import. An adventure uses the archive preview, consent and import controls and the name adventure.json. Inspect the conflict preview before confirming. Export the private adventure only to someone who should receive its play history. The native transfer service limits its reads and writes to the session exchange.

For a local Workshop preview, put a synthetic title at `exchange/workshop-cache/<item number>/story.locallore-title`. In Library open **Downloaded Workshop titles** and **Check downloads**. Review the item number and any conflicts before adding a title. For an identical file under another item, **Remember Workshop item** records another reporting route on this device. The file does not establish ownership. After a restart without the cache, check each edition’s details and report preview. Neither the observed item IDs nor the campaign travel in a title export. This exercise uses the local import path only. Live subscription and download need Steam.

A confirmed adventure import can be the first operation in an empty profile. The player initializes the Library before committing the staged story. Previewing or discarding a file alone does not create a campaign. On a duplicate story ID, open the existing episode or use a different test profile for the incoming copy.

## MCP

Set the local MCP server command to node with arguments pointing to the absolute path of apps/desktop/player.mjs followed by mcp. The locallore_player tool takes session, command and args and uses the same CLI operations. For example, send takes args with a text property. The transport is standard JSON-RPC over stdio. The CLI is available immediately without registering the server. [Native command contract](../../apps/desktop/PLAYER_STDIO.md) · [MCP stdio transport](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports)


## Keep Windows background work off the interactive desktop

For unattended Windows work, import `launchWindowsBackground` from `scripts/windows-background.mjs` into an already-running background Node process. It starts Python directly with hidden windows and piped output. The Python helper starts the command on a separate, never-shown desktop. Starting a separate PowerShell or Command Prompt before the helper can still show that first terminal.

Run these examples from a terminal you already opened. Set `LOCALLORE_BACKGROUND_PYTHON` to use a specific Python executable.

~~~powershell
node scripts/windows-background.mjs --probe
node scripts/windows-background.mjs -- node apps/desktop/player.mjs evening start
node scripts/windows-background.mjs -- node apps/desktop/player.mjs evening resume
node scripts/windows-background.mjs -- node apps/desktop/player.mjs evening stop
~~~

The probe checks the launcher and child consoles and reports whether the foreground changed during the sample. Use separate profiles for agent sessions. Steam, browser sign-in, and interactive file pickers need their own authorized sessions.

## Inspecting a synthetic conversation

In a local development build with the `dev-harness` feature only, set
`LOCALLORE_SYNTHETIC_TRACE=1` for the host process and observe its private
standard error stream. Use a disposable synthetic profile. The stream identifies selected sources and generation sizes without writing
story text. Inspect `request.prompt` in memory at `CreatorAttempt::generate`
for the actual input on synthetic play. Counts cannot reconstruct it later. The ordinary packaged build omits the trace.

The conversation entry identifies the immediately shared subject and the
best older topical match by event sequence. A private turn can select from
the most recent 48 receipts on the current branch. Audience, speaker, length
and receipt checks run before scoring. Equal scores favor the newer exchange.
An interrupted subject cannot silently supply the object of a pronoun.
For a short message, the director can use the current pair and role, then
an older match with at least two distinct terms. A longer self-contained
message omits the implicit pair. A named physical request still goes through
the action preview. Compare the generation entries with the visible reply
and the events returned by Send. A proposal or remembered statement does
not establish that a task was performed.

For a hearing check, send `I whisper, “Blue copper lantern.” What did you hear?`
and repeat with a short alphanumeric cue on a fresh synthetic profile. Check
that Send keeps the original audience and offers no unrelated invitation.
Compare with `I whisper, “Stay close.” Could you join me?` to verify the
separate request can still reach the listener. Record the reply source and
any retry separately. Dialogue routing alone proves neither that someone
heard the cue nor that the local model produced an accepted reply.

For a short code such as `K9` with one listener, also check what the person
actually says. In an otherwise uneventful exchange the local model can choose
between two written questions about the letters and numbers. Neither question
quotes the code, gives it a meaning or reports who else heard it. Record this
as a locally selected clarification. Keep exact recall, open-ended generation
and a story fallback separate. Use an invented code, never a real password
or PIN. What you type can appear in saves and exported adventures even when
the character doesn't repeat it.

After a direct clarification, close the player and resume from Library.
Immediately repeat the same whispered code and question to the same person.
Check for a brief acknowledgment that doesn't quote the code. Then try an
ordinary phrase and check that the listener responds to the new words.

In a fresh conversation, whisper the same code to one person, then a second
person, then the first again. Keep each exchange private. Check for a fresh
clarification each time and verify who heard each exchange in the saved turn.

In each bundled story, start a private exchange on a fresh profile. Ask
`If I sketch a lantern, could you compare it?` and then `What did I show you?`
The character can remember the question. They have no drawing to describe.
Verify that both turns commit and reopen with the same audience, with no
performed sketch in the saved events. Check the reply source separately.

On a second profile, sketch a triangle in the air with your index finger
for one person. Ask another character what they saw before returning to
the witness. The witness can name the shape. A reply such as “I don’t know
what you drew” expresses uncertainty even though it contains “you drew”.
