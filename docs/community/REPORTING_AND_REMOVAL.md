# Reporting, review, removal and appeal

**Status: proposed (M13.12, #556). Not implemented; no report action, review queue or removal behavior has been built or verified.** This is the contract the implementation must meet before open publishing.

## Reporting a listing
A player can report a listing from its page. A report identifies the **title and version** and one problem category: broken or won't start, wrong or misleading listing, rights/copyright, unsafe or prohibited content, other. A free-text note is optional.

## Privacy contract
- A report sends only: title ID, version, category and the player's note.
- It never uploads prompts, transcripts, saves, unpublished drafts, local paths or credentials automatically.
- A diagnostic attachment is optional. The player sees exactly what would be sent, can remove parts, and chooses whether to send it. The default is to send none.
- Reporting needs no LocalLore account. Where Steam's own reporting is used, Steam's privacy terms apply and the player is told.

## Review
The owner (or a delegate the owner names) triages reports. For each: confirm the title/version, check the listing against [CONTENT_AND_RIGHTS_RULES.md](CONTENT_AND_RIGHTS_RULES.md), then choose: no action, ask the creator to fix, delist pending fix, or remove. The decision and reason are recorded privately and summarized to the creator.

## Removal and broken listings
- A removed, broken or incompatible listing is labeled as such, not silently hidden from people who own it.
- A player's private campaign history is never deleted by a removal. Where the story needs its package to continue, the player is told what still works and what does not.
- Access, support and refund consequences follow the applicable Steam and store terms; this document makes no refund promise.

## Appeals and contact
A creator can appeal a removal by contacting the project (contact path to be published with the release docs, #563). The owner reviews the appeal and replies with a reason.

## Verification still needed
Report and removal behavior on test content, Steam-side alignment, and observation of a player reporting a broken story without disclosing private data.
