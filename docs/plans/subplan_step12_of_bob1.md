# B1 native acceptance — running cancellation and complete confirmation

Status: scoped cancellation and complete-confirmation repair accepted on
2026-12-01. The cancellation/interpreter cases passed in r6; the remaining
confirmation/storage defects were repaired and accepted in subplans 14–17.
Subplan 17's final nine-case batch includes the genuine large Source, private
terminals/upgrade, cold delivery and lost-ACK/rollback cases. Historical failures
below retain their original meaning. Return to subplan 10 step 2b; this is not
full Q1, authored approval or complete Bob implementation.

## Confirmed observations

- Current r4 compiles. Four outcome/profile shape tests and the real SQL test
  for missing/foreign/immutable original policy references pass.
- The large Source case now has one actual parser invocation, settled native
  Admission/terminal and post-Factory delivery. Confirmation is not yet accepted.
  Its watchdog incorrectly used one utility RPC's response timeout for the
  entire workflow and asynchronous confirmation. Keep those domains separate;
  do not reduce the candidate, truncate diagnostics or manually write success.
- Running cancellation at the real blocked selection boundary fails with
  `monty_service_reconciliation_required` both in r4 and the unchanged r2
  executable. The baseline comparison is historical evidence, not acceptance of
  current code. Never change this assertion to accept a service failure.
- Clippy reports one collapsible conditional in shared outcome shape checking.
  Collapse it without a suppression or changing the shape contract.

## Ordered work

1. Keep utility communication, resource-store IO, executing-time task limits and
   test watchdogs distinct. Capture the real acknowledged task-settings revision
   for the end-to-end confirmation test watchdog; it is test observation, not a
   new product wall-time deadline or native receipt. Individual IO diagnostics
   retain their own bound. A read-only original confirmation check must expose a
   real invalid original promptly; it must not create the missing confirmation.
2. Obtain the actual existing owner/service exit classification for cancellation
   using its closed observer, within the existing bounded native test. Preserve
   the original error even after service closure; no late settings lookup,
   executable payload/traceback/secret logging or invented terminal is permitted.
3. Trace the confirmed failing service/transport/continuation branch through
   cancellation signalling, pending host-future completion, addressed Resolve,
   finish_task, accounting and CloseTask/release. Correct the owning layer as
   one connected change. Cancellation of one task must not accidentally destroy
   a healthy global VM or consume another task's pending boundary. Preserve
   task/attempt/generation fences and all pending/withheld effect custody.
4. Do not abort or discard a begun host future, replay the Recipe, synthesize a
   native receipt, restore dispatch or use the Rust agent loop. Genuine unknown
   effects remain unresolved; acknowledged rollback/no external effect is
   distinct from merely requesting cancellation. Reuse current acknowledgement
   limits and supervision, without a hidden retry loop or new timeout constant.
5. Accept the real pre-submit and running-cancel cases and existing V207 upgrade
   scenario, including exact terminal/accounting/original status and one attempt.
   Exercise unrelated work remaining usable on the same global owner when the
   repaired branch can affect instance containment. Keep lost-ACK and cold
   delivery readers in the connected acceptance batch.
6. Complete the original large Source through automatic confirmation, subsequent
   reads after smaller live settings, exact SQL evidence boundaries and original
   lost-ACK/rollback/readback. If its read-only check identifies a real consumer
   defect, repair that actual owner before accepting it. Do not treat a test
   watchdog adjustment alone as evidence of product correctness.
7. Run the affected production-feature strict lint after the coherent repair.
   Record exact source/artifacts/cases, retain failed receipts and reuse only
   still-applicable passing evidence. Then resume subplan 10; full Q1, behavioral
   and human Q2 approval, later phases and the Bob plans remain open.

## r5 findings and connected correction (not yet accepted)

- All r5a sessions ended, each final notice accepted and actually received. The
  Source original still fails in `work_inspection` after genuine settlement and
  delivery; the read observer did not yet identify its exact lower boundary.
  Add closed delivery-read phases and explicit existing failure classifications,
  without logging the candidate/report or changing the reader contract.
- Running cancellation reaches a live service, but private Factory settlement
  rejects its retained Root answer. At the blocked selection transaction,
  recheck the atomic fence after the actual transaction returns, before mapping
  its error. Use transaction custody so rollback/unknown connections cannot be
  recycled. Return the actual cancellation classification before any feed.
- At Root Resolve, an exactly equal `RuntimeError(task_cancelled)` or equal
  compute interruption exception reaches its future unchanged. It is not a
  withheld answer. Preserve different failures and every replaced successful
  return exactly as before; retain the interruption phase/accounting fence.
  Test both cases on real interpreter continuations and prove a distinct native
  Work completes on the same VM after the actual blocked cancellation.
- Move the outcome profile test module after the last production implementation
  to resolve `items_after_test_module` without an allow annotation.

The pending build/check batch must identify the large-original read defect and
accept the actual cancellation path. These source corrections do not constitute
successful native acceptance or completion of any Bob plan.

## r6 scoped native result

All eleven native cases and four outcome/profile shape cases pass, including
blocked cancellation plus a different Work on the same VM. The large Source is
not accepted: its genuine confirmation SQL grew over twenty GiB of temporary
files. Its own PG instance was stopped normally to preserve disk reserve; the
failure is a documented safety interruption. Follow
[subplan 14](subplan_step14_of_bob1.md) before returning here. See
[the scoped receipt](../validation/2026-12-01-native-cancellation-and-confirmation-gap.md).
