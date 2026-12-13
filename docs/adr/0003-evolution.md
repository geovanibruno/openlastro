# D04 · Recoverable model evolution

Accepted 2026-12-13.

Catalog and business data live in separate databases. A crash can occur after local DDL commits and before catalog publication. Distributed transactions add operational dependencies. Replaying a log alone increases reconstruction cost.

Keep normalized current metadata, immutable applied snapshots and ordered changes. Serialize applications per system.

1. Validate a proposed model against the current head, destination identity, permissions and existing rows. Hash a deterministic serialization. Reject unsupported changes.
2. Acquire the system deployment lock, recheck the base version and mark the system applying. Drain conflicting operations.
3. In one destination transaction, lock the local head, check the expected parent, execute supported transactional DDL and store the deployment ID, version and checksum.
4. In one catalog transaction publish the normalized model, snapshot, applied status and head. Resume access only after verification.

On interruption, inspect the local marker under lock. A matching committed marker allows catalog finalization without replaying DDL. An unchanged verified parent allows retry after validation. Any inconsistent marker, checksum or physical structure requires reconciliation and blocks affected operations. Never infer rollback from a network timeout.

Database provisioning is separate from transactional DDL. The first release uses prepared destinations. This protocol trades temporary unavailability for recoverability.
