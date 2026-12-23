# B1 original Source selection without premature input expansion

Status: checked-subject slice exercised with subplan 43; R349 reopened Source
stability and subplan 45 accepts the same-original correction with R354/R355,
five R356 cases and simultaneous R357/R358. See
[the exact receipt](../validation/2026-12-03-source-original-preparation-seal.md).
It follows the bounded Root correction in subplan 41. R344/R345 now pass the
simultaneous large cases; R342's distinct runtime-start deadline stays open.
R322/R323's earlier passing diagnoses never replaced R319's failed receipt.

The original authoring transaction still expands the complete large validator
input solely to extract submission ID, checksum, candidate and subject kind for
the small selection. The full graph has already been checked by the immutable
submission owner in that exact transaction. Standalone submissions also construct
all changed-root queue documents despite having no queue targets. Neither copy
is needed by its consumer. Full input/capture construction belongs after COMMIT,
before the existing Ready seal, as required by subplan 38.

1. Reuse the opaque transaction-bound CheckedReviewSubmission for the existing
   Engine selection encoder. Centralize its actual route/kind and wire encoding;
   retain existing full-subject constructors and exact historical meanings.
   Do not accept a public raw subject, trust flag, new format or approval claim.
2. Keep every revision/graph/CAS/request/qualification check. Retain the same
   original selection and small Work atomically. Readiness remains blocked until
   the complete captured-policy input and definition are actually built and sealed
   by the existing post-COMMIT owner. Never truncate data or enlarge deadlines.
3. Skip queue-document construction only when no queue targets exist. Existing
   bound/joint queue capture and SQL guards must keep their full checks.
4. Extend only the existing test observer with closed original I/O stage facts
   and preserve those facts in the actual HTTP regression's failure output.
   This distinguishes authoring, seal and readback failure without logging source,
   SQL text, credentials or arbitrary native payloads. Do not mask either a write
   failure or a failed original readback.
5. Review the connected types/feature variants, compile and lint once sufficiently
   through local strict/Modal builds, then run actual concurrent large HTTP,
   Source original/producer-loss/restart/cancel and queue/selection refusal cases.
   Preserve failed diagnostics, confirm owned PG cleanup and report scoped results.
   Resume subplan 27's other CI clusters and the B1 profile/phase steps afterward.
