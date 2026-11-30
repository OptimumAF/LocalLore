# Licensing and contribution provenance

## First-party project material

**License change (owner-approved 2026-11-30, #552).** From the commit that adopted this change, first-party code and documentation are under the [PolyForm Noncommercial License 1.0.0](../LICENSE), with commercial rights reserved to the owner under [COMMERCIAL_AND_CREATOR_TERMS.md](../COMMERCIAL_AND_CREATOR_TERMS.md). Commits and tags before that commit remain available under the Apache License 2.0 ([LICENSE-APACHE-2.0.txt](../LICENSE-APACHE-2.0.txt)), and that grant is not withdrawn. This is source-available, not an OSI open-source license; do not describe it as open source. The owner appears to be the sole copyright holder of first-party code at the time of the change (all pull requests to date are the owner's); AI-assisted material has uncertain copyright status. This is not legal advice and has not had lawyer review.

Existing `SPDX-License-Identifier: Apache-2.0` headers and the crate/package `license` fields were not rewritten in the adopting change, to avoid conflicts across active branches and to avoid breaking the desktop license audit. They are superseded by the repository `LICENSE` for versions from the adopting commit onward, and a mechanical header and metadata sweep is a tracked follow-up on #552.

## Third-party material

Models, tokenizers, runtimes, assets, sample stories, and datasets retain their own applicable licenses. The application's license does not relicense an imported model. No weights or third-party story catalog are bundled in this starter package.

For every distributed dependency/artifact, record publisher/source, exact revision/hash, license identifier and text/notice location, redistribution obligations, modifications/conversion provenance, and distribution decision. A permissively licensed upstream model does not excuse an unverified third-party conversion or omitted notice. Prefer a baseline that can be built and used with open, redistributable dependencies; optional proprietary accelerators cannot be the only usable path.

Do not equate 'open weights' with a universal guarantee that a model meets every open-source definition or usage requirement. Verify each artifact at the time of selection. The research shortlist is not an approved redistribution inventory.

The Windows developer packager has a versioned, exact selected-dependency
[notice/source catalog](../licenses/desktop/catalog-v1.json). Its
[scoped audit evidence](desktop/D09_LICENSE_AUDIT_2026-10-23.md) distinguishes
mechanical material coverage from independent review and distribution approval.
The legacy `license_audit_complete` flag remains false. Included upstream MPL
source archives are public dependency source, separate from user stories and
model weights; the package still contains no weights. This implements inventory
checks under the policy above and does not change any applicable license.

The additive [MSVC notice/provenance record](desktop/D09_MSVC_NOTICE_ADDENDUM_2026-10-23.md)
separates STL header/template notices, embedded native CRT startup material and
external runtime DLL prerequisites. It preserves the original audit evidence and
keeps independent review and distribution approval pending.

The separate [embedded JSON header attribution correction](desktop/D09_JSON_NOTICE_CORRECTION_2026-10-23.md)
records a failed actual-collector review regression, its focused resource fix and
the conditional applicability of notices retained from the pinned header.

## Contributions and generated material

Contributors submit only material they have rights to contribute, under the repository license, and grant the owner the additional rights in `CONTRIBUTING.md`. There is no copyright assignment. Material AI assistance should be disclosed; it does not remove responsibility for provenance and review.

Use original synthetic fixtures. Do not copy another app's proprietary prompts, paid stories, branding, screenshots, or code into this project. Do not assert that all generated story output is copyrightable or automatically owned by the project; user-content/export terms need their own clear policy before release.

## Future changes

License changes require an owner-approved proposal and review of contributor/third-party rights. A governance vote or administrator permission alone does not establish legal permission to relicense others' contributions. Keep original notices and attribution when required.
