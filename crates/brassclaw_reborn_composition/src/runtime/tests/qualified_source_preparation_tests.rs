//! Actual committed originals survive loss of their preparation producer.
#![cfg(all(
    test,
    feature = "postgres",
    feature = "skills-db",
    feature = "test-support"
))]
use super::*;
use brassclaw_turns::run_profile::PrivateWorkReconciliationPort;

async fn committed_pending(
    runtime: &RebornRuntime,
    frame: &TestObservationFrame,
    queued: bool,
) -> (Uuid, String, String, String) {
    let id = Uuid::new_v4();
    let pause = runtime
        .installed_catalogue
        .pause_source_preparation(id)
        .await;
    let mut original = request(id, Uuid::new_v4(), false);
    if queued {
        original.create_queue_project = Some("source-preparation-original".into());
    }
    let catalogue = runtime.installed_catalogue.clone();
    let (actor, tenant, agent) = (
        runtime.actor_user_id.to_string(),
        runtime.thread_scope.tenant_id.to_string(),
        runtime.thread_scope.agent_id.to_string(),
    );
    let producer = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        crate::pg_review_submission::submit_with_catalogue(
            &catalogue.pool,
            &actor,
            &tenant,
            &agent,
            original,
            &catalogue,
        )
        .await
    }));
    watchdog(
        runtime,
        frame,
        id,
        "committed Source before capture",
        pause.reached.notified(),
    )
    .await;
    // The SAME capacity-one pool can be checked out while the producer is
    // paused: it holds neither the author transaction nor a read connection.
    let row = watchdog(runtime,frame,id,"original pending inspection",async {
        runtime.installed_catalogue.pool.get().await.unwrap().query_one(
            "SELECT w.status,w.private_request_bytes,s.subject_bytes::jsonb->>'preparation_checksum',v.selection_bytes,
             (SELECT count(*) FROM brassclaw_monty_private_preparations p WHERE p.work_id=w.work_id),
             (SELECT count(*) FROM brassclaw_monty_task_admissions a WHERE a.private_work_id=w.work_id)
             FROM brassclaw_turns w JOIN reborn_component_review_submissions s ON s.submission_id=w.work_id
             JOIN reborn_component_validator_selections v ON v.submission_id=w.work_id AND v.phase='original'
             WHERE w.work_id=$1 AND w.record_kind='private_work'", &[&id],
        ).await.unwrap()
    }).await;
    assert_eq!(row.get::<_, &str>(0), "awaiting_preparation");
    assert_eq!((row.get::<_, i64>(4), row.get::<_, i64>(5)), (0, 0));
    runtime
        .installed_catalogue
        .read_source_submission(id)
        .await
        .unwrap();
    producer.abort();
    assert!(producer.await.unwrap_err().is_cancelled());
    (id, row.get(1), row.get(2), row.get(3))
}

async fn assert_original(
    runtime: &RebornRuntime,
    original: &(Uuid, String, String, String),
    cancelled: bool,
) {
    let (id, request, preparation, selection) = original;
    let row = runtime.installed_catalogue.pool.get().await.unwrap().query_one(
        "SELECT w.status,w.private_request_bytes,v.selection_bytes,p.definition_bytes::jsonb->>'preparation_checksum',
         w.version,(SELECT count(*) FROM brassclaw_monty_private_preparations d WHERE d.work_id=w.work_id),
         (SELECT count(*) FROM brassclaw_monty_task_admissions a WHERE a.private_work_id=w.work_id)
         FROM brassclaw_turns w JOIN reborn_component_validator_selections v ON v.submission_id=w.work_id AND v.phase='original'
         LEFT JOIN brassclaw_monty_private_preparations p ON p.work_id=w.work_id
         WHERE w.work_id=$1 AND w.record_kind='private_work'", &[id],
    ).await.unwrap();
    assert_eq!(
        row.get::<_, &str>(0),
        if cancelled { "cancelled" } else { "ready" }
    );
    assert_eq!(row.get::<_, &str>(1), request);
    assert_eq!(row.get::<_, &str>(2), selection);
    assert_eq!(
        row.get::<_, Option<&str>>(3),
        (!cancelled).then_some(preparation.as_str())
    );
    assert_eq!(row.get::<_, i64>(4), 2);
    assert_eq!(
        (row.get::<_, i64>(5), row.get::<_, i64>(6)),
        (i64::from(!cancelled), 0)
    );
    runtime
        .installed_catalogue
        .read_source_submission(*id)
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_source_waiting_preparation_keeps_pool_and_other_original_available() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let (runtime, frame) = start(&rig, home.path()).await;
    crate::runtime::test_pg::stop_worker_for_state_fixture(&runtime).await;
    runtime.installed_catalogue.pool.resize(1);
    let first = committed_pending(&runtime, &frame, false).await;
    let other = committed_pending(&runtime, &frame, true).await;
    let held = runtime
        .installed_catalogue
        .lock_source_preparation(first.0)
        .await
        .unwrap();
    let mut waiting = Box::pin(
        runtime
            .installed_catalogue
            .prepare_private_validator(first.0),
    );
    // Poll the real preparation, not a copied lock flow. It must wait before
    // taking the sole PG connection or expanding the pending input.
    assert!(futures::poll!(waiting.as_mut()).is_pending());
    watchdog(
        &runtime,
        &frame,
        other.0,
        "different original while preparation waits",
        runtime
            .installed_catalogue
            .prepare_private_validator(other.0),
    )
    .await
    .unwrap();
    let row = watchdog(
        &runtime,
        &frame,
        first.0,
        "waiting original remains unsealed",
        async {
            runtime
                .installed_catalogue
                .pool
                .get()
                .await
                .unwrap()
                .query_one(
                    "SELECT w.status,w.private_definition_checksum IS NULL,
             (SELECT count(*) FROM brassclaw_monty_private_preparations p WHERE p.work_id=w.work_id)
             FROM brassclaw_turns w WHERE w.work_id=$1 AND w.record_kind='private_work'",
                    &[&first.0],
                )
                .await
                .unwrap()
        },
    )
    .await;
    assert_eq!(row.get::<_, &str>(0), "awaiting_preparation");
    assert!(row.get::<_, bool>(1));
    assert_eq!(row.get::<_, i64>(2), 0);
    assert_original(&runtime, &other, false).await;
    drop(held);
    watchdog(
        &runtime,
        &frame,
        first.0,
        "same original after gate release",
        waiting,
    )
    .await
    .unwrap();
    assert_original(&runtime, &first, false).await;
    runtime.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_source_pending_original_reconciles_without_wake_or_producer_and_seals_once() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let (runtime, frame) = start(&rig, home.path()).await;
    crate::runtime::test_pg::stop_worker_for_state_fixture(&runtime).await;
    runtime.installed_catalogue.pool.resize(1);
    for queued in [false, true] {
        let original = committed_pending(&runtime, &frame, queued).await;
        let settings = runtime.monty_settings_owner.store();
        let before = settings.get("default", "default").await.unwrap();
        let mut limits = before.execution_limits;
        limits.response_timeout_millis += 1;
        settings
            .upsert(
                "default",
                "default",
                &serde_json::from_value(
                    json!({"expected_revision":before.revision,"execution_limits":limits}),
                )
                .unwrap(),
            )
            .await
            .unwrap();
        let reconciler = crate::review_work_reconciliation::ReviewWorkReconciler::new(
            runtime.installed_catalogue.pool.clone(),
            runtime.installed_catalogue.clone(),
            runtime.installed_catalogue.source_work_context().unwrap(),
        );
        let (first, second) = watchdog(
            &runtime,
            &frame,
            original.0,
            "concurrent original finalizers",
            async {
                tokio::join!(
                    runtime
                        .installed_catalogue
                        .prepare_private_validator(original.0),
                    reconciler.reconcile_originals()
                )
            },
        )
        .await;
        first.unwrap();
        second.unwrap();
        assert_original(&runtime, &original, false).await;
        reconciler.reconcile_originals().await.unwrap();
        assert_original(&runtime, &original, false).await;
    }
    runtime.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_source_cancelled_unsealed_original_never_becomes_ready() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let (runtime, frame) = start(&rig, home.path()).await;
    crate::runtime::test_pg::stop_worker_for_state_fixture(&runtime).await;
    runtime.installed_catalogue.pool.resize(1);
    for queued in [false, true] {
        let original = committed_pending(&runtime, &frame, queued).await;
        PgTurnStateStore::new(
            runtime.installed_catalogue.pool.clone(),
            runtime.thread_scope.tenant_id.as_str(),
        )
        .cancel_private_work(original.0)
        .await
        .unwrap();
        let state = runtime
            .installed_catalogue
            .prepare_private_validator(original.0)
            .await
            .unwrap();
        assert_eq!(
            state.status,
            brassclaw_turns::private_work::PrivateWorkStatus::Cancelled
        );
        let reconciler = crate::review_work_reconciliation::ReviewWorkReconciler::new(
            runtime.installed_catalogue.pool.clone(),
            runtime.installed_catalogue.clone(),
            runtime.installed_catalogue.source_work_context().unwrap(),
        );
        reconciler.reconcile_originals().await.unwrap();
        assert_original(&runtime, &original, true).await;
    }
    runtime.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_source_pending_original_survives_runtime_restart_without_producer() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let (runtime, frame) = start(&rig, home.path()).await;
    crate::runtime::test_pg::stop_worker_for_state_fixture(&runtime).await;
    runtime.installed_catalogue.pool.resize(1);
    let (id, request, preparation, selection) = committed_pending(&runtime, &frame, true).await;
    runtime.shutdown().await.unwrap();
    // A genuinely new runtime's ordinary Worker discovers the committed Work.
    // No original producer, explicit prepare call or test-supplied wake survives.
    let (runtime, frame) = start(&rig, home.path()).await;
    watchdog(&runtime,&frame,id,"restarted Worker original native delivery",async {
        loop {
            let delivered: bool = runtime.installed_catalogue.pool.get().await.unwrap().query_one(
                "SELECT EXISTS(SELECT 1 FROM brassclaw_monty_private_deliveries WHERE work_id=$1)", &[&id],
            ).await.unwrap().get(0);
            if delivered { break }
            tokio::task::yield_now().await;
        }
    }).await;
    let row = runtime.installed_catalogue.pool.get().await.unwrap().query_one(
        "SELECT w.status,w.private_request_bytes,v.selection_bytes,p.definition_bytes::jsonb->>'preparation_checksum',
         (SELECT count(*) FROM brassclaw_turns t WHERE t.work_id=$1),
         (SELECT count(*) FROM brassclaw_monty_task_admissions a WHERE a.private_work_id=$1),
         (SELECT count(*) FROM brassclaw_monty_tool_invocations i WHERE i.run_id=$1),
         (SELECT count(*) FROM reborn_pure_component_approvals a WHERE a.root_id=(s.subject_bytes::jsonb->'candidate'->>'uuid')::uuid),
         (SELECT count(*) FROM brassclaw_monty_tool_invocations i WHERE i.run_id=$1
          AND i.phase='answered' AND i.selection_bytes::jsonb->>'capability_id'=$2)
         FROM brassclaw_turns w JOIN reborn_component_validator_selections v ON v.submission_id=w.work_id AND v.phase='original'
         JOIN brassclaw_monty_private_preparations p ON p.work_id=w.work_id
         JOIN reborn_component_review_submissions s ON s.submission_id=w.work_id
         WHERE w.work_id=$1 AND w.record_kind='private_work'",
        &[&id, &brassclaw_host_runtime::SOURCE_INSPECTION_CAPABILITY_ID],
    ).await.unwrap();
    assert_eq!(row.get::<_, &str>(0), "settled");
    assert_eq!(row.get::<_, &str>(1), request);
    assert_eq!(row.get::<_, &str>(2), selection);
    assert_eq!(row.get::<_, &str>(3), preparation);
    assert_eq!(
        (
            row.get::<_, i64>(4),
            row.get::<_, i64>(5),
            row.get::<_, i64>(6),
            row.get::<_, i64>(7),
            row.get::<_, i64>(8)
        ),
        // The workflow inspects source through its one qualified primitive.
        // Total == exact answered inspector count rules out candidate/other
        // Tool execution; this Source phase never writes a pure approval.
        (1, 1, 1, 0, 1)
    );
    runtime
        .installed_catalogue
        .read_source_submission(id)
        .await
        .unwrap();
    let view = crate::pg_review_submission::get_with_catalogue(
        &runtime.installed_catalogue.pool,
        &id.to_string(),
        &runtime.installed_catalogue,
    )
    .await
    .unwrap();
    assert!(!view.work.unwrap().q1_qualified);
    runtime.shutdown().await.unwrap();
}
