# Development

Use rustup to provision Rust 1.90.0 from rust-toolchain.toml. Use the locked PostgreSQL driver and SHA-256 dependency.

## Prerequisites

- Git and a Rust stable toolchain with rustfmt and Clippy. Run rustc --version from the project root to activate the pin.
- Windows supports MSVC with the Windows SDK or Rust GNU with MinGW-w64 on PATH. macOS requires Command Line Tools. Linux requires a C toolchain and linker.
- Install PostgreSQL separately and make psql and backup tools available. Use dedicated disposable databases for integration tests. Docker is optional.
- Use synthetic data and separate credentials for catalog setup, schema deployment and normal service access. Keep secrets outside the repository.

For a fresh checkout use `git clone https://github.com/geovanibruno/openlastro.git`. Preserve existing local work before integrating a checkout. Verify Git, rustc, cargo and psql with their version flags.

## Checks

During documentation review validate local links, Mermaid fences, decision references and whitespace. Run the following from the root.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace --release
```

With PostgreSQL 17 and an empty disposable database, run `createdb ol_test` once and run both `psql -X -d ol_test -f crates/postgres/tests/registry.sql` and `psql -X -d ol_test -f crates/postgres/tests/identity.sql`. The first tests catalog subtypes and singleton installation. The second tests a destination claim, rejects conflicting identities and invalid heads, and rolls back all DDL.

Use real PostgreSQL for constraint, isolation, migration and recovery tests. Test denied calls, optimistic conflicts, atomic batches and a crash between destination commit and catalog publication. Run the public demonstration through MCP and compare REST outcomes.

The CI workflow specifies Linux integration tests and native Windows and macOS builds and tests. Add dependency advisories and license checks before releasing. Commit Cargo.lock and review changes.

## Migrations and distribution

Keep catalog and local infrastructure migrations in separate ordered directories. Apply each once and verify checksums. User model changes follow [D04](adr/0003-evolution.md). Test upgrades from supported releases and restore into isolated databases before changing production systems.

Use semantic versioning for shipped releases. Publish native binaries, checksums and sample settings without credentials. No release is implied by a development checkpoint.

## Local catalog bootstrap

Use a dedicated empty UTF-8 database owned by a login without superuser,
role creation, database creation, replication or RLS bypass privileges.
Set OL_BOOTSTRAP_URL privately to a PostgreSQL URL with an explicit
127.0.0.1 or ::1 host. Only local plaintext transport is supported.
Run `cargo run -p openlastro-cli -- init sample owner` and capture stdout
directly in a secret store. The token is returned once. A duplicate call
checks migration hashes and fails without issuing another credential.

For the destructive integration test set OL_TEST_URL to a separate fresh
disposable database under the same restrictions. Run
`cargo test --test bootstrap -- --ignored`. Discard this test database
afterwards because the test intentionally corrupts a migration checksum.

## Loopback identity service

Create a separate unprivileged login for runtime access. As the catalog
owner, connect psql to the initialized database and run
`psql -X -v runtime=olruntime -f crates/postgres/runtime.sql`, substituting
the actual role. Set OL_RUNTIME_URL to its local connection URL in a
separate process without bootstrap credentials. Run
`cargo run -p openlastro-server` and stop with Ctrl+C.

GET /health and /ready on http://127.0.0.1:8787 are public. Use an
Authorization header with Bearer followed by the token for GET /api/v1/me
and /api/v1/me/capabilities. Grants are pairs of object ID and action.
POST /api/v1/me/rotate replaces the caller's token and preserves expiry.
Capture the token field privately. POST /api/v1/me/revoke invalidates the
caller immediately. Both can lock out the only administrator if the last
credential is lost. Invalid credentials return 401. Storage failure returns 503.

Windows smoke test (disposable database only): build the workspace, set
OL_BOOTSTRAP_URL and psql environment variables for the same fresh database
and owner, plus OL_RUNTIME_ROLE and OL_RUNTIME_URL for the separate runtime
login. Run `./crates/server/smoke.ps1`. It starts and stops a temporary
server and revokes the only credential. Expect REST smoke passed.

For the destination integration test set OL_TEST_A and OL_TEST_B to
two distinct empty disposable databases owned by restricted setup roles.
Run `cargo test --test destinations -- --ignored`. Discard both after
the test. It commits synthetic identities and simulates marker drift.

## Dedicated destinations

Before starting the server, set OL_DEST_FINANCE and OL_DEST_CONTRACTS
to restricted DDL owner URLs for separate empty loopback databases.
The server lowercases the alias after OL_DEST_. Keep these settings out
of client environments. On a freshly initialized catalog apply runtime.sql.
An administrator with grant authority can POST /api/v1/systems with
`{"name":"finance","destination":"finance","grant_self":"manage_system"}`.
The self-grant is required explicitly. Only an approved alias is accepted.
GET /api/v1/systems lists active systems with discovery or management
permission. GET /api/v1/systems/{id} hides inaccessible systems with 404.

Registration reserves the name and alias before making a local claim.
Retry an interrupted registration with identical arguments. A conflicting
destination leaves a pending reservation for operator reconciliation.
An active duplicate returns 409. Never point an alias at a new database
to recover a previously claimed binding without checking its identity.

Set both disposable destination variables to include registration in the
Windows smoke test. For the recovery test use fresh OL_TEST_URL and
OL_TEST_A databases and run `cargo test --test systems -- --ignored`.

## Modeling

With manage_system, POST /api/v1/systems/{id}/schema/plans with the
[compact request](ARCHITECTURE.md#minimal-model-requests). A ready
response contains plan_id, base_version, defaults and effective changes.
A blocked response contains issues. POST to the same path suffixed with
/{plan_id}/apply to publish. Retry that exact URL after interrupted
publication. Replan after a stale version. Drift requires reconciliation.

Supported changes are create_table, retire_table (name) and retire_column
(table and column). Required fields are the default. The
[deployment fixture](../crates/postgres/tests/deployment.rs) demonstrates
decimal parameters, ordered keys, relationships, indexes and numeric checks
with integer constants. Existing fields cannot be retyped or dropped.
The first deployment creates the data schema. Use two fresh databases as
for the systems test and run `cargo test --test deployment -- --ignored`.

## Records and history

Before deployment set OL_DATA_FINANCE and OL_DATA_CONTRACTS to the same
databases as the corresponding OL_DEST_ entries using separate restricted
logins. The DDL owner grants local data access during deployment. Only
synthetic data is supported for development.

POST /api/v1/clients with a name to obtain a new client_id and one-time
token. POST grants relative to /api/v1/systems/{id} with client_id and
tables. Each entry accepts name, read and write arrays of field names
and a history boolean. Grant access explicitly even to the creator.
Use POST batch with key and operations, POST query with table, columns,
optional filter, sort, limit and cursor, and POST history with table and id.
See the [records fixture](../crates/postgres/tests/records.rs) for examples.
Batch accepts up to 100 operations. Updates and deletes require id and
version. Use decimal strings. Queries default to 50 rows, maximum 200.
Cursors expire after 15 minutes and use offsets against the live data.
History currently allows up to 500 events. Receipts persist indefinitely.

For the records fixture use OL_TEST_URL and OL_TEST_A as in the systems
test and OL_DATA_TEST for a separate unprivileged login on OL_TEST_A.
Run `cargo test --test records -- --ignored` on disposable databases.
