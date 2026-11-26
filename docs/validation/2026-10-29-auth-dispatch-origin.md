> **Current scope / source correction — 2026-11-26 (F77):** Evidence availability caveat: the referenced temporary original/receipt archives were checked separately and remain locally unavailable. Recorded results are historical reports, not currently reverified test execution. Preserve original paths, hashes and result text; do not reconstruct receipts or replace historical hashes. Recover a real original archive before using it as fresh acceptance. See [implementation-status.md](../implementation-status.md) for current scope.

# Native authentication dispatch origin — lower caller acceptance

29 October 2026. Source is applied; lower acceptance passes. Composition/Reborn
caller compilation and native terminal-answer acceptance remain pending in the
coordinated Prefix batch. This is not native auth-wait, original credential-family,
K3, whole-plan, catalogue activation or installed-system acceptance.

## Corrected boundary

The invocation host distinguishes authentication failure during preparation from
an error returned after entering the dispatcher. The former carries
`AuthDispatchBoundary::BeforeDispatch`; the latter carries `DispatchAttempted`.
`Unproven` is conservative. These describe this invocation only and grant no
permission or absence-of-effect claim for preceding Recipe/auth operations.

CapabilityHost records dispatcher-entered/unproven authentication as
`Failed/AuthOutcomeUnresolved`, preserving preflight `BlockedAuth/AuthRequired`.
All three HostRuntime translators retain the origin separately from the stable
exact-requirement gate ID. The maintained LoopSupport adapter offers ordinary
auth waiting only for proven preflight. Other origins become terminal
`EffectOutcomeUnresolved`; a repeated request reads its original cached outcome
and does not dispatch again. Failure milestones retain that classification.
The maintained executor records the failure and final checkpoint before any
custom recovery or another model call, including uncertainty discovered during
an existing retry. Cancellation checks remain effective. No Rust-loop fallback
is added to ordinary global Monty execution.

The source also gives native SelectedTools distinct terminal auth-required and
unresolved reasons in its existing answer/journal path. Automation exposes a
nonretryable error for unresolved auth; the interim Effect channel stops.
Those Composition changes and the updated Reborn fixture still need the current
combined compiler/caller batch. A classified terminal answer does not implement
an auth continuation or qualify an authenticated Recipe.

## Executed checks

All 103 selected Rust cases passed; none ignored:

| Actual group | Cases |
| --- | ---: |
| Capabilities unit/conversion/transition tests | 18 |
| Actual CapabilityHost auth/run-state callers | 3 |
| HostRuntime production helper tests | 20 |
| Actual DefaultHostRuntime contract callers | 26 |
| Runtime capability adapter lifecycle/cache tests | 11 |
| Custom always-retry rejection, initial and retry outcomes | 1 |
| Classification/checkpoint serialization mappings | 3 |
| Existing retry and policy-recovery callers | 2 |
| Existing executor cancellation cases | 19 |

Four library test images and the two actual caller test images were built from
the shared checkout. Formatting and affected lower `--lib --tests` Clippy with
`-D warnings` passed. Actual source, images, features and opt0/debug0 test profiles
were retained. The source guard covers 34 local dependency packages plus workspace
configuration and all 21 changed paths; it remained unchanged. No simultaneous
Cargo, private build tree or target override was used. Screen inherited the
configured common target `/Users/ollama/brassclaw-target`.

The first batch found a new test using an unsupported `BoundedRing.contains`
method. The test now uses its actual iterator interface. Original failure/source
and the one-file successor are retained; no production workaround or suppression.
R2 builds and checks the repaired current source. The 103 cases do not include
historical Root113 evidence or any current Prefix regression result.

## Exact evidence and handoff

- Preparation/source history:
  `/private/tmp/brassclaw-auth-dispatch-origin-20261029-0c_jqzhg/`;
  `applied.json`, `repair-r1.json`, `current-applied.json` preserve source succession.
- Actual terminal receipt:
  `/private/tmp/brassclaw-auth-origin-validation-20261029/lower-2/partial.json`,
  SHA256 `b321dac45695f13fa398f33b8b823b62d6d54344e342d81ad4649fa7025da235`.
- Source manifest SHA256
  `7fac4ab8b52c22c25252ec61798f9c53d12cfcc45756b191dd261fc874254374`.
- Current Root65 inventory:
  `current-root-inputs-auth-origin-r2.json` through
  `/private/tmp/brassclaw-root-reviewed-current.txt`, SHA256
  `81fc2bbdaa36a6877462e5185baf8c287e420ef5c7fca7c3580c2beac7470f12`.
- Both own runners 91812/91930 are actually gone; the common lock was independently
  free and source hashes rechecked. Source/Cargo was explicitly returned to Prefix.
  The next owner must recheck actual state, not infer a live PID from this record.

## Remaining native continuation requirement

The current ProductWorkflow auth continuation calls coordinator `resume_turn`.
Its store moves BlockedAuth to Queued, clears gate metadata and publishes a new
worker wake. This is not notification to a still-live native Tool future. Native
waiting needs the existing owners to retain the original claim, invocation,
exact requirement and verified own auth/refresh resolution without queueing a
second admission. Dispatcher-entered/unknown effects cannot be retried merely
because credentials later become available. Legacy unproven state requires
supervised reconciliation; no old gate ID establishes preflight safety.

Original task/child/wait credential capture, authenticated material/final-use
checks and supported GSuite/authenticated HTTP native consumers remain open.
The three earlier unbound task-port/MontyHost proposals remain private/unapplied.
No release, tag, commit, push, SSH or deployment is claimed by this receipt.
