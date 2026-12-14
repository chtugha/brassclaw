# PR 3: complete Composition target scheduling

The published `4b0ab0964` run completes its four Composition library partitions:
1,555 passed, three failed and seven existing ignored cases (1,565 total).
The failures are the large Source pair seal and the original Catalogue/Prefix
and delivery-acknowledgement completion waits. Its reached integration targets
also fail the NoBody diagnostic and the old Gmail account-selection fixture.
Library failures prevent Cargo from reaching later integration targets in two
partitions, so this is not complete all-target coverage.

[Original Tests run](https://github.com/chtugha/brassclaw/actions/runs/49323459227)
finishes without cancellation. Across its six PR workflows, checks report
54 successes, 11 failures, four skips and three cancellations. Aggregates are
included in those counts. The three macOS arm64 cancellations carry hosted
runner acquisition/capacity annotations; they are not passing platform checks.
Cargo-deny still rejects unmaintained Chrono/Chrono-TZ, and the Features/Auth/
Engine groups retain their separate failures.

The scheduler now passes Cargo `--no-fail-fast`, preserving a failing target's
exit while continuing the remaining targets. The exact positive test filters,
complete unique discovery, original ignored cases and single-case execution
inside each runner remain. Eight hosted partitions replace four to shorten
future full cycles; no case deadline, assertion, profile or inventory is removed.
Other package matrix entries remain unchanged.

The existing four scheduler tests pass against their real tiny Rust libtest:
disjoint complete selection, failure propagation, exact-name filtering and
invalid/empty discovery. The actual workflow jq expression yields all eight
Composition entries and the unchanged single entries for other packages.
A separate dependency-free Cargo fixture goes through the actual scheduler main:
its deliberately failing library target is followed by actual integration-target
execution and Cargo's final target-failure diagnostic. Its collector expects the
panic name and FAILED on one line and fails because real panic output separates
them. Complete logs and the execution marker are recovered without rerunning;
that probe's exact Cargo exit code was not retained. The existing scheduler
self-test separately verifies failure-code propagation.

Local receipts: `/private/tmp/pr3-partition-r1094-result.json` and
`/private/tmp/pr3-cargo-target-failure-r1094-result.json`; original complete PR
observations remain in `target/validation/pr3-ci-watch-r1073/`. Whitespace checks
pass. These checks qualify scheduling, not application behavior or a green PR.

## Complete eight-partition result on 4472b2d53

[The subsequent complete Tests run](https://github.com/chtugha/brassclaw/actions/runs/49351447734)
finishes without cancellation. All eight actual selection records cover the
complete 1,839-name Composition inventory exactly once. Across its library,
integration and benchmark targets, 1,828 cases pass, four fail and seven existing
cases remain ignored. The library accounts for 1,566 of those cases: 1,557 pass,
two fail and seven remain ignored. Scheduler self-test output, including its
intentional failing tiny fixture, is excluded from these application counts.

The actual failures are:

- Partition 0: the validator-preparation race retains revision 3 instead of the
  fixture's expected revision 1; the native manual-token HTTP factory fixture
  receives 503 instead of 200.
- Partition 4: the original large L01 Source retry finishes verification at
  2,041 ms against its unchanged two-second authoring budget.
- Partition 5: the old Gmail HTTP fixture assumes implicit account selection.

Partition 7 completes successfully, including all 198 selected library cases
(197 passes and one existing ignore). Its library runs for 4,396.39 seconds;
its long duration is not a missing or cancelled result. The preceding
Catalogue/Prefix and delivery-acknowledgement completion failures do not recur
as failures in this complete run; this does not certify future intermittency.

Across all six workflows on this head, 76 checks complete: 58 successful,
10 failed, four skipped and four cancelled, including aggregate checks.
The four macOS arm64 cancellations carry hosted-runner acquisition/capacity
annotations. Cargo-deny and the separate Features/Auth/Engine E2E groups remain
red. Their results are not included in the Composition case counts above.

All eight final raw job logs and their hashes are retained on the native volume
as `/private/tmp/pr3-ci-job-<job-id>.log`. The exact selected inventories and
cross-checked counts are recorded in
`target/validation/pr3-ci-watch-r1099/composition-complete.json`; final workflow
and check states are in the same directory's `result.json`. The final failed
Screen message is received and its socket ends. Subsequent targeted repairs
must be verified separately and then by a new complete PR matrix.
