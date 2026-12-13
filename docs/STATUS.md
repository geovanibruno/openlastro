# Current status

## Milestone

Workspace foundation for 0.1.0. Decisions D01–D15 accepted on 2026-12-13. One dedicated database per active system. No intermediate releases.

## Delivered in this working tree

- Project instructions, contribution guide, MIT-0 license and security guidance.
- Vision, requirements, architecture, roadmap and development workflow.
- Six [decision records](ARCHITECTURE.md#accepted-decisions) covering fifteen accepted decisions.
- [Relational model](DATA-MODEL.md) reviewed, including retirement and declared indexes. Compact planning contracts remain a proposal.

- Five Rust crates and a three-platform CI definition with a PostgreSQL 17 job.
- Initial name validation and typed table planning tests for categories and duplicate fields.
- Destination identity and deployment marker DDL with a rollback test.

- Catalog installation and client registries with deferred subtype validation. No administrator privileges are assigned yet.

## Next task

Verify the registry CI job. Add credential verifiers, actions, positive grants and bootstrap audit, then implement the transactional bootstrap service. Keep secrets out of logs. Extend the bootstrap-only kind checks and deferred triggers when introducing groups and systems.

## Verification and limitations

Local checks cover staged whitespace, Markdown paths and fences. Rust and PostgreSQL were unavailable on the initial Windows host. GitHub Actions run 49173670028 passed formatting, Clippy, three Rust tests and release builds on Linux, macOS and Windows, plus PostgreSQL 17 destination checks. The registry follows in a separate change. No release is available. CLI and server exit with a development message. The planner has no JSON transport, authorization or persistent plans yet. The SQL fixture tests constraints only. Concurrent claims, migration tracking and recovery remain unverified.

## Deferred questions

History policy configuration, generic evidence enforcement and evidence storage remain open. See [D06 and D07](adr/0004-history.md).
