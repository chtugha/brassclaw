# B1 support49 — coherent private preparation and exact original readback

Status: scoped fixture correction accepted (R472/R473/R474/R475). Parent27.

R468/R469 show that the rejected ReadCommitted helper cannot verify bootstrap
approval: require_coherent accepts only RepeatableRead/Serializable. Keep that
guard and the native failures. Do not solve concurrent insertion by weakening
approval isolation or by weakening the lost-COMMIT-ACK test.

1. Restore the historical helper's RepeatableRead transaction. Its immutable
   domain original precedes Work; do not capture today's settings or another ID.
2. If preparation fails before COMMIT is sent, drop its Transaction and the
   existing custody-aware TransactionClient before any readback. The latter
   detaches its nonrecyclable connection, freeing the pool slot; no uncertain
   connection may service the new read. No transaction or task is retried.
3. Reuse read_private_prefix_original under the acknowledged I/O deadline. It
   opens a new coherent read-only snapshot and authenticates exact request,
   preparation/program/input bytes, domain, retained root and complete Work/
   Ready/claim/terminal disposition. Return success only for that actual complete
   original. Missing/different/incomplete originals preserve preparation and
   readback diagnostics. Record a resolved preparation refusal without payloads.
4. A COMMIT failure stays outside that resolution branch and remains explicitly
   unknown, even when committed rows exist. Preserve the existing wire-cut and
   same-original reservation readback assertions; never replay native effects.
5. Review the called coherent guard, original reader and connection Drop owner;
   then strict lint/build once and run both complete original native cases:
   concurrent prepare/claim/Chat-ID collision and lost-ACK reservation. Preserve
   the separate missing-pool failure for the next correction. No Q1/Bob claim.

Continue parent27 and the existing profile20/phase19, then B1/B2/B3 after scoped
acceptance. The R466/R467 build candidate rejected by R468/R469 is not accepted.

Accepted: strict all-target lint and actual Modal build/verified collection pass;
the complete original Claim/collision and lost-ACK cases each run1/0/0 with clean
own PostgreSQL and ordinary worker. Final messages were received and Screens
ended. See [the scoped receipt](../validation/2026-12-04-private-preparation-readback.md).
Continue the separate private delivery precondition/wiring correction, explicit
qualification fixtures and held-ACK shutdown contract. Parent27/B1/B2/B3 stay open.
