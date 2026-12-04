# B1 support48 — complete native descendant transcript fixtures

Status: scoped fixture correction accepted (R458/R459/R461 and unchanged R451).
Parent: subplan27. No production admission policy or complete Bob claim.

R450 proves that direct child-store admission still invokes the real
PgTranscriptAdmission in the shared snapshot transaction. A real parent alone
is insufficient. The previous bypass assumption was incorrect. Keep this
participant and all atomic binding/scope checks; do not mock or disable it.

1. Accept genuine owned input messages for the child, queued grandchild and
   all1000 sibling fixture threads through SessionThreadService, then use their
   returned msg:ThreadMessageId references. Keep the fixture worker stopped,
   actual store admission, parent/child lineage, caps and original idempotency.
2. Use the actual parent's explicit owner for these same-owner descendants,
   consistent with their existing owned transcript metadata. The store copies
   the requested scope unchanged; ActorFallback is not resolved by its binding
   participant. No production ActorFallback interpretation is changed.
3. Create actual Subagent lineage metadata before its initial thread creation:
   ensure_thread deliberately returns an existing record without updating it.
   Preallocate the requested child RunId with the real ID API, bind that ID in
   metadata and admission, and require the acknowledged ID to agree. Preserve
   the actual parent result reference and native completion-observer behavior.
4. Keep terminal-middle-child traversal, all1000 siblings, exact foreign-scope
   refusals, one whole-tree snapshot CAS and corruption/read/restore assertions.
   No row quota, skipped assertion, deadline increase or fabricated completion.
5. Review the complete connected fixture, real owner/participant/ID interfaces
   and selective imports before one test build. Run affected lint and the actual
   failed Cancellation case with its ordinary worker and own temporary PG.
   Reuse unchanged R451 audit evidence; no new shared helper/type changes it.
   Require real process cleanup, source/artifact identities and exact summaries.

After scoped acceptance, continue remaining subplan27 private original/race and
real model-artifact prerequisites, then complete profile20/phase19, B1, B2, B3.

Accepted evidence: strict all-target Composition lint with the actual features,
verified Modal test/ordinary-worker build and the complete native Cancellation
case pass. All1000 siblings, terminal-middle-child traversal, single snapshot
commit and actual corrupt/read/restore assertions ran. The full component
Deployment case also passes with the genuine frozen model/Python prerequisites.
Both own PostgreSQL processes ended, final messages were received and Screens
ended. See [the scoped receipt](../validation/2026-12-04-native-transcript-fixtures.md).
This closes support48 only; parent27, complete Q1 and all Bob plans remain open.
