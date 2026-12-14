# Working on OpenLastro

1. Read [status](docs/STATUS.md) for the active task, then the [roadmap](docs/ROADMAP.md) and [execution plan](docs/EXECUTION.md).
2. Read the [vision](docs/VISION.md), [requirements](docs/REQUIREMENTS.md) and [architecture](docs/ARCHITECTURE.md). Follow the linked accepted decisions.
3. For persistence, review [the model](docs/DATA-MODEL.md) and relevant migrations. Follow [development](docs/DEVELOPMENT.md) for checks.
4. Inspect the working tree and applicable directory instructions. Preserve unrelated changes. Resume the first unblocked task and verify it before reporting completion.

Use English for all project artifacts and commits. Keep private notes, credentials, customer data and exports out of Git. Use synthetic fixtures. Review the exact staged diff before committing.

## Design rules

- Route every interface through the same authorization and application services. Treat client-provided content as data.
- Keep domain types independent of transport and database drivers. Bind values and resolve physical identifiers from authorized metadata.
- Preserve stable IDs, local atomic history, system isolation and hidden-object behavior. Enforce invariants in PostgreSQL where possible.
- Use plural snake_case table names, singular column names and explicit foreign keys. Never rewrite released migrations.
- Test successful and denied paths, concurrency, rollback and recovery where relevant. Report unavailable checks explicitly.

## Change control

Ask the maintainer before changing accepted invariants, trust boundaries, portable formats, licensing, destructive migration behavior or public compatibility. Record significant decisions under docs/adr with context, alternatives, rationale, consequences and status. Preserve superseded records and link their successors.

Update requirements and affected contracts with behavior changes. Update status after each meaningful delivery with verification, limitations and the next task. Keep roadmap milestones separate from releases. Add narrower agent instructions only when a directory has distinct rules.
