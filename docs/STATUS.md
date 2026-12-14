# Current status

## Block 12 experimental pilot

The [Windows walkthrough](HANDOFF.md) provisions a disposable development
installation for functional testing. The maintainer authorized a 0.1.0 pilot for cloud testing. [Debian setup](VPS.md) targets a fresh VPS and private SSH forwarding. No infrastructure has been purchased or deployed.
D01–D15 remain accepted. Follow [development](DEVELOPMENT.md) for individual
checks and [OpenAPI](openapi.json) for the loopback operation names.

## Delivered

- Blocks 01–03. Rust workspace, PostgreSQL fixtures, tracked fresh catalog
  bootstrap, credential verification, expiry, rotation, revocation, group and
  direct permissions, scoped discovery and denial audit.
- Block 04. Approved loopback aliases, recoverable pending claims, isolated
  system databases, identity and deployment marker checks.
- Blocks 05–06. Scoped relational metadata, immutable snapshots, compact
  plans, transactional table creation, safe retirement, physical comparison,
  stale plan rejection and publication recovery without DDL replay.
- Blocks 07–08. Data roles, typed batches, record versions, retry receipts,
  projections, filters, sorting, cursors, local audit and atomic history.
- Blocks 09–11. REST, CLI, local MCP tools and resources, filtered schema
  descriptions and portable Draft 2020-12 export for schema managers.

## Evidence and limits

Tested implementation revision `2072579` on Windows with GNU Rust 1.90.0
and PostgreSQL 17.6. Both the isolated demonstration and interactive
walkthrough passed, including restricted metadata discovery, independent
contract validation and clean shutdown. Local checks passed formatting, Clippy,
workspace tests, release build, both SQL fixtures and five opt-in database
tests. Coverage includes competing initializations, alias conflicts,
interrupted activation, cross-table constraints, publication recovery,
missing indexes, concurrent updates, rollback on history failure, retries,
cursor scope and field denial. The public demonstration exercised finance
and contracts, denied an invalid reference, corrected a classification
across two versions and rejected partial export. Independent validators
accepted the OpenAPI document and portable schema.

- Use fresh databases and keep independent backups. No upgrade path or automated restore
  workflow is provided. Conflicting aliases can retain pending reservations.
  Failed or divergent deployments can require operator reconciliation.
- Modeling supports new tables and retirement. Checks compare numeric
  fields with integer constants. No general column alteration or backfill.
  Deferred component validation currently scans the catalog per event.
- Local transport only. Connections are bounded per server process rather
  than pooled. Use restricted test identities. CLI initialization and
  credential operations emit secrets once. Keep them out of transcripts.
- Query cursors use live offsets. History is limited to 500 events per
  record. Receipts and expired cursor rows are not pruned automatically.
  Metadata for limited readers omits relationship and constraint details.
- OpenAPI specifies top-level inputs. Nested modeling and record examples
  are in the fixtures. Error correlation depends on a catalog connection.
  Hosted run 49193506896 passed on 0268cbb across Windows, Linux, macOS and PostgreSQL 17. The distribution workflow includes license notices and SHA-256 checksums.

## Distribution and pilot

[0.1.0](https://github.com/geovanibruno/openlastro/releases/tag/v0.1.0) was published as a prerelease from 2c30304 in run 49194877482 with Linux and Windows packages and checksums. Debian container checks verified a synthetic record and its history after physical restore. The locked dependency review included license metadata and comparison to RustSec 9af89d8. No real VM or provider billing test has been performed. The [constrained CI run](https://github.com/geovanibruno/openlastro/actions/runs/49195264668)
on 9aae121 passed with 1 GiB memory, no swap and 0.25 CPU. Peak container
memory including packages, cache and recovery was 774455296 bytes with
zero OOM events. This small synthetic test excludes guest OS overhead.

## Next task

Select a private pilot host and monitor memory, disk and backup usage.
Gather maintainer feedback before migrating financial records.
Configurable history and generic evidence enforcement remain deferred
under [D06 and D07](adr/0004-history.md).
