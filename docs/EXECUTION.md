# 0.1.0 execution plan

The goal through block 11 is a working local installation for hands-on testing. Block 12 starts with maintainer feedback. These blocks refine the [roadmap](ROADMAP.md) and share its single release. Use the [requirements](REQUIREMENTS.md) as acceptance criteria.

## Resume protocol

1. Follow [AGENTS.md](../AGENTS.md). Read [status](STATUS.md), inspect main, recent changes, pending CI and the working tree. Reconcile stale notes with verified code. Use one writer per checkout. Preserve unrelated work and private material.
2. Resume the earliest incomplete check. Take conventional implementation decisions independently through block 11. No routine review between blocks. Preserve the change controls in AGENTS.md. When a decision needs the maintainer, record the specific question and continue independent work.
3. Implement small end-to-end slices. Add tests and update contracts alongside code. Bring up REST early and build history with the first write. Never expose an unprotected intermediate interface.
4. For maintainer-authorized pre-release work, use focused English commits directly on main. Review the staged diff, check the upstream head and avoid force pushes. Contributors still use pull requests. Run [checks](DEVELOPMENT.md), inspect CI for the exact revision and fix regressions first. A green build alone does not complete a block.
5. Update STATUS.md with the block, completed behavior, evidence, checks still pending, blockers and next executable step after each delivery. Before a session limit, save a coherent checkpoint. Never claim a local test from a hosted run. If a machine lacks tools, continue independent checks in CI and retain the local task.
6. Stop after the block 11 handoff. Do not tag, publish binaries, deploy or begin release work automatically.

## Blocks and exit checks

| Block | Deliverable | Evidence required |
| --- | --- | --- |
| 01 | Foundation | Workspace, accepted decisions, native CI and disposable PostgreSQL fixtures pass. |
| 02 | Catalog and bootstrap | CLI initializes an empty catalog with tracked migrations, first client, verifier, explicit self-grant and audit. Reject incompatible roles, checksum drift and duplicate bootstrap. Prove atomic rollback and concurrent initialization. |
| 03 | Identity and access | Rotate, expire and revoke credentials. Discover effective direct and group grants through authenticated services. Verify default deny, disabled principals, hidden resources and redacted denial audit. |
| 04 | Systems and databases | Register two approved destinations. Reject duplicate claims through aliases. Verify isolation, reconnect, identity mismatch and restore checks. |
| 05 | Metadata catalog | Persist typed tables and columns, composite keys, relationships, checks, indexes and versioned retirement. Reject invalid scopes, incomplete mappings and unsafe dependencies. |
| 06 | Planner and compiler | Compare compact and explicit plans. Apply transactional DDL, inspect physical state and reject stale plans or drift. Recover a crash between local commit and catalog publication without replay. |
| 07 | Records and queries | Exercise typed CRUD, bounded filters, projection, sorting, pagination and atomic batches. Verify concurrent edits, replay and field-level denial. Require block 08 protections from the first mutation. |
| 08 | History and audit | Reconstruct changes across versions with authorship. Fail a history insert and verify complete rollback. Test denied history, redaction and idempotent retries. |
| 09 | REST and CLI | Start on loopback, exercise health, readiness and public operations. Validate OpenAPI, error contracts and a clean command-line walkthrough. |
| 10 | Local MCP | Run stdio against authenticated REST. Compare allowed and denied results, discovery, modeling, records and history. Keep database secrets out of MCP. |
| 11 | Schema export and user handoff | Validate portable JSON, ordered relationships and indexes. Exclude data, credentials, grants and internal IDs. Reject partial visibility. Run the [demonstration](ROADMAP.md#demonstration) using public interfaces and synthetic data. |
| 12 | Maintainer testing, hardening and release | Collect user findings, fix regressions, test backup and restore, review dependencies and licenses, verify distribution and obtain release approval. |

## Handoff at block 11

Provide tested instructions for a clean local start, first client, isolated sample databases, REST and MCP connection, sample operations, export validation, shutdown and safe cleanup. Include expected results, the tested revision and known gaps. Use a second domain such as contracts to check generality. Never reuse a real database as a fixture. If local execution is unavailable, report it as pending.
