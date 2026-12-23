# Complete original CI at d0de246e

All six original pull-request workflows at
`d0de246ee4a2bd24ce7bba12b0a5c916a23175ea` and all 78 checks are complete:
**65 success, seven failure, four skipped and two hosted ARM-capacity cancellations**.
Only original attempt 1 is used. Overall CI remains red.

The eight original [Composition partitions](https://github.com/chtugha/brassclaw/actions/runs/50082462114)
pass with **1,933 actual passes, zero failures and seven existing ignored cases**,
covering all **1,940 unique names**. Original schedules, actual test starts,
harness totals and retained raw-log hashes are independently verified. The exact
preceding d04 inventory of 1,933 names remains, with precisely the seven qualified
[Manual original-retirement cases](2026-12-17-pr3-manual-original-uninstall.md)
added. The compiled library has 1,668 names; integration targets supply 272 more.
The existing ignored-name set is unchanged.

The [Intel native job](https://github.com/chtugha/brassclaw/actions/runs/50082462114/job/154406937592)
succeeds with **47 actual passes** across four harnesses, zero failed/ignored
cases and exactly the preceding accepted Intel name set. Actual worker build,
PostgreSQL intent selection, retained execution/Q1 and model-host compatibility
steps succeed. Original raw-log SHA-256:
`fe67f1c32a55c2ba2a5eb1117c678bc143407f876aba54f669f8ca94100484ec`.

The [production panic check](https://github.com/chtugha/brassclaw/actions/runs/50082461969/job/154406946305)
and [all-feature Clippy](https://github.com/chtugha/brassclaw/actions/runs/50082461969/job/154407266942)
now pass. The original d04 failures retain their historical meaning; `f373b3d8`
supplies the explicit test-module classification and equivalent `is_none_or`
predicate correction. Ubuntu/Windows native memory-capacity and Ubuntu contained
Monty/admission jobs also succeed. No finding exemption or lint allowance is added.

The [macOS ARM memory-capacity job](https://github.com/chtugha/brassclaw/actions/runs/50082462114/job/154406937567)
and [macOS ARM contained-Monty job](https://github.com/chtugha/brassclaw/actions/runs/50082462114/job/154406937439)
are cancelled with runner ID zero and no steps. Both annotations identify an
unacquired hosted runner and macOS arm64 capacity constraints. Neither job
executed its validation, and neither supplies a passing result or source failure.

[Reborn E2E](https://github.com/chtugha/brassclaw/actions/runs/50082462184) remains
failed: Auth has **22 failed, 26 passed and seven existing skipped**; Features
has **six failed and 11 passed**; Engine has **29 failed and 21 passed**, with no
setup errors. Each complete failed-name set matches d04 exactly. Retired routes,
obsolete extension/libSQL fixtures and unconnected current workflows remain
migration work. No additional skip, legacy execution fallback or fabricated
activation replaces that work.

[cargo-deny](https://github.com/chtugha/brassclaw/actions/runs/50082461969/job/154406946265)
fails solely on Chrono advisory `RUSTSEC-2026-0543`; bans, licenses and sources
pass. Original raw-log SHA-256:
`774a2688d5fab57a18a2d869a8a3af2859a600eb58525daab3a6c1445a770624`.
The connected temporal and original worker/calendar retention migration remains
open, without an advisory waiver or claimed patched release.

Scope, Classify and Regression succeed. The seven failed checks comprise
cargo-deny, its Style aggregate, the three E2E jobs, their aggregate and the Tests
aggregate. Aggregate check failures do not count as additional Rust case failures.

The independent full-matrix receipt is
`validation/pr3-ci-watch-r1772/checked-summary-current.json` under the canonical
target. The separate current Intel receipt is `intel-reviewed.json` there.
Both final Screen notifications were actually received, local notification
acceptance was checked separately, and both sessions ended. Original logs were
captured once; early completed-partition logs were reused during final collection.
Serialized libtest completion split by nocapture debug output is checked against
the retained named start and its completion before the next case.

This report covers the published d0de source and its Manual/CI corrections.
The subsequent native callback packet has separate source and execution records;
this matrix does not certify that pending packet, general private Auth settlement,
public all-tenant uninstall, deployed support or full v3.
