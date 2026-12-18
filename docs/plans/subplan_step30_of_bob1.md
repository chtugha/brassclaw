# B1 supporting large original-queue authoring without redundant body transfer

Status: scoped implementation and acceptance complete. Child of subplan 27 step 3. Existing owners
are Skills `review_queue_binding.rs`, Composition `validation_review.rs` and
`pg_review_submission.rs`, and V206's immutable original-binding constraints.
No new format, migration, authority, retry path or configurable limit is planned.

R195 actual-feature strict lint, R196 Modal compilation/verified collection,
R197 immutable source and all eight R198 native queue cases pass, including the
unchanged large HTTP input/deadline. The independent real heartbeat/shutdown
fixture also passes at R187. See [the scoped receipt](../validation/2026-12-03-ci-original-queue-capture.md).
Full hosted CI, complete Q1 and all Bob plans remain open. Continue subplan 27.

1. Preserve R169's real native failure: the escaped legal revision plus actual
   formatter output produces a seal above 64 MiB. The existing passive I/O
   observer records authoring_transaction/deadline, original policy revision 1,
   author_commit_started=false and no lost COMMIT acknowledgement. The actual
   build succeeded; the case failed and its own PostgreSQL resources are clean.
   Keep the HTTP, revision, full-original, strict parsing and timing contracts.
2. Audit both callers of queue::retain_in_transaction. The ordinary authoring
   transaction locks queue keys, all queues, then components, verifies complete
   queued projections and retains the immutable subject/request before inserting
   bindings. The other caller is the native forged-binding regression. V206's
   BEFORE INSERT trigger independently binds subject, candidate/base revision,
   complete locked component/queue/proposed bytes; the checksum constraint binds
   stored bytes; deferred constraints require the exact complete changed-root set.
3. Replace the redundant fresh-insert whole-body roundtrip with INSERT RETURNING
   the actual stored queue/submission/component IDs and stored checksum. The
   unchanged V206 CHECK independently computes SHA-256 of stored binding_bytes
   before INSERT can succeed; do not compute that same full-body digest again
   in RETURNING. Check every returned field against the locally constructed
   closed Binding and exact bytes before returning it. Caller-supplied checksum
   alone is insufficient; the actual constraint must be regression-tested. Preserve
   transaction custody, final COMMIT/deferred constraints and error propagation.
   Reuse the identical small original-request/root-membership check for fresh
   construction and historical reads; invalid membership must fail before COMMIT.
   The constructed value remains transactional, not commit or approval evidence.
4. Preserve full strict existing-original reads, canonical encoding, subject and
   membership checks, historical after-Q2 restoration and same-ID conflict
   behavior. Do not silently downgrade records or reinterpret old seals. Do not
   skip SQL integrity or weaken duplicate/unknown-field handling. If further
   redundant transfers occur, trace their actual owning callers before changing
   them; do not extend a deadline to conceal the regression.
   R177 still timed out before COMMIT. R181's read-only activity samples locate
   the last active operation at the real binding INSERT, following redundant
   full-row overlay/agreement roundtrips. Capture the locked component bytes,
   overlay and complete changed-root agreement together through the existing SQL
   functions. Preserve queue-before-component locking, scoped identity/class,
   full returned fields, independent INSERT verification and historical readers.
   R182's isolated SQL cost comparison found only a small improvement from
   replacing jsonb_each with key iteration; do not add a migration for that
   insufficient change. No applied migration or stored seal format changes.
   R186/R192 still reach the authoring deadline at the INSERT. R193 measures
   full-body SHA twice at 299 ms versus 147 ms once, and finds no useful gain
   from disabling TOAST compression. Preserve the existing storage policy.
   Reuse the independent checksum CHECK and return its acknowledged checksum
   without a second digest. With no proposal, transfer the component carrier
   only once and parse that same original for the reviewed row; retain the SQL
   agreement against that row. With a proposal, retain the actual overlay.
5. Self-review the entire connected diff against genuine forged proposals,
   changed roots, concurrent originals, pre-COMMIT cancellation and unknown COMMIT
   readback. The ordinary caller ignores the transactional binding return value;
   only acknowledged commit returns an authoring receipt. Retained originals and
   effect custody must survive every error without automatic replay.
6. Run strict affected Skills/Composition lint with actual supported features and
   one required test artifact build. Run the unchanged large HTTP acceptance and
   existing focused real PG original-binding/forgery/concurrency/replay cases.
   Extend the real native metadata fixture with missing request, wrong root count
   and unrelated queue membership: the genuine INSERT succeeds provisionally,
   construction returns Invalid before COMMIT, and acknowledged rollback removes
   the provisional row. These cases must not rely on deferred-constraint failure.
   Require actual selected tests and owned cleanup. A continued failure remains
   open and must be diagnosed through the existing I/O observer; no raised cap,
   sleep, skipped assertion or fake successful subject substitutes for repair.
   Include real PostgreSQL out-of-range JSONB numbers in both proposal/absent
   branches and require typed InvalidPayload instead of a panic. Challenge the
   checksum constraint with a genuine stored binding and one altered digest
   digit, identify the actual SHA constraint, and prove the original remains.
7. Record exact source/artifacts, outcomes and failed receipts. Update changelog
   and the existing status/plan ledger only after acceptance, then return to
   subplan 27's other CI clusters and eventually subplans 20/19. This supporting
   performance repair cannot establish complete Q1 or close any Bob plan.
