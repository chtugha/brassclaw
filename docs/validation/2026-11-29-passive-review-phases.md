# Passive review phase checkpoint — 2026-11-29

Accepted scope: separate preparation storage and restoration under the unchanged
review subject. This is not qualified full Q1, phase execution, human Q2, approval
or activation. B1-07 and all three Bob plans remain open.

V218 extends the existing selection table with `(submission_id, phase)` identity.
Historical rows default to `original`; their bytes/checksums and V211's exact
selection uniqueness/foreign key remain unchanged. Original APIs and reconciler
discovery explicitly select that phase. The two successor SQL functions preserve
their complete predecessor bodies except for their original-phase fences.

The strict `/4` envelope records `q1` / `phase-preparation-only`, the exact graph
and captured policy. Its encoder counts complete escaped bytes before allocating.
Restoration reads the bounded canonical policy carrier before the full envelope
and uses that policy, not current defaults. The existing inner selection checker
remains the sole manifest/revision verifier. Joint subjects retain their shape.
Private capture and Source admission explicitly reject a subsequent passive
phase; storing it creates no Work, verdict, dispatch or approval.

## Actual checks

Source was frozen across all compilation, native execution and strict lint.
`target/validation/b1-phase-build-20261129-r1/accepted.json` retains the checked
source, artifact and receipt hashes; source manifest SHA256:
`a6ff007c1ff98078ba4b5c2887560f7917a2db687b5582c16e91f5c9fa2de0d9`.
All 10,009 selected inputs were compared before acceptance. Actual executable
dep-info was checked against that inventory, including the migration directory.

- Real Monty worker test-profile build: passed, 3.07 s.
- Composition lib-test build with `postgres,skills-db`: passed, 701.72 s.
- Engine `retained_selection_contract` build with `skills-db`: passed, 32.73 s.
- Actual single-root Source plus separate phase: 1 passed, 28.39 s.
- Actual joint Source matrix plus separate joint phase: 1 passed, 41.97 s.
- Historical `/1` preservation and unqualified `/2` rejection: 1 passed, 28.24 s.
- Actual Pure Case return/exception/contract-defect chain: 1 passed, 28.77 s.
- Existing PG selection extension/integrity/original-limit tests: 3 passed,
  4.90 s combined.
- All-target Clippy for Reborn, Composition, PG, Engine and Skills, with
  Composition `postgres,skills-db` and `-D warnings`: passed, 198.71 s.
- Selected rustfmt, whitespace and exact copied-SQL-body audit: passed.

Each native selector resolved to exactly one actual nonignored test. The new
single/joint regressions check both stored originals, exact retries/conflicts,
invalid/missing/null/unknown/duplicate fields, forged candidate/graph hashes,
Source refusal, unchanged confirmation/Work, retained V211 FK and restoration
after an actual acknowledged settings change. Historical Pure Case acceptance
is separately exercised; it is not a claim of full Q1 qualification.

Artifact SHA256 values:

| Artifact | SHA256 |
| --- | --- |
| Worker | `7ca1959e2a8029e43a2e48611e73fd416c77ce0ee89a2ccdb250d1a5632ce52b` |
| Composition | `6cfc0959871d7da9ebaf522e29398d1c2e22990d89c3e684fb34ec8799d86aad` |
| Engine test | `491807b45d000871ad32dc8026efc212c7afd3e7c04d2d24055765dd23cf043c` |

Runs used the absolute Screen starter, current chat, canonical target and serial
local Cargo lock. Native tests ran concurrently against their own temporary PG
instances outside the previously established unchanged `shmget` sandbox block;
no existing/product database was used. Own native processes ended and no
postmaster PID files remained. All five final Screen notifications were actually
received; the correct socket directory reported no remaining sessions.

Remaining connected implementation is in
[the phase subplan](../plans/subplan_step_b1_07_review_phases_of_bob1.md): qualified
required-rule/behavior coverage, distinct phase Work/run and settlement custody,
phase-aware reconciliation, real verdict and exact-view human approval. Existing
general authored approval stays closed. Temporal dependency replacement and
hosted required-check acceptance remain separate open work; no branch protection
bypass or whole-product completion is inferred from these results.

This receipt and unembedded status/plan updates follow acceptance; they do not
change the compiled product inputs or claim installed uptake.
