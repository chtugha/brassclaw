# Catalogue public-delivery original observations

Accepted B1-04/subplan 20 prerequisite. The test job started on December 1 UTC;
its native acceptance completed after midnight in the operator's Berlin zone.
This establishes pending/private exclusion, not complete class Q1 or publication.

Engine's existing `PostgresSource` query, decoder, ordering and token-budget
handling now accept a caller-owned transaction. Ordinary retrieval delegates to
the same body with its usual pool connection. Tenant, consumer, validation and
private-tag filters are unchanged. The native qualifier executes that real query
inside its acknowledged rollback-only original fixture transaction, using the
ordinary `02:orchestrator` consumer with explicitly disabled token truncation.
The legacy-form fixture has that public tag without the private marker, proving
the pending-status filter independently; other cases retain private/empty tags.

New `catalogue-rollback-original-observation/3` records retain both administrative
and actual public-exclusion observations. Historical `/1` and `/2` remain readable
at their smaller original scopes. A version tag without its corresponding data,
mixed scopes, changed budget/consumer or leaked public item is refused. No fake
approved component, live review request, Work or installed qualification is made.

## Actual acceptance

- R134: all-target strict Clippy for Engine, Composition and Skills with
  `postgres,skills-db,test-support`, `--locked` and `-D warnings`: exit 0,
  200.020 seconds.
- R133: Modal Composition libtest build with the same features and explicit
  `aarch64-apple-darwin` target: exit 0, remote 1611.279 seconds; verified local
  collection and Screen completion succeeded. It reused the activated Rust 1.98.1
  image, eight CPUs and 32 GiB, without a new image or GPU. The SDK reports the
  provider's non-preemptible billing multiplier; an actual monetary receipt was
  not returned.
- R136: the complete admitted source was copied and verified independently.
  R137 used that immutable snapshot for runtime resources; subsequent checkout
  edits did not enter the test inputs.
- R137: all four exact cases passed, zero failed/ignored: historical codec
  (0.023 s), explicit administration/public scope (0.018 s), actual PG rollback
  authoring/public exclusion (3.109 s), and independent native checking plus
  original restoration (443.207 s). Total Screen duration 452.347 seconds.
  Full source and all collected artifacts were checked before/after execution.
  No owned process or `postmaster.pid` remained after orderly cleanup.

Source manifest: `59b5fda0dc65437264e24fde8b9a141c02a9187d47b5a5c79181793e3dd5ec64`.
Modal job: `58e573c0-7769-4c45-8d04-127ae22107e6`.
Image: `im-qm70mVr4NTtFZgxk748qWZ`.
Test executable: `d146569c4971aeef6c704e6b1a9a7638df9a9a8a39fc85d38942f70962485e5d`.
Normal worker: `80a285ddb7b291ef12af850b00a6dcd6981f3312966bf8532312a15e119f0d4d`.
Final native log: `6008bd257ece97ba5a25dfaec1414b4bc35a964f8a8674cf4436647f1e516370`.
Evidence: `target/validation/b1-public-original-native-20261201-r137/` and the
controller's original job directory. Final messages were actually received and
all four supporting Screen sockets ended.

The separately prepared `/4` comparison-base extension is **not** accepted by
this receipt. Its source, targeted native regression and qualification are a
successor package. Complete profile/phase/verdict, authored behavior/human Q2,
approval, dependency migration and all Bob plans remain open. No all-platform
or green full-CI claim is made. Documentation/status prose added after the frozen
snapshot does not claim installed uptake.
