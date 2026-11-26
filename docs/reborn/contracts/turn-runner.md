> **Current scope / source correction — 2026-11-26 (F82):** Current state correction: RecoveryRequired is terminal. In the inspected memory store, an expired lease selects Failed, or Cancelled for CancelRequested without native custody, and releases the active lock through expired_lease_terminal_outcome. The older universal lock-retention rule below is superseded for that path. Do not generalize this evidence to every persistence caller or automatically replay uncertain effects. See [implementation-status.md](../../implementation-status.md) for current scope.

# Reborn Contract — TurnRunner Execution Model

**Status:** Contract-freeze draft  
**Date:** 2026-05-06  
**Depends on:** [`turn-persistence.md`](turn-persistence.md), [`turns-agent-loop.md`](turns-agent-loop.md), [`loop-exit.md`](loop-exit.md), [`runtime-profiles.md`](runtime-profiles.md)

---

## 1. Purpose

`TurnRunner` is the trusted worker-side control plane for executable turn runs. It claims queued runs, maintains leases while model/tool work is active, records safe checkpoint/block/terminal transitions, and moves abandoned work to explicit recovery instead of blindly retrying side effects.

Product adapters must continue to use `TurnCoordinator`. Runner transition APIs are trusted-worker APIs and remain under `brassclaw_turns::runner`. Driver-facing loop exits remain distinct from trusted runner outcomes; see [`loop-exit.md`](loop-exit.md).

---

## 2. Claim and lease rules

- `submit_turn` creates a queued `TurnRunId` and active-thread lock, but no model/tool side effects may run before a runner claim succeeds.
- `claim_next_run` atomically moves one matching `Queued` run to `Running`.
- A successful claim stores `runner_id`, `lease_token`, `last_heartbeat_at`, `lease_expires_at`, increments `claim_count`, updates the active lock, and emits `RunnerClaimed`.
- `heartbeat` requires the matching `runner_id` and `lease_token`, only refreshes actively `Running` work, and rejects leases whose `lease_expires_at` has already passed. Once cancellation is requested, heartbeats no longer extend the lease; the runner must complete cancellation before the existing lease expires or the reconciler moves the run to recovery. On success, heartbeat refreshes `last_heartbeat_at`, extends `lease_expires_at`, touches the active lock, and emits `RunnerHeartbeat`.
- Pull-based claims are authoritative. Wake notifications are optimization hints only.
- After `TurnCoordinator` durably accepts a submitted run or requeues a resumed run, it may emit a redacted queued-run wake hint containing only the canonical scope, `TurnRunId`, queued status, and event cursor. Wake delivery is best-effort, is not a source of truth, must not fail the durable adapter call, and duplicate hints must be harmless.

---

## 3. Expired lease recovery

- A reconciler scans runner-owned `Running` and `CancelRequested` leases using durable `lease_expires_at` metadata.
- Expired `Running` or `CancelRequested` leases transition to `RecoveryRequired`, clear current runner ownership, emit a redacted `RecoveryRequired` event with reason `lease_expired`, and keep the same canonical-thread active lock.
- `RecoveryRequired` runs are not returned by the normal `claim_next_run` path. The system must not auto-retry uncertain side-effecting work.
- A duplicate/new submit for the same canonical thread remains `ThreadBusy` while recovery is required.
- Explicit cancellation of `RecoveryRequired` is terminal `Cancelled` and releases the active lock so a new turn can be submitted.

---

## 4. Existing checkpoint and terminal rules

- `block_run` requires the current, unexpired lease, persists a checkpoint/gate ref, clears runner ownership, keeps the active lock, and emits `Blocked`.
- `complete_run`, runner-side `cancel_run`, and `fail_run` require the matching, unexpired lease and release the active lock exactly once at terminal state.
- Failure and recovery/cancel reasons are stable sanitized categories only; raw prompts, tool input, host paths, backend errors, and secrets stay out of turn state and lifecycle events.

### Native authentication wait references

The trusted `block_native_auth` transition carries the existing canonical
`GateRef`, scope and original run/runner/lease. The native host owner binds that
opaque gate to its actual invocation and host-proven `BeforeDispatch` boundary;
turn APIs do not expose host invocation/process identifier types or replace
them with a run ID. Malformed, nil or noncanonical native gates fail before any
store mutation. A reference or supplied boundary label alone proves neither
authentication completion nor permission to dispatch.

This wait retains the original claim and active-thread lock without a loop
checkpoint or replacement queued attempt. Resolution, cancellation and expiry
keep their existing original-claim checks. The private `native-auth-wait/1`
storage retains the original UUID/phase fields and bytes; the public GateRef
boundary does not reinterpret old snapshots or introduce a new storage format.
The native invocation's inputs, credentials, effects and actual continuation
remain with their owning host/runtime services. Store lifecycle support alone
is not complete global Auth-wait or component qualification.

---

## 5. Loop exit validation

Agent-loop drivers return `LoopExit` claims. `TurnRunner` validates those claims before applying a trusted outcome:

- valid completed exits require host-verified durable reply/result refs and map to `TurnRunnerOutcome::Completed`;
- valid blocked exits require host-verified checkpoint + gate refs and map to `TurnRunnerOutcome::Blocked`;
- valid cancelled exits require observed host cancellation/interrupt and map to `TurnRunnerOutcome::Cancelled`; a missing final checkpoint is allowed for host-initiated cancellation because the host can preempt the driver before checkpointing; runner-side application then consults durable run state in one transition-port operation, terminalizing only recorded `CancelRequested` runs and mapping observed interrupts that race ahead of recorded cancellation to recovery instead of terminal cancellation;
- valid failed exits require host-verified evidence that the failure is safe to terminalize, then map stable sanitized failure kinds to `TurnRunnerOutcome::Failed`;
- invalid exits map either to sanitized terminal failure or runner/system-derived `RecoveryRequired` depending on side-effect safety evidence;
- runner-side loop-exit application must call trusted transition-port methods, not mutate durable run state directly.

## 6. Deferred work

The current slices define the core lease/recovery state machine, initial PostgreSQL/libSQL persistence adapters, pure `LoopExit` validation/mapping types, trusted `LoopExitApplier` policy derivation from host-owned evidence, and host-runtime production scheduler wiring. Durable exit-id replay storage, transcript draft validation, side-effect boundary checkpoint cadence inside the loop, and safe explicit retry/fork UX remain follow-up slices.

### Owned global-Monty claim transport

The ordinary worker uses `MontyTaskHandoff::new_claimed` to retain its actual
`Arc<ClaimedTurnRun>` through `MontyTaskHost`, including waits. Construction checks
agreement with the host's scope, actor, accepted message, run/turn, profile and
internal-source identity. Claim tokens remain Rust-only; neither carrier nor
host is serialized or debug-printed. This is identity transport, not fresh lease
proof or Tool permission. Any child admission must recheck the original claim
through the supported durable coordinator immediately before its effects.

The existing explicit-attempt constructor carries no full claim and must not
reconstruct one from IDs. A child adapter requiring the claim must reject that
absence. This transport does not implement the child execution/wait/result
primitive, retained child catalogue selection or activate subagent Recipes.
