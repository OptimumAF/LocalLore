# Whole-story deletion v1

M08.05's first deletion slice removes an entire story, including every timeline.
It exposes no branch-only operation. Retaining a child while deleting its parent
still requires a separate ancestry/materialization implementation and acceptance.

Deletion is an explicit library action, outside the gameplay/model proposal wire.
The shared Rust Store owns validation and the SQLite transaction. Kotlin displays
the authoritative preview and confirms an opaque native capability. No model,
summary, transcript, filename or title can authorize deletion.

## Preview and confirmation

`Store::prepare_story_deletion(root_scope, expected_revision, cancel)` checks
the root and replays all timelines before returning a non-cloneable,
non-deserializable `PreparedStoryDeletion`. Its serializable v1 preview contains
the title, story/root IDs, every timeline/head, committed/draft/noncommitted turn
counts, derived packet count, exact counts for all nine story-scoped tables, and
a fixed privacy warning. Noncommitted includes drafts. Preview is bounded to
64 KiB and 256 timelines; JNI's wrapped response also has a 64 KiB bound.

The opaque plan retains a distinct read-only SQLite connection without keeping a
read transaction open during consent. Its `PRAGMA data_version` is compared on
that **same observer connection** before/after preview and after the confirming
connection acquires `BEGIN IMMEDIATE`. Commits by the originating Store and
other connections/processes invalidate consent, including same-content
delete/reimport ABA. Unrelated database writes also conservatively invalidate it.
See the official [SQLite data_version semantics](https://www.sqlite.org/pragma.html#pragma_data_version).

The plan binds the canonical database path and detectable file metadata. Its
trust boundary is the existing app-private database and ancestors: these must
not be replaced while Stores are open. This is not a proof against an OS or
same-UID adversary replacing opened files. Foreign databases and detectable
path/metadata drift reject confirmation.

`Store::delete_story(plan, cancel)` consumes the plan even on failure, rechecks
the complete authoritative preview inside the write transaction, and deletes
only the selected story's rows, in dependency order:

1. `derived_memory`, `event_witnesses`, `accepted_events`, `turns`.
2. `branch_projections`, `branch_entities`, `entities`.
3. All target `branches` in one statement, then `stories`.

The existing deferred story/root foreign key permits atomic removal; no schema
migration or cascade is added. Other stories cannot reference the target's
lineage because ancestry keys include story ID. Actual row removals must match
the preview; foreign-key and zero-target-row checks precede commit. Cancellation
and panicking cancellation callbacks roll back before the final commit. SQLite
Busy/Full/integrity/database failures are fixed categories. There is no automatic
retry with consumed consent. See [SQLite foreign keys](https://www.sqlite.org/foreignkeys.html).

## Android ownership and stale work

`NativeArchive.prepareDelete` and `commitDelete` add two bounded JNI calls to
the existing seven archive calls. Handles, one-use owner/kind-bound tokens,
replacement prepares, cancellation generations and draining retired leases use
the existing registry. At most four owners, including draining owners, can
retain observers. Replacing/cancelling/closing a plan drops its connection.
There is no arbitrary SQL/path or story mutation command in the Host wire.

The process's `WorkspaceRegistry` serializes session creation, submit/commit,
resume/open and accepted deletion with a mutation gate. Deletion's transaction
and matching story-session invalidation finish before that gate reopens.
Matching sessions on every native workspace owner for the same canonical
database are removed; their work is cancelled and trace metadata is cleared.
Other story sessions remain available. Monotonic session IDs prevent late work
attaching to a new session. Prepare can run outside the gate to preserve cancel
responsiveness; an old completion can precede invalidation, but cannot commit
through the gate afterward. Separately captured UI snapshots/archive bytes
(including an independent archive owner's prepared export) and other-process
memory are outside this fence. The product UI excludes concurrent archive and
deletion consent; this is not a guarantee of forensic memory scrubbing.

The Kotlin controller confirms only the exact immutable preview object rendered
by the dialog; a retained callback cannot borrow a later story's token. It
consumes consent before IO, disables competing gameplay/archive/library actions,
and waits for actual work to drain on close/cancel. A late cancel can lose an
acknowledgement after commit. Every close therefore reconciles the real library,
even without a success result. Gateway replies must match the selected story,
root/head/title and accepted deletion counts. Unknown exceptions are sanitized.

The product initializes an empty workspace without creating a story. After
last-story deletion and process/owner recreation the library remains empty;
**New story** is an explicit create. Compatibility harnesses can retain their
one-time automatic seed option; reconciliation never uses that option.

## Privacy and limits

Logical deletion removes accepted history, messages/receipts, drafts and other
workflow statuses, projections, entities, and derived caches maintained by this
Store. It does not recursively remove files, delete shared model weights, erase
external exports or OS backups, or promise forensic flash erasure. Explicitly
importing a previously exported archive can restore its history as a new action.
The Android app still uses fake inference; this adds no runtime/model dependency,
network permission or cloud fallback. Desktop deletion UI is not included.

## Desktop preference cleanup prerequisite

Desktop deletion applies only to the active Library. Any previous-version copy remains in its own Library, like a separate backup.

Desktop stores accepted history in `stories-v1.sqlite` and player preferences in a separate `player-preferences-v1.sqlite`. The Store transaction above does not clear the second database. Drafts, bookmarks, response variants and provenance, reader persona, timeline names, story notes and imported episode metadata can belong to a single saved story. Recent sessions and resume previews mix entries from different stories. The selected-story pointer is a separate row in the same preference database.

The first Desktop caller proposed for whole-adventure removal is a verified native Lantern Quay template save. Its playable root is distinct from the built-in title assets. An authored Studio root can own both the published title and its playable timelines. That case needs a separate title and edition consent contract. Reusable creator definitions and cast or scene art, title notes, global notes and settings are outside template adventure cleanup. This includes keys whose textual suffix happens to equal the selected story ID. Per-adventure embedded author media from a portable transfer also needs an explicit ownership check before removing it. Bundled assets, Workshop content, original import files, private exports, OS backups, older WebView bytes and forensic remnants stay outside this transaction.

The Desktop prerequisite recognizes closed structured keys, rather than searching for story ID text. It protects an exact private native cleanup receipt from renderer writes or reads. Existing preference seed and write transactions reject new owned content for a completed retired scope and filter its entries from shared recents and previews. A scoped tombstone has a null value so an older WebView seed cannot restore it. The prerequisite does not install receipts in a running app.

The future confirmation path must pin the native root seed and revision, the authoritative Store preview, and the matching preference resource preview. It must shut down matching live sessions or refuse, and bind the plan to a single explicit consent and the active workspace. Before the Store commits, it must record a durable native-only recovery intent for this exact story and database. On an interrupted acknowledgement, read the authoritative catalog. A missing original root permits one idempotent preference cleanup and a completed receipt. A root that remains, or an ID whose identity cannot be bound to the prepared root, does not authorize cleanup. The common Desktop workspace constructor reconciles an existing pending operation before the first preference exchange. Never repeat the deletion without a new preview and consent.

A future explicit reimport of the same ID requires reconciling the cleanup intent, confirming the imported identity, and fencing earlier queued preference writes before activating that scope again. The completion guard's scrubbed aggregate reply also requires the renderer to rehydrate those values from native state. The prerequisite leaves activation and rendering unavailable. The test-only journal starts at a reviewed receipt, records when the Store may have committed, and verifies the original database by native file identity. Cancellation is accepted while the exact reviewed intent still precedes the Store call. For an armed receipt, only absence on that same database permits cleanup. A present same ID or a different database requires a hold, regardless of matching story contents. The live Store observer’s data version is not a restart witness. Keep whole-story removal unavailable until the journal is connected to explicit consent, active-session admission, cache refresh, and a safe same-ID reactivation path.

The synthetic native check removes a known Lantern Quay save through the existing Store APIs and exercises the same preference exchange Tauri and the background player use. The test-only finalization oracle installs the protected pending and completed fixture receipts. The exact child-process probe exits immediately after the real Store transaction and leaves the preference cleanup for cold readback. It verifies exact tombstones, aggregate and selected-pointer cleanup, surviving title and neighbor records, and refusal of late or re-seeded content. On separate disposable copies it preserves data after pre-Store cancellation, a same-ID reimport of the original archive and an absent target in a replacement database. An armed receipt protects exact direct writes and existing shared-map entries until the ambiguity is resolved. This is an isolated cross-database interruption proof. No production command issues the pending receipt. App-level consent, picker use and backup erasure remain outside this result.

The recovery commit also preserves the completed removal's template, story, root, removed revision, native database identity and original nonce. A private companion table stores that versioned provenance in the same transaction as the existing reservation and pending-receipt removal. Earlier Desktop builds still see the same reservation, and only private native recovery can record the provenance. An older reservation without a provenance row still reserves the story. Explicit same-profile restore admission must later verify the provenance and the chosen archive before consuming either record.

### Preference admission after same-profile restore

Native preference snapshots can include a profile write generation read in the same SQLite snapshot. Generation zero is implicit in existing profiles. The renderer binds saves to the generation in which they were requested, including queued edits, legacy seeds and the selected-story pointer. Each mutation matches that generation in its own immediate transaction before writing. Older readers with no generation can still write while the native generation is zero. An old queued change cannot cross a generation advance, including a whole-map replacement or a pointer write.

After an explicitly authorized same-ID reactivation, a native-only per-story marker must continue excluding that story's keys and shared-map entries from legacy WebView seeding. New explicit edits from the current generation can save. The marker stays private to the sidecar and is excluded from archive snapshots. An untouched older profile has neither metadata row. Restore advances the generation and publishes the marker in the same transaction that restores the adventure. Library reloads preferences at the new generation. A failed reload asks the player to reopen LocalLore. Ordinary Import still honors the reservation.

**Settings → Save archives → Restore a removed adventure** uses the native Windows picker and requires the original completed retirement receipt, an absent Lantern Quay root and the exact corresponding private backup. The player reviews the story, root revision and selected file digest before consenting. A one-use preview pins the choice. Commit rechecks the Store owner, both file identities, the template seed, revision, generation and retirement provenance. Both databases must already use DELETE rollback journaling with FULL durability. WAL profiles are refused in place. The attached SQLite transaction restores the canonical history and verified reader wording, advances the generation, installs the seed-block marker and releases the reservation together. A failed Library refresh preserves the successful receipt.

### Windows restore check, 2026-12-26

On Windows, build the regular frontend and the default Desktop executable. Use `cargo test --locked -p locallore-desktop-spike --bin locallore-desktop-spike prepare_native_restore_picker_fixture -- --ignored --nocapture` to generate a fresh synthetic directory. This opt-in test uses a disposable two-adventure catalog, exports the target, runs Store deletion and finalizes a test-only recovery receipt. Place the entire new directory on the same volume as a fresh portable build at `Player Data/Profiles/player-picker` without copying its catalog. The receipt binds the original file identity. Launch with `--player-profile=picker` and select the synthetic `removed.json` through the restore action above.

The regular Windows debug build used the production frontend and an isolated WebView on a never-shown desktop. The initial attempt to set the Windows dialog field directly left Open pending. Sending the filename as characters to that dialog's own edit control and invoking Open returned the selected backup. The preview displayed the matching SHA-256 and disabled Restore until consent. **Open restored adventure** reopened Lantern Quay. Library offered both Continue and Resume. After normal exit, read-only SQLite inspection found both IDs, the restored selected pointer, both note keys and the generation marker. The synthetic file digest was `cae44c7391a952eafa925a3813aabb6eea804d619d12a212fc36010fd6556b41`.

The fixture issues retirement receipts only in tests. Whole-adventure removal is still read-only in Story Lab. The check covers same-profile recovery on this Windows build. Distribution builds and other platforms require separate verification.

### Desktop Archive admission

Desktop Archive import attaches the trusted preference sidecar for every validated archive, including the original format without reader wording. The final destination write transaction checks for the exact native-only pending and completed keys before restoring rows. The normal conflict for an existing story remains authoritative. A reserved ID stays unavailable even when the primary Store has no matching story. The guard treats an unexpected value under that key as reserved and never consumes a marker. Optional wording and title restoration still applies only to archives that carry them. The temporary staging Store and the direct shared import used outside this Desktop path do not attach the player's preference sidecar.

A cancellation before admission leaves canonical and preference records and the selected archive intact. The trusted empty preference sidecar can be initialized for a profile that has no preference database yet. Cancellation at the existing pre-commit checks rolls back the destination changes. A future removal that loses its acknowledgement must reconcile the canonical catalog without repeating the deletion or clearing a marker. This gate does not activate whole-adventure removal or establish crash-atomic commit across separate database files. Controlled reactivation of a reserved ID still requires its own explicit decision and write admission.

### Cold Desktop startup

The Tauri shell and the background player construct their native workspace before servicing a reader preference snapshot or legacy seed. That constructor checks only the trusted existing preference sidecar. An armed receipt is recoverable only when the original canonical file identity still matches and the story row is absent. The cleanup rechecks the exact pending receipt and canonical absence at its preference transaction. It preserves an existing story, a changed database, and an invalid or only reviewed receipt. The selected-story table can be absent and is never created just to remove a pointer. A corrupt or unavailable recovery input leaves its receipt intact and leaves Library available.

The owned Windows fixture launches one hidden child which exits immediately after the real canonical Store commit. A second child runs the same workspace constructor as both product shells and then sends a stale legacy seed to the existing preference exchange. The targeted keys are absent and unrelated preferences remain. A second startup does not repeat cleanup. These checks do not issue a production receipt, command a deletion, or replace the renderer’s future cache refresh on in-session completion.

### Current Desktop profile ownership

The current Windows reader acquires the same per-profile native file lock as the background host before opening the catalog, exchanging preferences, or creating its WebView. The in-process test-window reopen retains this owner. Named player profiles remain separate. A second current process selecting the same profile is refused, including a second attempt to use a cold-resume link while that profile is already open. Return to the existing window or open a different profile. The lock file is retained as the shared coordination point and the file handle releases ownership at shutdown or process exit. It cannot be renamed or removed while a current Windows owner holds it. This is a boundary for current LocalLore processes that recognize the lock. It does not evict older processes or other programs that do not follow the protocol.

### Read-only native template review

The existing Story Lab retirement command can review an inactive built-in Lantern Quay template adventure through its current Workspace and window lease. An uninitialized workspace, an active target, a stale root revision, a foreign seed or author-owned archived title, and a reserved native cleanup identity each fail without changing the canonical or preference stores. The native template UUID-shaped ID must match the allocation grammar and its stored seed must equal the built-in seed at that scope. An archived authored title with the same ID is preserved.

This review runs the existing real Store deletion preview in a read-only connection and then discards the Store plan. It reports only the matching scope, revision and counts, including scoped preference rows, recent entries, reader previews and the selected-story pointer. It does not create a missing preference sidecar. Private values stay in the profile. The separate alternate retirement token is unaffected. This route grants no consent and cannot issue a native cleanup receipt or execute whole-story removal.
