//! Approval-flow E2E budget tests (#3841 follow-ups F3 / F4 / F5).
//!
//! These tests drive a `send_user_message` past the pause threshold so
//! the accountant returns `BudgetApprovalRequired`, then resolve the
//! pending gate three different ways:
//!
//! | # | Resolution | Expectation |
//! |---|---|---|
//! | F3 | `Approve { increased_limit }` | Subsequent send succeeds with the new cap |
//! | F4 | `Cancel { by }` | Gate terminal; subsequent send still fails the same way |
//! | F5 | Expiry via `expire_pending_older_than(cutoff)` | Same as cancel |
//!
//! The gate store is wired into the accountant by
//! `build_reborn_runtime` (local-dev composition); tests exercise the
//! flow without standing up a separate gate-handler service.

mod common;

use common::{PgRig, pg_rig};

use std::sync::Arc;
use std::time::Duration;

use brassclaw_host_api::TenantId;
use brassclaw_host_api::runtime_policy::{
    ApprovalPolicy, AuditMode, DeploymentMode, EffectiveRuntimePolicy, FilesystemBackendKind,
    NetworkMode, ProcessBackendKind, RuntimeProfile, SecretMode,
};
use brassclaw_loop_support::{ModelCost, ModelCostTable, StaticModelCostTable};
use brassclaw_reborn_composition::test_support::BudgetTestGateway;
use brassclaw_reborn_composition::{
    PollSettings, RebornRuntime, RebornRuntimeIdentity, RebornRuntimeInput, build_reborn_runtime,
};
use brassclaw_resources::{
    BudgetGateOutcome, BudgetGateStatus, BudgetPeriod, BudgetThresholds, ResourceAccount,
    ResourceLimits,
};
use brassclaw_turns::run_profile::ModelProfileId;
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

fn local_dev_runtime_policy() -> EffectiveRuntimePolicy {
    EffectiveRuntimePolicy {
        deployment: DeploymentMode::LocalSingleUser,
        requested_profile: RuntimeProfile::LocalDev,
        resolved_profile: RuntimeProfile::LocalDev,
        filesystem_backend: FilesystemBackendKind::HostWorkspace,
        process_backend: ProcessBackendKind::LocalHost,
        network_mode: NetworkMode::DirectLogged,
        secret_mode: SecretMode::ScrubbedEnv,
        approval_policy: ApprovalPolicy::AskDestructive,
        audit_mode: AuditMode::LocalMinimal,
    }
}

/// A free-input, paid-output profile isolates the money threshold from the
/// complete runtime prefix: 50 × $0.10 × 1.20 = $6.00 against a $10 cap.
/// This crosses pause(0.5) without crossing the hard ceiling. Input usage is
/// still accounted; neither token mode nor a smaller prompt bypasses the gate.
fn pause_inducing_cost_table() -> Arc<dyn ModelCostTable> {
    let mut table = StaticModelCostTable::new();
    table.insert(
        ModelProfileId::new("interactive_model").unwrap(),
        ModelCost {
            input_per_token: Decimal::ZERO,
            output_per_token: dec!(0.10),
            max_output_tokens: 50,
            cache_write_multiplier_milli: 0,
            cache_read_multiplier_milli: 0,
        },
    );
    Arc::new(table)
}

async fn build_runtime_with_pause_inducing_setup(
    rig: &PgRig,
    tag: &str,
    root: std::path::PathBuf,
) -> (RebornRuntime, Arc<BudgetTestGateway>) {
    let gateway = Arc::new(BudgetTestGateway::with_constant("ok", 5, 5));
    let input = RebornRuntimeInput::from_services(
        rig.build_input(&format!("{tag}-owner"), &root)
            .with_runtime_policy(local_dev_runtime_policy()),
    )
    .with_identity(RebornRuntimeIdentity {
        tenant_id: format!("{tag}-tenant"),
        agent_id: format!("{tag}-agent"),
        source_binding_id: format!("{tag}-source"),
        reply_target_binding_id: format!("{tag}-reply"),
    })
    .with_poll_settings(PollSettings {
        interval: Duration::from_millis(10),
        max_total: Duration::from_secs(3),
    })
    .with_model_gateway_override(gateway.clone())
    .with_model_cost_table_override(pause_inducing_cost_table());
    let runtime = build_reborn_runtime(input).await.expect("runtime builds");

    // Tight user cap so the estimate crosses pause but not the hard
    // ceiling — that's how the cascade lands on RequiresApproval rather
    // than LimitExceeded.
    let governor = runtime.budget_resource_governor().expect("governor");
    let user_account = ResourceAccount::user(
        TenantId::new(format!("{tag}-tenant")).unwrap(),
        brassclaw_host_api::UserId::new(format!("{tag}-owner")).unwrap(),
    );
    governor
        .set_limit(
            user_account,
            ResourceLimits {
                max_usd: Some(dec!(10.00)),
                period: BudgetPeriod::Rolling24h,
                thresholds: BudgetThresholds {
                    warn_at: 0.2,
                    pause_at: 0.5,
                },
                ..ResourceLimits::default()
            },
        )
        .unwrap();
    (runtime, gateway)
}

/// Drive the runtime past the pause threshold, then return the pending
/// gate. The send must fail (no gateway call, no completion).
async fn pump_until_pending_gate(
    runtime: &RebornRuntime,
    gateway: &BudgetTestGateway,
) -> brassclaw_resources::BudgetGateId {
    let conversation = runtime.new_conversation().await.expect("conversation");
    let outcome = tokio::time::timeout(
        Duration::from_secs(3),
        runtime.send_user_message(&conversation, "first try"),
    )
    .await
    .expect("send finishes");
    let _ = outcome; // we don't care about Err vs non-Completed shape here
    assert_eq!(
        gateway.call_count(),
        0,
        "pause threshold must short-circuit before any model call"
    );

    let store = runtime.budget_gate_store().expect("gate store");
    let pending = store
        .list_pending(&brassclaw_host_api::ResourceScope::system())
        .expect("list pending");
    assert_eq!(
        pending.len(),
        1,
        "exactly one pending gate expected after pause; got {pending:?}"
    );
    pending[0].id
}

/// F3: pause → user approves with an increased limit → retry succeeds.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn f3_approval_with_increased_limit_unblocks_retry() {
    let rig = pg_rig().await;
    let _db_guard = rig.lock_db().await;
    let root = tempfile::tempdir().unwrap();
    let (runtime, gateway) =
        build_runtime_with_pause_inducing_setup(&rig, "f3", root.path().to_path_buf()).await;

    let gate_id = pump_until_pending_gate(&runtime, &gateway).await;

    // Resolve: approve with a much larger cap so the next reservation
    // succeeds.
    let store = runtime.budget_gate_store().expect("gate store");
    let approver = brassclaw_host_api::UserId::new("f3-approver").unwrap();
    let increased = ResourceLimits {
        max_usd: Some(dec!(1_000.00)),
        period: BudgetPeriod::Rolling24h,
        thresholds: BudgetThresholds::DISABLED,
        ..ResourceLimits::default()
    };
    let resolved = store
        .resolve(
            &brassclaw_host_api::ResourceScope::system(),
            gate_id,
            BudgetGateOutcome::Approve {
                increased_limit: increased.clone(),
                by: approver,
            },
            brassclaw_host_api::checked_timestamp_from_system_time(std::time::SystemTime::now())
                .unwrap(),
        )
        .expect("resolve approve");
    assert!(matches!(resolved.status, BudgetGateStatus::Approved { .. }));

    // Apply the resolution to the governor — production wires this
    // through a gate-resolution handler; the test-only accessor mimics
    // that surface.
    runtime
        .apply_resolved_budget_gate(&brassclaw_host_api::ResourceScope::system(), gate_id)
        .expect("apply resolved gate");

    // Now retry. With the larger cap in place, the reservation
    // succeeds, the model call runs, and the budget event sink sees
    // Reserved + Reconciled.
    let conversation = runtime.new_conversation().await.expect("conversation");
    let reply = tokio::time::timeout(
        Duration::from_secs(3),
        runtime.send_user_message(&conversation, "approved retry"),
    )
    .await
    .expect("retry send finishes")
    .expect("retry send succeeds");
    assert_eq!(reply.status, brassclaw_turns::TurnStatus::Completed);
    assert_eq!(
        gateway.call_count(),
        1,
        "retry should issue exactly one model call"
    );

    runtime.shutdown().await.expect("shutdown");
}

/// F4: pause → user cancels → retry still fails the same way.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn f4_cancel_keeps_budget_blocked_on_retry() {
    let rig = pg_rig().await;
    let _db_guard = rig.lock_db().await;
    let root = tempfile::tempdir().unwrap();
    let (runtime, gateway) =
        build_runtime_with_pause_inducing_setup(&rig, "f4", root.path().to_path_buf()).await;
    let gate_id = pump_until_pending_gate(&runtime, &gateway).await;

    let store = runtime.budget_gate_store().expect("gate store");
    let canceller = brassclaw_host_api::UserId::new("f4-canceller").unwrap();
    let resolved = store
        .resolve(
            &brassclaw_host_api::ResourceScope::system(),
            gate_id,
            BudgetGateOutcome::Cancel { by: canceller },
            brassclaw_host_api::checked_timestamp_from_system_time(std::time::SystemTime::now())
                .unwrap(),
        )
        .expect("resolve cancel");
    assert!(matches!(
        resolved.status,
        BudgetGateStatus::Cancelled { .. }
    ));

    // Applying a cancel is a no-op on the governor (the limit stays
    // tight); calling the helper just confirms it doesn't panic.
    runtime
        .apply_resolved_budget_gate(&brassclaw_host_api::ResourceScope::system(), gate_id)
        .expect("apply resolved gate (cancel is a no-op)");

    // Retry — the same pause threshold fires, gateway still untouched.
    let conversation = runtime.new_conversation().await.expect("conversation");
    let _ = tokio::time::timeout(
        Duration::from_secs(3),
        runtime.send_user_message(&conversation, "retry after cancel"),
    )
    .await
    .expect("retry send finishes");
    assert_eq!(
        gateway.call_count(),
        0,
        "cancellation must NOT unblock the budget; gateway stays untouched"
    );

    runtime.shutdown().await.expect("shutdown");
}

/// F5: pause → no user action → admin expires stale gates → terminal
/// state is `Expired`; retry remains blocked exactly like F4.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn f5_expiry_marks_gate_terminal_and_keeps_budget_blocked() {
    let rig = pg_rig().await;
    let _db_guard = rig.lock_db().await;
    let root = tempfile::tempdir().unwrap();
    let (runtime, gateway) =
        build_runtime_with_pause_inducing_setup(&rig, "f5", root.path().to_path_buf()).await;
    let gate_id = pump_until_pending_gate(&runtime, &gateway).await;

    let store = runtime.budget_gate_store().expect("gate store");
    // Expire every pending gate whose `expires_at` is at or before
    // 365 days in the future — covers the default 24h expiry window
    // without us having to sleep or inject a clock.
    let cutoff =
        brassclaw_host_api::checked_timestamp_from_system_time(std::time::SystemTime::now())
            .unwrap()
            .checked_add(time::SignedDuration::days(365))
            .unwrap();
    let expired = store
        .expire_pending_older_than(&brassclaw_host_api::ResourceScope::system(), cutoff)
        .expect("expire pending");
    assert_eq!(expired.len(), 1, "exactly one gate should have expired");
    assert!(matches!(
        expired[0].status,
        BudgetGateStatus::Expired { .. }
    ));
    assert_eq!(expired[0].id, gate_id);

    // Confirm the expired gate is no longer pending — before doing
    // a retry that would itself open a fresh gate.
    let pending_after_expiry = store
        .list_pending(&brassclaw_host_api::ResourceScope::system())
        .expect("list pending");
    assert!(
        pending_after_expiry.iter().all(|g| g.id != gate_id),
        "the expired gate must drop out of the pending list — got {pending_after_expiry:?}"
    );

    // Retry — same as cancel, the budget is still tight.
    let conversation = runtime.new_conversation().await.expect("conversation");
    let _ = tokio::time::timeout(
        Duration::from_secs(3),
        runtime.send_user_message(&conversation, "retry after expiry"),
    )
    .await
    .expect("retry send finishes");
    assert_eq!(
        gateway.call_count(),
        0,
        "expired gate must NOT unblock the budget; gateway stays untouched"
    );

    runtime.shutdown().await.expect("shutdown");
}

/// Regression for the invented-gate-id bug: when the cascade pauses,
/// the accountant emits `BudgetEvent::GateOpened` with the *real*
/// `BudgetGateId` it just persisted in the gate store. The broadcast
/// sink must see that real id (not a phantom freshly minted at
/// projection time), so subscribers can resolve the gate they were
/// notified about.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn gate_opened_event_carries_id_that_matches_persisted_gate() {
    let rig = pg_rig().await;
    let _db_guard = rig.lock_db().await;
    let root = tempfile::tempdir().unwrap();
    let (runtime, gateway) =
        build_runtime_with_pause_inducing_setup(&rig, "gate-id", root.path().to_path_buf()).await;

    // Subscribe BEFORE the send so we don't miss the GateOpened event.
    let broadcast = runtime
        .broadcast_budget_event_sink()
        .expect("broadcast sink");
    let mut subscriber = broadcast.subscribe();

    let _real_id = pump_until_pending_gate(&runtime, &gateway).await;

    // The pending gate's id (from the store).
    let store = runtime.budget_gate_store().expect("gate store");
    let pending = store
        .list_pending(&brassclaw_host_api::ResourceScope::system())
        .expect("list pending");
    assert_eq!(pending.len(), 1, "exactly one pending gate after pause");
    let persisted_id = pending[0].id;

    // Drain the broadcast and find the GateOpened event.
    let mut received_gate_id = None;
    while let Ok(Ok(event)) =
        tokio::time::timeout(Duration::from_millis(200), subscriber.recv()).await
    {
        if let brassclaw_resources::BudgetEvent::GateOpened { gate_id, .. } = event {
            received_gate_id = Some(gate_id);
            break;
        }
    }
    let received = received_gate_id.expect("GateOpened reached the broadcast");
    assert_eq!(
        received, persisted_id,
        "the GateOpened event's gate_id must match the gate persisted in the store"
    );

    runtime.shutdown().await.expect("shutdown");
}

/// Bonus: opening a gate is idempotent on the same run — repeated
/// approval-required errors don't pile up duplicate pending gates.
///
/// Today the accountant rejects a second concurrent reservation for the
/// same `TurnRunId`, so the second send_user_message that pauses lands
/// in a *fresh* run — and therefore SHOULD produce a new gate. This
/// test documents that shape: two failed sends produce two pending
/// gates (one per run), which is the expected behavior because each
/// run is a separate user-visible attempt that may want its own
/// approval decision.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pause_in_distinct_runs_produces_distinct_pending_gates() {
    let rig = pg_rig().await;
    let _db_guard = rig.lock_db().await;
    let root = tempfile::tempdir().unwrap();
    let (runtime, gateway) =
        build_runtime_with_pause_inducing_setup(&rig, "dup", root.path().to_path_buf()).await;

    // First send → first gate.
    let _gate_a = pump_until_pending_gate(&runtime, &gateway).await;

    // Second send (fresh conversation, fresh run) → second gate.
    let conversation = runtime.new_conversation().await.expect("conversation");
    let _ = tokio::time::timeout(
        Duration::from_secs(3),
        runtime.send_user_message(&conversation, "second"),
    )
    .await
    .expect("send finishes");

    let store = runtime.budget_gate_store().expect("gate store");
    let pending = store
        .list_pending(&brassclaw_host_api::ResourceScope::system())
        .expect("list pending");
    assert_eq!(
        pending.len(),
        2,
        "two distinct paused runs must produce two pending gates"
    );
    let _ = Decimal::ZERO; // keep the rust_decimal import live across compile shapes

    runtime.shutdown().await.expect("shutdown");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_budget_gates_preserve_terminal_payloads_and_reject_corruption() {
    use brassclaw_resources::{
        BudgetGateStatus, BudgetGateStore, PgBudgetGateStore, ResourceApprovalNeeded,
        ResourceDimension, ResourceValue,
    };
    let rig = pg_rig().await;
    let store = PgBudgetGateStore::new(rig.pool.clone(), "gate-store-tenant");
    let scope = brassclaw_host_api::ResourceScope::system();
    let now = brassclaw_host_api::checked_timestamp_from_system_time(std::time::SystemTime::now())
        .unwrap();
    let gate = brassclaw_resources::BudgetApprovalGate {
        id: brassclaw_resources::BudgetGateId::new(),
        needed: ResourceApprovalNeeded {
            account: ResourceAccount::tenant(TenantId::new("gate-store-tenant").unwrap()),
            dimension: ResourceDimension::Usd,
            limit: ResourceValue::Decimal(dec!(1)),
            current_usage: ResourceValue::Decimal(dec!(0)),
            active_reserved: ResourceValue::Decimal(dec!(0)),
            requested: ResourceValue::Decimal(dec!(0.95)),
            utilization: 0.95,
            period_end: None,
        },
        opened_at: now,
        expires_at: now.checked_add(time::SignedDuration::seconds(60)).unwrap(),
        status: BudgetGateStatus::Pending,
    };
    store.open(&scope, gate.clone()).unwrap();
    store.open(&scope, gate.clone()).unwrap();
    let mut conflict = gate.clone();
    conflict.expires_at = now;
    assert!(store.open(&scope, conflict).is_err());
    assert!(
        store
            .expire_pending_older_than(&scope, now)
            .unwrap()
            .is_empty()
    );
    let cutoff = gate.expires_at;
    let expired = store.expire_pending_older_than(&scope, cutoff).unwrap();
    assert_eq!(expired.len(), 1);
    assert_eq!(expired[0].status, BudgetGateStatus::Expired { at: cutoff });
    assert_eq!(
        store.get(&scope, gate.id).unwrap(),
        Some(expired[0].clone())
    );
    assert!(store.list_pending(&scope).unwrap().is_empty());
    let mut pending = gate.clone();
    pending.id = brassclaw_resources::BudgetGateId::new();
    store.open(&scope, pending.clone()).unwrap();
    let client = rig.pool.get().await.unwrap();
    client
        .execute(
            "UPDATE brassclaw_budget_gates SET payload='{}'::jsonb WHERE id=$1",
            &[&pending.id.to_string()],
        )
        .await
        .unwrap();
    drop(client);
    assert!(store.list_pending(&scope).is_err());
    assert!(store.expire_pending_older_than(&scope, cutoff).is_err());
    assert!(store.get(&scope, pending.id).is_err());
}
