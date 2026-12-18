# PR 3: complete published-head matrix and targeted ARM retry

Tested published source: `a8f62bd371fff30f36fa59c2b1f2d873e5dd4226`
on `codex/b1-catalogue-qualified-phase`. This receipt covers that commit,
including the checked audit-installer and replay-wait corrections. It does not
qualify subsequent Auth changes, which have their own scoped receipt.

All six original pull-request workflows and all 78 original checks finished
before any retry. The original matrix had 66 successes, seven failures, four
skips and one cancellation. The complete original logs remain retained.

The [Composition matrix](https://github.com/chtugha/brassclaw/actions/runs/49926390345)
executed all **1,884 actual scheduled cases** across eight partitions:
**1,877 passed, zero failed and seven existing ignored**. Independent acceptance
compared the exact emitted case names, partition schedules, summaries and raw
log hashes. The complete preceding 1,884-case inventory and the same seven
ignored cases are preserved; no required scenario was removed.

The [native Intel Composition job](https://github.com/chtugha/brassclaw/actions/runs/49926390345/job/153878469448)
passed **47 actual cases**, zero failed/ignored, including native PostgreSQL
selection, retained execution/Q1 and model-host compatibility. Its exact case
set matches the native Linux job. Intel raw-log SHA-256:
`2ed8af87f0532929c6d7a78d68b547757f038a5ab03ac3fc8a6055a1e7ecd6b0`.
Linux/macOS Control each passed 189 actual cases; native Linux Composition
passed 47. Platform repetitions are not added to the unique matrix inventory.
The Replay gate passed 14 actual cases across six binaries, zero failed/skipped.

The original ARM memory job acquired no runner and executed no steps. GitHub's
annotations reported hosted ARM64 capacity constraints. After preserving and
accepting the complete original attempt, a single-job retry was requested for
that cancelled job. The
[actual retry](https://github.com/chtugha/brassclaw/actions/runs/49926390345/job/153934688241)
obtained runner `1000049964` and passed **six actual native memory/containment
cases**, zero failed/ignored, plus the portable host-adapter check. All its steps
and the final Tests aggregate succeeded. Retry raw-log SHA-256:
`f6b81a2bce38ef66207d8a9b6d0efba4dd7ef97ada5802ff3f6d366a99c0c930`.
Other completed gates keep their original execution evidence; copied job
metadata in the latest attempt does not establish a new execution.

After the retry, all 78 current checks are terminal: **68 success, six failure
and four skipped**. **Tests (Reborn) is successful.** The six failures are the
three required browser groups, their E2E aggregate, cargo-deny and its Style
aggregate. Required browser output still has 57 failures: Features 6, Auth 22
and Engine 29, with the same failed-node sets as the preceding checked baseline.
The checksum-verified native cargo-deny 0.20.2 audit fails solely on
Chrono/RUSTSEC-2026-0543; bans, licenses and sources pass. No advisory waiver,
scenario suppression or full-v3 acceptance is claimed.

Retained independent receipts: `$CARGO_TARGET_DIR/validation/pr3-ci-watch-r1456/checked-summary-current.json`,
`$CARGO_TARGET_DIR/validation/pr3-ci-watch-r1456/native-composition-macos-a8f62bd-reviewed.json`
and `$CARGO_TARGET_DIR/validation/pr3-arm-retry-r1483/accepted.json`. Each completed Screen's
actual final notification, accepted delivery, exit/signal/error data and socket
termination were checked separately. The PR description was updated and read
back exactly against its unchanged published head.
