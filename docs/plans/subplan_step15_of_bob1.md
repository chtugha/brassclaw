# B1 — distinguish completion storage failure from an invalid native result

**Scoped acceptance complete — 2026-12-01 r20.** The connected product custody,
Source/retained-Q1/catalogue and shipped-transfer cases passed in r16; the explicit
development ACK-loss case passed in r17; the exact negative-readiness/no-publication
and complete-original-readback case passed in r20 (34.29 s). Relevant strict lint,
host tests and full-feature builds passed as recorded below. This closes only
this completion-classification repair, not full Q1, authored approval or B1.
Continue [subplan 16](subplan_step16_of_bob1.md), then the transfer-size repair and
the still-open parent subplans. Earlier pending observations below are retained
chronologically and are superseded by this scoped acceptance.

Required prerequisite of subplan 14; not accepted. The real r11 rollback case
reaches `GlobalRecipePorts::finish`, where Source observation persistence fails.
`service.rs` treats every `TaskPorts::finish` error as `InvalidPortResult` and
contains the global VM with one task retained. Native execution must not be
replayed, and the clean-shutdown assertion must not be weakened.

1. Retain the r9–r11 failures, exact source/artifacts and closed owner facts.
   Preserve unknown versus failed storage and the native original. No Q1,
   confirmation, approval or successful completion follows from storage repair.
2. Extend the existing host `PortFailure` with a closed, typed classification
   for trusted review-completion storage failures. Its existing constructor is
   still a contract failure. Provide only the three actual producer categories:
   structural-review storage, component-evidence storage and Source-observation
   storage/read availability. This is Rust hosting metadata, not a Tool, user
   flag, new service, wire-approval record or permission.
3. Classify real connection/database/unresolved errors at the structural and
   Source producers. Keep malformed originals, checksum/subject/receipt mismatch,
   invalid contracts, capacity rejection and panics as contract failures. Do not
   infer categories from error text or reclassify every verifier failure.
4. In both service host-result paths (ordinary processing and progress while a
   settings exchange is held), preserve fatal contract/panic containment. Deliver
   only the typed storage failure to its original pending Python future as the
   actual safe domain error. Do not set a completed outcome, fabricate a return,
   discard another task's continuation, repeat a write or replay native work.
   Different returned finish outcomes remain fatal protocol violations.
   Preserve the pending task's actual VM account: rejected finish moves only
   from `Finishing` to `Failing`, never back to `Running`. Retain the typed cause
   in the service record and accept at most one failed finish with that exact
   reason. A successful retry or ordinary/effect port must be refused before
   calling its implementation. Test both refused transitions on the real VM.
5. In the canonical global Monty worker, handle exactly those closed completion
   storage reasons around the original finish call. Make one explicit failed
   finish carrying the same reason. No loop, new Work identity, Recipe/model/Tool
   retry or successful receipt. All other finish errors still propagate. This
   sequencing belongs to Monty; add no Rust agent-loop fallback. The existing
   installation/revision owner retains the changed canonical root, preserving
   historical root bytes and authored overrides; installation runs no fixtures.
6. Strengthen the real rollback case: verify exact failed native classification,
   a still-live same global owner, one parser invocation for that original,
   metadata-only repair with no confirmation, a distinct subsequent successful
   Source Work on the same VM and clean shutdown. Preserve lost-ACK, bounded
   readback and original legacy migration checks.
7. Exercise real service contract-failure containment and typed storage-error
   delivery on actual Monty continuations, plus successful Source/structural
   native completion and the existing interruption suite. Check production
   features with strict lint once the connected implementation is coherent.
   Reuse unchanged scoped evidence; no blanket requalification or fake receipts.
8. Record exact scope, then resume subplan 14 and subplans 12/11/10 in order.
   General phase Work, full class checks, behavior/Q2 and authored activation
   remain open. Audit the existing native verification read deadline separately
   through its actual captured/acknowledged policy before claiming full I/O
   lifecycle coverage; this completion classification does not establish it.

## Scoped host result; connected production acceptance pending

The independent `tests/monty_control` workspace passes all 22 global-host tests
and six selected real service cases. The new storage case covers all three
categories with and without a held, actually written/fsynced settings record.
Negative cases reject a successful retry, further effect dispatch and an
unclassified error with the same text. Existing refused completion, panic under
publication and child-heap cleanup still pass. This does not certify the actual
review producers or installation.

The first connected build found a missed third native-verifier consumer in
`installation_inventory_observation.rs`. All three actual consumers now share
the native verifier's typed integrity/connection/database result. Ordinary Source
maps actual storage failure to its Work finalization classification; controlled
installation retains its existing bounded build-error path and error source.
The independent qualification consumer retains its original contained failure
contract. Do not select behavior by string parsing or extend ordinary recovery
to controlled qualification by accident. Rebuild and accept these connected
consumers before closing this subplan.

## Connected r16 results and remaining development-observer gate

The r16 full-feature build passed. Three actual native custody/cancellation cases
and nine Source/retained-Q1/catalogue cases passed. This includes real diagnostics
larger than 8 MiB, rollback without parser replay, distinct subsequent Work on the
same global VM, original confirmation ACK loss and clean shutdown. The separate
fresh/repeated-start case also passed: ordinary installation transfers shipped
validation without admitting qualification work. Receipts are retained under
`target/validation/b1-component-observation-accept-20261130-{custody,source,transfer}-r16`.

The historical `installation_structure_completion_ack` test failed before its
expected intent because it still invoked ordinary installation while expecting
development qualification. Its existing fault-test owner now explicitly invokes
`shipped_validation::qualify_package`; all original negative/ACK/effect checks
remain. This is a test-only scope correction, not restored instance qualification.
Its connected development-observer acceptance remains open until rebuilt and run.
The r16 product evidence remains valid for unchanged production inputs.

The explicit development-scope ACK-loss case passed in r17 (256.98 s), including
the original real wire cut, complete metadata checks and clean shutdown. Its
Screen final notification was not delivered; the local receipt confirms the
result and the session ended. Do not retry that notification or re-run the case
merely to obtain a chat message.

The negative development case exposed another stale test assumption: complete
negative observations were incorrectly expected to permit runtime readiness.
The existing catalogue calls `require_positive_for_qualification` before any boot
catalogue publication. The test now independently requires completed negative
native records, that exact readiness rejection and no published boot catalogue;
its readback must still restore the complete original as negative. This correction
changes no product gate and grants no qualification. The r18 focused build/run is
required before closing the remaining controlled-observer acceptance.

The r19 native case reached the exact required negative readiness guard, but
`global_monty_startup::start` erased its `RebornBuildError` into an identifier-error
string. The existing runtime error already has the appropriate typed `Build`
variant. Forward the catalogue error through that variant, consistently with the
other runtime constructors; no new error service or successful fallback. The
negative test retains its exact underlying cause match. Successful-start control
flow is unchanged, so reuse r16 positive transfer/Source and r17 ACK evidence.
Run the focused negative gate and affected-feature strict checks after this fix.
