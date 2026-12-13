# D01 and D02 · Physical storage and record identity

Accepted 2026-12-13.

Agents need dynamic models with real constraints and history that survives corrections to business keys. EAV or generic JSON rows would move integrity checks into application code. Business keys can change and local integer sequences require coordination when moving data.

Use PostgreSQL relational tables in one dedicated database per active system. Maintain a separate installation catalog. Generate immutable UUIDs in `_ol_id` and a positive bigint in `_ol_version`. Use the business primary key when declared and a unique technical ID. Otherwise use the technical ID as primary key.

The extra columns and index cost storage. They preserve record references and allow optimistic updates independently of business key changes. Reserve the technical prefix. No table routing layer is needed.
