# B1 — consistent PostgreSQL outcome transfer preflight

Scoped repair accepted on 2026-12-01 after subplan 16, with the exact native
and resource receipts below. General Q1, authored approval and the complete Bob
plans remain open. Retain this plan explicitly in Git despite the subplan ignore rule.

## Verified problem and unchanged compatibility

The isolated PG proof in
`target/validation/b1-jsonb-transfer-proof-20261201-r1/` measured 4200 canonical
JSON bytes, a 4530-byte settlement request, but 5215 actual PostgreSQL JSONB-text
bytes and a 5227-byte single-field DataRow. This is representation evidence only,
not native execution, a verdict or approval. Its own server stopped normally.

The current writer checks canonical JSON/request framing, whereas later readers
check PostgreSQL's actual stored encoding. A write can therefore pass and commit
an outcome its original reader rejects. Preserve the existing roles: captured
profiles bound the actual JSONB outcome payload, canonical report/terminal bytes
and complete outgoing requests; combined original projections must additionally
fit PostgreSQL's intrinsic framing. Historical NULL profiles retain report-only
data bounds and intrinsic transfer checks. Do not silently add an operational
quota to old combined rows, reinterpret escaped old reports, truncate data,
change an original's settings or manufacture a migration to hide this mismatch.

## Exact implementation steps

1. Reinspect `pg_monty_admission_core.rs`, `pg_monty_private_admission.rs`,
   `private_work_terminal.rs`, `pg_private_delivery.rs` and every original result
   reader. Keep claim, cancellation, phase, checksum, attempt, native receipt,
   source binding and immutable Preparation checks intact.
2. Reuse `PgMontyAdmission::preflight_private_result` as the single actual stored
   representation guard. It already obtains only small lengths/checksum/carrier
   metadata before large transfers. Keep its distinction between valid capacity
   rejection and malformed original metadata explicit. Preserve exact existing
   captured/NULL profile semantics; add no second JSONB renderer or guessed
   whitespace multiplier.
3. Call that guard inside `record_private_terminal`, after the terminal and Work
   transition have been written and before returning to either caller's COMMIT.
   Use the actual claimed request/checksum already held there. This covers both
   `settle_private_native` and `settle_private_unsubmitted` centrally. A failed
   check must roll back this transaction; do not retry native work or acknowledge
   an unreadable committed success.
4. The complete terminal does not exist when `SETTLE_OUTCOME_UPDATE` executes.
   Prefer the existing complete small-header guard at the point where all actual
   fields exist over an incomplete outcome-only UPDATE RETURNING proof. Keep the
   exact current SQL constant, typed execution, CAS/count check and request-size
   counter coherent; no SQL changes are necessary merely to count one field.
5. In `private_delivery_metadata`, after an actual delivery INSERT and before its
   readback/COMMIT, apply the same guard to the now-complete original projection.
   The read-only recovery path already verifies its unchanged existing original
   and must not issue another INSERT or replay settlement.
6. If needed, carry the already verified `PrivateWorkState.request_checksum` in
   the internal `PrivateCompletionOriginal` projection. Update both actual
   construction sites (`verify_private_completion` and `read_private_delivery`).
   Do not invent a request codec, recompute provenance under current defaults,
   expose a claim or add an approval constructor.
7. Oversized actual payload/report/terminal/projection must produce an explicit
   resource failure, preserving native/effect custody. Malformed profile/hash/
   identity remains an integrity failure. Inspect actual reason-kind consumers
   first. Neither failure is a negative candidate verdict or authority to replay
   a Recipe, reset an attempt or enter Tier 2 without the repair-queue contract.
8. Correct the existing English/German
   `montyVm.executionHelp.max_ipc_frame_bytes` descriptions. Explain its actual
   Rust/VM message, private SQL request and stored JSONB outcome-transfer roles,
   retained accepted bounds and separate intrinsic PG framing. Use the existing
   setting; add no hidden ceiling or duplicate knob. Do not change provider/server
   configuration. These explanation edits do not create a new setting contract.

## Acceptance and evidence

9. Add focused real-PG resource boundary checks using actual server JSONB output,
   including escaping, Unicode, object/array separators and numeric formatting.
   Exercise exact and one-byte-over capacities and transaction rollback. Pure
   resource fixtures cannot authenticate native completion or approval; label
   that scope explicitly. Use actual acknowledged original policy where testing
   the connected private Work path, never a forged TaskReceipt.
10. Exercise a genuine native Source through settlement, delivery and confirmation,
    including its retained original after later smaller settings. Check the real
    native invocation count and absence of false Q1/approval. Include affected
    NULL-profile historical restoration and ACK/rollback consumers. Preserve old
    bytes and do not invent missing historical evidence.
11. Review all producers/readers and qualification identity dependencies together,
    rustfmt and targeted full-feature strict checks before the linked test build.
    Run the smallest connected native batch on retained actual programs. Compile
    the distinct product feature path on the activated Modal worker in parallel
    when that saves time; use separate locks and captured inputs, never duplicate
    a running local build. Respect Screen ownership and orderly PG cleanup.
12. Record exact accepted scope and resume subplans 14/12/11/10, then B1's open
    phase/check-set, behavior and human-Q2 owners. This transfer repair cannot
    activate general authored approval or close any entire Bob plan.

## Connected source checkpoint — not yet accepted

The shared stored-length guard now runs after both terminal-producing paths have
written their complete metadata, and after a new delivery INSERT, before either
transaction can commit. It keeps existing captured payload/report limits and
NULL-profile semantics. Capacity errors have an explicit resource classification;
profile/checksum corruption remains an integrity error. The verified request
checksum is carried in the existing internal completion projection at both
construction sites. The shared qualification owner also binds its actual private
settlement/terminal/delivery and PG wire-capacity dependencies; historical records
are not rewritten. English/German help explains the existing setting's effects.

A real PG resource case obtains acknowledged settings from the actual runtime,
derives a manageable test allowance from its existing source/output allowances,
and measures server JSONB overhead for escaped/Unicode/object/array/numeric data.
It checks exact capacity, one byte over, rollback without a committed second row,
NULL-profile compatibility and the unchanged original after smaller live settings.
Its temporary table has no Work or receipt; this is explicitly resource evidence,
not approval. Actual Source settlement/delivery/confirmation and historical/ACK
acceptance remain required alongside compilation and strict feature checks.

The first r25 strict pass stopped before linking because the new test lacked an
explicit `AgentLoopDriverError` import. That test-only import is now corrected;
the failed receipt is retained and establishes no acceptance. Production source
is unchanged by this correction, so the independently running r25 product build
remains scoped to its original captured production inputs.

## Accepted scope — r26 native / r25 product, 2026-12-01

Full-feature five-package all-target Clippy passed with warnings denied (20.272
seconds after the test import correction), followed by the actual worker and
Composition/Engine/Skills test build. The independent Modal Apple CLI/worker
product build passed and its collected artifacts were verified. Its production
inputs are unchanged by the corrected import in the test-only module.

Nine actual PostgreSQL test cases passed: measured JSONB exact/over capacity,
rollback and retained policy after settings changes (25.178 seconds); complete
large Source settlement/delivery/confirmation (75.867 seconds); confirmation
ACK loss and Source observation rollback/readback (29.485 and 35.009 seconds);
private pre-submit/running-cancel terminals (31.945 seconds); actual previous-
schema upgrade with both native terminals (32.037 seconds); cold-process original
delivery reading (49.829 seconds); delivery COMMIT-ACK loss without Source replay
(28.914 seconds); and controlled qualification/original readback (260.286 seconds).
The capacity case is explicitly resource-only; only the genuine Source cases
establish their native execution facts. No result or approval was fabricated.

All own PostgreSQL fixtures stopped normally, all final notices were actually
received, and every owned Screen session ended. Local evidence is under
`target/validation/b1-component-observation-strict-20261201-r26/`,
`target/validation/b1-component-observation-build-20261201-r26/` and the eight
`b1-component-observation-accept-20261130-*-r26` group directories. The directory
date prefix is historical; these executions occurred on December 1. Modal
original job: `077795ea-d227-49af-9924-4a9b9a391f11`.

This closes the complete stored-representation preflight repair. Preserve failed
r25 evidence and earlier original-profile/shape receipts at their actual scope.
Resume the named parent B1 steps; these results neither activate general authored
approval nor qualify all workflows or supported platforms.
