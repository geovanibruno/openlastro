# D12–D15 · Managed database objects

Accepted 2026-12-13.

Clients need reproducible performance choices without having to describe every physical object the engine creates. Mirroring the entire engine would couple the portable model to one database. Omitting all indexes would lose explicit access paths on export.

- D12. Include indexes and index_columns for ordinary nonunique B-tree indexes, including ordered composite indexes. Keys express uniqueness. Exclude implicit backing indexes from the portable list.
- D13. Keep functions and triggers internal to reviewed migrations. Do not expose arbitrary executable database code.
- D14. Defer business data consolidation and lineage. Preserve stable IDs and historical versions now. Infrastructure migrations and schema deployments remain in scope.
- D15. Defer managed views until relational queries and permission propagation are defined.

The compiler must distinguish requested indexes from engine artifacts and validate ordered column membership. Later projections and migrations must preserve source access boundaries.
