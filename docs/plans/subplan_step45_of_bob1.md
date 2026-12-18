# B1 same-original preparation coordination before capture

Status: scoped implementation accepted by R354/R355, all five actual R356
cases and simultaneous R357/R358; see [the exact receipt](../validation/2026-12-03-source-original-preparation-seal.md).
R349 and the separate startup/full-CI findings remain recorded.
Existing InstalledMontyCatalogue/private Source preparation owner only.

R349 fails after acknowledged authoring at source-work-seal. R351 is an
authenticated read-only probe of its own dedicated native cluster. It records
two backends for the same original Work/key: one granted advisory lock and
definition INSERT (1075.421 ms), one waiting on that exact backend/key
(263.859 ms). Both callers have already constructed the full capture before
requesting that SQL lock. R351/R352 pass but are diagnostics, not erasure of
R349. Reports and earlier completion labels are corrected before publication.

1. Coordinate only the same Work in the existing catalogue before pending-original
   reads, native reinspection and capture construction. Use a short synchronous
   weak registry and an owned asynchronous per-ID mutex, not another queue,
   scheduler, VM, authority or cached successful result. Different IDs stay
   independent; dead weak entries are reclaimed on the next acquisition.
2. No PG connection is held while a caller waits. Drop/cancellation releases its
   waiter/owner normally. After acquisition, reread actual original state and
   keep every qualification, queue, cancellation and Ready/definition check.
   Retain the SQL advisory lock/CAS for other processes and uncertain outcomes;
   process-local coordination is not durable ownership or COMMIT evidence.
3. Use a genuine pending-original regression: hold one coordination gate, poll
   its real preparation future to pending, then complete a different original
   over the same capacity-one pool. Verify the held original remains unsealed,
   release its gate and complete that same original. Existing concurrent
   producer/reconciler, cancellation, lost-ACK and restart cases remain required.
   Do not manufacture a Source verdict or change receipt/readiness semantics.
4. Review all callers/Send/lifetime/drop paths, then one joint strict/Modal batch
   and native gate, same-original race, large simultaneous originals and genuine
   ACK/cancel cases. If a failure remains, preserve its actual stage before the
   next correction. No larger deadline/quota, skipped SQL guard or blind retry.
5. Record exact scope, finish subplans 38/43/27 and then B1 profile/phase work.
   The native port/directory slice has independent R346/R347/R348 acceptance;
   startup R342 and other CI/Bob steps remain open.
