# Current status

## Milestone

Block 05 relational metadata for 0.1.0. Decisions D01–D15 accepted on 2026-12-13. One dedicated database per active system. No intermediate releases.

## Delivered in this working tree

- Project instructions, contribution guide, MIT-0 license and security guidance.
- Vision, requirements, architecture, roadmap and development workflow.
- Six [decision records](ARCHITECTURE.md#accepted-decisions) covering fifteen accepted decisions.
- [Relational model](DATA-MODEL.md) reviewed, including retirement and declared indexes. Compact planning contracts remain a proposal.

- Five Rust crates and a three-platform CI definition with a PostgreSQL 17 job.
- Initial name validation and typed table planning tests for categories and duplicate fields.
- Destination identity and deployment marker DDL with a rollback test.

- Catalog installation and client registries with deferred subtype validation. Local CLI bootstrap adds tracked migrations, a SHA-256 verifier, an installation self-grant and audit in one transaction.

- Catalog migrations 0005 and 0006 define scoped columns, keys, indexes, relationships, checks, snapshots, ordered changes and lifecycle guards. The systems fixture tests composite mappings, invalid ordinals, required fields, unsafe retirement, unpublished heads and immutable applied changes. Validation currently scans all component groups per deferred event. No public modeling endpoint yet.

## Next task

Block 06. Expand and persist typed plans, compile transactional DDL and publish normalized definitions. Test stale plans and reconciliation after local commit.

## Verification and limitations

CI run 49173963673 passed on 50657f7. Windows GNU Rust 1.90.0 and
PostgreSQL 17.6 passed the baseline workspace checks and both SQL fixtures.
The bootstrap integration test passed rollback, concurrent initialization,
verifier, grant, audit and checksum drift checks. CLI smoke tests confirmed
superuser rejection and restricted owner success. PostgreSQL tests also cover disabled clients and groups, group fallback, default deny, expiry, rotation, self-revocation and redacted denials. Fresh catalogs only. Hosted checks for new
commits remain pending. Loopback identity REST passed the Windows smoke test with a separate runtime role. Destination adapter tests passed concurrent alias claims, isolation, reconnect, mismatched identity, changed head and checksum, and rejection of catalog bootstrap on a claimed database. REST smoke registered finance and contracts on distinct databases. The systems test forced publication failure after claim, resumed with the original ID and verified hidden and missing responses after revocation. Alias conflicts retain pending reservations. Physical model restore checks, request correlation and MCP remain pending.

## Deferred questions

History policy configuration, generic evidence enforcement and evidence storage remain open. See [D06 and D07](adr/0004-history.md).
