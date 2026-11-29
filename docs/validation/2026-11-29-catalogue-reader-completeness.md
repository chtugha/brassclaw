# Catalogue reader checkpoint — 2026-11-29

Accepted: the existing `PgExtensionCatalogueStore` full-list methods return all
scoped rows without their former silent 1,000-row cutoff. Delivery additionally
excludes the exact `05:validator` tag. Administration still sees pending/private
rows. Both queries order by `prompt_uid,id`; V053 does not make prompt UID unique.
No interface, additional cap/settings owner or component approval is introduced.

The real native test persists 1,002 deliverable rows, including a tied prompt
UID, a pending nonprivate row, a validated private row, and validated/nonprivate
rows differing independently in tenant, user, agent or project. It compares all
ordered identities and scoped metadata, including Unicode and source-like prose.
Fixture status labels test retrieval only and confer no Q1 or approval.

| Required check | Actual result |
| --- | --- |
| Worker test-profile build | Passed, 0.68 s |
| Composition lib-test build, `postgres,skills-db` | Passed, 369.47 s |
| Native complete/scoped/private-list regression | 1 passed, 0 failed/ignored, 2.66 s |
| Composition all-target Clippy, `postgres,skills-db`, `-D warnings` | Passed, 171.26 s |
| Selected rustfmt and whitespace | Passed |

Exact retained source and executable receipts are in
`target/validation/b1-catalogue-reader-build-20261129-r1/accepted.json`.
The 10,011 captured inputs stayed frozen through all runs. Manifest SHA256:
`4c8790434ef1dad56fc3eb0896ec8481f0ea18e5a0c75ee561576c484d8a57ef`.
Composition executable SHA256:
`5cb7b37dae3ec8754edb32467cf9e520434be7af1022614473a50a176a5de29f`.
The worker remains byte-identical to the preceding phase checkpoint.

All runs used the absolute Screen starter and canonical target; Cargo ran
serially under its existing lock. The native test used only its own temporary
PostgreSQL instance outside the already-established unchanged sandbox block;
no model, provider or Python fixture was needed. Own processes ended, no
postmaster PID files remained, all three final notifications were received and
the correct Screen socket directory was empty.

This proves the actual store methods, not a newly connected UI or full class-23
validator. The pre-existing module-wide dead-code allowance is unchanged and
its ownership audit remains open. Continue steps 3–6 in
[the catalogue subplan](../plans/subplan_step_b1_04_catalogue_rules_of_bob1.md)
for the structural checking component, qualification/phase consumption and
required versus obsolete consumers. B1-04 and the three Bob plans remain open.
This receipt and unembedded status/plan updates follow the accepted frozen build.
