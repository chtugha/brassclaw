# PR #3 merge readiness, 2026-12-22

The original six workflows for published head
`0d7f0d7b5bb206559dcf3607ef8f2084ad4d7d9f` completed on attempt 1.
Their 78 checks comprise 67 successes, seven failures and four skips. No run
was rerun or cancelled. The integration merge
`6518959cf931639b2243b2be703c04b21435dc85` has parents
`86ee91b341ae1f735510bc73bd4f12c0cd0313c8` and that published head, and the same
tree as the head.

Independent reading of all eight retained Composition logs verifies 2,023
distinct scheduled and actually executed names: 2,016 passed, zero failed and
the same seven ignored. All 2,011 preceding names are preserved with exactly
12 new DCR local-retirement/page cases. Both original Native jobs execute all
61 expected distinct cases, zero failed or ignored, with harness totals
10/5/8/2/12/24; each preserves the preceding 49 plus those same 12 cases.

The three E2E children retain their preceding results: Features 11 passed/six
failed, Auth 26 passed/22 failed/seven skipped, and Engine 21 passed/29 failed.
Their aggregate fails. Cargo-deny fails for Chrono's unmaintained advisory
RUSTSEC-2026-0543; no advisory exclusion is added. The new seventh failed check
is the production panic guard, which flags helpers in the two extracted DCR
test modules because their own files lack explicit test-only attributes.

The correction adds only `#![cfg(test)]` to those two modules. Their containing
module is already test-only. Test bodies, assertions, production logic and the
guard are unchanged. Rustfmt, whitespace validation, the guard's 11 self-tests
and the full PR panic scan pass with the correction. Existing behavioral
results remain applicable; no Cargo compilation is required solely for these
redundant test-only guards or this unembedded receipt.

Raw original logs were captured once. Local independent receipts are
`/Users/ollama/brassclaw-target/validation/pr3-ci-watch-r2249/checked-summary-current.json`,
`native-linux-checked-r2256.json`, `native-intel-checked-r2256.json` and
`captured-failure-index-r2254.json` in that directory. The old three CI observer
Screen notifications failed delivery while this chat runtime was unavailable;
their retained results were recovered locally, and are not described as
successfully delivered. The new independent reader completed successfully,
its actual final notification was received and its Screen session ended.

GitHub requires both `Tests (Reborn)` and `Code Style (fmt + clippy)` on `main`.
The latter remains blocked by dependency health. Current RustSec still lists
no patched Chrono version. Complete the connected maintained-time and retained
original-worker migration in the existing
[dependency-health owner](../plans/subplan_step_b1_ci_dependency_health_of_bob1.md)
before merging; no admin bypass, weaker required check or advisory ignore is
part of this correction. General Auth settlement, public uninstall, installed
activation and complete v3 support are not established by this receipt.
