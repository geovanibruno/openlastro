# OpenLastro

An open-source, self-hosted foundation for systems of record.

An authorized agent should be able to start with an empty catalog, design a relational model, write records, check their history and share the model with another installation. Applications use the same public contracts.

**Documentation foundation.** The first planned release is 0.1.0. No executable or production deployment is available yet.

## First scenario

A collector imports a purchase. Another client proposes a category. A reviewer corrects that category while preserving the original amount and the identity of each contributor. The owner can change agents without rebuilding the ledger.

The planned Core uses Rust and PostgreSQL. One installation manages a shared catalog and one dedicated database per active system. REST and MCP expose the same rules. A CLI supports headless administration.

## Start here

- Read the [vision](docs/VISION.md) and [requirements](docs/REQUIREMENTS.md).
- Review the [architecture](docs/ARCHITECTURE.md) and [catalog proposal](docs/DATA-MODEL.md).
- Check [current status](docs/STATUS.md) and the [roadmap](docs/ROADMAP.md) before contributing.
- See [development](docs/DEVELOPMENT.md), [contributing](CONTRIBUTING.md) and [security](SECURITY.md).

Licensed under [MIT-0](LICENSE).
