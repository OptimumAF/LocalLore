# Relicensing proposal: noncommercial source terms with founder-controlled commercial rights

**Status: proposal for owner review (M13.01, #552). Not adopted. No `LICENSE`, `NOTICE`, header or contributor term has been changed.** This is an engineering analysis, not legal advice; a qualified lawyer should review the license choice, the creator agreement and the trademark position before adoption. Per [LICENSING.md](../LICENSING.md), a license change needs an owner-approved proposal and a review of contributor and third-party rights.

## Owner direction (recorded on #552 and #551)

Keep the repository public for noncommercial installation, use, modification and contributions. Reserve commercial redistribution of future first-party engine versions to the owner. Independent creators keep the right to sell their own stories. Existing Apache-2.0 grants and third-party licenses stay in force.

## Facts as of 2026-11-30

- The repository is Apache-2.0 and public. At inspection: 0 forks, 0 stars, no releases. Clones and downloads are not countable, so "nobody has a copy" is not established.
- All 400 PRs are by the owner. History shows two author identities, both the owner's. On this evidence the owner appears to be the sole copyright holder of first-party code. This should be confirmed (including any code copied from elsewhere).
- Some material is AI-assisted. Its copyright status is uncertain and should not be assumed to be ownable in the usual way. See [LICENSING.md](../LICENSING.md).
- Third-party code, tools and model weights keep their own licenses. Nothing in a new first-party license changes them.
- There is no contributor agreement today.

## What cannot change

Anyone who received a copy under Apache-2.0 keeps that grant for that copy. It cannot be revoked. Relicensing applies to versions published from the effective commit onward. Earlier tags and commits remain available under Apache-2.0.

## Options

| Option | Fit to the direction | Notes |
|---|---|---|
| **PolyForm Noncommercial 1.0.0** | Closest: permits noncommercial use, modification and distribution; commercial use needs separate permission | Source-available, not OSI open source. Owner issues commercial permission separately. "Noncommercial" has gray areas (e.g. nonprofit vs hobby). |
| Functional Source License (FSL, converts to Apache or MIT after two years) | Partial: restricts only *competing* commercial use, so broader permitted use than requested | Gives a later open-source conversion, which may not be wanted. |
| Business Source License 1.1 | Partial: custom "additional use grant", converts on a set date | Flexible but needs careful parameters and explanation. |
| AGPL-3.0 plus commercial license | Different: allows commercial use if source is shared | Open source; does not reserve commercial rights as requested. |
| Keep Apache-2.0 for engine, protect only content and trademark | Does not reserve engine commercial rights | Simplest; relies on brand and content for control. |

**Recommendation:** PolyForm Noncommercial 1.0.0 for first-party source from a named effective commit, pending lawyer review. Re-evaluate FSL if a later open conversion becomes attractive.

## Proposed structure

1. **Source license:** PolyForm Noncommercial for first-party code and docs from the effective commit. Apache-2.0 text retained for earlier tags.
2. **Official distribution:** the Steam build ships under the owner's own end-user terms; the source license and the shipped-game terms are separate documents.
3. **Creator permission:** a short written grant allowing creators to publish and sell their own stories commercially, with creator ownership retained, aligned with #553, #555 and #558.
4. **Story content:** each official story carries its own content license, separate from the engine license.
5. **Contributions:** before accepting any outside PR, adopt a contributor license agreement (or DCO plus an inbound grant permitting relicensing) so the owner can keep dual-licensing.
6. **Trademark:** "LocalLore" is a working name, not cleared. Clear it, and publish a short trademark policy so forks cannot present as official.

## Transition steps (each a separate owner-approved change)

1. Lawyer review of license choice, creator agreement and trademark.
2. Confirm sole authorship and inventory third-party and AI-assisted material.
3. Adopt the contributor agreement and update `CONTRIBUTING.md`.
4. Tag the last Apache-2.0 commit; update `LICENSE`, `NOTICE`, SPDX headers, README and `LICENSING.md` in one change; state the effective commit.
5. Publish the creator permission and the official end-user terms.
6. Re-check dependency and model license compatibility using the existing catalog.
7. Announce the change plainly: what stays Apache-2.0, what is new, and what players and creators may do.

## Related cleanup (separate, owner decision)

Tracked files contain local Windows paths (`C:/Users/...`) and git history contains a personal email address. Removing them from history would require a rewrite and is not proposed here; tidying current files is optional.

## Open questions for the owner

Which option; whether a later open-source conversion is wanted; the effective date; who may grant commercial permission; the contributor agreement form; the trademark route.
