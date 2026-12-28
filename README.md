# LocalLore

LocalLore is a single-player Windows story game. Ask someone what they saw, try a method the author never wrote, and come back to the people who are waiting for your decision. The local language model supplies dialogue. The game records which characters witnessed an action and what actually changed.

![The planetarium from the last row](docs/steam/media/saturn.webp)

[Wishlist LocalLore on Steam](https://store.steampowered.com/app/5780070/LocalLore/). The free Windows game is coming soon. Sign in and add it to your wishlist for a reminder at launch.

**Have a Windows review ZIP?** Extract the whole ZIP to a writable folder and open **LocalLore Desktop.exe**. In Discover, choose a title, pick an opening and select **Start story**. Type your own line, then choose **Send** when local dialogue is ready. **Library → Continue** returns to your saved branch. This standalone build runs without Steam. [Windows quick start](docs/steam/QUICK_START.md) · [Player and creator guide](docs/steam/PLAY_AND_CREATE.md) · [Steam roadmap #551](https://github.com/OptimumAF/LocalLore/issues/551)

**Play in the background.** The local CLI and MCP adapter run the production reader and bundled model in a separate persistent profile. You can play through a terminal while somebody else uses the desktop. [Background player commands](docs/steam/BACKGROUND_PLAYER.md)

**Build or contribute.** Start with the Windows player build and local-model instructions, then select an unclaimed task and propose a focused PR with verification. Use the license accompanying your exact source revision. Avery Fernandez retains upstream release authority. [Windows contributor walkthrough](CONTRIBUTING.md#build-and-try-the-windows-player) · [Contribution workflow](docs/ISSUE_WORKFLOW.md) · [Current license](LICENSE) · [Licensing decision #552](https://github.com/OptimumAF/LocalLore/issues/552)

The broader engine and Android work remains tracked in [roadmap #3](https://github.com/OptimumAF/LocalLore/issues/3). LocalLore is a working name awaiting clearance. Earlier setup evidence is preserved in [archive #2](https://github.com/OptimumAF/LocalLore/issues/2).

## What we are building

- A progressive player record: abilities, inventory, attributes, injuries, affiliations, goals, and their supporting events.
- Short- and long-term story memory: recent scenes, durable events, evidence-linked summaries, and unresolved threads.
- A character network: persistent NPC identities, directed relationships, interactions, beliefs, and knowledge boundaries.
- A consequential chat interface: interpret player messages as intentions, not unrestricted permission to rewrite the world.
- Multiple independent stories and alternate timelines, with no accidental cross-story memory.
- Fully on-device inference and storage during play, explicit export, and no silent cloud fallback.

These are planned capabilities, not claims about implemented software. Free-form prose cannot be promised perfectly consistent; the project will enforce defined mechanical invariants and evaluate narrative consistency separately.

## Engineering history

The [fresh SDK16 bridge](docs/native/KNOWLEDGE_FRESH_BRIDGE_V1.md) connects
separately approved preparation to the existing owned Knowledge UI runner.
[Host verification](docs/native/KNOWLEDGE_FRESH_BRIDGE_VERIFICATION_2026-11-02.md)
records 219 distinct passing tests and real file-only startup checks. Actual
preparation, boot and the four Android methods remain unrun; retirement approval
and a separate bounded run proposal are still required.

The [SDK16 preparation inspector](docs/native/KNOWLEDGE_PREPARE_INPUTS_V1.md)
verifies frozen source, installed tools and the original APK pair, then emits five
nonexecutable planning records. [Verification](docs/native/KNOWLEDGE_PREPARE_INPUTS_VERIFICATION_2026-11-02.md)
records a genuine completed inspection and 173 unique passing host tests. Capacity
remains blocked; no guest, preparation, admission, boot or actual retirement is
authorized. The current operator also recognizes the existing SDK15 retirement
closure protocol while retaining every consent/cleanup/identity/storage guard.

The [fresh SDK16 guest and capacity preview](docs/native/KNOWLEDGE_FRESH_CAPACITY_V1.md)
reject the used SDK15 guest and report shared-ledger capacity without granting
admission. [Verification](docs/native/KNOWLEDGE_FRESH_CAPACITY_VERIFICATION_2026-11-02.md)
records 12 new checks, 44 storage regressions and 39 SDK16 profile checks passing.
At that inspection the fixed target parent was absent; a representative preview confirmed
both the retained-root and byte limits block a fresh guest. No boot, shared-ledger
write or real guest-image deletion occurred; the Knowledge journeys remain unrun.
The ordinary project parent was subsequently created before inspection; the
inspector leaves the guest itself absent.

The [checked Windows host cleanup](docs/native/WINDOWS_JOB_CLOSE_VERIFICATION_2026-11-02.md)
keeps failed handle, constructor and capture closure unqualified across five
development-tool callers. All 28 new fault tests, 221 regressions and 39 SDK16
host checks pass; original failures remain preserved. This host work does not
qualify an Android or model run.

The [fixed SDK16 Knowledge profile](docs/native/KNOWLEDGE_UI_PROFILE_V1.md)
connects the verified Knowledge APK pair to the existing guarded owner, finite
client, complete proof replay and joined cancellation/cleanup controller. It
selects only four model-free journeys. [Host verification](docs/native/KNOWLEDGE_UI_PROFILE_VERIFICATION_2026-11-02.md)
passes 39 new and 97 regression tests; the initial oracle error is retained.
The four Android journeys remain unrun. No guest or shared-ledger change occurred.

The [Knowledge UI build contract](docs/native/KNOWLEDGE_UI_BUILD_VERIFICATION_2026-11-02.md)
binds the current frozen APK pair and four compiled journeys without granting
device execution. A forced 579-case JVM run, 25 host contract checks and genuine
manifest creation/readback pass. The four Android journeys remain unrun.

The [bounded SDK15 recovery operator](docs/runtime/android/SDK15_RECOVERY_OPERATOR_2026-11-02.md)
joins verified preparation recovery to fresh run inputs and the four-method UI
runner. All 39 host checks pass, including a real owned-host-job capture test
and refusal before recovery when the running Python does not match its pins.
One [explicitly approved SDK15 run](docs/runtime/android/SDK15_APPROVED_RUN_VERIFICATION_2026-11-02.md)
completed guarded recovery and passed all four model-free Library UI tests.
The guest closed with its images preserved. The grant is spent. Further
operations need separate approval and admission. Device/model and full
journey acceptance remain open.

The [SDK15 recovery input inspection](docs/runtime/android/SDK15_RECOVERY_READINESS_2026-11-02.md)
creates a source-bound, file-only plan for the original charged reservation.
Seventeen host tests and the original inspection pass. It creates no execution
authority and cannot authorize another recovery or boot after the completed run.

The [current library/recovery UI profile](docs/native/LIBRARY_UI_V1.md)
selects four fixed PR #351 journeys through the current guarded owner and
recovery source. It has separate SDK15 authority and exact frozen-build
attestation. Host qualification and actual Android execution are separate;
spent SDK14 grants do not authorize the current product or selectors.
The [host verification report](docs/native/LIBRARY_UI_VERIFICATION_2026-11-02.md)
records 46 new checks, 173 existing regressions and genuine byte replay, with
the original failed permission expectation preserved. Its original frozen
four-method Android run now passed as reported separately above; that result
does not retroactively qualify changed tool sources or SDK16 Knowledge tests.

The [current Story Record UI harness](docs/native/RECORD_CONTROLS_UI_V1.md)
binds nineteen chat, inventory, profile, retained-control and promise journeys
to PR #337's exact APK pair. [Host verification](docs/native/RECORD_CONTROLS_UI_VERIFICATION_2026-11-01.md)
passes 56 new checks and 79 existing regressions; actual Android execution
remains unrun and needs matching execution authority.
The [authorized preparation failure and parent preflight correction](docs/native/PREPARE_PARENT_PREFLIGHT_2026-11-01.md)
record the successful exact retirement, the subsequent charged preparation
failure and the nineteen UI methods that remain unrun.
The [guarded preparation recovery contract](docs/runtime/android/PREPARE_RECOVERY.md)
retains the reservation and failed history through a one-use, owned preparation;
live recovery and later UI execution require their own verified gates.
The [current owner handoff](docs/runtime/android/RECOVERED_OWNER_HANDOFF.md)
admits the recovery dependency before live dispatch and uses separately
preserved activation inputs. The subsequently authorized B77 recovery attempt
refused the host commit-capacity gate before intent or ledger migration;
all nineteen UI methods remain unrun. The retained report distinguishes the
refusal from a later passing read-only resource sample.

The [Player state UI qualification harness](docs/native/PLAYER_PROFILE_UI_V1.md)
binds fourteen fixed chat, inventory and self-profile tests to PR #333's exact
APK pair. [Host verification](docs/native/PLAYER_PROFILE_UI_VERIFICATION_2026-11-01.md)
passes 47 new checks and 26 existing regressions in separate cohorts; actual
Android execution remains unrun and requires matching execution authority.

The [SDK12 inventory and chat UI profile](docs/native/PLAYER_INVENTORY_UI_V1.md)
binds eleven methods to the separately frozen B59 inventory APK pair, with
a fixed byte-attestation guard, separate ownership records and joined cleanup.
Host verification and Android execution are separate gates; all eleven
Android methods remain unrun. Earlier SDK11 inputs retain their own authority.
The [host evidence report](docs/native/PLAYER_INVENTORY_UI_VERIFICATION_2026-11-01.md)
records 41 new checks, 16 existing regressions and the separate artifact replay.

The [SDK11 current-chat harness](docs/runtime/android/CURRENT_CHAT_UI_SDK11_CONTRACT_2026-11-01.md)
binds eight keyboard/status/heading/action methods to the audited B55 APK pair.
Its [host verification](docs/native/CURRENT_CHAT_UI_HARNESS_VERIFICATION_2026-11-01.md)
records separate passing cohorts, the original fixture and storage failures,
and genuine build replay. Android execution remains unrun; the older SDK10
proposal and its different APKs remain unchanged.

The [transcript navigation UI harness](docs/native/TRANSCRIPT_UI_COHORT_V1.md)
adds a separate, model-free SDK10 profile for six ordinary-app Compose tests,
including fixed-window transcript rollover. It checks the preserved PR #317
build without rebuilding it or borrowing another cohort's authority. The
[host verification report](docs/native/TRANSCRIPT_UI_COHORT_VERIFICATION_2026-11-01.md)
separates host checks from the six Android executions, which remain unrun.
The [fixed activation coordinator](docs/native/TRANSCRIPT_UI_ACTIVATION_V1.md)
adds the caller-start barrier and joined cleanup needed to run that cohort.
Its host checks pass; a concrete bounded operation still requires fresh approval.

The [presentation-process runner](docs/native/PLAYER_PRESENTATION_PROCESS_RUNNER_V1.md)
adds a distinct guarded three-APK host profile for the
[V3 saved-task proof](docs/native/PLAYER_PRESENTATION_PROCESS_V3.md). It revalidates
the separately frozen product build, limits the external controller to one
claim, and replays original SDK/raw evidence. Host checks and closed build
qualification do not establish Android process-restoration execution, which
remains a separate gate. The [host verification report](docs/native/PLAYER_PRESENTATION_PROCESS_RUNNER_VERIFICATION_2026-11-01.md)
records the tests, original failures and remaining device gates.

The [native Knowledge corpus gate](docs/android/KNOWLEDGE_CORPUS_GATE_2026-11-02.md)
detects engine/fixture drift during host checks. Real copied-source row and
line-ending mutations are rejected; 620 Core tests and 18 orchestration tests
pass after restoring one missing generated schema entry. No Android run follows.

The [Knowledge record filters](docs/android/KNOWLEDGE_FILTERS_VERIFICATION_2026-11-02.md)
separate observations, statements, beliefs and discoveries using the existing
native player query. The actual Core corpus and all 579 JVM checks pass;
four new Compose journeys compile but remain unrun on Android.

The [record-search Unicode fix](docs/android/RECORD_SEARCH_UNICODE_2026-11-02.md)
rejects malformed text before reader/JSON dispatch while preserving valid text
and existing byte limits. 566 JVM tests and the offline build/lint/APK audits
pass; no device or model result follows from these host checks.

The [fork-control scope fix](docs/android/FORK_ACTION_SCOPE_2026-11-02.md) keeps
retained dialog actions from affecting a replacement recovery request.
557 JVM tests and the offline build/lint/APK audits pass. Five new Compose
cases compile and remain unrun; existing recovery-run inputs stay frozen.

The [library and recovery control fix](docs/android/LIBRARY_ACTION_SCOPE_2026-11-02.md)
keeps old views and disposed screens from retargeting current storage navigation.
Twelve independent regressions pass after eleven reproduced failures; the full
offline Android gate passes 550 JVM checks and APK audits. Four UI journeys compile
but remain unrun on Android. The earlier failed build remains recorded separately.

The [chat cancellation fix](docs/android/CHAT_CANCEL_SCOPE_2026-11-01.md)
binds Cancel to its displayed response while preserving acknowledgement and
commit-wins reconciliation. Ten independent regressions pass after six reproduced
failures; the full offline Android gate passes 538 JVM checks and APK audits.
Two Compose journeys compile but remain unrun on Android.

The [new-story dismissal fix](docs/android/CREATION_DISMISS_SCOPE_2026-11-01.md)
binds Close to its displayed review and preserves joined cancellation. Nine
independent JVM regressions pass after six reproduced failures; the full offline
Android gate passes 528 JVM checks and APK audits. Two Compose journeys compile
but remain unrun on Android; full milestone acceptance stays pending.

The [deletion control fix](docs/android/DELETION_ACTION_SCOPE_2026-11-01.md)
binds story/timeline consent and cancellation to the displayed view, with fresh
frames after busy reopen. Eleven original assertion failures become green with
unchanged tests; the full offline Android gate passes 519 JVM cases and APK
audits. Two new UI journeys compile but remain unrun on Android.

The [archive control fix](docs/android/ARCHIVE_ACTION_SCOPE_2026-11-01.md)
binds consent controls to the exact displayed view and delivers fresh frames
after equal-valued reopen. Nine original assertion failures become green with
unchanged tests; the full offline Android gate passes 505 JVM cases and APK
audits. Three new UI journeys compile but remain unrun on Android.

The [archive opening clarification](docs/android/ARCHIVE_CORRECTED_OPEN_2026-11-01.md)
replaces a stale warning: explicit Open resumes the original root, then the
library can select a playable corrected timeline. Thirteen native tests and
the full 494-case JVM/offline Android gate pass; two new UI tests compile only.

The [focused relationship view](docs/android/RELATIONSHIP_FOCUS_2026-11-01.md)
shows the native dimensions for one visible target, with exact case-sensitive
IDs and scoped evidence. The offline Android gate passes 492 JVM cases and
both APK audits; 39 Core and 18 workspace tests pass. Two new Compose
journeys compile but remain unrun on Android.

The [promise status controls](docs/android/PROMISE_STATUS_BROWSING_2026-11-01.md)
offer All, Open and Overdue views using Rust's existing player-visible query.
The offline Android build passes 479 JVM cases and both APK audits; four
native query regressions pass. Two new Compose journeys compile but remain
unrun on Android.

The [Story Record control fix](docs/android/STORY_RECORD_ACTION_SCOPE_2026-11-01.md)
binds controls to the exact rendered view and preserves fresh frame delivery
when record values repeat. Thirteen original JVM regressions pass within the
full 467-case Android build gate. Three new Compose journeys compile but remain
unrun; the pending SDK13 proposal retains its older frozen APK pair.

The [cached Player state view](docs/android/PLAYER_SELF_PROFILE_2026-11-01.md)
retains the native self profile and renders a scoped read-only overview.
The full offline build passes 454 JVM cases and APK audits; three new UI
journeys compile but remain unrun. Existing progression provenance stays
in Story Record; no gameplay rules or native schema were added.

The [inventory APK verification](docs/android/PLAYER_INVENTORY_APKS_2026-11-01.md)
builds both Rust Android targets and the ordinary app/test pair from the inventory
change. All439 JVM cases, lint and public APK audits pass; eleven concrete JUnit
test definitions and bounded bodies are verified in the test APK. Android UI
execution remains unrun. The pending SDK11 proposal retains its older APKs.

The [player inventory view](docs/android/PLAYER_INVENTORY_2026-11-01.md)
preserves all validated native item IDs and quantities for saved stories instead
of showing a healing-potion row in every world. A scoped read-only dialog keeps
empty and unavailable inventory distinct. Native host11 and JVM439 pass;
Android-test compilation and lint pass. Its three new Compose journeys remain
unrun, and the pending SDK11 operation keeps its older frozen APK pair.

The [current chat APK verification](docs/android/CURRENT_CHAT_APKS_2026-11-01.md)
builds both Rust Android ABIs and the ordinary app/test packages. The 428 JVM
tests, lint and package audits pass; all eight new UI methods are defined in the
test APK. Android execution remains unrun, and the frozen SDK10 proposal retains
its separate source and APK bindings.

The [quick-action scope fix](docs/android/QUICK_ACTION_SCOPE_2026-11-01.md)
binds rendered buttons to their story and branch before starting work. Four
stale-target regression failures are preserved; all 428 JVM tests, Android-test
compilation and lint pass after the fix. The two retained-button Compose
journeys remain unrun on Android.

The [saved-story heading fix](docs/android/SAVED_STORY_HEADING_2026-11-01.md)
uses the selected saved title and a neutral introduction instead of describing
Lantern Quay in every saved world. Five regression methods went from three
assertion failures to passing; all 420 JVM tests, Android-test compilation and
lint pass. The two new Compose journeys remain unrun on Android.

The [chat status announcement fix](docs/android/CHAT_STATUS_ANNOUNCEMENT_2026-11-01.md)
keeps a compact Polite status outside the scrolling transcript. Host regressions,
Android-test compilation and lint pass; the new Compose journeys and actual
screen-reader behavior remain unrun.

The [chat keyboard inset fix](docs/android/CHAT_IME_INSETS_2026-11-01.md)
handles keyboard space around both the scrolling chat and Latest control.
Host tests, Android-test compilation and lint pass; the two new injected-inset
journeys and real keyboard/accessibility behavior still require Android execution.

The [fixed SDK17 parent](docs/native/DIAGNOSTIC_OPERATION_PARENT_V1.md)
puts the entire frozen fresh-helper invocation, including expensive preflight,
inside an owned job deadline. Its small bootstrap remains cooperative; it grants
no retirement, guest admission, preparation or boot authority.

The [fixed SDK17 fresh handoff](docs/native/DIAGNOSTIC_UI_FRESH_HANDOFF_V1.md)
joins separately approved guarded preparation to the existing six-test
diagnostic runner. It adds no execution authority, capacity exception or model
operation. Actual preparation and Android qualification remain separately gated.

The [fixed diagnostic UI profile](docs/native/DIAGNOSTIC_UI_PROFILE_V1.md) binds
six compiled diagnostic journeys to guarded ownership, complete replay and
sticky cancellation/cleanup. Its [host verification report](docs/native/DIAGNOSTIC_UI_PROFILE_VERIFICATION_2026-11-03.md)
separates synthetic and saved-artifact evidence from Android execution. No new
guest or run grant is created; the six Android journeys remain unrun here.

The [buffered restart qualification](docs/native/BUFFERED_RESTART_RUN_2026-10-29.md)
completes one newly approved API 35/x86_64 run using PR #270's frozen build:
verified local model transfer/import, real AUTHOR creation, idempotent retry,
and passive restart without inference in a later process. The prior PID was
already absent before the host stop command, so this run does not prove that
command caused a live process to die. All 66
controller calls and the requested owned guest/private-service closure pass.
Earlier spent/refused runs retain their outcomes; phone/ARM64 performance,
broad reliability and full milestone acceptance remain separate.

The [held-AUTHOR process-death protocol](docs/native/LIVE_AUTHOR_DEATH_PROTOCOL_V1.md)
adds a separate SDK6 harness that retains a real native workspace while the
host observes alive, force-stop and death. Its [host and offline-build checks](docs/native/LIVE_AUTHOR_DEATH_VERIFICATION_2026-10-29.md)
pass; Android live-death execution remains unrun.

The [authored scene V2 slice](docs/runtime/AUTHORED_SCENE_V2_2026-10-30.md)
adds explicit Core/Host narration using typed location names the player has
observed. The configured Android external owner now selects the
[native story recipe](docs/native/ANDROID_STORY_SCENE_V1_VERIFICATION_2026-10-31.md)
per validated story; ordinary scripted construction retains its behavior.
Fake-provider and build checks do not qualify a real model or physical device.

The [complete evidence-word narration guard](docs/runtime/NARRATOR_EVIDENCE_WORDS_2026-10-30.md)
adds versioned fresh validation while preserving genuine recorded histories.
Its host, desktop consumer and Android packaging checks remain separate from
phone, real-model and release qualification.

The [owned-target model run](docs/native/OWNED_TARGET_VERIFICATION_2026-10-29.md)
now verifies one real local-model import/AUTHOR/internal-reopen case on an
explicitly approved emulator. The [external restart follow-up](docs/native/ORIGINAL_AUTHOR_RESTART_VERIFICATION_2026-10-29.md)
adds actual host process-death/PLAYER retry checks and a compiled passive Android
method. That earlier cohort leaves Android external process death unrun; physical-device and broad
story-quality gates remain separate.

The [same-boot restart controller](docs/native/ORIGINAL_AUTHOR_RESTART_CONTROLLER_VERIFICATION_2026-10-29.md)
adds a separately admitted SDK5 path. Its first approved fresh guest preparation
passes, but initial private-server proof exceeds the unchanged three-second
limit before any guest boot or model operation. The report preserves that
failure and the tested guard optimization. A subsequent approved run verifies
local model transfer/import, one accepted AUTHOR creation, idempotent retry and
ordinary reopen. Its fixed session expires during later package checks;
external process death and passive restart remain unverified. The owned guest
and private service close with all15 recorded cleanup checks passing.

The [closed validation profiler](docs/native/CLOSED_VALIDATION_PROFILE_V1.md)
measures host hashing and proof replay against that preserved refusal. Its
bounded diagnostic keeps existing guards and deadlines intact; it does not
qualify a restart or infer Android/model latency from profiled host costs.

[Host guard phase observations](docs/native/HOST_GUARD_PHASES_V1.md) separately
break down the live observer's existing checks into bounded diagnostic counters.
Their optional sidecar follows cleanup and the authoritative result; it cannot
grant acceptance, remove checks or extend a session.

The [receipt SHA256 streaming comparison](docs/native/RECEIPT_DIGEST_STREAM_V1.md)
adds a measured reusable-buffer implementation while preserving fresh full-file
checks. Its synthetic host result is separate from Android/model qualification.

The [buffered restart preparation](docs/native/BUFFERED_RESTART_ADMISSION_2026-10-29.md)
advances the fixed target to an unused path while preserving previous guests
and all admission requirements. It grants no emulator run.

The [current phone-profile artifacts](docs/native/CURRENT_PHYSICAL_ARTIFACTS_VERIFICATION_2026-10-29.md)
pass606 JVM tests, fresh lint and the complete paired APK audit from a frozen
offline build. Phone installation, inference and privacy qualification remain separate.

The [physical APK backup linkage](docs/native/PHYSICAL_APK_BACKUP_LINKAGE_2026-10-29.md)
defines the strict resource contract for the phone artifact checker. The
current build above supplies its qualified APK pair.

The [APK backup policy audit](docs/native/APK_BACKUP_AUDIT_2026-10-29.md) checks
compiled backup flags and referenced cloud/device-transfer exclusions.
Physical backup/restore behavior remains a separate qualification gate.

The [isolated ADB owner](docs/native/ISOLATED_ADB_LEASE_VERIFICATION_2026-10-29.md)
passes77 focused checks and one actual finite host-only readiness/stop lease.
It preserves the first unsupported-listener failure and uses a distinct corrected
protocol. Its subsequent target-specific integration and model case are recorded above;
the completed test service is closed.

The [compiled Windows TCP control](docs/native/WINDOWS_NATIVE_TCP_STATE_VERIFICATION_2026-10-29.md)
passes 355 host tests and reproduces inconsistent listener states using native
SDK definitions outside Python FFI. Its acquired diagnostic remains inconsistent;
current emulator/model qualification still requires trustworthy service admission.

The [explicit SDK3 bridge](docs/native/ANDROID_SDK3_VERIFICATION_2026-10-29.md)
adds source-bound host receipts and passes 307 host tests. Its first live
pre-command ownership proof refuses an unsupported raw server state; no SDK,
emulator or model command ran. Fresh runtime qualification remains gated.

The [player/NPC AUTHOR contract](docs/native/AUTHOR_PLAYER_CONTRACT_VERIFICATION_2026-10-28.md)
clarifies player and NPC identities and preserves versioned native provenance.
Its original host/build checks and blocked listener attempt remain preserved;
the separately admitted owned-target run above records the later model result.

The [original AUTHOR refusal diagnosis](docs/native/ORIGINAL_AUTHOR_DIAGNOSTIC_VERIFICATION_2026-10-27.md)
adds opt-in private response capture and one native diagnostic validator. Fresh
real-model import passes; native AUTHOR validation rejects the proposal's names.
The report preserves that failure and separates diagnostic evidence from creation.

The [original story authoring implementation](docs/native/ANDROID_ORIGINAL_STORY_AUTHORING_2026-10-27.md)
adds a bounded premise/cast generation path, editable world review and explicit
native creation. Its report distinguishes scripted plumbing, actual host/build
checks and pending real-model/device qualification. It is not an accepted release.

The [initial narration presentation](docs/native/ANDROID_STORY_PRESENTATION_2026-10-27.md)
adds native-reviewed tone and literal phrase exclusions, retained with the story
and checked before narration can commit. Its report separates host/build checks
from actual Android qualification and the remaining semantic/model gates.

The [initial player-name setup](docs/native/ANDROID_PLAYER_SETUP_2026-10-26.md)
adds an editable name and explicit native review before creating a story.
Its report records host/build checks, scripted native/player-setup execution,
and current-source creation/broad regression runs in separate fresh emulators.
Physical-model qualification and broader authoring remain in the milestone scope.

The [original starter choice](docs/native/ANDROID_STARTER_CHOICE_2026-10-26.md)
adds explicit selection of Lantern Quay fantasy rules or the original Bracken
Harbor narrative rules, with a native-owned preview before Create. Its report
records host/build and scripted emulator execution; physical-model gates remain
separate.

The [explicit starter review and named creation](docs/native/ANDROID_STORY_CREATION_VERIFICATION_2026-10-26.md)
adds a Rust-owned preview, an editable title and explicit Create/Cancel to the
persistent Android shell. The report records exact host/build/device evidence
and limits. Full premise, tone and character customization remain pending.

The [archive import follow-up](docs/native/ANDROID_ARCHIVE_IMPORT_FIX_2026-10-27.md)
uses a one-time content read and releases passive test readers. Fresh native10
and both retained-archive chooser methods pass on API35/x86_64, retaining the
original permission and canonical-history assertions. The report preserves
the original failures; physical-phone/model qualification remains separate.

The [retained-parent deletion UI qualification](docs/native/ANDROID_RETAINED_PARENT_UI_VERIFICATION_2026-10-26.md)
passes real Compose Cancel, explicit native deletion preserving a child's
original history, and stale-preview refusal after an independent parent turn.
The fixed two-method UI phase is separate from native component and lifecycle
checks. It uses scripted inference on API35/x86_64; phone/model gates remain separate.

The [current external restoration execution](docs/native/ANDROID_EXTERNAL_PROCESS_EXECUTION_2026-10-26.md)
passes the real scripted Compose/JNI/Rust root, active-child, retired-leaf and
selected-parent controls across two saved-task process deaths per case. Four original
snapshots preserve the retained child's inherited receipts and exclude the
parent's later tail. The report retains the failed setup attempt, the explicit
fork-recovery consent correction, host-validator correction and current verification.
This is API35/x86_64 evidence; phone and real-model qualification remain separate.

The [Android saved-task restoration check](docs/native/ANDROID_PROCESS_RESTORATION_VERIFICATION_2026-10-26.md)
exercises the real Compose screen and Rust storage across background process
death, including a selected second story and an unsent draft. It uses scripted
inference on an emulator; physical-phone and real-model qualification remain
separate gates.
An [active-child follow-up](docs/native/ANDROID_CHILD_PROCESS_RESTORATION_VERIFICATION_2026-10-26.md)
also exercises the real fork confirmation/resume flow and two child process
deaths, retaining the parent receipt and draft while a child turn leaves its
parent unchanged. Its host-verifier correction and remaining limits are recorded.
The [retired-child follow-up](docs/native/ANDROID_RETIRED_SELECTION_VERIFICATION_2026-10-26.md)
checks native retirement between save and restore, a visible fallback notice,
and clearing the unavailable timeline's draft. It also fixes stale editor
callbacks: rapid kind/text edits preserve both fields, and Send uses the latest
valid scoped draft. Phone and real-model qualification remain separate.
The [retained-parent implementation and preservation handoff](docs/native/ANDROID_RETAINED_PARENT_VERIFICATION_2026-10-26.md)
records interrupted verification and missing private evidence, including the
earlier retired-child index. Source is preserved; the new lifecycle case
requires a fresh owned run.
The [versioned host driver](docs/native/ANDROID_PROCESS_HOST_DRIVER.md) and its
[component verification](docs/native/ANDROID_PROCESS_HOST_DRIVER_VERIFICATION_2026-10-26.md)
retain fresh build, host and ten-method native component evidence. The current
external execution above records the separately qualified lifecycle scope.
The [external evidence validators](docs/native/ANDROID_EXTERNAL_CONTROLLER_HOST.md)
check original controller, producer and retirement records with synthetic host
regressions; their tests do not establish a new Android lifecycle result.

| Document | Purpose |
|---|---|
| [Roadmap and project status](https://github.com/OptimumAF/LocalLore/issues/3) | Authoritative milestone tickets, task IDs, dependencies, acceptance criteria, status, and evidence |
| [Ticket workflow](docs/ISSUE_WORKFLOW.md) | Claim work, post verification/handoffs, revise tasks, and record owner acceptance |
| [Agent prompt](AGENT_PROMPT.md) | Paste into an implementation agent when implementation is authorized |
| [Agent rules](AGENTS.md) | Repository-wide instructions, authority boundaries, and evidence standards |
| [Product requirements](docs/PRODUCT_REQUIREMENTS.md) | User experience, scope, and non-goals |
| [Architecture](docs/ARCHITECTURE.md) | Component boundaries, turn lifecycle, and proposed stack |
| [Data model](docs/DATA_MODEL.md) | Canonical history, projections, epistemic state, and branch semantics |
| [Memory and retrieval](docs/MEMORY_AND_RETRIEVAL.md) | Context compilation, summaries, provenance, and bounded retrieval |
| [Model evaluation](docs/MODEL_EVALUATION.md) | Real-device experiments and model/runtime selection gates |
| [Evaluation and testing](docs/EVALUATION_AND_TESTING.md) | Consistency, crash, privacy, quality, and regression tests |
| [Privacy and threat model](docs/PRIVACY_AND_THREAT_MODEL.md) | Local-only contract, untrusted inputs, backups, and exports |
| [Governance](GOVERNANCE.md) | Community participation with founder-controlled upstream decisions |
| [Contributing](CONTRIBUTING.md) | Contributor workflow and review expectations |
| [Repository setup](docs/REPOSITORY_SETUP.md) | Publication and GitHub controls; not evidence that settings are enabled |
| [References](docs/REFERENCES.md) | Primary sources and verification notes |

## Run the host contract proof

The first implementation provides strict typed proposals, engine validation,
in-memory accepted history, observer-filtered contexts, branch fixtures and a
deterministic fake provider. With Python 3.9+ and Rust 1.93.1 installed:

```powershell
python scripts/check.py host
cargo run --locked -p locallore
```

The original Lantern Quay demo gives the player's sole potion to Mira, verifies
replay equality, and checks that the absent Sable did not observe the gift.
The host command does not implement disk saves or real inference. Read
[development instructions](docs/DEVELOPMENT.md), [contract v1](docs/DOMAIN_CONTRACT_V1.md),
and [host verification evidence](docs/IMPLEMENTATION_EVIDENCE.md). Official-source
[runtime preparation](docs/runtime/FEASIBILITY_2026-10-22.md) selects no backend;
physical-device measurements remain blocked.

A separate [development runtime spike](docs/runtime/spike/README.md) exercises
verified local model files through actual LiteRT-LM and llama.cpp on Windows
CPU. It adds no Android inference backend. Host compatibility, strict synthetic
proposal acceptance and process cleanup do not establish phone support or prose
quality; those gates remain pending.

The [isolated Android runtime experiment](docs/runtime/android/README.md) runs
both candidates and the existing Rust oracle on authorized emulators. It adds
no production inference dependency; physical-device and reliability gates remain
open, with failures retained in the dated results.

The [2026-10-25 admission reassessment](docs/native/EMULATOR_COMMIT_REASSESSMENT_VERIFICATION_2026-10-25.md)
corrects an unsupported 18 GiB host commit cutoff to an explicit 10 GiB project
budget for the unchanged 8 GiB emulator. Actual startup and 12 preflight checks
pass without stopping other emulators or changing system settings. Two original
1 GiB transfer controls pass; an alternate shell path fails its binary prerequisite
and is refused. A connected Samsung ARM64/4 KiB phone also passes nine actual
Rust JNI/SQLite tests with fake inference. These establish no new phone model
performance or playable-scene qualification.

The subsequent [Windows binary staging and scene run](docs/native/WINDOWS_BINARY_TRANSFER_VERIFICATION_2026-10-25.md)
reproduces the text-mode truncation mechanism and refuses the unsafe Windows
shell route. A fresh isolated receipt test build passes **122 app checks**:
full local model import, actual SDK Gift and literal Dialogue validated/committed
by Rust, inspector/invalid-action guards, and a new-process reopen of both
receipts without inference. This qualifies the current codec for that original
emulator fixture; phone model performance and production backend selection
remain pending. Historical failures are preserved.

The separate [physical-model harness](docs/native/PHYSICAL_MODEL_HARNESS_VERIFICATION_2026-10-25.md)
now builds the six guarded phone phases, with 488 JVM tests and a signed APK
pair audit passing. The selected USB phone was absent at the initial refresh;
these host/build checks establish no phone import or inference result.

Separate [Android model-storage receipt checks](docs/native/RECEIPT_FRESH_TARGET_VERIFICATION_2026-10-24.md)
passed four methods on a fresh isolated emulator, including cancellation and
owned process-death recovery, using a tiny synthetic file. Existing-target
staging headroom remains held. An explicit debug-only
[receipt-backed setup route](docs/native/RECEIPT_SETUP_FAILURE_TRACE_VERIFICATION_2026-10-24.md)
passes three initial synthetic setup methods and a separate-process reopen on a
fresh emulator, with all44 proof checks and owned cleanup verified. Earlier
START-only and READY-timeout attempts remain documented; their causes are unknown.
The positive run emitted no failure status. A separate
[controlled failing test](docs/native/RECEIPT_SETUP_FAILURE_TRANSPORT_VERIFICATION_2026-10-24.md)
delivered the bounded record and preserved its original error; it does not
diagnose the earlier timeout.
The earlier [real-candidate probe](docs/native/RECEIPT_REAL_CANDIDATE_VERIFICATION_2026-10-24.md)
is compiled and host-tested; its fresh8 GiB emulator preflight verified tiny
local staging and capacity. The owner has now authorized the new test-app
destination. The [authorized execution](docs/native/RECEIPT_REAL_EXECUTION_VERIFICATION_2026-10-24.md)
records the earlier successful full-model receipt import after a tested bounded I/O
correction. Its PLAY attempt stopped at the inference-ownership fence before
an accepted gift or restart. The
[earlier partial result](docs/native/MODEL_RECEIPT_ANDROID_VERIFICATION_2026-10-24.md)
is preserved. [Closed worker-stage observations](docs/native/LITERT_WORKER_TRACE_CONTRACT.md)
expose no prompts or private errors. A separately admitted
[C-root follow-up](docs/native/RECEIPT_C_ROOT_EXECUTION_VERIFICATION_2026-10-25.md)
passes full import and records a first SDK terminal/close observation before a
second conversation attempt lacks a return. The subsequent
[role-aware timed run](docs/native/LITERT_WORKER_TIMING_VERIFICATION_2026-10-25.md)
passes import and observes42.175s from director send to DONE; narration starts
59.580s after trace creation near the60s turn deadline and PLAY fails its ownership fence. This does
not establish a long second-creation hang. A separately admitted
[fresh four-core run](docs/native/RECEIPT_FOUR_CORE_VERIFICATION_2026-10-25.md)
now passes 56 protocol checks: full local model import, one actual SDK gift
validated/committed by Rust, and a new-process reopen of the unchanged receipt
without inference. This is a synthetic emulator proof; phone, sustained-use,
DocumentsUI and performance qualification remain open. Earlier failures are retained.
The subsequent [real cancellation/recovery control](docs/native/RECEIPT_REAL_CANCELLATION_VERIFICATION_2026-10-25.md)
passes 82 checks across five emulator methods. It verifies the Main-thread
gateway API's actual SDK cancellation with unchanged canon, then a new-process
gift and no-inference reopen. Cancellation latency and broader phone
qualification remain open.
The [real Compose control](docs/native/RECEIPT_COMPOSE_CANCELLATION_VERIFICATION_2026-10-25.md)
passes 95 checks across five fresh-emulator methods: actual New story/Send/Cancel,
unchanged cancelled canon, a real recovery gift and another-process visible
reopen of the same receipt without inference. Stable accepted-message IDs keep
transcript checks distinct from retained draft text. The initial visibility
failure is preserved; its discarded cause remains unproven. Whole-test timings
do not measure cancellation latency or qualify physical-phone performance.
The [ordinary setup route](docs/native/RECEIPT_ORDINARY_ROUTE_VERIFICATION_2026-10-25.md)
now passes the actual setup READY/Start transition into `LiteRtPlayActivity` and
one real, Rust-committed gift on a fresh emulator: 56 qualified checks including
preflight/import. Its later inspector/dialogue method fails inside the director
send wrapper; no Dialogue receipt or ordinary-route reopen is qualified. The
retained trace does not identify the discarded exception or prove SDK async-call
entry. The next gate is a bounded observation separating argument construction
from SDK invocation, while preserving quarantine and the existing deadlines.
The [portable Dialogue follow-up](docs/native/LITERT_SEND_BOUNDARY_VERIFICATION_2026-10-25.md)
replaces a known unsupported schema keyword with bounded choices covering every
permitted audience set. Its fresh ordinary Start/gift passes again. Dialogue now
returns from the public SDK call and receives 21 message callbacks before an
asynchronous error; no accepted Dialogue or ordinary-route reopen is qualified.
The new privacy-safe send record works on the actual failure path. The async
error's cause remains unknown; all owned processes stopped and evidence is sealed.
The [closed callback follow-up](docs/native/LITERT_CALLBACK_VERIFICATION_2026-10-25.md)
again passes import and the ordinary Start/gift. Its actual failure record shows
one SDK JNI-category error after 21 accepted chunks/61 UTF-8 bytes; configured
request sizes are recorded without text. These are not token counts or an error
diagnosis. Dialogue and ordinary-route reopen remain unqualified; all owned
processes stopped and evidence is sealed. Safe native-status retention is the
next investigation, with the existing privacy and ownership fences preserved.
The [wrapper-declared status follow-up](docs/native/LITERT_STATUS_VERIFICATION_2026-10-25.md)
tests a receipt-only bounded prefix bridge: the wrapper declares code13/INTERNAL on
the actual Dialogue failure, after 15 validated chunks/58 UTF-8 bytes. It retains
no private error payload and grants no resource or gameplay authority. Import
and the real ordinary gift pass again; Dialogue and ordinary restart remain
unqualified. A host grammar oracle is the next experiment; the cause is unproven.

The [format and tokenizer follow-up](docs/native/SDK_FORMAT_TOKENIZER_VERIFICATION_2026-10-25.md)
records the actual prepared REGEX argument on a fresh Dialogue failure. Import
and the real Rust-committed gift pass again; Dialogue and ordinary restart remain
unqualified. The selected SentencePiece vocabulary has no raw ASCII-space pieces.
Native controls retain every original sample and expose representation/callback
limits; they do not establish the SDK failure's cause. All owned emulator
processes are stopped, and earlier failures remain preserved.

The [JSON spelling controls](docs/native/JSON_SPELLING_VERIFICATION_2026-10-25.md)
preserve decoded speech while allowing bounded equivalent space/Unicode escapes.
Rust, JVM and native controls pass their stated scopes; both fresh attempts
stop during model copy before SDK execution. A bounded host trace identifies a
client timeout with a partial host read on the second attempt. Import, corrected
Dialogue and restart remain unqualified.

The [original synthetic transfer probe](docs/native/RECEIPT_TRANSFER_PROBE_VERIFICATION_2026-10-25.md)
adds fixed local copy controls and a Windows commit-capacity guard. Its host
checks pass; the first emulator exits before preflight for insufficient commit
headroom. No transport speedup or new inference result is qualified.

An opt-in [current Rust play probe](docs/runtime/android/PLAY_PROTOCOL.md) connects
the isolated SDK to guarded free-text preparation and durable commit. Its
[verification](docs/runtime/android/PLAY_VERIFICATION_2026-10-23.md) establishes
host/build and missing-model cleanup checks; that separate probe's real-generation
qualification remains pending.

## Run the Android engine demo

The minimal Compose app calls the actual Rust engine through bounded JNI. It
supports pending, cancel, failure, retry and reset with fake inference and no account.
The app saves accepted turns in its private SQLite workspace and offers a saved-story
library and resume. From the repository root, with Python 3.9+,
Java 17 and Android
SDK 36, NDK 29.0.14206865 and both Rust Android targets installed:

```powershell
python scripts/check.py android
```

The **Write a turn** composer now sends Action/Dialogue input through Rust's
guarded play-v2 flow using an explicitly scripted fixture, with no language model.
**Potion example** fills a draft; **Send** proposes the gift for engine validation.
Dialogue records the player's literal statement without establishing world truth.
Cancellation, exact-key recovery and saved-story reopen were exercised on both
test emulators. This is input plumbing, not the real-backend/reference-phone demo.
See [verification and limitations](docs/native/ANDROID_INPUT_VERIFICATION_2026-10-23.md).

See [Android build and sample instructions](apps/android/README.md) and
[dated native/emulator verification](docs/native/VERIFICATION_2026-10-22.md).
The [durable-app FFI follow-up](docs/native/APP_DEVICE_VERIFICATION_2026-10-22.md)
records current production-transport cancellation, disposal and process-restart checks.
The [shared check runner/CI instructions](docs/ci/CHECKS.md) document offline
mode, prerequisites and separate authorized emulator commands. Build/static
checks do not establish hosted execution or device qualification.

**Timelines** selects existing validated branches, including their inherited
accepted transcript and independent progress. Gameplay and lineage checks remain
in Rust. See the [catalog contract](docs/native/TIMELINE_CATALOG_CONTRACT.md).
Use **Delete timeline** on a nonroot timeline to retire it while preserving
required original ancestry for retained children. See the
[retention contract](docs/native/PARENT_RETENTION_CONTRACT.md).

**Local diagnostics** previews a bounded memory-only log of timing/error enums;
explicit export writes exactly the reviewed JSON through the system picker.
Exports are plaintext and their selected provider may sync them. See
[diagnostic verification and limits](docs/diagnostics/VERIFICATION_2026-10-22.md).

**Story archive** adds explicit full-private export/import previews through the
system document picker. The shared Rust Store validates and replays every import
before committing; existing IDs conflict and accepted history remains authoritative.
See [Android archive checks and limits](docs/native/ANDROID_ARCHIVE_VERIFICATION_2026-10-23.md).
This partial adapter is under review; it does not establish cross-device or model support.

**Delete story** previews every timeline and removes the story atomically through
the shared Store, with explicit confirmation and native session invalidation.
An empty library stays empty until **New story**. This whole-story slice is under
review; forensic erasure is not provided. Individual timeline retirement uses
the separate preview described above. See
[deletion verification and limits](docs/native/STORY_DELETION_VERIFICATION_2026-10-23.md).

## Initial technical direction

The [finite-schema SDK correction](docs/native/LLGUIDANCE_LITERAL_VERIFICATION_2026-10-25.md)
uses exact public regex constraints for supported finite schemas. Actual Kotlin
output passed215 native byte-mask cases, and both Android variants passed host
tests and package audits. This addresses a reproduced escaped-literal compiler
tail omission; it does not establish the cause of earlier SDK errors or qualify
the full real-model scene. The [fresh Android follow-up](docs/native/LLGUIDANCE_LITERAL_VERIFICATION_2026-10-25.md#second-fresh-attempt-import-and-real-gift-pass-dialogue-still-fails)
passes full receipt import and one ordinary Rust-committed SDK gift. Dialogue
still reports INTERNAL13, so its restart check remains unrun. The actual SDK
format selection and model-tokenizer failure need further investigation.

The [isolated LLGuidance development oracle](docs/native/LLGUIDANCE_ORACLE_PROTOCOL.md)
exports actual engine Dialogue schemas and checks their exact bytes with a
pinned host compiler. It uses original synthetic fixtures and no model or SDK;
its result does not qualify real inference or a phone.

The [shared SQLite owner](docs/storage/README.md) provides scoped seed storage,
atomic root-branch turns and validated save/resume with exact durable retries.
Run `cargo run -p locallore-storage --example durable_smoke --locked --offline -- --directory target/my-fresh-durability-proof`
for a synthetic potion-spend/reopen/retry/backup proof; the directory must be new.
Both Compose and desktop now use this owner through the shared
[native workspace adapter](docs/storage/APP_INTEGRATION.md). Each application
keeps its own local database; this does not sync saves between devices. No model is needed;
Android cross-build evidence is separate from actual device execution/support.

The [desktop Play/Story Lab shell](apps/desktop/README.md) adds a native Windows
window over the same Rust engine, with typed fixture actions, finalized receipts,
fake inference, durable sessions and explicit spoiler-bearing inspection.
[D02 verification](docs/desktop/D02_VERIFICATION_2026-10-22.md) records native IPC,
app-only rendering and compatibility checks. [ADR-0006](docs/adr/0006-desktop-host.md)
records the Tauri choice.
See [desktop epic #21](https://github.com/OptimumAF/LocalLore/issues/21) for the
staged scope and current qualification; the D02 record describes its original
fixture gate.

The [authoring generation admission checks](docs/desktop/D04_AUTHORING_GENERATION_ADMISSION_VERIFICATION_2026-10-30.md)
verify that the native routing leaves cancellation/status available during shared
authoring generation. This code prerequisite does not enable original-story
creation or qualify author-role inference.

The [experimental Author worker code checks](docs/desktop/D04_AUTHOR_WORKER_CODE_VERIFICATION_2026-10-31.md)
pass90 independent validator cases and syntax-check both worker modes. The new
profile remains unqualified and unconsumed; no worker/model/app was launched,
and production Author access remains disabled.

The [scripted selected-scene Rust gate](docs/desktop/D07_SELECTED_SCENE_V4_SHARED_QUALIFICATION_2026-10-29.md)
adds isolated Protocol4 selected-turn runs, durable resume and observer-filtered
reads through the existing engine/Store. The [desktop selected-scene qualification](docs/desktop/D07_SELECTED_SCENE_DESKTOP_QUALIFICATION_2026-10-29.md)
adds Story Lab controls and verifies scripted native IPC, rendering and cold
restart in an isolated workspace. It uses fake inference. Native-model selected
Protocol4 execution and story-quality acceptance remain unavailable.

The proposed first target is Android, with a Kotlin/Jetpack Compose interface, a portable Rust story engine, and SQLite persistence. One locally loaded model initially performs director, narrator, and archivist roles sequentially. A narrow inference interface allows backend replacement without committing to multiple production integrations.

These are starting decisions subject to feasibility work and recorded architecture decisions. No specific phone, RAM capacity, model speed, minimum operating-system version, or production inference backend is confirmed. Android-first is an execution proposal, not a permanent exclusion of iOS.

## Community and control

Community members are welcome to propose features, submit patches, review designs, write stories they have rights to share, and contribute reproducible device benchmarks. **Avery Fernandez (`@OptimumAF`) is the sole initial owner and final decision-maker for the official project.** No contribution count, vote, automated agent, or reviewer score grants merge, administrative, or release authority.

Avery controls the official repository and releases. Users and fork maintainers keep the license rights granted for the revision they use. Earlier Apache-2.0 grants remain in force.

## License and provenance

First-party code and documentation are source-available under [PolyForm Noncommercial 1.0.0](LICENSE). Players and contributors can install, run, build and modify LocalLore for noncommercial purposes. Commercial software use requires the owner's written permission. Earlier versions retain their [Apache-2.0 license](LICENSE-APACHE-2.0.txt).

Creators own their original stories and may share free stories under the [commercial and creator terms](COMMERCIAL_AND_CREATOR_TERMS.md). Those terms reserve a route for paid stories through a future LocalLore marketplace. That marketplace and its creator agreement are pending. Selling a story for use with LocalLore through another route requires separate written permission from the licensor.

Copyright 2026 Avery Fernandez. Third-party models, runtimes, artwork and imported stories retain their own licenses. Source checkouts exclude model weights. The free Windows edition bundles Qwen with its publisher notices. See the [licensing policy](docs/LICENSING.md).

This is an independent project. Do not copy proprietary app code, prompts, branding, datasets, or paid story content. Similarity in product category is not permission to reuse another product's materials.

## First implementation objective

Prove a small local scene in which a player can give their last potion to a character, the item remains spent after restarting, the character remembers the act, and an unwitnessed NPC does not acquire that knowledge. Do not build a large interface around an unmeasured model first.
