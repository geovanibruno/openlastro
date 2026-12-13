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

## Next task

Verify the [development checks](DEVELOPMENT.md) on a connected checkout. Then implement the catalog installation registry and bootstrap client with transactional subtype checks. Test invalid parentage, duplicate bootstrap and rollback before adding credentials and grants.

## Verification and limitations

Local checks cover staged whitespace, Markdown paths and fences. Rust and PostgreSQL were unavailable on the initial Windows host. Check the branch CI results before merging. No release is available. CLI and server exit with a development message. The planner has no JSON transport, authorization or persistent plans yet. The SQL fixture tests constraints only. Concurrent claims, migration tracking and recovery remain unverified.

## Deferred questions

History policy configuration, generic evidence enforcement and evidence storage remain open. See [D06 and D07](adr/0004-history.md).
