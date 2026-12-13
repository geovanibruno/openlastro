# D08–D11 · Ownership, names and retirement

Accepted 2026-12-13.

Binding tables directly to storage makes a move look like a model change. Separate logical and physical aliases add ambiguity without a current mapping requirement.

- D08. A system owns its tables. The database supplies the physical destination.
- D09. Tables and columns each have one name shared by the model and PostgreSQL. Identity survives a rename.
- D10. Use plural snake_case for project tables. Avoid automatic inflection of user vocabulary.
- D11. Use active and retired states in 0.1.0. Retirement preserves the physical object, history and ID. Exclude retired resources from ordinary discovery and operations.

Moving a database preserves grants and table identity. A rename requires a coordinated deployment. Retirement requires dependency checks and reserves the name while the object remains stored.
