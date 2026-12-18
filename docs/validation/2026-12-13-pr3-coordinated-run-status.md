# PR #3: coordinated Run status belongs to the Turn lifecycle

The [68b Engine job](https://github.com/chtugha/brassclaw/actions/runs/49196437611/job/151345653027)
passed 20 cases, reported 29 legacy startup errors, and failed the current
Recipe → model → Recipe sequence. Its helper already awaited a correlated
`completed` SSE projection, yet the next submission returned `deferred_busy`
with that same original Run still Running. Retrying or accepting busy would
hide the discrepancy.

The existing runtime projection maps ModelCompleted and other invocation-level
events to a RunStatus using the invocation UUID. For ordinary chat that UUID
also identifies the outer coordinated Turn, whose terminal acknowledgement can
follow model completion and transcript/history work. Runtime completion is not
the Turn's admission-release acknowledgement.

The WebUI projection owner now removes runtime RunStatus items for Runs that
the scoped Turn coordinator actually owns. Their lifecycle events supply the
status; independent runtime invocations retain their existing projections.
Capability activity/display data is retained. A removed state-only payload
becomes the existing typed KeepAlive, preserving its original replay cursor and
delivery offset. Owner lookup errors return a transient failure; they never
authorize execution or publish assumed completion. No submission retry,
production timeout change, new workflow loop or authority is introduced.

Affected-package strict Clippy passes (R903, 25.80s). R904 remotely built the
fresh library and actual worker, with verified collection manifest
`3b6c57d699913e344ca12a1afb8011beaa28fbf306a5dce0dde730db89c3f869`.
Its native R908 selection passed all 75 projection cases, including the new
model-completed / Turn-running then acknowledged-completed cursor-resume case,
unchanged independent invocation, gate, privacy, display and cursor consumers.
The actual runtime/WebUI bundle then reached completed state but failed its
final event allowlist because that fixture omitted typed KeepAlive. The batch
remains failed; no owned process, postmaster or worker remained.

That consumer now explicitly permits the existing cursor control frame and also
requires the real coordinator to report Completed at the first completed
projection. This revision is entirely within `#[cfg(test)]`; the product source
prefix is unchanged. Its strict compilation passes (R912), and the fresh library
consumer passes in R916 (31.43s), and current CLI acceptance passed below.
R905 ran no test because disk reserve preflight failed. R906 restored the
unchanged reserve by fully verifying
lossless archives of seven named, closed development artifacts before removing
their raw duplicates; exact restoration metadata remains in its receipt.

The separate R907 product build lost its local Modal connection. R911 reconciled
original job `a30deefd-c06a-4b8d-afc1-636d466d13db` only after the provider
confirmed the App stopped with zero tasks and zero containers, its retained
request matched, and no worker completion existed. Compiler outcome is unknown;
R910's successful status lookup was not compiler success. No duplicate build
was submitted while that original was unresolved.

The [result-polling repair](2026-12-13-pr3-modal-result-transport.md) keeps the
original FunctionCall after a transport read fault. After R907 was physically
reconciled, R914 completed the new actual product build and verified collection.

R913 built the revised library and verified collection manifest
`868ec8849e1d22c5ec2f004a9f1f6cd73343734094f119e6f0473f56e5a01d45`.
R916 executed only the previously failed Runtime/WebUI consumer, with the
actual retained worker and dedicated temporary PostgreSQL: one passed, none
failed or ignored. Source and artifact hashes matched before and after the
case, and no owned process, postmaster or worker remained. The Screen ended
with zero exit, no signal/error, and an accepted, received notification.
Program SHA-256:
`87a1e481902d969d4f6c8c2dcac9944d1e05effb8a9db6d0b27988c35c86dbf4`;
case log SHA-256:
`74fe0dd4ffb588282aef535c7c42f09e2b3c5a116d4568cb4b1b1332513acfa5`.
Evidence remains in `target/validation/pr3-turn-status-owner-native-r913`.
The 75 unchanged R908 projection cases were not repeated.

R909 passed all five selected current product cases on that fresh CLI/worker:
gateway model/Tool smoke, Recipe → model → Recipe, and PAT, Google and Notion
history isolation, **5 passed in 173.23 seconds**. Every compiled and selected
test input matched the frozen source before and after execution. Actual exact
replies, model request counts, typed history, secret isolation and duplicate
checks remain. No owned process or PostgreSQL postmaster remained. CLI SHA-256:
`03ae5a19b31fd4cb88d94d78f24ac915cabcbbe2d3c6616a0b5944e94d450396`;
worker SHA-256:
`550ec5fb6d50b1638a4687d06e08562e32df8c1b18ceedbafccae414e8c9c14e`.
The test log SHA-256 is
`f92967a564b903649f03fb3bc96748fec51e89000adee2e611b2c56e3b9a23bd`.
Detailed evidence is retained in `target/validation/pr3-turn-status-product-native-r909`.

The three current Auth history cases additionally wait for completed Run
projections before their second message and final readback. Their reviewed
test-only changes pass together on the actual Linux CI program/worker (R902,
3 passed in 65.31s); this preceding artifact does not validate the new Rust
projection correction. Full hosted acceptance of these new source changes
remains pending.
