# D06 and D07 · History and provenance

Accepted 2026-12-13.

An update can preserve a value while changing its interpretation. A single audit log cannot express the distinction between source evidence and review.

Store required history in the same database transaction as each mutation. Capture the resulting row on insert, both states on update and the previous row on delete. Keep client, credential, request and model version references. The storage cost is intentional. Future policy changes must be explicit and cannot recreate missing history.

Represent evidence, inferences and confirmations in each business model. A universal evidence ontology would impose domain assumptions on unrelated systems. Directives convey guidance and clients can declare use of a version. They do not enforce conditions.

For example, a rule requiring approved evidence at insertion needs a trusted status and an atomic check against the relevant evidence. A row check can constrain a local value but cannot authenticate its source. A composite foreign key may also prevent later status changes. Decide whether the rule applies at insertion or continuously before introducing cross-record enforcement. Generic evidence enforcement is deferred.
