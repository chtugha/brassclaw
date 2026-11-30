# Supporting workflow-record custody — 2026-11-30

Accepted scope: step 1 of [the B1 persistence subplan](../plans/subplan_step10_of_bob1.md).
`ReviewAdmissionSource` carries the actual installed catalogue's acknowledged
resource-store source into `persist_workflow_review`. Each call captures one
validated deadline for its write and any fresh readback. There is one metadata
write, never an automatic second write or native execution.

Both write and read-only RR transactions use the existing `TransactionClient`.
Only an acknowledged COMMIT permits recycling. After a failed/timed-out write,
that future/client ends before bounded readback through the same pool. Readback
requires exact ID, Recipe/version, selection bytes/hash, kind and evidence bytes/
hash. Missing, conflicting or unreadable originals remain errors; retained error
values preserve the actual record. No completed task or approval is fabricated.

Newly constructed structural inspection records derive their ID with standard
UUID-v5 from an explicit versioned domain, exact selection and complete report/
success fields. These are reusable selected-variant source facts, not candidate
or task execution evidence. Identical reconstruction therefore recovers the
same bytes. Distinct behavioral execution identities and all immutable historical
records retain their existing meaning and format.

## Actual acceptance

All seven native selectors pass, one selected case each, zero failed/ignored:

| Native selector | Seconds | Scope |
| --- | ---: | --- |
| `native_workflow_observation_recovers_commit_ack_and_bounds_locked_readback` | 25.01 | Real inspected canonical graphs; actual lost COMMIT ACK through one capacity-one proxy pool; new backend session; identical reconstruction/single row; real trigger rollback and exact retry; acknowledged live deadline plus actual table lock bounding write/readback |
| `run_q1_validation_retained_passes_and_persists_evidence` | 24.17 | Existing actual private structural Work/global driver/evidence/settlement |
| `catalogue_original_work_reaches_global_driver_and_confirms_both_structural_outcomes` | 25.41 | Original-bound actual positive and negative Catalogue execution |
| `native_qualified_pure_source_original_reaches_existing_worker` | 24.29 | Unchanged qualified Source caller and ordinary transferred startup |
| `actual_structural_reviews_retain_exact_source_and_are_not_combination_approval` | 3.00 | Existing native inspection and exact persisted structural records |
| `behavioral_records_require_actual_execution_and_keep_failed_expectations_and_commit_evidence` | 8.78 | Actual native behavior, negative expectations, deferred COMMIT rejection and retained original recovery |
| `retained_workflow_review_uses_each_steps_accepted_limits_for_complete_handoff` | 1.90 | Existing actual large handoff and original per-step bounds |

Composition/Engine/Skills production-feature all-target Clippy passes with
**`-D warnings`**, no warnings or suppression, **175.31 seconds**. No additional
release/default/hosted CI/Modal/platform acceptance is claimed. The contained
shared fixtures use the real host bootstrap policy; runtime cases use actual
live acknowledged settings. No mock database, synthetic receipt or model result
substitutes for these tests.

Tests used dedicated temporary PostgreSQL under its preauthorized sandbox
exception, offline pinned model data and the retained local worker. They shut
down normally; no own PostgreSQL/Monty/compiler processes or PG PID files remained.
Every owned Screen session ended and its final notification was actually received.

## Exact source and artifacts

Base `f4a7d57918638da4f2484bdcef95be13996becfe` plus this reviewed packet;
Rust **1.98.1**, unchanged canonical target and common three-package feature graph.
Final build: `target/validation/b1-workflow-record-custody-build-20261130-r3/`.
**10,051** captured inputs cover all **1,753** actual compiler inputs/SQL members.
Source manifest SHA-256:
`be9fcef4ffcd4280f2c67cbb72ff02f0f60a2383917e75e984490cd9e7da4c44`.
Worker build: 0.62 seconds; lib-test build: **323.32 seconds**.

Retained executable SHA-256:

- Composition: `24ce192d9dbe6ac42a456ff223c96c5ebcb5394dedb5634eb0fe7739d3e327f2`.
- Engine: `fecf17b973dcf4efc7fc2d3c19307586c3b6553e3627af72419e230b46eca337`.
- Skills: `103ab3352aa4fbf6be825f8c720fcbb5336ac70ccbbf39ea0107518357b62146`.
- Worker: `7ca1959e2a8029e43a2e48611e73fd416c77ce0ee89a2ccdb250d1a5632ce52b`.

Exact commands/features, source/artifact hashes and logs are in the final build's
`build-results.json`, `source.json`, `source-after.json`, `artifacts.json` and
`compiler-input-check.json`. Native results:
`target/validation/b1-workflow-record-custody-accept-20261130-native-r3/result.json`.
Strict result:
`target/validation/b1-workflow-record-custody-strict-20261130-r3/result.json`;
log SHA-256 `7b7141325c2f6fd95ae1b5454cb9f61bfc85f7b093186665c1c2b6baa9748e0b`.

The first compile exposed nine missed callers in the separately included
`tests/monty_control/tests/support/q1_review_fixture.rs`. They now explicitly use
the real selected host bootstrap policy. The next launch stopped at the disk
guard before Cargo. All failed logs remain. Audited cleanup preserved exact
historical executable copies, current static/linked outputs, current test codegen,
active resources and evidence. It also removed completed normal-library
incremental cache to meet disk policy; a future source change may consequently
rebuild more normal-library work. No guard was weakened.

Only verified unembedded plans/status/this receipt change after acceptance;
compiled source and the embedded changelog stay unchanged. Step 2 still owns the
fixed Rust/SQL record-capacity constraints, captured policy/reader cutover and
legacy Q1 evidence deadline. Full class Q1, phase Work/verdict, behavior/human Q2,
authored approval and all Bob plans remain open.
