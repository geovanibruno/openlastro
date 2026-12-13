# Catalog and record model

**Design for 0.1.0.** D01–D15 are accepted. Physical constraints and interface details still need implementation tests. The first [destination migration](../crates/postgres/migrations/system/0001_identity.sql) defines the local identity and deployment markers.

## Review focus

1. Verify one database per active system and stable identities when moving servers.
2. Review subtype integrity and the proposed separation of discovery, read and write grants.
3. Review composite key mappings, restricted referential actions and historical field visibility.
4. Confirm that immutable snapshots and local deployment markers support recovery.

## Ownership

```mermaid
erDiagram
    INSTALLATIONS ||--o{ SYSTEMS : owns
    SYSTEMS ||--o| DATABASES : binds
    SYSTEMS ||--o{ TABLES : defines
    TABLES ||--o{ COLUMNS : contains
    DATA_TYPES ||--o{ COLUMNS : types
    TABLES ||--o{ KEYS : defines
    KEYS ||--|{ KEY_COLUMNS : orders
    COLUMNS ||--o{ KEY_COLUMNS : participates
    TABLES ||--o{ RELATIONSHIPS : originates
    KEYS ||--o{ RELATIONSHIPS : targets
    RELATIONSHIPS ||--|{ RELATIONSHIP_COLUMNS : maps
    TABLES ||--o{ CONSTRAINTS : enforces
    TABLES ||--o{ HISTORY_POLICIES : governs
    TABLES ||--o{ INDEXES : declares
    INDEXES ||--|{ INDEX_COLUMNS : orders
    COLUMNS ||--o{ INDEX_COLUMNS : participates
```

A draft system may lack a destination. Activation requires exactly one verified database. A table belongs to a system and inherits its destination. Moving the database changes its connection reference and preserves table IDs, permissions and history. No table bindings or default database flag exist.

## Notation and scope

The catalog database uses the catalog and audit namespaces. Each business database uses data for application tables and openlastro for internal tables. Qualify all generated SQL names.

U = uuid, T = text, I = integer, L = bigint, B = boolean, Z = timestamptz, J = jsonb, ? = nullable. P denotes the primary key, A an alternate unique key and → a foreign key. Identifiers without an explicit referenced column target id. UUIDv7 is proposed for generated identities. Mutable definitions also carry created_at Z and updated_at Z. Use UTC instants and positive ordinals.

## Registry

The [initial registry migration](../crates/postgres/migrations/catalog/0001_registry.sql) supports only installation objects and client principals. Extend both kind checks and subtype validation as each resource is added.

| Relation | Columns | Keys and references |
| --- | --- | --- |
| objects | id U, kind T, parent_id U?, retired_at Z? | P id, A (id, kind), parent_id → objects |
| installations | id U, singleton B, name T, format_version I | P id → objects, A singleton, require true |
| systems | id U, installation_id U, name T, display_name T?, description T?, status T, current_version_id U? | P id → objects, installation_id → installations, A (installation_id, name), scoped head → schema_versions |
| databases | id U, system_id U, engine T, connection_ref T, status T | P id → objects, A system_id → systems, A connection_ref |
| data_types | id U, code T, parameter_schema J, representation J, description T | P id, A code |

Registry hierarchy is installation → system → database, table, directive or operation, and table → column. Require one root. Each subtype uses a fixed kind discriminator and composite FK to objects(id, kind). A deferred constraint trigger checks exactly one matching subtype and the correct parent at commit. Retain retired identities for attribution. Reject cycles and moves between systems.

Connection references are operator-controlled aliases. Two aliases can reach the same database. Claim a singleton local identity transactionally and reject any conflicting installation, system or database UUID. Changing host preserves the UUID. Check the identity on pool creation and after reconnection.

## Relational definitions

| Relation | Columns | Keys and references |
| --- | --- | --- |
| tables | id U, system_id U, name T, description T? | P id → objects, system_id → systems, A (system_id, name) |
| columns | id U, table_id U, name T, description T?, data_type_id U, type_parameters J?, nullable B, default_value J?, position I | P id → objects, table_id → tables, data_type_id → data_types, A (table_id, name), A (table_id, position) |
| keys | id U, table_id U, name T, kind T | P id, table_id → tables, A (table_id, name) |
| key_columns | key_id U, table_id U, column_id U, position I | P (key_id, position), A (key_id, column_id), scoped FKs to keys and columns |
| relationships | id U, system_id U, name T, source_table_id U, target_table_id U, target_key_id U, on_update T, on_delete T | P id, A (source_table_id, name), both tables → tables in system, target key → keys in target table |
| relationship_columns | relationship_id U, position I, source_table_id U, source_column_id U, target_key_id U | P (relationship_id, position), A (relationship_id, source_column_id), scoped FKs below |
| constraints | id U, table_id U, name T, expression J | P id, table_id → tables, A (table_id, name) |
| constraint_columns | constraint_id U, table_id U, column_id U | P (constraint_id, column_id), scoped FKs to constraints and columns |

Use unique referenced tuples (system_id, id) on tables and (table_id, id) on columns, keys and constraints. In relationship_columns reference relationships(id, source_table_id, target_key_id) as a unique tuple, columns(table_id, id) and key_columns(key_id, position). This determines the target column by ordinal and avoids duplicating its identity.

Validate nonempty contiguous key positions and full ordered relationship coverage at commit. Require compatible types, one primary key at most and nonnullable primary columns. Materialize alternate keys as unique constraints. Prefer nonnullable candidate keys for relation targets. Initially restrict updates and deletes of referenced keys to avoid implicit mutations bypassing history. Defer cascades until dependent changes can be attributed atomically.

Compile typed checks from an allowlisted expression tree and verify that constraint_columns matches its dependencies. Reject raw SQL. Use stable column IDs internally and logical names in portable exports. Names must survive PostgreSQL identifier limits without truncation or collisions. Reject reserved _ol_ names. Use one name for both logical and PostgreSQL table and column identifiers in 0.1.0. Require lower snake_case and quote validated identifiers. Reserve names and column positions while retired objects remain physically present. Renames update both layers through a deployment while retaining IDs. Revisit separate physical names only for a concrete mapping need such as unmanaged legacy tables.

| Logical type | PostgreSQL | JSON |
| --- | --- | --- |
| boolean, integer | boolean, integer | boolean, number |
| bigint | bigint | signed integer string |
| decimal | numeric(p,s) | exact decimal string |
| text, uuid | text, uuid | string |
| date, time, timestamp | date, time, timestamptz | ISO date, local time, RFC 3339 instant |
| json | jsonb | JSON value |

L denotes a signed 64-bit integer for counters and versions. A decimal column uses data_types.code = decimal and columns.type_parameters such as {"precision":18,"scale":2}. Precision counts total digits and scale counts fractional digits. Propose 1 <= p <= 1000 and 0 <= s <= p for portability. Reject nonfinite values, overflow and values requiring rounding before binding. Preserve exact values through queries and history. Distinguish an absent default from an explicit JSON null. Every record has immutable _ol_id U and _ol_version L starting at 1. Use _ol_id as PK until a business PK exists, then preserve it as unique and required. Increment the version in the same conditional write that checks the previous version.

## Declared performance indexes

| Relation | Columns | Keys and references |
| --- | --- | --- |
| indexes | id U, table_id U, name T | P id, table_id references tables, A (table_id, name), A (table_id, id) |
| index_columns | index_id U, table_id U, column_id U, position I, direction T | P (index_id, position), A (index_id, column_id), scoped FKs below |

Reference indexes(table_id, id) and columns(table_id, id) using the same table_id. Require at least one column, contiguous positions from 1 and ASC or DESC. Preserve column order and direction in snapshots and exports. Validate access to all columns before exposing an index. Validate dependent indexes before retiring a column.

Compile ordinary nonunique B-tree indexes only. Generate a collision-checked PostgreSQL relation name from the index UUID, since the public index name is table-scoped. Keep this deterministic mapping in the adapter. Reject raw expressions, predicates and unique flags. Represent unique requirements as keys. Exclude key backing indexes from indexes and from separate CREATE INDEX operations.

## Lifecycle and future consolidation

In 0.1.0 a proposal lives in schema_versions until publication. An applied table or column is active when objects.retired_at is null. Retirement is a versioned metadata change, never an implicit DROP. Hide retired objects and their descendants from ordinary discovery, queries, writes and current exports. Authorize historical access separately and evaluate current field permissions. Retiring a table masks its columns without overwriting their individual retirement timestamps.

Block retirement when active references, keys, checks or required insert fields would break remaining operations. Validate the entire resulting model including physical constraints. A required field without a usable default cannot simply disappear from inserts. Preserve rows, identities and historical snapshots. Defer reactivation until dependency and grant review is available.

For later consolidation, first decide whether a read-only projection over authorized sources suffices. For a physical merge, preserve source events and create new target events. Record source table, record and version, target identity, mapping version and migration run. Support many-to-many links, check duplicates and reconcile counts and totals by currency before retiring sources. Preserve source occurrence times separately from migration time. Never invent a missing source history or propagate permissions automatically. No migration engine or lineage tables are required for the initial demonstration.

## Access

```mermaid
erDiagram
    PRINCIPALS ||--o| CLIENTS : identifies
    PRINCIPALS ||--o| CLIENT_GROUPS : identifies
    CLIENTS ||--o{ CREDENTIALS : authenticates
    CLIENTS ||--o{ GROUP_MEMBERSHIPS : joins
    CLIENT_GROUPS ||--o{ GROUP_MEMBERSHIPS : includes
    PRINCIPALS ||--o{ PERMISSIONS : receives
    OBJECTS ||--o{ PERMISSIONS : scopes
    ACTIONS ||--o{ PERMISSIONS : defines
```

| Relation | Columns | Keys and references |
| --- | --- | --- |
| principals | id U, kind T, status T | P id, A (id, kind) |
| clients | id U, name T, description T? | P id → principals, A name |
| client_groups | id U, name T, description T? | P id → principals, A name |
| group_memberships | group_id U, client_id U, granted_at Z, granted_by U | P (group_id, client_id), group_id → client_groups, client_id and granted_by → clients |
| credentials | id U, client_id U, kind T, public_prefix T, secret_hash T, expires_at Z?, revoked_at Z?, last_used_at Z? | P id, A public_prefix, client_id → clients |
| actions | id U, code T, description T | P id, A code |
| action_targets | action_id U, object_kind T | P (action_id, object_kind), action_id → actions |
| permissions | id U, principal_id U, action_id U, object_id U, object_kind T, grantable B, granted_by U, granted_at Z, expires_at Z?, revoked_at Z? | P id, principal_id → principals, granted_by → clients, composite FKs to action_targets and objects |

Apply the registry subtype pattern to clients and groups. Only clients join groups. Bootstrap creates the first administrative client and records its self-grant as bootstrap. Use principals.status as the sole enabled state. Keep disabled identities and record state changes in audit. Revocation preserves earlier attribution.

Proposed semantics for narrow access require a table operation grant and matching field grants for projection, filtering, ordering or changes. Separate discovery from reading values. Never inherit access across systems. Exporting a complete model requires full metadata visibility. Deny partial exports that would reveal hidden dependencies. A history grant also requires access to each returned field. Omit retired fields unless explicitly authorized.

## Model evolution

```mermaid
erDiagram
    SYSTEMS ||--o{ SCHEMA_VERSIONS : owns
    SCHEMA_VERSIONS ||--o{ SCHEMA_CHANGES : orders
    SCHEMA_VERSIONS ||--o| SCHEMA_DEPLOYMENTS : applies
    DATABASES ||--o{ SCHEMA_DEPLOYMENTS : receives
    SYSTEMS ||--o{ DIRECTIVES : defines
    DIRECTIVES ||--|{ DIRECTIVE_VERSIONS : preserves
    DIRECTIVE_VERSIONS ||--o{ DIRECTIVE_SCOPES : targets
    SYSTEMS ||--o{ OPERATIONS : exposes
    OPERATIONS ||--|{ OPERATION_VERSIONS : preserves
```

| Relation | Columns | Keys and references |
| --- | --- | --- |
| schema_versions | id U, system_id U, version L, parent_id U?, status T, definition J, checksum T, created_by U, applied_at Z? | P id, system_id → systems, A (system_id, version), parent → same system version, created_by → clients |
| schema_changes | schema_version_id U, sequence I, operation T, subject_kind T, subject_id U, before_definition J?, after_definition J?, destructive B | P (schema_version_id, sequence), schema_version_id → schema_versions |
| schema_deployments | id U, system_id U, schema_version_id U, database_id U, status T, applied_by U?, started_at Z?, finished_at Z?, error_code T?, checksum T | P id, A schema_version_id, applied_by → clients, scoped FKs to schema_versions and databases |
| history_policies | table_id U, operation T, enabled B, capture_before B, capture_after B, format T, destination T | P (table_id, operation), table_id → tables |
| audit.audit_events | id U, request_id U, client_id U?, credential_id U?, system_id U?, object_id U?, action T, outcome T, occurred_at Z, details J? | P id, FKs to clients, credentials, systems and objects when known |

Use A (system_id, id) on versions and databases. Constrain system heads and parents by scope. Only applied versions can become heads. A parent must precede its child. Proposals contain local subject IDs, including objects that do not yet exist in the live catalog. Resolve these against snapshots rather than a live FK. Store CREATE, ALTER and DROP intent. Reject destructive application in the first release.

Record the initiating client on each deployment attempt in audit. Require applied_by on success even when the proposer and applier differ. Only publish normalized definitions on successful deployment. See [the recovery protocol](adr/0003-evolution.md). Freeze applied snapshots and changes. Serialize retries under the same deployment ID and record each attempt in audit.

Initial history policies mandate local JSONB capture for INSERT, UPDATE and DELETE. Future policy revisions belong in snapshots. Do not permit a destination that cannot meet mandatory atomicity.

## Later extensions

| Relation | Columns | Keys and references |
| --- | --- | --- |
| directives | id U, system_id U, name T, status T | P id → objects, system_id → systems, A (system_id, name) |
| directive_versions | id U, directive_id U, version L, content T, author_id U, valid_from Z, valid_until Z?, checksum T | P id, directive_id → directives, author_id → clients, A (directive_id, version) |
| directive_scopes | directive_version_id U, object_id U | P both, FKs to directive_versions and objects in same system |
| operations | id U, system_id U, name T, status T | P id → objects, system_id → systems, A (system_id, name) |
| operation_versions | id U, operation_id U, version L, input_schema J, output_schema J, error_schema J, definition J, checksum T | P id, operation_id → operations, A (operation_id, version) |

Validate half-open validity intervals and same-system scopes. Version content is immutable. Publication does not grant execution. See [the evidence example](adr/0004-history.md).

## Local infrastructure in each system database

Catalog UUIDs are logical references across databases. Never assume a cross-database foreign key. Verify identities at connection and compare snapshots on restore.

| Relation | Columns | Keys |
| --- | --- | --- |
| database_identity | singleton B, installation_id U, system_id U, database_id U, head_id U? | P singleton, require true, head_id → schema_deployments |
| schema_deployments | id U, schema_version_id U, checksum T, applied_at Z | P id, A schema_version_id |
| audit_events | id U, request_id U, transaction_id U, client_id U, credential_id U, table_id U?, record_id U?, action T, outcome T, occurred_at Z | P id |
| record_history | id U, audit_event_id U, table_id U, record_id U, schema_version_id U, operation T, before_data J?, after_data J?, occurred_at Z | P id, audit_event_id → audit_events, schema_version_id → schema_deployments(schema_version_id) |
| idempotency_keys | client_id U, operation T, key T, input_hash T, receipt J, expires_at Z | P (client_id, operation, key) |
| directive_usage | audit_event_id U, directive_version_id U | P both, audit_event_id → audit_events, future extension |

Local audit identifies the target directly for reads and writes. Require a table for record targets. For multi-table batches issue per-target events with a shared transaction ID. Record history survives deletion. Store snapshots keyed by stable field ID and interpret them using the applied model version. Enforce correct before and after shapes. Replay only after reauthorization and matching input hash. Financial values retain exact decimal representation.

## Physical implementation boundary

Keep PostgreSQL functions, triggers and automatically created indexes out of the public object catalog in 0.1.0. Internal migrations may use deferred constraint triggers for subtype completeness. Restrict direct writes to managed tables to trusted database roles. Core history guarantees cover mutations through supported interfaces. A future direct-write contract would require separate enforcement and attribution.

## Index and review checklist

- Index FK lookup paths without duplicating primary and alternate key prefixes.
- Partial uniqueness for one primary key per table and one applying deployment per system.
- Unique unrevoked grant per principal, action and object. Retire expired rows transactionally before regranting. Check expiry during authorization.
- Index memberships by client, permissions by object and credentials by client.
- Index history by (table_id, record_id, occurred_at, id), audit by request and client with time, and catalog audit by system with time.
- Test duplicate bindings, invalid subtypes, cross-system FKs, reordered composite keys, stale plans, denied fields, partial failures and recovery before accepting migrations.
