# Player agency, memory and progression

**Status: proposed design (M13.03 supporting, #554, under #551). Nothing here is implemented, measured or verified.** It extends [DOMAIN_CONTRACT_V1](../DOMAIN_CONTRACT_V1.md), [MEMORY_AND_RETRIEVAL](../MEMORY_AND_RETRIEVAL.md) and [DATA_MODEL](../DATA_MODEL.md) and does not relax any AGENTS.md invariant. It does not describe any other product's internals; "freedom" below is the owner's stated target.

## Goal

A player can speak as their character, act, recruit someone, leave a scene, introduce a plausible detail, or decide a different problem matters more, and the story follows. The test: do something neither the author nor the developer anticipated, and find tomorrow that it still matters. Memory and progression must make that visible, not just true in the database.

## The tension to resolve

Players want to say "I have a key from my old job." Invariants 4-5 say a player message is intent or dialogue and does not establish arbitrary history, and v1 has no temporary-entity creation. Freedom therefore cannot mean "the message becomes fact". It means **every player contribution gets an honest, typed outcome**, and most outcomes keep the story moving.

## 1. Intent kinds (the trusted app constructs these)

Speak, Act, Leave/Travel, Ask-for-judgment (an NPC decides for themselves), Introduce-detail, Pivot-goal, Out-of-story direction (to the narrator or UI), and Author correction (separate and explicit).

Free text is classified by the director into a *proposed* kind. Ambiguity that is cheap to resolve is resolved in fiction; an irreversible one asks one focused question. The model never authorizes its own interpretation (v1).

## 2. Outcomes for an Introduce-detail or unscripted Act

Each proposal gets exactly one recorded outcome, shown to the player in plain words:

| Outcome | Meaning | Record created |
|---|---|---|
| Accepted | Plausible under current rules and state; engine validates | accepted event; new state or entity within a bounded **player-detail budget** |
| Accepted with cost | Possible but has a visible consequence | event plus resource, relationship or thread change |
| Claimed | Not checkable now ("I'm the heir") | a **claim** attributed to the player's character; believers and doubters tracked per NPC |
| Attempted | Outcome depends on the world | attempt event; the world's response decides |
| Reinterpreted | Nearest coherent reading, shown to the player first | only the confirmed reading |
| Declined in fiction | Violates a hard rule (unlearned ability, dead actor, no co-location) | no state change; an in-world reason; never a silent drop |

Hard rules stay hard (abilities need acquisition events; items have one owner). Detail acceptance uses **tiered authority**: scene-local color is cheap; a detail that grants power or money, or rewrites a character's past, is a claim or an attempt, never an automatic fact.

## 3. Memory the player can feel

Add to the existing layers a **player-contribution trail**: each accepted or claimed player idea becomes an open thread with an owner, a status and the NPCs who know it. The return screen and an on-demand panel show:

- **What the story remembered** from your last session, each line linking to its supporting accepted events ("why does the story think this?").
- **Open because of you**: threads and promises your choices created, separate from the author's.
- **Who knows what you did** (witness-bounded; no secret leaks).
- **Your decision**: the one pending choice that is yours, with the draft preserved.

Retrieval additions: pin unresolved player-created threads regardless of age; always include the latest player-contribution events for the speakers present; record what was omitted (existing rule) so a missed callback is diagnosable as retrieval or model failure.

Cold-restart rule: the recap is built from accepted events and the thread list only. It cannot invent facts or clear obligations.

## 4. Progression

Progression is **earned through accepted events** and is visible and bounded:

- Abilities, injuries, items, affiliations and goals work as in v1, each with provenance.
- **Standing**: directed per-NPC relationship facets (trust, respect, obligation) change only through cited events.
- **Reputation by observer**: what a faction or witness set believes you did, kept separate from truth.
- **Milestones**: named story-level changes (a goal achieved, a bridge burned) recorded as events and shown in the player's record, never a numeric reward granted by the model.

Starter-story authors declare which axes their story uses (narrative, progression, relationships) in the package metadata (#553). The rules a model may propose against are declared content, not model invention.

## 5. Player control surfaces (out of story)

Regenerate a reply, stop, rewind to a prior turn on a **new branch**, edit a reply as a labeled author correction with an impact preview, and redirect the narrator ("less combat, more dialogue") as a *tone or pacing hint* that is never canon. All use the existing branch and correction flow and appear in the record.

## 6. Invariant check

| Invariant | How this design complies |
|---|---|
| 1 LLM untrusted | Outcomes are engine-validated proposals |
| 3 Scope before retrieval | The contribution trail is branch- and observer-filtered before use |
| 4 Record types | Claim, fact and belief stay distinct; the Claimed outcome exists for this |
| 5 Player intent | No ability or history is granted by wording |
| 6 Narrator limits | The narrator only elaborates accepted outcomes |
| 7 Atomic turns | A contribution and its outcome commit with the turn |
| 8 Replay | Outcomes are stored; replay calls no model |
| 9, 12 Local and private | No telemetry; no private story text in diagnostics |

## 7. Open decisions (owner)

Player-detail budget size and tiers; whether Reinterpreted always confirms or only on risk; how prominent the visible record is (return screen or on demand); how stories can forbid Introduce-detail.

## 8. Focused play checks (no broad suite)

1. Invent a plausible detail: it is Accepted, Claimed or Declined with an honest reason, never silently ignored.
2. Say "I'm the heir": it is stored as a claim; one NPC believes it, one doubts it.
3. Ask an NPC to act on their own judgment: they decide, and it is attributed to them.
4. Abandon the author's problem for another: the new goal becomes an open thread.
5. Close the app and reopen the next day: the recap lists what changed because of you, and the pending decision and draft are intact.
6. Ask "why does the story think this?": supporting accepted events appear, with no hidden reasoning.

## 9. Implementation boundary

Docs only. Wiring belongs to whoever owns the play branch (currently the Codex thread on `review/firstlight-*`), as small vertical slices played through ordinary Send with the bundled local model. Any new domain command or schema change goes to the domain contract owners first.
