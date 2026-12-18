# PR 3: serialization dependency patches

## Selected graph

The existing dependency-health owner records the verified package archives,
checksums and MSRVs in
[its patch selection](../plans/subplan_step_b1_ci_dependency_health_of_bob1.md#serialization-patch-selection--2026-12-13-scoped-native-checks-passed).
The root graph selects Serde/core/derive 1.0.230, serde_json 1.0.157 and
pin-project-lite 0.2.19. Only those five version/checksum records change in the
root lock. Production features and dependency edges are unchanged; `raw_value`
is enabled only in the existing host-API test dependency. The root lock SHA-256
is `c7be19b405b02454aa97e694e4b218fad952bd1b56750a9750359efb4969acba`.

Current independent control/scheduler/vendor locks receive the same patch records
without changing their other dependencies. Full locked metadata resolution passed
for `tests/monty_control`, `tests/monty_scheduler` and `vendor/monty-control`.
The inherited host/deadpool lock snapshots are reconciled separately. Historical
upstream-baseline and v1-upgrade comparison locks keep their original provenance;
this patch does not certify their contained historical dependency exposure.

## Actual local and remote acceptance

R780 used the canonical local target and serial Cargo lock. Locked metadata,
all host-API tests (95 passed, none failed or ignored), strict all-target host-API
Clippy and 33 architecture cases passed. Existing deep JSON cleanup, duplicate
keys and canonical timestamp tests remain covered. Three added regressions check
borrowed RawValue envelope injection, bounded nested private RawValue input and
Unicode boolean-map-key errors. The last reproducer was never run against the
vulnerable dependency.

R781 compiled the actual Apple composition libtest and its normal worker remotely
on the prepared immutable image. Collection verified all bytes, metadata and
runtime-package dependencies. Job `f7e72609-09c7-4bea-88bf-e663492a56f3` used image
`im-qm70mVr4NTtFZgxk748qWZ`, source manifest
`98ef84d941fd1fa9a443bca54e65fc6e5e0da5d2ce2011727b6588b702409a00`.
The harness SHA-256 is
`c6ba2ee8501e827a3d4aa004b0a3012d3dff55755b43a51175a65ff36fcf27f2`;
the actual new worker is
`bbf498f30563858b4c659a890af6cb076b992d51ae30422dba3e1422e1526d3f`.

R790 executed three uniquely selected cases from those verified artifacts locally:

| Actual native case | Result | Log SHA-256 |
| --- | --- | --- |
| `native_shared_pool_replay_filters_authority_before_pagination` | 1 passed, 0 failed, 0 ignored | `12a43ebaa77dc702db36592b4e8ad1dfb4e1dba62ce1ba030f91e25178bb6927` |
| `native_original_pure_upgrades_preserve_live_and_approved_originals` | 1 passed, 0 failed, 0 ignored | `4b3bd0ac3e19303335ff9852fa699af4b229d40de43171a9e7b09694fbf7ec53` |
| `global_no_match_reply_obeys_live_tool_policy_without_model_replay` | 1 passed, 0 failed, 0 ignored | `f2747e02c407f2f6388da195db52a7c3bd3069548456006f9dad32866043f698` |

These used real dedicated PostgreSQL and the compiled native worker, preserving
original Source/plan/Cases/Factory/Q1/authored v1/v2 bytes, decision ACK cuts and
restart behavior in their supported scope. Source verification excluded only the
seven independently changed E2E/CI files listed in the retained runner; all Rust,
locks, component inputs and embedded documents matched the remote capture.
All three normal fixture cleanups left no postmasters, process groups or workers.
Screen completion and accepted final notifications were checked separately.

Receipts and failed intermediate attempts remain under `target/validation/`:
`pr3-serialization-lock-r779`, `pr3-serialization-local-r780`,
`pr3-serialization-audit-r783`, `pr3-serialization-deny-r784`, and
`pr3-serialization-native-20261213-r790`. R779's unrelated resolver edge changes
were precisely reconciled before the accepted locked checks. R783's audit command
had invalid argument order; R784 is the actual audit result.

## Remaining gates

`cargo deny --locked --all-features check` no longer reports the three JSON
advisories or the patched yanked versions. It still fails on the genuine Chrono
and Chrono-TZ unmaintained advisories. No ignore or advisory policy changed.
The full gate is open. The standalone product build and its actual browser
acceptance are recorded below. The earlier R765 browser executable remains
distinct from this new graph. These component upgrade tests also do not certify
restoration across
different worker checksums. Existing B2 artifact-retention/upgrade work and the
temporal migration remain required before those broader claims.

Hosted confirmation on published `5bd6f70ad`: the all-features Clippy job
[151116263200](https://github.com/chtugha/brassclaw/actions/runs/49125443879/job/151116263200)
passed. The actual dependency audit
[151116234664](https://github.com/chtugha/brassclaw/actions/runs/49125443879/job/151116234664)
reports only RUSTSEC-2026-0543 and RUSTSEC-2026-0555. The formatting, production
panic and platform/feature-boundary jobs also passed. This is not a green full CI
result.

## Collected standalone product and actual caller

R795 cross-compiled `brassclaw-reborn` with its ordinary default features plus
`libsql` for `aarch64-apple-darwin`, and collected the native worker from the same
patched graph. Job `e63a620b-5722-4717-ba1f-4ab1d1711973`, source manifest
`7aff4a227e7464e3d28c912e1261d5ee665ffdb6e01f31e9801326ebe18e4812`.
The CLI is 450,570,384 bytes, SHA-256
`f854252087ec50488804e3dd27847e1997ac8efc48a75395684376076b2375f7`;
the worker is 70,112,560 bytes, SHA-256
`3f49b5d53584ef4ef88f3d0363f8b42aa0e7ad72e320a5164c8e1c6c7a4c33e6`.

R804 verified collection receipts, native identity and all captured Rust,
manifest and lock inputs against published `5bd6f70ad`, then ran the normal
`test_reborn_gateway_smoke.py` against this exact collected CLI: **2 passed**.
Chromium loaded the current shell; the actual dedicated PostgreSQL/serve path
persisted correlated model and matched Tool replies. Log SHA-256
`f62878b8c81a29f3a595a3ce00ee5824f1ca32eebff7488fa5d451a0e24d103f`.
The test process group and postmaster markers were empty after normal cleanup.
Both Screen jobs completed successfully, their final notifications were accepted
and received, and their sockets ended. Full receipts remain under
`target/validation/pr3-serialization-product-smoke-r804`.

This capture predates the separate Extension manifest and browser history
corrections. It accepts the serialization packet's actual standalone caller,
not those later source changes or a rebuilt root compatibility binary.
