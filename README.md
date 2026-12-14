# OpenLastro

**Open-source, self-hosted, agentic-first infrastructure for building and operating systems of record.**

OpenLastro gives agents and applications a common way to define what an organization records, who can act on it and how those records evolve. A single installation can host multiple independent systems of record, each with its own relational model, permissions and history.

A **system of record** is the authoritative source for a defined set of facts. The tools that produce and consume those facts can change. Their replacements still need to understand the data, respect its constraints and trace earlier decisions.

> **0.1.0 · Experimental pilot**
>
> Start with the [persistent Debian VPS guide](docs/VPS.md) for a private, always-on pilot. Follow the [Windows walkthrough](docs/HANDOFF.md) to start an isolated installation, test authenticated REST and MCP, and inspect portable export. See [implementation status](docs/STATUS.md) for limits.

## What agentic-first means

An authorized agent should be able to start with an empty catalog and build a working system through public interfaces. It should also be able to enter an existing system and discover enough context to work safely, without a private briefing from the agent that built it.

| A client needs to know | How OpenLastro is designed to answer |
| --- | --- |
| What can I do here? | Return the authenticated identity, effective capabilities and visible resources. |
| What does this system record? | Describe tables, typed fields, keys, relationships and constraints within the client's scope. |
| How do I change the model? | Accept a compact description of the intended change and explain the resulting plan, defaults and blocking issues. |
| Can I apply this plan now? | Recheck authorization and the model version against the exact plan before applying it. |
| Can I safely update this record? | Require its expected version and report a conflict if another writer got there first. |
| What changed, and who changed it? | Return authorized history with authorship, request context and the model version in effect at the time. |

The agent supplies the business meaning. OpenLastro supplies mechanical defaults such as stable identifiers, record versions and history capture. For example, a required text field does not imply uniqueness. The client must declare that rule if the domain requires it.

When a change is incomplete, the planner should report all visible issues together with field paths and suggested corrections. When a plan is ready and policy permits, the agent can proceed without asking a human to approve routine implementation details.

## One installation, independent systems

```mermaid
flowchart TD
    Agents[Agents] --> MCP[Local MCP adapter]
    MCP --> REST[REST API]
    Apps[Applications and CLI] --> REST
    REST --> Core[OpenLastro Core]
    Core --> Catalog[(Installation catalog)]
    Core --> Inventory[(Inventory system)]
    Core --> Contracts[(Contract management system)]
```

The Rust Core applies the same authorization, validation and history rules across interfaces. The installation catalog holds declared models, identities, grants and deployment state. Each active system owns a dedicated PostgreSQL database containing its records, local history and deployment markers.

The catalog describes what should exist. PostgreSQL enforces relational integrity and exposes what actually exists. If OpenLastro cannot verify the two agree, affected writes must stop until the discrepancy is resolved.

## Design commitments

- **Relational integrity.** Models compile to real tables, typed columns, composite keys, checks, foreign keys and explicitly declared indexes.
- **Scoped access.** Clients start with no access. Positive grants control discovery and operations. Hidden fields must remain hidden in filters, ordering, history and errors.
- **Stable identity.** A record remains identifiable when its business key changes. Retiring a field preserves its identity and historical meaning.
- **Atomic history.** A mutation and its required history commit together. A failed history write rolls back the mutation.
- **Recoverable evolution.** Versioned snapshots and local deployment markers let operators reconcile an interrupted change without blindly replaying it.
- **Portability.** A portable Schema describes the model independently of records, internal IDs, credentials and grants.

Operators control hosting, PostgreSQL and approved destinations. External tools own reasoning, orchestration, scheduling, integrations and user interfaces. Agents and conventional applications can coexist or replace one another while the system of record remains under the operator's control.

## Explore the project

| Question | Start here |
| --- | --- |
| Why build OpenLastro? | [Vision](docs/VISION.md) |
| What will the first release support? | [Requirements](docs/REQUIREMENTS.md) and [roadmap](docs/ROADMAP.md) |
| How does it work? | [Architecture and accepted decisions](docs/ARCHITECTURE.md) and [relational model](docs/DATA-MODEL.md) |
| What is implemented today? | [Current status](docs/STATUS.md) |
| How can I contribute? | [Development](docs/DEVELOPMENT.md), [contributing](CONTRIBUTING.md) and [security](SECURITY.md) |

Licensed under [MIT-0](LICENSE).
