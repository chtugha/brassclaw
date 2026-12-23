# Complete original CI at e2aecb1d

All six original pull-request workflows at
`e2aecb1d6220b458b490d54392274ce6d18fec8b` and all 78 checks are terminal:
**65 success, seven failure, four skipped and two cancellations**. Only original
attempt 1 is used. Overall CI remains red.

The eight original [Composition partitions](https://github.com/chtugha/brassclaw/actions/runs/50114276443)
cover **1,952 unique scheduled names: 1,945 actual passes, zero failures and seven
existing ignored cases**. Independent review checks every retained schedule,
actual named start, harness total and raw-log hash. The preceding
[d0de inventory](2026-12-17-pr3-complete-ci-d0de.md) remains intact, with exactly
the twelve qualified [native callback cases](2026-12-17-pr3-native-oauth-callback.md)
added. The compiled library contains 1,680 names; integration targets supply 272
more. The seven ignored names are unchanged.

The [Intel native Composition job](https://github.com/chtugha/brassclaw/actions/runs/50114276443/job/154519733858)
succeeds. This report does not infer a new case count from its preceding run.
The [macOS ARM memory-capacity job](https://github.com/chtugha/brassclaw/actions/runs/50114276443/job/154519733519)
is cancelled with no executed steps and an annotation identifying unavailable
hosted ARM runner capacity. It supplies no passing result.

The [Intel installer job](https://github.com/chtugha/brassclaw/actions/runs/50114276443/job/154519337007)
is a different cancellation: its five-minute limit expires during GNU Screen
selection while Homebrew acquires source-build prerequisites. The actual helper
validation step never executes. Its cancellation is not attributed to ARM
capacity. A separately tested local correction builds the pinned official GNU
release directly; native ARM helper results do not establish hosted Intel uptake.

[Auth E2E](https://github.com/chtugha/brassclaw/actions/runs/50114276415/job/154524557831)
has **30 failed, 18 passed, seven existing skipped and one teardown error**.
All preceding 22 failed names remain, with eight additional failures. This is a
regression, not an unchanged baseline. The original process artifact contains
two OAuth listener failures with `tokio-rt-worker` stack overflow and process
abort. The unoptimized product executable SHA-256 is
`83934c15ac00c2105f65fd23b359baf1d85264d7d7d766293690195d2cddcea7`.
The retained process ZIP SHA-256 is
`210f8ee79ce8a4c1fa4faceed0761b5f74bc691d5cb332caa801d37fe578fc03`.
A local callback-future boxing correction is undergoing separate validation;
this original CI cannot establish that correction's product acceptance.

[Features E2E](https://github.com/chtugha/brassclaw/actions/runs/50114276415/job/154524557901)
remains **six failed and 11 passed**;
[Engine E2E](https://github.com/chtugha/brassclaw/actions/runs/50114276415/job/154524557850)
remains **29 failed and 21 passed**, with no setup errors. Both complete failed-name
sets match d0de. Current workflow/route migration and tenant-wide uninstall remain
implementation work; these findings are not replaced with skips or legacy
execution fallbacks.

[cargo-deny](https://github.com/chtugha/brassclaw/actions/runs/50114276454/job/154519379094)
fails solely on Chrono advisory `RUSTSEC-2026-0543`; bans, licenses and sources
pass. Original raw-log SHA-256:
`9bf4dee9aa8e76fa976cf6f05f3446e7420fdc0bcf49c0257719dffb82852252`.
The connected temporal and retained worker/calendar migration remains open,
without an advisory waiver or claimed patched release.

The seven failed checks are cargo-deny and its Style aggregate, the three E2E
jobs and their aggregate, and the Tests aggregate. Aggregate failures are not
additional Rust case failures. Scope, Classify and Regression succeed.

Evidence is retained once under the canonical target in
`validation/pr3-ci-watch-r1826/`: `checked-summary-current.json` independently
checks the complete Composition matrix; the three `*-baseline-comparison.json`
files preserve E2E comparisons; `auth-process-fatal-review-r1836.json` checks the
actual process artifact; the cancelled-job and audit reviews retain their own
original metadata and logs. Both monitoring notifications were actually
received, acceptance was checked separately, and both monitoring sessions ended.

This report covers the published callback source at e2aecb1d. It does not certify
its subsequent local refresh/stack/installer corrections, public uninstall,
complete private Auth settlement, deployed support or full v3.
