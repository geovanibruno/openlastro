# Roadmap

## 0.1.0 · First functional release

These are development checkpoints within one release. Follow the [execution plan](EXECUTION.md) for implementation order and acceptance checks.

1. Review the catalog and physical constraints. Establish reproducible tooling, workspace and CI.
2. Bootstrap the catalog, client credentials, grants and capability discovery.
3. Register independent systems using approved databases. Verify isolation and recovery.
4. Apply compact versioned model requests with composite keys, constraints, declared indexes and retirement. Verify physical state.
5. Deliver records, filtered queries, concurrency, transactional history and audit.
6. Exercise REST and MCP together, validate export and run the full demonstration.

## Demonstration

Start with an initialized installation, an authorized client and an available destination. Use only public interfaces.

1. Connect and authenticate.
2. Discover effective permissions.
3. Create a personal finance system.
4. Propose institutions, accounts, transactions, categories and classifications.
5. Apply tables, columns, keys and relationships.
6. Insert synthetic records and verify that an invalid reference fails.
7. Query a purchase and correct its classification with optimistic locking.
8. Verify the original amount, both classification states and authorship.
9. Confirm a restricted second client cannot discover hidden fields.
10. Export and validate the portable model without data, credentials or grants.

## After 0.1.0

Prioritize Schema import, group administration, configurable history, directives, remote MCP, declarative operations and transfer tooling based on actual use. Evaluate authorized views, data consolidation and lineage after 0.1.0.

## 1.0 readiness

Stable contracts, tested upgrades and restores, individual system portability, supported platform packages and independently usable operator documentation.

Studio, other engines, embedded evidence storage and multiple databases per system remain uncommitted. Multiple databases would require a new decision.
