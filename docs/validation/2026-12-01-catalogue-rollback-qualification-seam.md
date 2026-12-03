# Catalogue authoring transaction — scoped acceptance

The existing pending Catalogue author now calls one transaction-taking helper
for the actual row, immutable revision, submission, request and queue binding.
The caller still owns transaction acknowledgement, uncertain-connection custody,
bounded original readback and the post-commit wake. The helper neither commits
nor schedules work. Class/version checks and queue-before-component locking
remain in force.

This gives the closed development qualification owner the actual production
transaction body for rollback-only fixtures. Qualification must not commit
ordinary pending submissions that the live reconciler could later claim.
The connected native fixture producer, complete checking profile and phase
binding remain work in [subplan 20](../plans/subplan_step20_of_bob1.md).
No complete Q1 or authored approval is established by this extraction.

## Executed evidence

Source: `44a50ea0eac783fd26f34c9bef97598250ce79d0` plus the reviewed store/test
extraction and subplan correction. Frozen Modal source manifest:
`c687ac2916f15c060c150961b055e46cc6ff6b107f61dda3592786684ea6d386`.

- Formatting and six-package actual-feature all-target strict Clippy passed.
  Command and source are retained in
  `target/validation/b1-catalogue-transaction-20261201-r38/`;
  strict check duration 23.323 seconds, log SHA-256
  `5704bf9dabb8de6d411530de06602b53949a00da6c0e6dd066009dac96b9561d`.
- Actual Apple ARM Composition library test build on Modal image
  `im-qm70mVr4NTtFZgxk748qWZ`, Rust 1.98.1, environment `brassclaw`, job
  `1503fb1d-eb39-4206-bef5-d6d7e0876fcf`, passed. The command uses
  `cargo test --locked -p brassclaw_reborn_composition --features
  postgres,skills-db,test-support --lib --no-run --target aarch64-apple-darwin`.
  Build/package duration was 642.514 seconds. The collector verified the exact
  402,910,624-byte harness, normal Monty worker and embedded pgvector package.
  Harness SHA-256:
  `b907a99ba2d2fc24e7dd6691f973df3e3f5cc9bb41d479ded0c3ea296cfaeb49`.
- The exact collected harness passed the existing native UUID-routing case.
  This qualifies test-package transport, not PostgreSQL or general runtime
  behavior. The independent Apple test mode was activated and read back ACTIVE
  for that exact image/job/worker; ordinary product activation is separate.
- The same harness then ran all three `pg_extension_catalogue_store::tests::`
  cases on macOS, with three independent bundled temporary PostgreSQL instances:
  original metadata/listing, queue-insert fault/rollback/idempotent retry, and
  the new production-transaction rollback-only fixture. All three passed,
  zero ignored; test duration 2.79 seconds. The new case forces the real
  deferred guards, reads the complete original and queue binding, detects a
  changed current row without changing the original, acknowledges rollback,
  and proves all seven affected row/request/work counts remain zero.
  No postmaster remains. Evidence:
  `target/validation/b1-catalogue-transaction-native-20261201-r39/`, log SHA-256
  `d7bf871768504f571d154accaad48071aa983824ca70b66bb5001948907a6f6d`.

The strict, successful Modal and native Screen sessions ended; the initial
failed Modal session also ended. Their final notifications were accepted and
actually received; the recorded socket directory has no remaining session.
The PostgreSQL run used the existing authorization for its own temporary servers
outside the unchanged sandbox restriction. It used no forced shutdown/watchdog.

## Initial collection failure and limits

Original job `e035a873-3e91-4d31-9192-4bc3a2c6d009` completed Cargo successfully
but its collector rejected the test artifact. The existing self dev-dependency
enables `test-support`; the original declared feature contract omitted it.
The original SDK exception, successful Cargo finish and stopped app with zero
tasks were verified and retained as terminal failure evidence. No successful
artifact receipt, native acceptance or activation was invented for that job.
The succeeding invocation declares the effective feature explicitly. It reused
600 cached dependency artifacts but rebuilt some project artifacts; complete
cache reuse is not claimed. A local preflight refusal is the next build-owner
repair, so this discrepancy is caught before paid execution.

These scoped checks do not certify the full hosted CI matrix. Its separate HTTP
test expectation, Linux runtime ABI and Chrono maintenance failures are open.
No private uncompiled fixture draft is part of this accepted source package.
