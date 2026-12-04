# Contributing

Thank you for helping build LocalLore. Check the [roadmap and status ticket #3](https://github.com/OptimumAF/LocalLore/issues/3) and accepted PRs for current capabilities and verified development instructions. Do not interpret an open ticket as implemented functionality.

## Pick a small, useful change

Browse the [good first issues](https://github.com/OptimumAF/LocalLore/issues?q=is%3Aissue%20is%3Aopen%20label%3A%22good%20first%20issue%22) for a bounded change. Look for a clear scope and a way to verify the result before claiming it. Use invented examples and public source when sharing evidence.

Read the [README](README.md), [governance policy](GOVERNANCE.md), [agent instructions](AGENTS.md), and [ticket workflow](docs/ISSUE_WORKFLOW.md). Check the relevant milestone ticket and recent claims before editing. Reference the ticket and stable task ID in your claim, along with the branch and files you plan to change. For substantial work, open a proposal and use the [ADR template](docs/adr/0000-template.md) to describe options, risks, and verification. The [code of conduct](CODE_OF_CONDUCT.md) explains participation and how to raise concerns.

Community reviews and reproducible device measurements are useful even without code contributions.

Use a fork and a feature branch. Do not request administrator access to make a normal contribution. No contributor gets merge or release rights automatically. The owner makes final upstream decisions.

## Pull-request expectations

Explain the problem and solution, reference ticket numbers and stable task IDs, include tests and exact results, and describe risks and limitations. Post verification and a PR link on each affected ticket; update user-facing docs and migration notes where needed. Use `Refs #N (Mxx.yy)` for partial milestone work so the PR does not auto-close the whole milestone. A screenshot is useful for UI work but not proof of persistence or inference correctness. Clearly distinguish fake-provider, emulator, desktop, and physical-device results.

Keep changes narrowly scoped. Shared event schemas, migrations, runtime APIs, and security promises need design review before parallel implementations depend on them. Do not add a cloud dependency, hosted telemetry, heavyweight framework, or model weight file merely to make a demo easier.

## Licensing and provenance

Only submit material you have the right to contribute. By submitting a contribution you keep your copyright and grant the project owner (Avery Fernandez) a perpetual, worldwide, irrevocable, royalty-free license to use, modify, distribute, sublicense and relicense it, including commercially and under other terms, and you license it to everyone else under the repository license ([PolyForm Noncommercial 1.0.0](LICENSE)). You confirm the contribution is yours to give. If you cannot agree, do not submit it. Identify copied/adapted material and preserve required notices. Third-party assets, weights, and datasets need independent license review. Do not copy proprietary prompts, paid stories, copyrighted character packs without permission, or another product's code.

AI assistance is allowed. You are responsible for understanding, testing, licensing, and maintaining your submission. State material AI assistance in the PR and never use an AI review score as a substitute for evidence or human approval. Do not upload real player data to a hosted coding or evaluation service.

## Privacy-safe reporting

Use synthetic minimal examples by default. Never attach private saves, raw personal chats, model access tokens, device serials, signing keys, or full diagnostic archives. A safe benchmark report records the device model and memory tier without unique identifiers. Follow `SECURITY.md` for vulnerabilities; do not file exploit details publicly when private reporting is available.

## Definition of ready for owner review

The task is scoped; acceptance criteria are addressed; relevant tests were run; remaining gaps are stated; affected docs and ticket evidence are updated; dependency/license impacts are disclosed; and the branch does not include unrelated generated files. Passing checks permits review, not automatic merge. Do not check a ticket task as done until accepted and verified; close a milestone only after its full exit gate is accepted.
