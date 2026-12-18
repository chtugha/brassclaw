# Complete original PR matrix and retained startup failure

Published head: `2cce223b939fc35f5db65ffada209a1809bfde81` on
`codex/b1-catalogue-qualified-phase`. All six original pull-request workflows and
all 78 checks completed before any replacement head was pushed. Their terminal
checks are **66 success, eight failure and four skipped**. This is failed CI.

All eight actual Composition partition logs were retained once and independently
checked against their complete scheduler selections and raw/archive hashes.
The union contains **1,888 actual cases: 1,880 passed, one failed and seven existing
ignored**. It preserves all 1,884 names from preceding `a8f62bd37` and adds exactly
the four qualified account-origin cases. The ignored-name set is unchanged.
No failed/unfinished partition is treated as complete coverage.

The sole actual Composition failure is
`runtime::tests::qualified_source_review_tests::native_qualified_pure_source_rejects_swapped_subject_base_and_dependency`
in [partition 0/8](https://github.com/chtugha/brassclaw/actions/runs/49945784885/job/153945577857).
It fails while constructing the runtime, before its source-swap assertions:
`original observation I/O deadline elapsed; outcome unresolved`.
That library segment contains 203 passes, one failure and one existing ignored
case. The earlier deliberate scheduler toy failure is excluded from actual case
accounting. The raw partition log SHA-256 is
`6c0571792a2fdea5347e058fd74a87724cc43c2b7bf430006b40dd135f05bc0e`.

The subsequent isolated Linux diagnostic executes this exact case using the
source-verified R1509 program, SHA-256
`e9d4fa8a13675a9e5cf4211068fbdd2ab9f0660575a745a74203748c8e2a1560`.
Its relevant runtime source and deadline are unchanged; intervening Auth-only
changes are disjoint. It passes one actual case with zero failed/ignored in
21.40 seconds, reusing the qualified offline model files/oracle and real native
worker. Its own temporary PostgreSQL processes end before cleanup. This passing
diagnostic does not establish the original CI timing cause, reclassify that
failure, qualify the separate Auth fixture failure or certify the complete matrix.

Current native [Linux](https://github.com/chtugha/brassclaw/actions/runs/49945784885/job/153945317908)
and [Intel-macOS Composition](https://github.com/chtugha/brassclaw/actions/runs/49945784885/job/153945318004)
each pass **47 actual cases**, zero failed/ignored. Their exact case-name sets
match. Intel's raw log SHA-256 is
`401fd1bec95ca1df12c9484a8e7d9e94545a2c8ea7247fecc58cfc1534c6b741`;
its gzip SHA-256 is
`3d41ea06febd3ad8114815d0fdf196c6f8a55070884a0b2f3747911dbf0d29b4`.
Linux's raw log SHA-256 is
`7f3c669a9ef06c2a0002b856d30018d23139e129e23f94e910b517f213821dc7`.

The current three browser suites retain 57 failures: Features six, Auth 22 and
Engine 29. Their exact failed-node sets match preceding `a8f62bd37`; this is an
inventory comparison, not a causal diagnosis or waiver. The native checksum-
verified cargo-deny 0.20.2 audit still fails solely on Chrono/RUSTSEC-2026-0543;
bans, licenses and sources pass. No advisory suppression, failed-case removal,
timeout increase or CI rerun is used by this report.

Receipts live under the canonical target in `validation/pr3-ci-watch-r1486/`:
`checked-summary-current.json`, `composition-complete.json`, eight
`part*-completed.json` files with their original logs, and the current native
`*-reviewed.json` receipts. The diagnostic is separately retained in
`validation/pr3-qualified-source-repro-r1514/accepted.json` with its exact
executable/source, fixture-process end and closed logs. Actual final Screen
notifications were received; RPC acceptance and socket/session end were checked
separately. These receipts preserve the published head's failures and do not
claim full-v3 support, public tenant-wide uninstall or a fixed later commit.
