# B1 large original Source preparation outside the authoring transaction

Status: scoped implementation exercised through R335/R336/R340,
six genuine R338 custody cases and simultaneous R344/R345 large original cases;
see [the exact receipt](../validation/2026-12-03-source-original-preparation-seal.md).
R349 later reproduces a Source-seal deadline. Subplan 45 now accepts the
same-original coordination correction through R354/R355, all five R356 cases
and simultaneous R357/R358, using R351's actual duplicate-preparation observation. The independent
R342 runtime-start deadline and full CI/Bob work remain open.
This
extends the existing submission/private preparation/reconciliation owners;
it creates no second queue, scheduler, VM or approval authority.

1. Retain the actual R247/R251 results: both large single subjects succeed;
   the joint subject reaches the private-definition INSERT too late within the
   unchanged 2000 ms authoring deadline. V225's equivalent envelope predicate
   and checked-subject reuse are applicable improvements, but insufficient.
   Do not increase the deadline/caps, truncate the original or skip qualification.
2. Audit both actual submission callers (`pg_review_submission` and the queued
   PythonCode creation participant), unknown-COMMIT readback, Source inspection,
   `private_task_catalogue` and `review_work_reconciliation` before changing the
   lifecycle. Reuse durable AwaitingPreparation -> Ready semantics. The first
   transaction must retain the complete original subject/queue/qualified selection
   and the small original Work atomically, before reporting successful authoring.
3. Build the large typed input/capture/definition from the actual committed
   original outside an open authoring/write transaction. Never manufacture a
   RetainedValidatorSubject or a stored component snapshot from an unstaged draft.
   Restore the subject's original captured preparation, exact selected W and
   qualification/worker pins. No current defaults, requalification, replacement
   Work ID or candidate invocation. Any missing historical original stays an
   explicit readiness gap. Confirm every new producer retains the required /4
   preparation; preserve legacy Ready definitions and historical reader meanings.
4. Seal the same Work through the existing serialized, bounded write owner,
   with custody-aware connections, checked request/subject/selection identities,
   cancellation/version CAS, current required qualification and exact worker.
   Root/native admission references must be pinned before execution through their
   existing preparation contract; do not silently invent upgrade substitution.
   Reuse immutable checked data only after validating its actual stored binding.
   Do not spend the write deadline rebuilding or repeatedly parsing the complete
   large input. A timeout/lost ACK requires original readback, never native replay.
5. Connect producer-future interruption after authoring COMMIT, missing wake,
   restart, concurrent finalizers and same-ID retry to that same durable owner.
   AwaitingPreparation inspection must authenticate the real request and selection
   without pretending a Ready definition exists. Success responses, readiness and
   ordinary consumers must reflect the actual persisted phase. A wake is only a
   notification. No orphaned committed original may depend on a detached future.
6. Preserve existing formats where their actual meanings suffice. If an identity
   cannot be retained under the existing contract, design its connected successor
   in the single B2 reader/serializer owner before exposing it; never guess a
   format/migration number or add permissive fields. Keep source-only qualification
   distinct from full Q1, behavior, human Q2 and activation.
7. Review connected types, transactions, cancellation, recovery and all feature
   callers before one sufficient build/lint package. Run actual unchanged large
   joint HTTP, atomic subject/Work, rollback/unknown ACK, cancelled producer,
   concurrent finalizer, no-wake/restart and original-policy-after-edit cases.
   Use genuine PG/current native worker and real immutable originals; retain
   failures and orderly cleanup. Record precise scope and resume subplans
   36/35/33/31/27, then the open Bob steps.

Implementation uses existing Work AwaitingPreparation and Ready only. Fresh Source
subjects require their original /4 preparation. Author COMMIT retains subject,
qualified selection and the small Work; SourceReviewPreparation.complete and the
existing reconciler finish that original after COMMIT. One RR read authenticates
the actual subject through the existing opaque checked-subject owner, reused by
the shared selection reader and validator-input builder. Capture construction is
outside SQL; warm producer inspection is reused only for exact original bytes.
A serialized bounded write rechecks request/version/cancellation/current queue
and qualification, then the existing full-definition/Ready CAS seals it. Exact
readback resolves unknown ACK without replay; historical Ready readers remain.
New native tests cover capacity-one producer loss, both authoring routes, no-wake
fresh reconciler, concurrent finalizers, later Settings edits, unsealed cancellation
and a genuine runtime restart. Existing held-author-COMMIT evidence now asserts
its actual pending Work rather than a not-yet-built definition. Required compile,
strict lint, unchanged L01 and connected native fault acceptance remain pending.
