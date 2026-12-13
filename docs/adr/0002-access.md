# D03 and D05 · Object and principal identities

Accepted 2026-12-13.

Grants must refer to real resources and beneficiaries across multiple resource kinds. Polymorphic ID pairs lose referential integrity. Separate grant tables would multiply access paths.

Use objects for addressable resources and principals for clients and groups. Verify subtype, parent and scope consistency. Start from no access and combine active positive grants. Omit explicit deny rules. A group grant can keep access effective after removal of a direct grant.

This adds joins and requires transactional subtype validation. Every transport must evaluate the same effective permissions before disclosing metadata or values. Grant administration must show all contributing grants.
