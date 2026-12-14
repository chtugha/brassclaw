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
