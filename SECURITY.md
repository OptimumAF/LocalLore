# Security policy

## Current status

The Windows x64 player is in private release testing. For a candidate report, identify the commit, package hash or Steam Build ID and describe whether you used the standalone or Steam edition. The [release roadmap](https://github.com/OptimumAF/LocalLore/issues/551) tracks release status and qualification. A full independent security audit remains open.

## Reporting

Private vulnerability reporting was enabled and verified on 2026-10-22. Use the official repository's **Security → Advisories → Report a vulnerability** action. See [dated setup evidence](https://github.com/OptimumAF/LocalLore/issues/2). This channel is for vulnerabilities; conduct concerns follow `CODE_OF_CONDUCT.md`.

If that private action is not available, open a minimal issue asking the owner to establish a private reporting channel. Do not include exploit instructions, credentials, private saves, or affected users' information in the public issue. Do not send sensitive reports to an invented email address. The project makes no response-time guarantee during private testing.

A useful private report contains affected version/commit, a synthetic reproduction, expected versus actual behavior, impact, and relevant platform/runtime/model versions. Redact all personal content and unique device identifiers.

## Security priorities

Protect story data, local exports, native model parsers, import archives, repository automation, and release/signing credentials. Treat imported packs, model outputs, files, and retrieval content as untrusted. No model-generated command may invoke arbitrary code or access the filesystem/network. Validate archive paths and limits before extracting; reject executable story packs.

Models do not provide a security boundary. Prompt instructions supplement capability restrictions and validation; they do not replace them. Do not claim local inference protects against a compromised OS, a networked keyboard, a user-selected cloud export destination, or every operating-system backup behavior.

See `docs/PRIVACY_AND_THREAT_MODEL.md` and `docs/EVALUATION_AND_TESTING.md` for implementation requirements. Before a release, maintainers must declare supported versions, assess dependencies, define an update path, and verify the private reporting channel.
