# B1 integration prerequisite: partition the timed-out native CI gate

Status: implemented and locally checked, hosted acceptance pending, 2026-11-29.
The preceding private-preparation package was accepted at `5f008b25b` before
changing the workflow. This is an
existing CI execution-owner repair, not another product validator or build system.

## Implementation checkpoint

The existing workflow now separates `monty-composition-gate` from
`monty-control-gate`, preserves every original test/lint command and supplies an
actual worker on each runner. Each job caches its actual targets with a distinct
workload key. The applicable `Tests (Reborn)` rollup requires both jobs; required
check names and protection settings are unchanged. The explicit old workload
timeout is removed, without replacing individual test/protocol deadlines.

Local checks passed: Actionlint, the existing CI scope-classification regressions,
`git diff --check`, and a mechanical comparison against the original workflow.
The comparison checked command ownership, unchanged selectors/configuration,
worker prerequisites and cache scopes. Executing the actual rollup shell body
with substituted event results confirmed success for both successful jobs,
failure for applicable failed/cancelled/skipped Composition, and the existing
docs-only/no-Reborn-scope skip behavior. The one-off audit script is
`/private/tmp/brassclaw-ci-partition-review-20261129.py`; it makes no network,
database or Cargo calls.

Step 7 remains open: the changed hosted workflow has not yet run. Do not label
this checkpoint complete hosted acceptance or repeat product effects merely for
the YAML edit. Continue the dependency-health repair before submitting the
connected candidate through the ordinary required-check path.

## Observed cause

Main `66cc40fff`, Tests (Reborn) run `46265406987`, Linux job
`141354229441`: the runner began at 13:03:27 UTC and was cancelled at 13:33:35.
The current `monty-control-gate` has `timeout-minutes: 30`. The actual log contains
successful test summaries, including the final kernel-policy case, then
`The operation was canceled`; the final Engine Clippy step did not complete.
Retain this as incomplete acceptance, not a failed product assertion or success.

Measured build stages include 9m06s for the Composition integration artifact and
9m29s for its unit-test artifact. Those are different actual Rust artifacts;
giving their commands the same feature spelling does not eliminate both builds.
The isolated control workspace, Engine and kernel gates add further compilation.
Do not change the timeout or invent a speed estimate as the primary remedy.

## Exact repair sequence

1. Keep the existing `monty-control-gate` as the low-level gate, on both current
   operating systems, with its existing scope condition and real commands. Keep
   isolated worker compilation, all 12 control harness targets, harness Clippy,
   root worker compilation, three retained Engine integration targets, both
   kernel-policy commands and Engine all-target Clippy. Preserve their feature
   configuration, environment, locked inputs and actual serial per-job execution.
2. Move the three existing Composition steps, without deleting their selectors,
   into one separate native Composition job on the same two OS targets. It owns
   `intent_step_link`, `retained_execution_tests::`,
   `pg_association_review::tests::native_evidence::` and
   `model_host_compatibility::`. Compile the actual root `monty_worker` there
   before execution; a worker compiled on another runner is not present locally.
   Preserve the exact original feature configurations and test threads. Do not
   fabricate a shared artifact between integration and unit-test executables.
3. Give the new job the same checked-out ref, pinned toolchain action/version,
   Linux PostgreSQL ABI dependency, no-provider environment and applicable native
   profile settings. Remove the old explicit 30-minute workload cutoff rather
   than guessing a new compilation allowance. Leave GitHub's documented provider
   boundary in force, as the existing crate-test job already does; do not copy a
   Cargo-abort timer into either job. Preserve real backend checks, individual
   protocol/test deadlines and orderly cleanup. Provider cancellation remains
   incomplete acceptance, never a completed test result.
   Execution on separate hosted runners may overlap; do not share a mutable
   target directory or write another runner's source tree.
4. Reuse the existing pinned Rust-cache action. Cache each job's actual workspace
   targets, including the root target where used, with distinct OS/toolchain/
   workload keys. Check the pinned action's `workspaces` syntax before editing;
   do not assume that caching `tests/monty_control` includes the root workspace.
   Cache correctness is not acceptance, and cold-cache execution must still work.
   Verified at the pinned action `49a0bdc70d2e1b713ca9e2869b211fcce03d3c1c`:
   newline-separated entries have `$workspace -> $target` form; a relative target
   is relative to that workspace. Use `. -> target` and
   `tests/monty_control -> target` in the low-level job; the new Composition job
   needs only `. -> target`. Keep automatic Rust-environment hashing enabled;
   do not share one forced key between distinct workloads.
5. Add the new job to `reborn-tests.needs` and to the existing guarded
   `require_success` rollup. Match the same scope/skip logic as the retained
   control gate. A cancelled/failed/skipped required native job must fail the
   applicable Reborn rollup. Preserve required-check names and branch protection.
6. Review the original and new command inventories mechanically: every original
   command/selector remains in exactly one intended owner, except the necessary
   per-runner worker build. Run the existing CI scope-classification regressions,
   YAML/action validation and relevant architecture checks. Do not rerun product
   effects locally solely to validate moved YAML commands.
7. Qualify the actual new workflow through the ordinary required-check PR path.
   Retain per-job durations, exact feature/artifact scopes and cold/warm cache
   observations. Any remaining timeout needs its actual phase diagnosis; no
   automatic replay of a cancelled workflow and no successful rollup in advance.
   Resume the dependency-health subplan and ordinary Bob work after this bounded
   CI repair and its applicable acceptance; keep other open gates explicit.
