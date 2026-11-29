# B1 resume: accepted bounded joint-source prerequisite

Status: the bounded joint-source prerequisite is accepted on 2026-11-28. The
Bob plans, full Q1/behavior/human-Q2 and publication cutover remain open. No
approval guard, policy limit or qualification requirement has been suppressed.
The chronology below preserves actual failures; the final acceptance section
states which results apply and which earlier checks were reused.

## Reused and new evidence

Main `89039da60` includes the old unvalidated `3d932d9d6` checkpoint plus the
existing canonical call-target checker and its transitive-closure regression.
The [intervening compiled receipt](2026-11-26-markdown-audit-compiled-acceptance.md)
establishes successful compilation, library strict lint and 63 scoped cases,
not complete B1 qualification. Relevant code and embedded inputs matched its
recorded manifest before the resumed edits.

The retained Composition harness at
`target/validation/markdown-audit-20261126-r2/brassclaw_reborn_composition`
has SHA-256
`e05da8ad2b93e7100664c1dccc770fdd8824a5fc4b808c317e8d6cb85fffe9f6`.
Its real registered typed-edge regression for all four function-primary classes
passes: one case, zero failed, zero ignored. Its existing hybrid coverage test
fails with `technical value bound exceeded` before reaching its PostgreSQL part.
The original command, artifact checks, outputs, counts and failed result remain
in `target/validation/b1-resume-unit-20261127-r1/`; that failed run is not accepted.

The failure is a fixture contradiction: receipt inputs retain the rule,
collection and aggregation, each carrying 300,000 diagnostic entries, while the
reduced fixture policy admits only 600,000 nodes. Raising the fixture's node
budget alone was insufficient: the complete three-copy input also exceeds its
16-MiB byte policy. The follow-up correction admits the complete input/receipt
with 32 MiB, within the separate 32-MiB wire-frame budget, retaining a genuine
node-policy reduction and historical-default rejection. Production rejection
and complete-result retention remain unchanged. Follow-up acceptance is pending.

## Current source package

- Extend the existing own-checker fixtures with sixteen exact interface-boundary
  negatives and six call-target prerequisite/format counterexamples. These are
  explicit data inputs for actual checking exports, not candidate executions or
  approvals. Inventory facts come from the existing native inspector. Bind the
  fixture source bytes in the affected qualification claims.
- Extend the existing real joint-source matrix with original stored submissions
  for changed workflow/prerequisite/worker/package/check-set pins. Passive
  preparation may retain well-formed pins; the opaque qualification owner must
  reject the exact mismatch before Work creation. Also reject historical/Pure
  relabeling and caller-selected `system_seed` fields. Use the existing test
  observation frame and transaction custody on interruption.
- Reconcile the four component guides, root summary, development policy and Bob
  plans with the forced repair-queue/Tier-2 rule. B3 still must implement the
  actual acknowledged ordinary-query handoff without replaying confirmed
  effects. Private ResultOnly validator work has no fabricated associated query.
- Correct the approval writer's source comment to include the actual `/3`
  source-prerequisite format; none of `/1`, `/2` or `/3` establishes full Q1.

## Actual resumed execution — 2026-11-28

`target/validation/b1-resume-build-20261128-r1/` contains source manifests before
and after the successful coherent build, commands, full Cargo logs and exact
artifacts. Rust 1.98.1, macOS ARM64, normal test profile and
`postgres,skills-db` are used. The Composition build took seven minutes; the
unchanged worker was reused by Cargo. Composition SHA-256 is
`3a451666609c1ffc71c115401424900416adf815c67a76b15bb1d939e82daf42`;
worker SHA-256 is
`4d06f90f6162ecd9c3b1d55c30307288b701f0b6056785a27d08a61693f5e970`.

- Strict Composition library Clippy passes with `postgres,skills-db` and
  `-D warnings`; Screen `b1-resume-strict-20261128-r1`.
- Actual joint-source matrix passes, including all supported primary classes,
  original Work/readback and the added proof/profile counterexamples: one
  registered case, zero failed/ignored, 65.62 seconds. Exact receipt:
  `target/validation/b1-resume-native-20261128-joint-r1/result.json`.
- Historical standalone Pure admission and `/1` preservation/unqualified `/2`
  rejection both pass: two registered cases, zero failed/ignored. Exact receipt:
  `target/validation/b1-resume-native-20261128-historical-r1/result.json`.
- Hybrid coverage fails at the still-insufficient byte policy described above.
  The genuine failed receipt remains in the `coverage-r1` directory.
- Explicit package qualification fails with `pure qualification complete source
  closure differs`. A negative first variant omits the fixture encoder, while
  the source verifier correctly requires the whole claimed fixture codebase.
  The repair selects an actual retained variant whose complete executable
  closure equals every claimed Python revision, and uses that same selection
  for inspection and verification. It does not reorder away negative cases,
  omit the encoder, weaken count/identity checks or expand candidate approval.
  The genuine failed receipt remains in the `qualification-r1` directory.

The four native batches used separate, dedicated temporary PostgreSQL resources.
All four roots are empty after the tests and no process referencing those roots
remains. All r1 Screen sessions ended; exit statuses and actual final-message
receipt were verified separately. No forced PostgreSQL stop was used.

## Next required execution

Continue [B1-02 step 6](../plans/subplan_step_b1_02_joint_source_of_bob1.md): one
coherent worker/Composition artifact, actual explicit package-qualification case,
joint-source original matrix, corrected hybrid coverage, applicable historical
Pure/source regressions and strict feature lint. Reuse the resulting artifact
between native batches; never claim the old artifact covers these new bytes.
Keep PostgreSQL tests limited to their owned temporary instances and normal
ordered shutdown. The earlier unchanged sandbox `shmget` block is recorded in
the compiled receipt.

The former IPC blocker is resolved by the separately implemented shared daemon
transport. Actual completion messages from this chat's r1 jobs were received.
After the operator required an absolute starter with no `SCREENDIR` assignment,
its first default-path launch failed before starting the command. The long
macOS temporary root left a truncated dead socket and no helper/build process.
The internal default now uses the short POSIX temporary root with the existing
private-owner/mode checks. A new real-Screen regression with long `TMPDIR` passes;
the whole notifier suite passes all fourteen cases in 5.92 seconds. The absolute
starter then acknowledged `b1-resume-build-20261128-r2-s1`, with
`screen_dir=/private/tmp/screen-sockets-501`.

The r2 build covers both the complete source-program selection repair and the
fixture byte-policy correction. It succeeds, followed by strict feature library
lint, all three selected typed-edge/closure/reference-integrity cases and the
explicit package qualification (281.12 seconds, one registered case, zero
failed/ignored). Its Composition hash is
`e2990a30fab9cc9816eda1833e431b6f2d15f8ef143d9fdfa18c42a1df1cc931`.
The exact qualification result is retained in
`target/validation/b1-resume-native-20261128-qualification-r2/result.json`.

The r2 coverage case passes the large-result, complete-receipt, live-policy and
observation checks, then exposes an obsolete final fixture assumption: today's
shared selection owner rejects a forged compiler step order before storing it.
The test formerly expected storage success followed by failed restoration. The
correction now requires `SubmissionStoreError::Invalid`, no stored selection,
and an unchanged unreviewed/unactivated original view. No store/reader check is
weakened and no malformed row is inserted through a bypass. The r3 rebuild is
for this test correction only; unaffected explicit qualification evidence remains
scoped to r2 and is not counted as execution on r3.

The r3 build succeeds. The complete corrected hybrid coverage case passes, as
do all four additional real integrity cases: changed subject/base/dependency,
live parser-policy denial, ignored draft heads with original pins, and an
unselected hidden Host call. Exact results are under
`target/validation/b1-resume-native-20261128-{coverage,integrity}-r3/`.

The size-one-pool/actual lost-COMMIT-ACK case fails: after authoring, a claimed
private Work is reserved but not submitted, while its pooled connection remains
in a read-only transaction. The original-selection reader hits its existing
30-second observation watchdog. A single unchanged diagnostic replay with an
independent read-only `pg_stat_activity` observer fails instead during same-ID
readback. Its last observed pooled query is `START TRANSACTION ISOLATION LEVEL
REPEATABLE READ, READ ONLY`. These outcomes do not yet establish the blocked
Rust await or justify increasing pool capacity/timeouts. Both failed receipts
and the hashed SQL observations remain in the `custody-r3`, `pooldiag-r3` and
`b1-resume-pool-observation-20261128-r3` directories.

The subsequent r4 build adds preparation-phase labels only to the existing
test observer, covering ownership/reservation, connection/BEGIN, definition,
root/subject/selection verification and native restoration. It does not log
candidate payloads, change production paths or grant progress/approval authority.
The interrupted first r4 launch did not create a session or process; that was
checked before starting `b1-resume-build-20261128-r4` through the absolute starter.
Its returned socket directory is `/private/tmp/screen-sockets-501`.

The size-one-pool failure and the two as-yet unexecuted cancellation/restoration
cases must be resolved/accepted before this source package is closed. No source
prerequisite or Bob plan is declared complete by the passing subset.

Logs/manifests remain separate for every attempt.
No old paused job or uncertain send was replayed. The foreign daemon protocol
implementation remains distinct from this task's short-default-path repair.

## r4 diagnostic and worker progress repair

The r4 build passed (Composition executable
`aeea73f89358738bdfcc73e7469c58923317db5846e8e3ff50529dd4ba87357c`).
Both real native cancellation/lost-delivery and original-restoration cases passed,
one registered case each, in `b1-resume-native-20261128-control-r4`. Their completion
message was received and their Screen session ended.

The atomic size-one-pool case still failed. This time the first task reached
native completion and factory settlement, but delivery/confirmation remained
absent and the original projection timed out acquiring a pool connection. The
independent PostgreSQL observer saw idle sessions without SQL blockers. This
does not prove which future held the connection.

Source inspection identified an independent, concrete wait cycle in
`TurnRunnerWorker::run_with_admission_capacity`: its wake branch awaited lease
recovery without polling the active executions owned by `FuturesUnordered`.
An active execution could hold the only connection while recovery awaited that
connection. The repair retains and polls one recovery future together with the
active executions. Pool settings, timeouts, claims and Monty sequencing remain
unchanged. See the [bounded repair steps](../plans/subplan_step_b1_02_worker_progress_of_bob1.md).
The corrected production-path acceptance is pending; no failure is relabeled as
passed by the source diagnosis alone.

The r5 atomic case progressed through all six positive/cancelled/unknown-ACK
originals and the seventh deliberately corrupt run-index write. All effect/write
counts and rollback assertions passed. Its remaining failure was the final
`runtime.shutdown().unwrap()`: the finish owner had correctly rejected corrupted
evidence with `InvalidPortResult`, and runtime shutdown correctly preserved that
already observed fatal failure. The test now requires the exact producer failure,
actual joined owner observation and worker reaping without containment/reap errors,
then checks that shutdown reports exactly `global_monty_shutdown_failed`. An
arbitrary error or successful verdict is not accepted. Service failure semantics
are unchanged; no warning/error is suppressed.

The expanded all-targets strict lint found one existing ordering violation:
the test module preceded production items in `bootstrap_function_workflow.rs`.
Only the unchanged test block is moved to the end, without an allow annotation.
Because that file is included in the qualification's exact factory checksum,
the next artifact must repeat explicit development qualification; its earlier
receipt remains historical rather than being applied to different source bytes.

## Accepted final scope — 2026-11-28

The r6 build completed with identical before/after inputs. Rust is
`1.98.1 (48a229cea 2026-09-01)`, native `aarch64-apple-darwin`, normal test
profile, `postgres,skills-db`, configured target `/Users/ollama/brassclaw-target`.
The actual source manifest has SHA-256
`ef634afecf678023b18654d99216649a6722b78942cff3830046ac5a8fb13b58`.
Composition executable:
`3e7990a93f72308d421fdc240ef2a1b2f799ac8f7a82e879e96449d73af631ad`;
unchanged normal worker:
`4d06f90f6162ecd9c3b1d55c30307288b701f0b6056785a27d08a61693f5e970`.
Exact commands, runners, source/artifact manifests and individual logs remain in
`target/validation/b1-resume-{build,native,strict}-20261128-*-r6/`
(the build and strict directories omit the native phase name).

| Final r6 execution | Actual result |
| --- | --- |
| Size-one pool / real lost author and evidence ACK / cancelled author writes / timed-out evidence / corrupt run index | 1 registered case passed, 36.24 s; seven actual metadata write attempts with asserted counts and rollback; exact expected fatal corruption refusal and reaping |
| Cancellation or missing native delivery | 1 passed, 25.56 s; no fabricated successful Source confirmation |
| Restore original preparation | 1 passed, 25.33 s; original retained input/preparation preserved |
| Joint Skill/Code native matrix and proof/profile counterexamples | 1 passed, 38.37 s; actual PostgreSQL/global Monty, all four primary classes, changed/context roles and no Pure approval |
| Explicit independent package qualification | 1 passed, 220.60 s; actual checking exports, boundary fixtures and original native evidence, outside ordinary startup |
| Typed edges, canonical checker closure, packaged reference/provenance | 3 passed, 0.05 s total |
| Reborn + Composition full-feature all-target Clippy, `-D warnings` | Passed, 118.83 s, no suppression |

There are eight actual passing registered cases on the final artifact, zero
failed and zero ignored. Earlier r3 hybrid coverage/integrity and r1 historical
receipts retain only their unchanged parser/observation/format scopes. They are
not reported as final-artifact executions or evidence for the changed worker
progress path. The r6 custody cases directly exercise that path.

All owned completion messages were actually received, notification acceptance
was checked separately, and all owned Screen sessions ended. The final process
inspection found no PostgreSQL or Monty process matching these dedicated B1
temporary test roots. No foreign session/process was changed or force-stopped.

This accepts the bounded joint Source prerequisite and worker progress repair.
It does not produce full class Q1, own functional/behavior approval, semantic
review, human Q2, publication or repair-queue routing. The authored approval
guard remains closed. Continue the existing B1 steps before downstream B2/B3
cutover; these are not replaced by successful source parsing or flags.
