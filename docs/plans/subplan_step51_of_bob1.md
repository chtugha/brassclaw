# B1 CI — preserve actual pool capacity across resize and in-flight creation

Status: bounded pool prerequisite accepted, 2026-12-07. R522's 42 generic tests,
R531's selected-package strict lint, R529's actual-feature consumer strict lint,
all five R535 macOS and the same five R532 Linux PostgreSQL cases pass. Keep
R493's original failure and R532's separate Catalogue replay-oracle failure;
neither is a complete-suite pass. Exact original backend identity, checkout
capacity, ACK cancellation/readback and physical cleanup are verified. See
[the scoped receipt](../validation/2026-12-07-pool-capacity-and-native-custody.md).
Resume subplans 19/20 and all remaining Bob work. This repair grants no Q2,
activation, publication or full-CI completion.

## Observed defect and owner

R493's actual macOS Composition suite failed
`private_prefix_producer_held_ack_release_reuses_confirmed_connection` at the
existing `one_connection_identity` assertion: max/size/available was `(1,2,1)`,
expected `(1,1,0)`. Keep this failure; do not weaken that assertion, increase the
capacity, wait until an invalid capacity sample disappears or skip the case.

Cargo.lock selects Deadpool 0.13.1. Its actual `managed::Pool::resize` removes
permits only while allocated object count exceeds the new capacity. Unallocated
old permits survive shrinking a partly filled pool, allowing additional creates.
Returning oversized objects later does not establish that the earlier bound
was enforced. In-tree `.resize` callers are tests; ordinary pools still require
correct generic capacity/cancellation and PostgreSQL resource custody.

Upstream independently documents the defect in
[issue 504](https://github.com/deadpool-rs/deadpool/issues/504). The proposed
[PR 506](https://github.com/deadpool-rs/deadpool/pull/506) is open and explicitly
not fully reviewed by its author. Its relevant commit is
`9d725773b6bae541102e9ae6279723ea8eb6b3fe`; it is source to review, not accepted
evidence. The downloaded patch SHA-256 is
`f0fb32641a144f76862bb425af6ebf6a029017755dc06ba299232f33f047374b`.
The released package remains 0.13.1; do not invent a released fixed version.

## Sequential implementation and acceptance

1. Retain the exact released crate under the existing vendor/patch ownership,
   verify package bytes against Cargo.lock, preserve licenses and attribution,
   and document the bounded compatibility successor. Inspect the complete
   relevant upstream delta and adapt only its pool/slot/resize fix. Exclude the
   unrelated devcontainer change. Never edit the registry cache in place.
2. Audit creation, recycling, failed hooks, cancellation, return/detach, shrink,
   grow and close as one capacity protocol. Account for permits owed while
   objects/creation futures are checked out. Admission after shrink must respect
   the new limit; existing checked-out ownership must retire correctly. Do not
   introduce a second PostgreSQL pool, semaphore wrapper or test-only success.
3. Keep the upstream meaningful slot and resize cases, adding missing relevant
   cases if review finds a gap. Cover an empty/partly filled pool, zero capacity,
   shrink/grow with borrowed objects, creation failure/cancellation, hook failure,
   detach and close. A generic slot test proves that primitive only.
4. Wire the exact reviewed patch through the root Cargo owner and lockfile;
   preserve existing versions/features and supported toolchains. Run the
   smallest package/feature lint and real slot/resize tests through Screen and
   the canonical Cargo lock/target. No new standalone build tree.
5. Accept the actual native PostgreSQL held-ACK reuse/cancellation/shutdown and
   one-connection paths with real selected backend identity and physical
   cleanup. Keep exact pool-capacity assertions. Test status alone is not proof
   of connection reuse; unchanged PID/object identity and native ACK are required.
   Reuse applicable existing cases and parallel immutable remote builds; respect
   R493's two occupied local PostgreSQL groups until its actual end.
6. Preserve previous source-specific receipts. A changed dependency needs its
   relevant consumer/native regression on the changed graph before integration;
   an old binary's pass cannot certify the patch. Record the scope and continue
   the unfinished Catalogue phase and all remaining Bob work. Do not claim
   full CI, authored approval, activation or all-Bob completion from this repair.

## Applied source and bounded cleanup

`vendor/deadpool-resize` retains the verified released 0.13.1 package and both
licenses, with the reviewed relevant upstream change and an additional atomic
close/resize fix. The closed check runs under the same slot-state mutex as resize;
close wakes waiters and establishes final zero capacity under that mutex. A real
thread-race regression accompanies the upstream model/resize/cancellation cases.
The root patch changes no existing dependency versions or edges. Its lockfile
only removes the released Deadpool source/checksum for this exact path successor.

R519 could not test a dependency package outside the workspace; R520 could not
resolve uncached standalone test dependencies offline. Neither compiled anything.
R522 used the package's own locked manifest, the canonical shared native target
and Cargo lock through the existing launcher, and completed the selected tests.
This separate generic evidence is not the application's PostgreSQL result.

R518 retired only 14 inventoried superseded Composition incremental files after
Cargo-lock, no-compiler, real `lsof` positive-control and closed-file checks.
Every executable, source snapshot, receipt and permanent lock was preserved.
