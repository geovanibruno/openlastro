# Current status

## Milestone

Documentation foundation for 0.1.0. Decisions D01–D15 accepted on 2026-12-13. One dedicated database per active system. No intermediate releases.

## Delivered in this working tree

- Project instructions, contribution guide, MIT-0 license and security guidance.
- Vision, requirements, architecture, roadmap and development workflow.
- Six [decision records](ARCHITECTURE.md#accepted-decisions) covering fifteen accepted decisions.
- [Relational model](DATA-MODEL.md) reviewed, including retirement and declared indexes. Compact planning contracts remain a proposal.

## Next task

Verify checkout integration and developer prerequisites. Preserve private local material. Confirm the upstream history before staging only project files. Then prepare the Rust workspace and PostgreSQL test environment as described in [development](DEVELOPMENT.md). Use the compact categories example as a planner contract test.

## Verification and limitations

Documentation only. No executable, migrations, CI run or database tests yet. Validate links and formatting before committing. Confirm the active checkout and available tools on each machine.

## Deferred questions

History policy configuration, generic evidence enforcement and evidence storage remain open. See [D06 and D07](adr/0004-history.md).
