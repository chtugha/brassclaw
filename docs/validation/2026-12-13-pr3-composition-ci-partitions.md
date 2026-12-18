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

## Complete eight-partition result on b9cd7be91

[Tests run 49382810822](https://github.com/chtugha/brassclaw/actions/runs/49382810822)
also finishes without agent cancellation. All eight final selection records
cover all 1,839 unique Composition names exactly once: **1,829 pass, three fail
and seven existing cases remain ignored**. Partition 6 completes with all 230
selected cases passing; its library target takes 3,711.09 seconds. The actual
test summaries are counted after each partition's selection marker, excluding
echoed scripts and the scheduler's intentional tiny-fixture failures.

The three failures are distinct:

- Provider startup restores Sempai, but shutdown returns
  `global_monty_shutdown_failed`. The service retains one task and reports
  `InvalidPortResult`; the worker process is reaped. This is not a successful
  shutdown or evidence that dropping a pending callback would be safe.
- The large escaped original queue binding reaches its binding write after
  974 ms, then exceeds the unchanged two-second authoring transaction budget.
  The transaction has not started commit. The preceding targeted Source
  codec pass does not establish this complete-run queue-storage result.
- The private same-ID capture/reconstruction/fallback case exceeds its
  existing 30-second waiter watchdog. Logs show its work was claimed and
  actual native operations continued; this is not evidence of no admission
  or a proven deadlock. No watchdog was increased.

The preceding manual-token HTTP, controlled validator preparation and Gmail
implicit-account failures do not recur as failures in this complete run.
Separately, all five actual native PostgreSQL/global-Monty Chromium cases pass.
This does not certify unresolved product scenarios: Features reports 11 passes
and six failures, Auth 26 passes/22 failures/seven existing skips, and Engine
21 passes/29 failures with zero fixture setup errors. The restart correction
removes the previous setup errors, while the reached legacy bodies remain red.

Across all six exact-head workflows, 76 checks finish: 61 successful, nine
failed, four skipped and two cancelled, including aggregates. The two macOS
cancellations carry hosted-runner acquisition/capacity limitations; they were
not cancelled by this agent and are not passing platform acceptance.
Cargo-deny remains red. Later unpushed timezone/Identity/clipboard/compact-queue
candidates have separate evidence and cannot retroactively qualify this head.

Final raw partition logs are retained as
`/private/tmp/pr3-b9-composition-part-<partition>.log`; their source/job identities,
hashes, exact inventories and totals are in
`target/validation/pr3-ci-watch-r1123/composition-complete.json` and the referenced
eight partition receipts. The failed Screen exits one, its final notification
is accepted and actually received, and its session ends in its recorded socket
directory. Remaining repairs require their own caller acceptance and a later
complete PR matrix.

## Complete eight-partition result on dc02f787b9

[Tests run 49411831380](https://github.com/chtugha/brassclaw/actions/runs/49411831380)
finishes without agent cancellation. Its eight completed selection records cover
all **1,842 unique Composition names exactly once: 1,832 pass, three fail and
seven existing cases remain ignored**. Per-partition pass/fail/ignore totals are:

| Partition | Pass | Fail | Ignore |
| --- | ---: | ---: | ---: |
| 0 | 231 | 0 | 0 |
| 1 | 230 | 0 | 1 |
| 2 | 228 | 0 | 2 |
| 3 | 229 | 0 | 1 |
| 4 | 227 | 2 | 1 |
| 5 | 230 | 0 | 0 |
| 6 | 230 | 0 | 0 |
| 7 | 227 | 1 | 2 |

Partition 7 completes its library target in 3,916.28 seconds. Its single failure
is the lost-COMMIT-acknowledgement delivery test: the outer waiter expires while
waiting for the native driver to reach its private settlement pause, before
the transport is armed to cut the acknowledgement. This result does not prove a
failure to reconcile a cut acknowledgement or a replay of the source compiler.
The two partition-4 failures are the authored-Catalogue failed-build terminal
waiter and the private same-ID capture/reconstruction/fallback terminal waiter.
Their later targeted watchdog corrections have separate evidence; they do not
retroactively turn these three failures into passes.

The large escaped original queue case actually belongs to partition 3 on this
head and passes with its unchanged two-second authoring budget. The private
fallback case belongs to partition 4 and fails. A partition number from a
different inventory cannot establish the result of either case. The preceding
Sempai-startup shutdown failure does not recur on this head; its nonrecurrence
does not identify the cause of the historical intermittent failure.

Across all six exact-head PR workflows, **76 checks finish: 59 successful,
13 failed and four skipped**, including aggregate checks. Both native Monty
Composition platform jobs actually pass; this head has no macOS capacity
cancellation. Two independent Monty targets fail their locked-dependency check
before running tests, and the panic scanner flags two test-only helper bodies.
The later lock/helper corrections are qualified separately. Cargo-deny still
rejects unmaintained Chrono; it is not waived.

Separately, Features reports 11 passes/six failures, Auth 26 passes/22 failures/
seven existing skips, and Engine 21 passes/29 failures with zero fixture setup
errors. The reached legacy scenario failures remain visible; successful setup
or history checks do not qualify guided Auth or task dispatch.

Exact inventories, final checks and cross-checked totals are retained in
`target/validation/pr3-ci-watch-r1162/composition-complete.json`, `result.json`
and the eight `partN-completed.json` receipts. Large raw logs are retained as
compressed `partN-raw.log.gz` files where collected through the CLI; the
partition-7 uncompressed-log SHA-256 is
`7a142d59b2947e89f388d26413eba83d724b91fcfbbd087a6ee4143655f58d44`.
The failed Screen exits one with no signal or helper error, its final message
is accepted and actually received, and its session ends in its recorded socket
directory. New source corrections require their own caller acceptance and a
later complete combined-head PR matrix.

## Complete eight-partition result on fe1b483a72

[Tests run 49437621645](https://github.com/chtugha/brassclaw/actions/runs/49437621645)
finishes without agent cancellation. All eight actual partition inventories
cover **1,844 unique Composition names exactly once: 1,835 pass, two fail and
seven existing cases remain ignored**. Their observed totals are:

| Partition | Pass | Fail | Ignore |
| --- | ---: | ---: | ---: |
| 0/8 | 231 | 0 | 0 |
| 1/8 | 230 | 0 | 1 |
| 2/8 | 228 | 1 | 2 |
| 3/8 | 229 | 1 | 1 |
| 4/8 | 229 | 0 | 1 |
| 5/8 | 230 | 0 | 0 |
| 6/8 | 230 | 0 | 0 |
| 7/8 | 228 | 0 | 2 |

The three preceding failed native-driver callers now pass in this complete
matrix: authored-Catalogue failed-build terminal observation, private same-ID
capture/reconstruction/fallback, and lost-COMMIT-acknowledgement delivery.
Partitions 4 and 7 are green. Their targeted watchdog corrections retain their
separate development evidence and unchanged effect/readback assertions.

The two current failures concern different original-store deadlines:

- Partition 2: `native_l01_acknowledged_revision_profiles_keep_bytes_nodes_pairs_after_reduction`
  returns HTTP 503 after acknowledged authoring COMMIT. Its captured revision-2
  observation identifies `source-work-seal` deadline followed by Source-completion
  error. A passive private stage-diagnostic candidate is being examined; this
  receipt claims no Source-seal fix.
- Partition 3: `original_queue_escaped_source_near_revision_limit_roundtrips_without_seal_quota`
  returns HTTP 503 with `authoring_transaction` deadline before COMMIT starts.
  The initial checked-original read finishes after 227 ms. Historical `/1`
  binding readback remains in scope; no authoring timeout or size ceiling is
  increased. A private same-transaction subject-reuse candidate has a separate
  qualification run and is not included in this published head.

Across all six exact-head PR workflows, **76 checks finish: 63 successful,
nine failed and four skipped**, including aggregate checks. Both actual native
Monty Composition platform jobs pass. Both native control/upgrade lock checks,
production panic scanning and full-feature workspace Clippy pass. There are no
macOS capacity cancellations in this result. Code Style remains red because
cargo-deny rejects Chrono RUSTSEC-2026-0543; its bans, licenses and sources pass.

[E2E run 49437621433](https://github.com/chtugha/brassclaw/actions/runs/49437621433)
retains the independent current scenario outcomes: Features 11 pass/six fail,
Auth 26 pass/22 fail/seven existing skip, Engine 21 pass/29 fail with zero fixture
setup errors. Core passes. Unmigrated extension cleanup, hosted OAuth refresh,
implicit Skill/install, approval and legacy chat/auth assertions remain visible;
setup/history passes do not certify those workflows.

Exact inventories, final checks, log identities and totals are retained in
`target/validation/pr3-ci-watch-r1170/composition-complete.json`, `result.json`
and all eight `partN-completed.json` receipts with compressed original job logs.
The partition-7 logical log SHA-256 is
`32daab96d18672f42501884bcaffc450c42f021a3083f4564ad1cc348289bff4`.
The CI watcher exits one for the actual red matrix; the independent inventory
collector exits zero for complete collection. Both final notifications are
accepted and received, and both Screen sessions end in their recorded socket.
Later local dependency and Timestamp changes have their own scoped evidence;
they do not retrospectively qualify this head or resolve either current failure.

## Complete eight-partition result on b039c84d34

[Tests run 49453594461](https://github.com/chtugha/brassclaw/actions/runs/49453594461)
finishes without agent cancellation. All eight actual partition inventories
cover **1,844 unique Composition names exactly once: 1,837 pass, zero fail and
seven existing cases remain ignored**.

| Partition | Pass | Fail | Ignore |
| --- | ---: | ---: | ---: |
| 0/8 | 231 | 0 | 0 |
| 1/8 | 230 | 0 | 1 |
| 2/8 | 229 | 0 | 2 |
| 3/8 | 230 | 0 | 1 |
| 4/8 | 229 | 0 | 1 |
| 5/8 | 230 | 0 | 0 |
| 6/8 | 230 | 0 | 0 |
| 7/8 | 228 | 0 | 2 |

Both preceding failed callers pass in this complete matrix: the near-limit
historical original-queue retry in partition 3 and the full acknowledged L01
bytes/nodes/pairs case in partition 2. Queue retry reuses the fully checked
subject in its transaction. The Source case passes without a Source-domain SQL
successor in this head; this pass does not establish a causal or all-load fix
for the earlier intermittent seal deadline.

All six exact-head PR workflows finish with **76 checks: 63 successful,
nine failed and four skipped**, including aggregates. Native Monty Composition
passes on Linux and macOS. Production panic scanning, formatting and the full
Clippy jobs pass. Both Control jobs reject their stale independent lock before
running tests; the aggregate Tests check consequently fails despite the green
Composition partitions. The subsequent lock correction has separate complete
Linux/macOS qualification in the [independent-lock receipt](2026-12-13-pr3-monty-leaf-locks.md)
and is not in this head. No workflow is cancelled.

[E2E run 49453594367](https://github.com/chtugha/brassclaw/actions/runs/49453594367)
reports Features 11 pass/six fail, Auth 26 pass/22 fail/seven existing skip,
and Engine 21 pass/29 fail with zero fixture setup errors. The failed Auth and
Engine case names exactly match the preceding complete matrix. Core passes.
Legacy extension cleanup/hosted refresh and guided Auth/task-dispatch gaps remain
visible. These cannot be qualified by changing only URLs or restoring obsolete
chat-token/implicit-Skill behavior. The user-authorized tenant-wide cleanup scope
preserves reusable/shared/system accounts.

[Code Style run 49453594463](https://github.com/chtugha/brassclaw/actions/runs/49453594463)
fails only through cargo-deny Chrono RUSTSEC-2026-0543; bans, licenses and sources
pass. No advisory waiver is added.

Exact inventories, final checks, totals and all eight compressed original logs
remain in `target/validation/pr3-ci-watch-r1194/`. The CI watcher exits one for
the actual red matrix; the inventory collector exits zero for complete
collection. Both final notifications are accepted and received, and both
recorded Screen sessions end. The later checked Control lock and two-root
current-queue reader require their own combined-head PR matrix; their scoped
passes do not retrospectively change this result.

## Complete eight-partition result on 52b4d8bd5

[Tests run 49467963706](https://github.com/chtugha/brassclaw/actions/runs/49467963706)
finishes successfully without cancellation, including both original Control jobs
and both native Linux/macOS Monty Composition jobs. All eight actual Composition
partitions cover **1,845 unique names exactly once: 1,838 pass, zero fail and seven
existing cases remain ignored**. This includes the new current-queue two-root
regression, rather than assuming the preceding 1,844-name inventory is unchanged.

| Partition | Actual job | Pass | Fail | Ignore |
| --- | --- | ---: | ---: | ---: |
| 0/8 | 152281316945 | 230 | 0 | 1 |
| 1/8 | 152281316934 | 230 | 0 | 1 |
| 2/8 | 152281316953 | 230 | 0 | 1 |
| 3/8 | 152281317002 | 230 | 0 | 1 |
| 4/8 | 152281316965 | 229 | 0 | 2 |
| 5/8 | 152281316989 | 230 | 0 | 0 |
| 6/8 | 152281316935 | 230 | 0 | 0 |
| 7/8 | 152281316952 | 229 | 0 | 1 |

All six exact-head PR workflows finish with **76 checks: 66 successful, six failed
and four skipped**, including aggregates. The six remaining failures are the
three Features/Auth/Engine Python jobs, their E2E aggregate, cargo-deny and its
Code Style aggregate. Tests, classification, scope labels and regression checks
pass. Both previously failing independent Control locks now pass in ordinary
public CI, not only in their private qualification packet.

[E2E run 49467963637](https://github.com/chtugha/brassclaw/actions/runs/49467963637)
reports Features 11 pass/six fail, Auth 26 pass/22 fail/seven existing skip and
Engine 21 pass/29 fail with zero fixture setup errors. All three failed-name sets
exactly match `b039c84d34`; no case is removed or relabelled to manufacture a pass.
Core passes. The legacy extension/Auth/task workflows still require current-path
functional migration. [Code Style run 49467963634](https://github.com/chtugha/brassclaw/actions/runs/49467963634)
still fails through Chrono RUSTSEC-2026-0543; bans, licenses and sources pass.

The final workflow/check inventory and eight exact partition reports with their
compressed actual job logs are retained in `target/validation/pr3-ci-watch-r1200/`.
This completed public head does not include the later private installation
generation prerequisite or establish automatic tenant-wide uninstall completion.

## Complete eight-partition result on 03270665e

[Original Tests attempt 1](https://github.com/chtugha/brassclaw/actions/runs/49480679541/attempts/1)
executes **1,848 unique Composition names exactly once: 1,839 pass, two fail and
seven existing cases remain ignored**. Discovery, disjoint selection and complete
coverage are verified across all eight actual job logs, including failed targets.

| Partition | Actual job | Pass | Fail | Ignore |
| --- | --- | ---: | ---: | ---: |
| 0/8 | 152323415491 | 231 | 0 | 0 |
| 1/8 | 152323415322 | 231 | 0 | 0 |
| 2/8 | 152323415410 | 229 | 1 | 1 |
| 3/8 | 152323415458 | 230 | 0 | 1 |
| 4/8 | 152323415445 | 230 | 0 | 1 |
| 5/8 | 152323415349 | 230 | 0 | 1 |
| 6/8 | 152323415398 | 229 | 1 | 1 |
| 7/8 | 152323415397 | 229 | 0 | 2 |

The two reached failures are:

- `native_original_behavior_plan_bounds_complete_case_sets_before_copying`:
  `pure_behavior_aggregate_tests.rs:130` unwraps an elapsed completion waiter.
  Modes 0 and 1 complete; the escaped-string scenario 2 begins before the
  existing 600-second workflow watchdog expires. This is not a two-second
  Source-authoring budget failure.
- `private_delivery_cold_process_reads_only_original_ack`:
  `private_delivery_tests.rs:264` unwraps an elapsed wait for the real Factory
  settlement pause, before the child original-readback assertions. Its current
  fixture derives that wait from the actual preparation response policy.

Neither cause is established by these logs. Earlier complete or targeted passes
do not repair these failures. A later diagnostic experiment must preserve actual
worker execution, original custody and existing deadlines; a SQL status snapshot
cannot manufacture a completion proof.

All six original exact-head workflows finish with **76 checks: 61 successful,
ten failed, four skipped and one cancelled**, including aggregates. Both original
Linux/macOS Control and native Monty Composition jobs pass. The ten failures are
the two Composition partitions, Tests aggregate, three Python E2E jobs and their
aggregate, cargo-deny and Code Style aggregate, plus the Linux Installer.
Features remains 11 pass/six fail, Auth 26 pass/22 fail/seven existing skip, and
Engine 21 pass/29 fail. All three failed-name sets match the preceding head.
The known Chrono advisory remains unresolved and cargo-deny remains failed.

The CI watcher exits one for this actual red matrix; the complete-inventory
collector exits zero. Both final notifications are accepted and received, and
both recorded Screen sessions end. Final original workflow/check inventories,
all eight exact reports and compressed actual logs remain in
`target/validation/pr3-ci-watch-r1210/`. Later targeted retries retain their own
meaning and do not rewrite these original totals.

### Targeted Installer retries on the same head

The original Linux Installer passes its script checks, then fails during the
pinned Modal 1.6.3 SDK download with `Broken pipe`; the matrix's macOS job is
cancelled. The Linux rerun is requested only after the original workflow ends.
[Linux job 152371376930](https://github.com/chtugha/brassclaw/actions/runs/49480679541/job/152371376930)
in attempt 2 passes the complete Installer job, including the three actual
Modal SDK polling tests without cloud jobs.

GitHub rejects retrying the old attempt-1 macOS job id after attempt 2. Inspection
finds its current copied cancelled entry, `152371379030`; the targeted retry of
that actual attempt-2 entry is accepted.
[macOS job 152372794113](https://github.com/chtugha/brassclaw/actions/runs/49480679541/job/152372794113)
in attempt 3 also passes its complete Installer job and the three SDK polling
tests. No complete failed-workflow rerun or unmodified Composition rerun is
requested to reach the Installer jobs.

GitHub creates new-ID carryover entries for other outcomes in later attempts.
Those copies do not establish another execution of the successful or failed
Composition cases. The overall workflow remains failed through the two original
Composition failures. Both targeted Screen monitors exit zero, their final
notifications are accepted and received, and their recorded sessions end.

Linux actual log: 87,996 logical bytes, SHA-256
`6d35929cd827e2f5da19dc89ee42541f89341b5a170ca4008c097717e80486c0`.
macOS actual log: 93,617 logical bytes, SHA-256
`e11e22f981629e31b85552ca8287d55a5caad48d7963151e4cb74f3debb7c7b9`.
The reports, exact job metadata and compressed logs remain in
`target/validation/pr3-installer-retry-linux-r1216/` and
`target/validation/pr3-installer-retry-macos-r1216/` respectively.

## Follow-up test-file boundary after publication b72406fc8

The new combined-head Panic check
[job 152388410290](https://github.com/chtugha/brassclaw/actions/runs/49500154568)
reports 55 assertions/unwraps in the shared helper of
`pg_auth_manual_setup_tests.rs`. The parent already includes this module only
under `#[cfg(test)]`; the standalone file now also declares `#![cfg(test)]` so
its complete test-only boundary is explicit to both Rust and the existing scanner.
No scanner rule, safety exemption, test body or production behavior changes.

The unchanged scanner's 11 self-tests and the actual full PR merge-base scan
against `86ee91b341ae1f735510bc73bd4f12c0cd0313c8` pass locally, as do exact-file
rustfmt and scoped whitespace checks. The already qualified R1215 test bodies
are byte-identical after removing only the new inner guard and its blank line;
no additional PostgreSQL execution is claimed for this annotation-only change.
The original failed CI log remains under `target/validation/pr3-ci-watch-r1218/`:
42,786 logical bytes, SHA-256
`2628f043b545acac5b8d2f5f34e05ab4aec8e8aed4c982465ba64a925e1dff3c`.
The b72406fc8 matrix and the separate private runtime diagnostic continue; this
local correction does not change their original results.

## Private completion timeout diagnostic R1217

[Run 49497064711](https://github.com/chtugha/brassclaw/actions/runs/49497064711)
qualifies a test-only diagnostic candidate based on the exact failed public
`03270665ecc8872711c6feb19a0c6857908a42f8`, not the later Auth/removal changes.
The two complete previously failed callers pass: the original Pure aggregate
case (all five scenarios) in 54.75 seconds, and the actual cold-process original
ACK/readback case in 41.83 seconds. The adjacent borrowed/conflicting-plan and
lost-COMMIT/no-source-reexecution cases also pass, in 17.67 and 30.07 seconds.
All four actual cases have zero failures/ignores, and strict Composition
library/test Clippy passes. Every own process group and temporary PostgreSQL
instance settles. A targeted pass does not reproduce or causally repair the two
full-matrix failures; they remain open pending actual failure evidence.

The only source changes add a five-second, failure-only metadata read from the
fixture's own database after its original watchdog expires. It records work,
preparation/terminal/delivery presence and backend wait categories, without SQL
text, task values, tokens, execution or reconstructed completion proof. The
600-second aggregate watchdog, captured Factory policy timeout, successful
execution paths and real assertions remain unchanged. The successful cases do
not exercise the timeout-only SQL branch. No runtime workaround or production
settlement change is introduced.

The exact three test files match private head
`180110da38a8a7ea0ce01c244516a7ebaff78072`. The ordinary Composition libtest uses
opt1/debug1, assertions, overflow checks and the seven selected ordinary
features; SHA-256
`08c236c423f09e9a5b8b6918fc179f1ffebe07c2bb89e88667fb0d15f7f4e6fb`.
The separately built actual native worker has SHA-256
`336fdb87e4868507a090ae64adfe37f41d0924d2e7b0ef706e548e4f4c39e47a`
and is selected by its exact Cargo artifact path, without a substitute worker.
Source and both programs remain unchanged. The 1,576-name library inventory is
not a claim that the full library ran. Native exact-source rustfmt and scoped
whitespace checks pass; no native Composition build is claimed here.

The verified report and compressed actual job log remain in
`target/validation/pr3-private-timeouts-linux-r1217/`: 232,887 logical log bytes,
SHA-256 `ec6aeb1755cb4bcd1d27e4f34e776a5567585e2ec03448cf87befffac3f566ed`.
Job `152377680595` retains artifact `16859694868`, 218,513,335 bytes, with GitHub
digest `bb349391844a8169ccf7fdf46cd8b5b7c8c503148cf05064dd45a4a9ebad72ad`.
The archive is not downloaded or independently rehashed. The qualification-only
workflow/helper are not adopted. The Screen command exits zero, its final message
is accepted and received, and its session ends in the recorded socket directory.
