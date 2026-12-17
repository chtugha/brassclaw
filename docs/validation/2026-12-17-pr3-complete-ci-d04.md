# Complete original CI at d04ae42d

All six original pull-request workflows at
`d04ae42db5f1d068b18a4c33a530ce5d8ca9106c` and all 78 checks are complete: 61 success, 12 failure, four skipped and one
hosted ARM-capacity cancellation.
Use original attempt 1 only. Overall CI remains red.

The eight original [Composition partitions](https://github.com/chtugha/brassclaw/actions/runs/50061666073)
pass with **1,926 actual passes, zero failures and seven existing ignored
cases**, covering all **1,933 unique names**. Actual scheduled names, test starts, harness totals,
original byte hashes and the exact preceding b30 inventory plus the nine new DCR
cases are independently verified.

The [Intel native job](https://github.com/chtugha/brassclaw/actions/runs/50061666073/job/154333902682)
succeeds with **47 actual passes** across its four selected harnesses, with zero
failed/ignored cases and exactly the preceding accepted Intel name set. The actual
worker build, PostgreSQL intent selection, retained execution/Q1 and model-host
compatibility steps succeed. Original raw log SHA-256:
`8980da7e986813938ac84a2c777f120b33d52e629d60aa04f1d3a0fdd5d4126b`.

The [macOS ARM capacity job](https://github.com/chtugha/brassclaw/actions/runs/50061666073/job/154333903125)
is cancelled with runner ID zero and no steps. Its actual annotation says no
hosted runner acquired it and identifies macOS arm64 capacity constraints. This
is unexecuted capacity validation; it establishes neither a passing test nor a
source failure.

[Reborn E2E](https://github.com/chtugha/brassclaw/actions/runs/50061666104)
remains failed. Its original Auth result is 22 failed, 26 passed and seven existing
skipped; Features has six failed and 11 passed; Engine has 29 failed and 21 passed.
Each exact failed-name set matches b30: no new failed names and no previously
failed names disappearing from those sets. Retired routes, obsolete
extension/libSQL fixtures and unconnected current workflows remain required
migration work, without compatibility bypasses or additional skips. These
failures are not repaired by the internal checkpoint/DCR prerequisites alone.

The [production panic check](https://github.com/chtugha/brassclaw/actions/runs/50061666019/job/154333916245)
fails on 16 helpers in the dedicated DCR test child module. Rust already compiles
its parent only for tests; the unchanged source scanner needs the child to carry
an explicit `#![cfg(test)]`. The source correction in `f373b3d8` has its own current-source
scanner/strict receipt. No finding suppression or filename exemption is added.
The original raw log SHA-256 is
`dfebb1db118d414b7690d5242aefe02f4e6b88cd59c31650831bb595ea19797d`.

Ubuntu/Windows memory-capacity and Linux/macOS contained-Monty jobs fail their
final strict Clippy step on `removals.rs:112` (`nonminimal_bool`). The actual
preceding probes/image cases/contained harnesses pass; those partial successes
do not make their jobs pass. The equivalent `is_none_or` predicate is separately
qualified on current source in `f373b3d8`. There is no lint allowance or toolchain change.

[cargo-deny](https://github.com/chtugha/brassclaw/actions/runs/50061666019/job/154333916186)
fails solely on Chrono advisory `RUSTSEC-2026-0543`; bans, licenses and sources
pass. Original raw log SHA-256:
`7de2d5990efc5b0d8a431f2b4b040e8d2a69e780671ab356b400718883d48c0f`.
The connected timestamp/scheduler/SQL and original worker/calendar retention
migration remains open. No advisory waiver or claimed patched release is added.

[Scope](https://github.com/chtugha/brassclaw/actions/runs/50061666035),
[Classify](https://github.com/chtugha/brassclaw/actions/runs/50061666018), and
[Regression](https://github.com/chtugha/brassclaw/actions/runs/50061666006) succeed.
Aggregate check failures are counted in the 78-check result above, not added as Rust
case failures.

Independent full-matrix receipt under the canonical target:
`validation/pr3-ci-watch-r1726/checked-summary-current.json`.
Both final Screen notifications were actually received, their separate local
notification acceptance was verified, and both Screen sessions ended.
Every original partition log is retained once beside its exact schedule/result
record. Auth, Features, Engine, audit, capacity, contained and panic findings have
separate original reviews. The subsequent Manual packet and the two CI source
corrections retain their own source manifests and acceptance; they do not alter
this historical published-head result or certify public all-tenant uninstall,
general private Auth settlement or full v3.
