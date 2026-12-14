# Requirements

The following acceptance checks define the first functional release. IDs remain stable across revisions.

| ID | Required behavior | Verification |
| --- | --- | --- |
| INS-01 | Bootstrap a catalog and validate operator-approved destinations | Reject incompatible permissions or a reused destination |
| SYS-01 | One dedicated database per active system | Access to finance reveals no business records |
| IAM-01 | Rotate and revoke credentials independently of client identity | Old credential fails and prior attribution survives |
| IAM-02 | Default deny with positive grants and filtered discovery | Hidden and absent objects have equivalent public errors in queries, sorting, history and metadata |
| IAM-03 | Apply equivalent rules through all interfaces | Replay the same authorized and denied requests through REST and MCP |
| MOD-01 | Model real tables, typed columns, composite keys, checks and relations | Reject a mismatched key or invalid foreign key |
| MOD-02 | Validate plans against data and the current version | Reject stale or unsupported destructive plans and recover interrupted deployment |
| MOD-03 | Support ordered nonunique indexes and retirement | Round-trip a composite index, reject cross-table fields and hide retired objects without losing history |
| MOD-04 | Accept compact logical changes through REST and MCP | Compare expanded plans, report defaults and group actionable errors without exposing hidden objects |
| OPS-02 | Compare the applied model to physical storage | Detect a missing constraint and insufficient inspection privileges without silently rewriting metadata |
| REC-01 | Support typed CRUD, bounded queries and local atomic batches | Invalid batch member rolls back the entire batch |
| REC-02 | Preserve stable identity and prevent lost updates | Change a business key and reject a stale concurrent update |
| HIS-01 | Record complete history by default in the same transaction | Failed required history prevents commit |
| AUD-01 | Attribute outcomes to client, resource, request and time | Correlate successful and denied calls without exposing secrets |
| POR-01 | Export a validated portable JSON Schema artifact | Inspect an allowlisted export for leaked data, internal IDs and secrets |
| OPS-01 | Verify restored identities and model state | Block writes on mismatch |
| DEM-01 | Complete the [finance demonstration](ROADMAP.md) | Run from an empty catalog without manual SQL or a GUI |

## Local test contract

The [OpenAPI document](openapi.json) lists operation names and top-level inputs.
The [walkthrough](HANDOFF.md) exercises DEM-01 and IAM-03 through local clients.
Schema managers can export complete active definitions only. Readers receive
filtered table and column descriptions. Current limits and deferred verification
are tracked in [status](STATUS.md).

## Later guarantees

- DIR-01. Preserve directive authorship, scope, validity and declared usage by immutable version. A declaration cannot authorize a write.
- POL-01. Version history policy changes per table and operation. Explain any loss of reconstructability.
- XFR-01. Transfer a single system with historical context without activating source credentials.
- OPR-01. Publish typed operations with explicit execution grants.
- LOSS-01. Require an impact report and separate authorization before supporting destructive model changes.
