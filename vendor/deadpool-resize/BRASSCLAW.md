# Deadpool pool-capacity compatibility repair

This is the released `deadpool` 0.13.1 package, with its original MIT/Apache
license text and attribution retained (only the final extra blank line of each
license is normalized for the repository whitespace gate). The source package SHA-256 is
`3e98a7e119cd347f4201e1159b19831029e203e2d8b790547708e8157b4acf1e`.
Root Cargo patches this exact package; it does not edit the registry cache or
replace `deadpool-postgres`, transport policy, credentials or application pools.

The managed pool/slot/resize delta comes from Michael P. Jung's upstream commit
`9d725773b6bae541102e9ae6279723ea8eb6b3fe`, co-authored by Claude Opus 5.5,
[PR 506](https://github.com/deadpool-rs/deadpool/pull/506), addressing
[issue 504](https://github.com/deadpool-rs/deadpool/issues/504). That PR is open
and explicitly not fully reviewed upstream. Its code and tests require local
review and actual validation; upstream status grants no acceptance here.
The unrelated devcontainer change is excluded. Tokio's minimum is 1.37 for
`Semaphore::forget_permits`; all public package versions/features stay intact.

BrassClaw additionally serializes resize's closed check with its state mutation
and closes the semaphore before the final locked resize to zero. This prevents
a concurrent grow from leaving a closed pool with nonzero reported capacity;
waiter wakeup occurs outside the state mutex. A concurrent close/resize case
checks the contract alongside the upstream slot/model/resize cases.

`Cargo.toml` is the active normalized package manifest. `Cargo.toml.orig` and
the packaged lockfile retain upstream source/release context; the root lockfile
owns application resolution. Do not copy a later unreviewed upstream tree over
this compatibility package. Replace the patch with a released successor only
after equivalent capacity, failure/cancellation and real PostgreSQL ACK/reuse
acceptance. See [Bob subplan 51](../../docs/plans/subplan_step51_of_bob1.md).

Status: bounded compatibility repair accepted, 2026-12-07. The 42 selected
locked-package tests and strict lint pass. Real PostgreSQL capacity/backend
identity and all four held-ACK reuse/cancellation/shutdown cases pass on macOS
and Linux. See [the scoped receipt](../../docs/validation/2026-12-07-pool-capacity-and-native-custody.md).
This establishes the pool prerequisite, not full CI or Catalogue approval.
