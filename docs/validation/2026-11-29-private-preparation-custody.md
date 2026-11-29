# Private preparation custody: implementation and acceptance

Status: bounded package accepted with r12 evidence. This is the bounded
[B1-07 prerequisite](../plans/subplan_step_b1_07_preparation_custody_of_bob1.md),
not full Q1, behavior, human Q2, catalogue activation or Bob completion.

## Connected behavior

`PgMontyAdmission::persist_reservation` and
`InstalledMontyCatalogue::capture_private_original` use the existing PG
`TransactionClient`. Every successful branch permits recycling only after its
COMMIT acknowledgement. Cancellation or an unknown transaction result drops the
uncertain connection out of the pool. Catalogue reads release it before native
inspection/source construction. Claim identity, original admission keys,
definition pins and kernel policy are unchanged. No new timeout, retry, queue,
workflow service or native result is introduced.

The new regression claims genuine private Source Work through the runtime's
existing state driver and Factory participant, then cancels actual held BEGIN
exchanges at both original preparation owners. It requires the original owner
phase, peer closure, a replacement backend in the same size-one pool, unchanged
original checksums and zero native submissions/effects/terminals/deliveries.
It then reads the original normally, fences the actual claim through the store
and shuts down the real runtime and dedicated PostgreSQL instance orderly.

## Failure diagnosis retained

- r7 failed compilation because the test called a private implementation method.
  The correction uses the existing `MontyCatalogueProvider::capture_private`
  port without changing product visibility.
- r8 compiled and passed affected strict lint and all three original Source
  custody/cancellation/restore cases, but the new BEGIN test timed out.
- r9 proved the original caller returned successfully before the selected hold.
- r10 additionally proved the exact Bind and frontend Query were observed on
  the selected backend without a selector reset. PostgreSQL has distinct BEGIN
  and START TRANSACTION command tags; the proxy previously recognized only BEGIN.
- r11 accepts those two exact transaction-start tags behind the same exact Query,
  Bind, backend and arm-generation conditions. Passive diagnostic facts retain
  no SQL, parameters, credentials or cancellation key.
- The expanded r11 HTTP snapshot case found a separate incorrect selector:
  its expected RepeatableRead/read-only Query omitted tokio-postgres's comma.
  The fixture now expects the actual builder bytes and detects a caller returning
  before its selected ACK, instead of waiting for an uninformative timeout.
  Observation deadlines and product transaction semantics are unchanged.

## Observed r11 results

All cases below used the actual compiled full-feature Composition executable
from `target/validation/b1-resume-build-20261129-r11/`, native Apple Silicon,
Rust 1.98.1, test profile, `postgres,skills-db`, real PG and the retained actual
worker. Each listed passing case selected one registered test, with zero ignored.

| Actual case | Result | Seconds |
| --- | --- | ---: |
| Private preparation BEGIN cancellation | passed | 30.17 |
| Retained chat reservation, real kernel policy and retained output failure | passed | 10.09 |
| Held intent BEGIN/COMMIT fencing | passed | 53.86 |
| Prefix producer BEGIN cancellation | passed | 23.97 |
| Prefix producer BEGIN/COMMIT release and confirmed recycling | passed | 48.89 |
| HTTP snapshot BEGIN/COMMIT/cancellation | failed; selector correction awaiting execution | 53.73 |
| Reborn, Composition and PG all-target full-feature Clippy, `-D warnings` | passed | 187.69 |

Per-phase actual runners, command/result JSON and logs remain under
`target/validation/b1-resume-native-20261129-{preparation,chat,wire}-r11/` and
`target/validation/b1-resume-strict-20261129-r11/`. Earlier run artifacts and
failures are preserved under their original names, not relabeled as passes.
The three r8 Source cases retain their unchanged-production-logic scope; they
are not reported as r11 executions. Canonical checker definitions and their
qualification factories did not change in this custody repair.

The earlier batch manifest covered pending crate/vendor/source inputs but did
not enumerate every separately included test helper or release reference. The
final batch expands its capture using the existing source-description owner and
checks the actual compiler dependency list. Do not claim the older manifests
alone established a complete embedded-input freeze.

## Final r12 acceptance

The corrected HTTP selector and embedded changelog compiled together. The final
input manifest uses the existing `modal_source_sync` source description owner
locally, without Modal submission, source copying or a replacement build system.
It captures file kinds, executable modes and symlink targets, includes the
separately embedded documents/test helpers, and checks all actual compiler
dependency entries before and after compilation (582 worker and 1,073 Composition
entries). All captured inputs remained unchanged during compilation and checks.

| Actual r12 check | Result | Seconds |
| --- | --- | ---: |
| Private preparation BEGIN cancellation | 1 passed, 0 ignored | 26.95 |
| HTTP snapshot held BEGIN/COMMIT, cancellation, original readback and recycling | 1 passed, 0 ignored | 25.75 |
| Typed-edge, canonical-prerequisite and complete-reference checks | 3 passed, 0 ignored | 0.04 total |
| Reborn, Composition and PG all-target full-feature Clippy, `-D warnings` | passed | 24.57 |

Exact retained identities:

- Source manifest: `a8b176b8d134805bb2b884e82b842e1cb2aefe75428ab937c86c370b7bc4d15f`.
- Composition test executable: `711c2d5f51513f6c8ecdd7d812aaa6f1decb58bf8abcb861f10646cbc2fba7af`.
- Actual companion worker: `4d06f90f6162ecd9c3b1d55c30307288b701f0b6056785a27d08a61693f5e970`.

`target/validation/b1-resume-build-20261129-r12/accepted.json` was written by a
separate post-run acceptance step after rechecking the source, artifacts and
actual result files. It also identifies the four unchanged-logic chat/intent/
Prefix r11 cases and three r8 Source cases reused here; they are not relabeled
as r12 runs. The r11 wire batch's failed fourth HTTP case remains failed in its
original receipt. All five r12 Screen completions were received in this chat,
reported exit 0 without signal/error, and completed their accepted final send.
A query in their actual Screen socket directory confirmed no sessions remained.
Orderly runtime/PG shutdown assertions passed; no own PG process matched the
dedicated temporary-root filter afterwards.

## Limits and continuation

The separate terminal writers and full metadata deadline contract remain B3-06
work. The existing dependency-health and native CI job-partition failures remain
open in their named subplans. No green CI or whole-plan completion is claimed.
