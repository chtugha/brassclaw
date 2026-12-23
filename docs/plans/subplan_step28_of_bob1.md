# B1 supporting admission cancellation and PostgreSQL custody repair

Scoped implementation and acceptance complete: R156 native PG/strict checks and
R153/R155 native Linux contract coverage. See
[the exact receipt](../validation/2026-12-03-admission-transaction-custody.md).
Not activation or full Bob completion. Child of subplan 27 step 3.

1. Preserve the actual three failing original-admission CI cases and their four admission phases. Inspect current Turn lifecycle/PG CAS contracts, `pg_turn_state_store.rs::write_snapshot`, `pg_monty_admission_core.rs::{persist_reservation,check_and_start}`, shared `TransactionClient` and AckHoldTicket. The existing reservation owner detaches uncertain transactions; the snapshot/start owners still return raw pooled connections on cancellation. Do not repair this with a weaker assertion or pool saturation fiction.
2. In the existing PG snapshot mutation owner, wrap the one actual checkout in existing TransactionClient. Preserve all statement order, CAS, participant, identity and error mapping. Mark recyclable only after each acknowledged COMMIT or explicit ROLLBACK. On cancellation/transport failure detach the connection; do not spawn another write or reinterpret an unknown commit as a CAS conflict. The existing CAS loop may retry only the confirmed false/rollback branch. No libSQL state-machine or persistence-format change.
3. Apply identical existing custody to check_and_start's transaction. Keep live claim/catalogue/model checks and write semantics unchanged; recycle after confirmed commit only. Audit all exit paths and borrow/move ordering before compilation.
4. Correct the actual fault tests to assert the new real boundary: each original held COMMIT reaches the observed closed-stream terminal after interruption (EOF or transport failure, never ticket abandonment/proxy shutdown), cannot be released, and a capacity-one pool obtains a new actual backend session. Retain the actual observed close classification in the test log. Preserve original immutable bytes and exact run/claim/admission/effect counts. Never run original.admit again successfully. Do not call close early merely to demand failure after a safely detached socket.
5. For the cancellation ACK regression, arm the actual new session, interrupt its real cancellation COMMIT through the existing deadline, confirm CancelRequested via the independent fixture pool, observe closed socket, then close using exact stored cancellation. Assert only the original completion increments snapshot version; no duplicate cancellation or replacement operation. Distinguish wire close from a released ACK; all waits bounded using existing test timing contract, no sleeps or raised deadlines.
6. Review new types/ownership, acknowledged and unknown exits, hooks and feature configurations. Compile once with actual postgres,skills-db,test-support and strict affected lint. Run the three exact real PG cases, plus existing applicable conditional-write/parity cases identified by actual selectors. Preserve unchanged valid evidence. Confirm orderly dedicated PG/proxy/process cleanup. Record original failures and actual results separately; do not imply full-hosted or all-platform approval.
7. Finish this correction and return to subplan 27's next recorded CI cluster, then existing class-profile/phase owners (20 and 19). No second admission service, VM, repair queue or Rust workflow loop.

Actual acceptance selection: the three original-admission cases above plus
`native_atomic_admission_binds_input_and_rolls_back_invalid_or_rejected_commit`
and `native_atomic_child_admission_keeps_input_link_when_commit_ack_is_lost`
exercise the actual snapshot participant rollback and lost-ACK paths. The current
Turns crate exposes PostgreSQL plus in-memory/filesystem contract tests; no
current libSQL adapter is invented. A complementary native Linux Turns libtest/
integration batch compiles the changed PG owner with the supported image compiler
and exercises the existing collected contract tests; it does not claim Linux PG
runtime acceptance or repeat component qualification.

Connected fixture corrections found during acceptance:

- R154 compiled successfully but its first native case exposed an overly narrow
  EOF-only test oracle. The transport explicitly classifies reset/write/read
  failures separately from EOF; both can result from detaching the held client.
  Require actual held COMMIT, closed stream, unreleasable ACK and a new session,
  preserving the observed classification and exact original counters.
- R153 native Linux compilation/strict lint and 187 earlier collected tests
  passed. Its loop-checkpoint file exposes an older fixture still expecting
  LocalFilesystem to support version CAS, which the current owner intentionally
  refuses. Keep that refusal. Exercise generic supported roundtrip with the real
  versioned unit backend, and separately prove actual local bytes remain exact
  when a second checkpoint mutation is refused. Retain the TempDir guard rather
  than leaking fixture storage. This adds no production in-memory fallback or
  new local versioning service. Rebuild only this changed test binary on Linux;
  reuse the unchanged validated source/artifacts for remaining original binaries.
