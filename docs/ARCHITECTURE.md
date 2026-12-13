# Architecture

Target design for 0.1.0. See [status](STATUS.md) for implementation progress.

```mermaid
flowchart TD
    Agents --> MCP["Local MCP adapter"]
    MCP --> REST
    CLI --> REST
    Apps["Applications and future Studio"] --> REST
    REST --> Core["Application services"]
    Core --> PG["PostgreSQL adapter"]
    PG --> Catalog[("Installation catalog")]
    PG --> Finance[("Finance")]
    PG --> Business[("Business")]
```

## Runtime

A modular monolith keeps authorization, validation and history consistent. The Cargo workspace has five crates. The boundaries below describe their intended responsibilities.

| Crate | Boundary |
| --- | --- |
| openlastro-domain | Logical types, identities and invariants |
| openlastro-core | Application services and storage contracts |
| openlastro-postgres | Catalog, model compiler, queries and transactions |
| openlastro-server | Composition, configuration, HTTP and diagnostics |
| openlastro-cli | Administration and local MCP over stdio via authenticated REST |

The CLI performs local bootstrap before the server exists. Subsequent administrative calls use the public API. A local MCP process receives client credentials through its environment, keeps stdout for protocol traffic and never receives database credentials.

Prefer Tokio, Axum, Tower, SQLx, Serde, rmcp, Clap and tracing. Review maintenance, license, platform support and dependency cost before pinning. Keep PostgreSQL-specific compilation in its adapter. Evaluate other engines only against concrete requirements.

## Public contracts

Proposed REST prefix `/api/v1`. Expose health and readiness separately with minimal public output. Discover identity and capabilities before listing visible systems, tables and authorized columns. Publish OpenAPI and JSON Schema contracts and check them against actual responses.

| REST family | MCP examples | CLI families |
| --- | --- | --- |
| me, me/capabilities | get_identity, get_capabilities | status, doctor |
| systems, systems/{id}/database | list_systems, create_system | system, database |
| systems/{id}/schema, tables | describe_system, describe_table | schema, table |
| schema/plans, versions, export | plan_schema_change, apply_schema_change, export_schema | schema |
| tables/{table}/query, records, batch | query_records, insert_records, update_records, delete_records | record |
| records/{id}/history, audit | get_record_history | record, audit |

Routes in the table are relative to the relevant system or table. MCP resources expose authorized model descriptions. Keep tools generic across tables. Return stable error codes, safe messages and request IDs. Distinguish invalid input, conflicts and unavailable storage. Hide unknown and invisible objects identically.

Queries accept a typed filter tree, explicit projections, bounded limits and ordering with a stable ID tie-breaker. Bind cursor scope to the query and client and recheck access on every page. Bind SQL values. Resolve identifiers through authorized metadata. Reject raw SQL.

## Minimal model requests

Proposed contract for REST and MCP. Both use one planner. Accept logical intent rather than one call per catalog row. With the system selected, a client can submit the following to `POST /api/v1/systems/{id}/schema/plans` or `plan_schema_change`.

```json
{
  "changes": [{
    "create_table": {
      "name": "categories",
      "columns": [{"name": "label", "type": "text", "nullable": false}]
    }
  }]
}
```

Resolve names inside the authorized scope. Supply stable IDs, technical key and version, column order from array order, mandatory local history and generated names for unnamed constraints and indexes. An explicit index can omit direction (ASC). No performance index or business uniqueness is implied. Do not infer currency, business keys, destructive conversions or access grants from names.

Return a compact summary, effective defaults, base version and any blocking issues together. A ready plan returns a plan ID for application without another human prompt when policy permits. Bind the exact expanded plan to its base version. Recheck authorization and version at apply time. Never recompute defaults silently on apply. A blocked plan returns field paths, stable codes and actionable corrections for visible inputs only. Missing decimal parameters can be supplied together. A stale plan requires replanning. Do not retry unchanged invalid requests.

Expose defaults and supported features through capabilities on demand. Keep low-level catalog joins, connection secrets and physical identifiers out of agent inputs. Verify that equivalent compact and explicit requests produce equivalent effective models independent of generated IDs.

## Catalog and physical inspection

Store declared intent, portable types, identities, grants, lifecycle and change history in the catalog. Use PostgreSQL to enforce constraints and inspect actual state. Read standard metadata from information_schema and implementation details such as index validity from pg_catalog. Avoid copying engine statistics, internal identifiers or automatically generated supporting indexes into model definitions.

Compare the expected physical projection with the observed structure during deployment, restore and diagnostics. Include retained physical objects and technical columns in that projection. Missing inspection privileges mean verification is incomplete. Block affected writes on unverified or incompatible structure and report safe diagnostics. Never silently adopt a manual change. An extra unmanaged index is a diagnostic finding unless it changes semantics. Filter discovery by client grants independently of the database role used for inspection.

## Request lifecycle

Authenticate a high-entropy opaque credential using its stored verifier. Check expiry, revocation and client status. Resolve direct and group grants, then validate every referenced object. Use bounded pools per destination and verify local identity and model version before operating. New calls fail closed if authorization cannot be checked.

Mutations require an expected record version for updates and deletes. Scope idempotency keys to a client and operation, reject changed input and reauthorize retries. Commit the mutation, mandatory history, success audit and retry receipt together. Log denials separately with redaction. Never hold a transaction across agent turns.

## Operations

Use TOML for nonsecret settings and environment or protected secret references for credentials. Bind to loopback by default. Require TLS for remote service access. Restrict destinations to operator-approved references. Separate bootstrap, DDL and runtime roles. Log request IDs, elapsed time, outcome and safe diagnostics.

Use [recoverable deployments](adr/0003-evolution.md). For coordinated backup, quiesce changes, reconcile pending deployments, capture catalog and all databases with a checksummed manifest, then resume. Test an isolated restore and compare identities, versions, constraints and data before enabling writes. A portable Schema excludes records and secrets. A future system transfer package must also preserve history and attribution.

## Accepted decisions

- [D08–D11 · Ownership, names and retirement](adr/0005-catalog.md)
- [D12–D15 · Managed database objects](adr/0006-database-objects.md)

- [D01 and D02 · Storage and identity](adr/0001-storage.md)
- [D03 and D05 · Authorization](adr/0002-access.md)
- [D04 · Model evolution](adr/0003-evolution.md)
- [D06 and D07 · History and provenance](adr/0004-history.md)
