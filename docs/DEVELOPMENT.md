# Development

Use rustup to provision Rust 1.90.0 from rust-toolchain.toml. The workspace currently has no external crate dependencies.

## Prerequisites

- Git and a Rust stable toolchain with rustfmt and Clippy. Run rustc --version from the project root to activate the pin.
- Windows requires the MSVC C++ build tools and Windows SDK. macOS requires Command Line Tools. Linux requires a C toolchain and linker.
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
