# B1-07 prerequisite: private preparation connection custody

Status: bounded change accepted, 2026-11-29; see
[the exact r12 receipt](../validation/2026-11-29-private-preparation-custody.md).
This extends the existing B3
admission/catalogue owners for their actual B1 consumer. It creates no workflow,
queue, approval path, native result or replacement Work.

Observed r8: the full-feature test build and strict all-target Clippy passed.
All three original Source custody/cancellation/restore cases passed against that
artifact. The new preparation test failed: its original observation watchdog
expired before the selected BEGIN hold was observed. This is not acceptance of
the new cancellation boundary. The next diagnostic revision races the actual
caller result against the wire observation and checks the priming connection's
backend identity; it retains the same watchdog and all custody assertions.

Observed r9–r10: the original caller completed successfully before the hold.
Passive r10 transport facts show the matching Bind and exact frontend Query
were both observed on the selected backend, without selector reset. The proxy
recognized only the `BEGIN` command tag, whereas PostgreSQL defines a separate
[`START TRANSACTION` tag](https://github.com/postgres/postgres/blob/REL_16_STABLE/src/include/tcop/cmdtaglist.h)
and the pinned tokio-postgres 0.7.18 transaction builder emits that statement.
Correct the existing transaction-start ACK recognizer to accept these two exact
tags only after the same exact-query/Bind/backend checks. Retain passive,
generation-local diagnostic facts without recording SQL or parameter values.
This changes real test fault selection, not product completion or approval.
The corrected cancellation regression remains required before acceptance.

Final r12 result: the corrected private cancellation and real HTTP snapshot cases
pass, three contract/reference cases pass, and full-feature all-target Clippy
passes for Reborn, Composition and PG. The source freeze now includes separately
embedded references/test helpers and is checked against actual compiler inputs.
Earlier successful chat/intent/Prefix and Source cases retain their exact scoped
reuse; failed intermediate records remain unchanged. All owned Screen sessions
ended and final notifications arrived. Full-Q1 phase carriage, terminal writers,
metadata deadlines and the separate CI subplans remain open.

1. Replace the raw connection in `PgMontyAdmission::persist_reservation` with
   the existing `TransactionClient`. Recycle only after acknowledged COMMIT in
   both the private-read and ordinary-chat-write branches. Preserve all claim,
   identity, lock, conflict and error checks and original admission keys.
2. Use that same custody owner in `InstalledMontyCatalogue::capture_private_original`.
   Each successful domain branch marks the connection recyclable after COMMIT
   and releases it before native inspection/source construction. An error or
   cancelled BEGIN/read/COMMIT discards the uncertain connection. Do not hold a
   SQL transaction across parser execution, or add a new pool/deadline/retry.
3. Exercise both BEGIN-cancellation boundaries against the actual runtime's
   size-one proxy pool and a genuine private Source Work claimed by the real PG
   store/Factory participant. Stop the fixture Worker gracefully before manual
   claiming so it cannot race this controlled metadata test. Retain the actual
   Factory host/admission; do not manufacture another key, fake a chat or write
   a claim/terminal directly into SQL.
   Call capture through the existing `MontyCatalogueProvider` port, as the
   production Factory does; the implementation method is intentionally private.
4. Prime each real wire selector with a read-only bound marker. Hold the actual
   BEGIN acknowledgement; assert that the corresponding original owner reached
   its BEGIN boundary. Abort only that test caller. Require peer closure, a
   different backend session from the same pool, unchanged immutable originals
   and zero native submissions/effects/completions. Release no withheld ACK as
   success. Then run the original reads normally and fence the genuine claim
   through the store before orderly runtime/PG cleanup.
5. Compile once after connected review; run this real regression and applicable
   original Source/custody cases, plus affected full-feature strict lint. Reuse
   unchanged canonical checking-function qualification; these custody changes
   do not change those definitions or their fixture factories.
6. Record exact scope and resume B1's complete-Q1/behavior/approval work. The
   separate private terminal writers and full metadata-deadline contract remain
   B3-06 obligations; this bounded read/preparation repair does not claim them.
