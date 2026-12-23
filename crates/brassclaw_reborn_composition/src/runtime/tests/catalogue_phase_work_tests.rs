//! Actual queued authoring -> positive original -> private claim/global VM ->
//! native delivery -> exact queue CAS. No fake observation or completed task.
use crate::catalogue_review_preparation::tests::{
    counts, review_draft, review_draft_with_outcome, scope,
};
use crate::catalogue_review_preparation::{ReadBinding, read, read_phase_original};
use brassclaw_product_workflow::{MontyMemoryMode, MontyVmSettingsStore};
use secrecy::ExposeSecret;
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio_postgres::IsolationLevel;
use uuid::Uuid;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_catalogue_q1_phase_completes_both_outcomes_without_source_replay_or_activation() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    rig.configure_runtime_memory(MontyMemoryMode::Manual).await;
    let home = tempfile::tempdir().unwrap();
    let runtime = crate::build_reborn_runtime(crate::RebornRuntimeInput::from_services(
        rig.build_input("catalogue-q1-connected-phase", home.path())
            .with_runtime_policy(crate::local_dev_runtime_policy().unwrap()),
    ))
    .await
    .unwrap();
    let owner = &runtime.installed_catalogue;
    let before=rig.pool.get().await.unwrap().query_one("SELECT (SELECT count(*) FROM brassclaw_session_threads),(SELECT count(*) FROM brassclaw_inbound_message_receipts)",&[]).await.unwrap();
    let before = (before.get::<_, i64>(0), before.get::<_, i64>(1));
    let mut completed = Vec::new();
    for valid in [true, false] {
        let capture = owner.capture_task_preparation().await.unwrap();
        let draft = review_draft_with_outcome(capture.original().clone(), valid);
        let id = draft.submission_id();
        crate::queued_review_submission::create(
            &rig.pool,
            scope(owner),
            &draft,
            &crate::pg_review_submission_io::SubmissionIo::compatibility().unwrap(),
            None,
        )
        .await
        .unwrap();
        owner.prepare_catalogue_q1(id).await.unwrap();
        let (one, two) = tokio::join!(
            owner.prepare_catalogue_phase_work(id),
            owner.prepare_catalogue_phase_work(id)
        );
        let work = one.unwrap().unwrap();
        let competing = two.unwrap().unwrap();
        assert_eq!(work.request.work_id(), competing.request.work_id());
        assert_ne!(
            work.request.work_id(),
            id,
            "phase and historical Source identities stay distinct"
        );
        let deadline = std::time::Duration::from_millis(capture.policy().response_timeout_millis);
        let record = tokio::time::timeout(deadline, async {
            loop {
                let mut client = rig.pool.get().await.unwrap();
                let tx = client
                    .build_transaction()
                    .isolation_level(IsolationLevel::RepeatableRead)
                    .read_only(true)
                    .start()
                    .await
                    .unwrap();
                let record = crate::review_work_confirmation::read_catalogue_phase(&tx, id, owner)
                    .await
                    .unwrap();
                tx.commit().await.unwrap();
                drop(client);
                if let Some(record) = record {
                    break record;
                }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("actual phase must complete within original response deadline");
        assert_eq!(record["checks_succeeded"], valid);
        assert_eq!(record["q1_qualified"], valid);
        assert_eq!(record["complete"], true);
        assert_eq!(record["human_q2"], false);
        assert_eq!(record["activation"], false);
        if !valid {
            assert!(
                record["errors"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|error| error.as_str().unwrap().contains("duplicate group name"))
            );
        }
        let mut client = rig.pool.get().await.unwrap();
        let tx = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .start()
            .await
            .unwrap();
        let view = crate::review_phase_inspection::inspect(&tx, id, Some(owner))
            .await
            .unwrap()
            .unwrap();
        let projected = view.work.unwrap();
        assert_eq!(projected.q1_qualified, valid);
        assert_eq!(projected.checks_succeeded, Some(valid));
        let row=tx.query_one("SELECT q.state,q.validation_errors,c.validation_status,
            (SELECT count(*) FROM brassclaw_turns WHERE validator_submission_id=$1),
            (SELECT count(*) FROM brassclaw_turns WHERE validator_submission_id=$1 AND private_request_bytes::jsonb->'original'->>'purpose'='validator_structural'),
            (SELECT count(*) FROM reborn_component_review_work_confirmations WHERE submission_id=$1),
            (SELECT count(*) FROM reborn_validator_q1_runs WHERE submission_id=$1 AND review_phase='q1'),
            (SELECT count(*) FROM reborn_validator_q1_runs WHERE submission_id=$1 AND review_phase='original'),
            (SELECT count(*) FROM reborn_pure_component_approvals WHERE root_id=$2)
            FROM reborn_validation_queue q JOIN reborn_extension_catalogues c ON c.id=q.component_id
            WHERE q.component_id=$2",&[&id,&draft.candidate().uuid]).await.unwrap();
        assert_eq!(row.get::<_, i16>(0), if valid { 2 } else { 1 });
        assert_eq!(row.get::<_, Vec<String>>(1).is_empty(), valid);
        assert_eq!(row.get::<_, &str>(2), "pending");
        assert_eq!(
            (
                row.get::<_, i64>(3),
                row.get::<_, i64>(4),
                row.get::<_, i64>(5),
                row.get::<_, i64>(6),
                row.get::<_, i64>(7),
                row.get::<_, i64>(8)
            ),
            (1, 0, 0, 1, 0, 0)
        );
        let saved=tx.query_one("SELECT confirmation_bytes,checksum FROM reborn_component_review_phase_confirmations WHERE submission_id=$1 AND phase='q1'",&[&id]).await.unwrap();
        let saved = (saved.get::<_, String>(0), saved.get::<_, Vec<u8>>(1));
        for (field, value) in [
            ("qualification_checksum", json!("00".repeat(32))),
            ("phase_selection_checksum", json!("00".repeat(32))),
            ("checks_succeeded", json!(!valid)),
            ("human_q2", json!(true)),
            ("extra", json!(true)),
        ] {
            let mut changed = record.clone();
            changed[field] = value;
            let changed = changed.to_string();
            let digest: Vec<u8> = Sha256::digest(changed.as_bytes()).to_vec();
            tx.batch_execute("SAVEPOINT wrong_phase").await.unwrap();
            let error=tx.execute("INSERT INTO reborn_component_review_phase_confirmations(submission_id,phase,work_id,delivery_checksum,confirmation_bytes,checksum)
                SELECT submission_id,phase,work_id,delivery_checksum,$2,$3 FROM reborn_component_review_phase_confirmations WHERE submission_id=$1 AND phase='q1'",
                &[&id,&changed,&digest]).await.unwrap_err();
            assert_eq!(
                error.code(),
                Some(&tokio_postgres::error::SqlState::CHECK_VIOLATION),
                "{error:?}"
            );
            tx.batch_execute("ROLLBACK TO SAVEPOINT wrong_phase")
                .await
                .unwrap();
        }
        tx.commit().await.unwrap();
        drop(client);
        let recovered = crate::review_work_confirmation::confirm_catalogue_phase(owner, id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(recovered, record);
        completed.push((id, saved));
    }
    let after=rig.pool.get().await.unwrap().query_one("SELECT (SELECT count(*) FROM brassclaw_session_threads),(SELECT count(*) FROM brassclaw_inbound_message_receipts)",&[]).await.unwrap();
    assert_eq!(
        (after.get::<_, i64>(0), after.get::<_, i64>(1)),
        before,
        "private phase creates no user chat or inbound message"
    );
    runtime.shutdown().await.unwrap();
    // Cold owner inherits shipped qualification; it neither recreates evidence
    // nor reruns a native checking workflow to authenticate old completion.
    let restarted = crate::build_reborn_runtime(crate::RebornRuntimeInput::from_services(
        rig.build_input("catalogue-q1-connected-phase", home.path())
            .with_runtime_policy(crate::local_dev_runtime_policy().unwrap()),
    ))
    .await
    .unwrap();
    for (id, saved) in completed {
        let mut client = rig.pool.get().await.unwrap();
        let tx = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .unwrap();
        assert!(
            crate::review_work_confirmation::read_catalogue_phase(
                &tx,
                id,
                &restarted.installed_catalogue
            )
            .await
            .unwrap()
            .is_some()
        );
        let original=tx.query_one("SELECT confirmation_bytes,checksum FROM reborn_component_review_phase_confirmations WHERE submission_id=$1 AND phase='q1'",&[&id]).await.unwrap();
        assert_eq!(
            (original.get::<_, String>(0), original.get::<_, Vec<u8>>(1)),
            saved
        );
        tx.commit().await.unwrap();
    }
    restarted.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_catalogue_q1_phase_retains_cancelled_and_changed_originals_without_claim_or_replay()
{
    use brassclaw_turns::{
        PgTurnStateStore,
        private_work::{
            PrivateOriginalRef, PrivatePreparationReason, PrivateWorkRequest, PrivateWorkStatus,
        },
    };
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    rig.configure_runtime_memory(MontyMemoryMode::Manual).await;
    let home = tempfile::tempdir().unwrap();
    let runtime = crate::build_reborn_runtime(crate::RebornRuntimeInput::from_services(
        rig.build_input("catalogue-q1-cancelled-phase", home.path())
            .with_runtime_policy(crate::local_dev_runtime_policy().unwrap()),
    ))
    .await
    .unwrap();
    crate::runtime::test_pg::stop_worker_for_state_fixture(&runtime).await;
    let owner = &runtime.installed_catalogue;
    let capture = owner.capture_task_preparation().await.unwrap();
    let draft = review_draft(capture.original().clone());
    let id = draft.submission_id();
    crate::queued_review_submission::create(
        &rig.pool,
        scope(owner),
        &draft,
        &crate::pg_review_submission_io::SubmissionIo::compatibility().unwrap(),
        None,
    )
    .await
    .unwrap();
    owner.prepare_catalogue_q1(id).await.unwrap();
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    let expected_work = read_phase_original(&tx, id, owner)
        .await
        .unwrap()
        .unwrap()
        .work_id();
    tx.commit().await.unwrap();
    drop(client);
    use brassclaw_pg::test_support::{AckBoundary, AckCutRule, AckCutTransport};
    let wire = AckCutTransport::start(
        rig.url.expose_secret(),
        vec![AckCutRule::after_bind(
            1,
            vec![
                expected_work.as_bytes().to_vec(),
                b"private-work-definition/2".to_vec(),
            ],
            vec![],
            AckBoundary::Commit,
        )],
    )
    .await
    .unwrap();
    wire.arm(1).unwrap();
    let state = owner
        .prepare_catalogue_phase_work_using_write_pool(id, &wire.pool)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        wire.cut_count(),
        1,
        "genuine sealed phase Work lost its actual COMMIT acknowledgement"
    );
    wire.shutdown().await.unwrap();
    assert_eq!(state.status, PrivateWorkStatus::Ready);
    let work_id = state.request.work_id();
    let context = state.request.context().clone();
    let store = PgTurnStateStore::new(rig.pool.clone(), context.tenant_id.as_str());
    store.cancel_private_work(work_id).await.unwrap();
    let cancelled = owner
        .prepare_catalogue_phase_work(id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(cancelled.status, PrivateWorkStatus::Cancelled);
    assert_eq!(cancelled.cancellation_revision, 1);
    assert_eq!(cancelled.request_checksum, state.request_checksum);
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .start()
        .await
        .unwrap();
    let original = read_phase_original(&tx, id, owner).await.unwrap().unwrap();
    let view = crate::review_phase_inspection::inspect(&tx, id, Some(owner))
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        view.work.unwrap().status,
        brassclaw_product_workflow::ReviewPhaseWorkStatus::Cancelled
    ));
    assert!(
        crate::review_work_confirmation::read_catalogue_phase(&tx, id, owner)
            .await
            .unwrap()
            .is_none()
    );
    let row=tx.query_one("SELECT q.state,w.private_claim_attempts,(SELECT count(*) FROM brassclaw_monty_task_admissions WHERE run_id=w.execution_run_id),
        (SELECT count(*) FROM reborn_component_review_phase_confirmations WHERE submission_id=$1),
        (SELECT count(*) FROM reborn_validator_q1_runs WHERE submission_id=$1)
        FROM brassclaw_turns w JOIN reborn_component_review_queue_bindings b ON b.submission_id=w.validator_submission_id
        JOIN reborn_validation_queue q ON q.id=b.queue_id WHERE w.work_id=$2",&[&id,&work_id]).await.unwrap();
    assert_eq!(row.get::<_, i16>(0), 1);
    assert_eq!(row.get::<_, i64>(1), 0);
    assert_eq!(
        (
            row.get::<_, i64>(2),
            row.get::<_, i64>(3),
            row.get::<_, i64>(4)
        ),
        (0, 0, 0)
    );
    for (bytes, expected) in [
        (vec![0u8; 32], "8729f222-7b41-8a18-8eb7-8a0675e3ef85"),
        (vec![0xab; 32], "ff5bed23-d807-854b-aea0-6b37cac62639"),
    ] {
        let actual: Uuid = tx
            .query_one(
                "SELECT private_validator_phase_work_id($1,'q1',$2)",
                &[
                    &Uuid::parse_str("00112233-4455-6677-8899-aabbccddeeff").unwrap(),
                    &bytes,
                ],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(actual, Uuid::parse_str(expected).unwrap());
    }
    let mut wrong = state.request.clone();
    let PrivateWorkRequest::V1 {
        original:
            PrivateOriginalRef::ValidatorPhaseV1 {
                qualification_checksum,
                ..
            },
        ..
    } = &mut wrong
    else {
        panic!("qualified original");
    };
    *qualification_checksum = [0; 32];
    tx.batch_execute("SAVEPOINT wrong_qualified_original")
        .await
        .unwrap();
    assert!(
        store
            .submit_private_work_in_transaction(
                &tx,
                &wrong,
                PrivatePreparationReason::PreparationPending,
                owner.as_ref()
            )
            .await
            .is_err()
    );
    tx.batch_execute("ROLLBACK TO SAVEPOINT wrong_qualified_original")
        .await
        .unwrap();
    tx.commit().await.unwrap();
    drop(client);
    let settings = crate::pg_monty_vm_settings::PgMontyVmSettingsStore::new(
        rig.pool.clone(),
        "default",
        "default",
    );
    let current = settings.get("default", "default").await.unwrap();
    let mut smaller = current.execution_limits;
    smaller.max_value_bytes /= 2;
    smaller.validate().unwrap();
    let reduced = settings
        .upsert(
            "default",
            "default",
            &serde_json::from_value(
                json!({"expected_revision":current.revision,"execution_limits":smaller}),
            )
            .unwrap(),
        )
        .await
        .unwrap();
    assert!(reduced.revision > capture.original().revision());
    let retained = owner
        .read_catalogue_phase_work(&original)
        .await
        .unwrap()
        .unwrap();
    assert!(retained.request == state.request);
    assert_eq!(retained.status, PrivateWorkStatus::Cancelled);
    // New metadata retains its own original. An edit after preparation must
    // block fresh Work and leave positive historical preparation untouched.
    let changed = review_draft(
        owner
            .capture_task_preparation()
            .await
            .unwrap()
            .original()
            .clone(),
    );
    let changed_id = changed.submission_id();
    crate::queued_review_submission::create(
        &rig.pool,
        scope(owner),
        &changed,
        &crate::pg_review_submission_io::SubmissionIo::compatibility().unwrap(),
        None,
    )
    .await
    .unwrap();
    owner.prepare_catalogue_q1(changed_id).await.unwrap();
    rig.pool.get().await.unwrap().execute("UPDATE reborn_extension_catalogues SET overview_doc='changed after positive preparation' WHERE id=$1",
        &[&changed.candidate().uuid]).await.unwrap();
    assert!(
        owner
            .prepare_catalogue_phase_work(changed_id)
            .await
            .is_err()
    );
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    assert!(matches!(
        read(&tx, changed_id, owner).await.unwrap(),
        ReadBinding::Checked(_)
    ));
    assert_eq!(counts(&tx, changed_id).await, (1, 1, 0, 0));
    tx.commit().await.unwrap();
    drop(client);
    runtime.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_catalogue_q1_phase_keeps_original_source_and_recovers_confirmation_ack_without_replay()
 {
    use brassclaw_pg::test_support::{AckBoundary, AckCutRule, AckCutTransport};
    use brassclaw_turns::{
        PgTurnStateStore, TurnLeaseToken, TurnRunnerId, run_profile::MontyTurnDriverPort,
        runner::ClaimRunRequest,
    };
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    rig.configure_runtime_memory(MontyMemoryMode::Manual).await;
    let home = tempfile::tempdir().unwrap();
    // Real MCP prerequisite holds the ordinary Worker at its existing startup
    // gate. Explicit claims below still use the real reservation/native owner.
    let runtime = crate::build_reborn_runtime(
        crate::RebornRuntimeInput::from_services(
            rig.build_input("catalogue-q1-original-ack", home.path())
                .with_runtime_policy(crate::local_dev_runtime_policy().unwrap()),
        )
        .with_inbound_mcp_required(true),
    )
    .await
    .unwrap();
    let owner = &runtime.installed_catalogue;
    let capture = owner.capture_task_preparation().await.unwrap();
    let draft = review_draft(capture.original().clone());
    let id = draft.submission_id();
    crate::queued_review_submission::create(
        &rig.pool,
        scope(owner),
        &draft,
        &crate::pg_review_submission_io::SubmissionIo::compatibility().unwrap(),
        None,
    )
    .await
    .unwrap();
    let bridge = owner.validator_bridge_for_test(&runtime.monty_test_controls.0);
    let queue = crate::validation_queue::ValidationQueueStore::new(rig.pool.clone());
    let driver = &runtime.monty_test_controls.0;
    let original_run = brassclaw_turns::TurnRunId::from_uuid(id);
    let ready = driver.pause_private_start(original_run);
    let original_store =
        PgTurnStateStore::new(rig.pool.clone(), runtime.thread_scope.tenant_id.as_str());
    let original_scope = scope(owner);
    let validation = crate::q1_orchestrator::run_q1_validation_retained(
        &rig.pool,
        &original_scope,
        draft.candidate().uuid,
        23,
        &queue,
        brassclaw_monty_host::utility::UtilityLimits::from_execution(capture.policy()).unwrap(),
        Some(&bridge),
    );
    // The ordinary Worker is deliberately gated above. Wait for the actual
    // producer's Ready publication, then claim and drive that same original
    // through the production reservation/native path before checking its bytes.
    let drive_original = async {
        ready.consumer_waiting.notified().await;
        let claim = original_store
            .claim_next_private_work(
                &ClaimRunRequest {
                    runner_id: TurnRunnerId::new(),
                    lease_token: TurnLeaseToken::new(),
                    scope_filter: None,
                },
                runtime.monty_test_controls.1.as_ref(),
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(claim.request().work_id(), id);
        ready.release.notify_one();
        driver
            .drive_private(std::sync::Arc::new(claim))
            .await
            .unwrap();
    };
    let (original, ()) = tokio::time::timeout(
        std::time::Duration::from_millis(capture.policy().response_timeout_millis),
        async { tokio::join!(validation, drive_original) },
    )
    .await
    .expect("original Source and its real native owner must settle");
    let original = original.unwrap();
    assert!(matches!(
        original,
        crate::q1_orchestrator::Q1Outcome::StructuralObserved
    ));
    let before=rig.pool.get().await.unwrap().query_one("SELECT w.private_request_bytes,p.definition_bytes,c.confirmation_bytes,e.evidence_bytes
        FROM brassclaw_turns w JOIN brassclaw_monty_private_preparations p USING(work_id)
        JOIN reborn_component_review_work_confirmations c ON c.submission_id=w.validator_submission_id
        JOIN reborn_validator_q1_runs r ON r.submission_id=w.validator_submission_id AND r.review_phase='original'
        JOIN reborn_component_review_evidence e USING(evidence_id) WHERE w.work_id=$1",&[&id]).await.unwrap();
    let before = (
        before.get::<_, String>(0),
        before.get::<_, String>(1),
        before.get::<_, String>(2),
        before.get::<_, String>(3),
    );
    owner.prepare_catalogue_q1(id).await.unwrap();
    let state = owner
        .prepare_catalogue_phase_work(id)
        .await
        .unwrap()
        .unwrap();
    let work = state.request.work_id();
    assert_ne!(work, id);
    let store = PgTurnStateStore::new(rig.pool.clone(), state.request.context().tenant_id.as_str());
    let first = ClaimRunRequest {
        runner_id: TurnRunnerId::new(),
        lease_token: TurnLeaseToken::new(),
        scope_filter: None,
    };
    let second = ClaimRunRequest {
        runner_id: TurnRunnerId::new(),
        lease_token: TurnLeaseToken::new(),
        scope_filter: None,
    };
    let (a, b) = tokio::join!(
        store.claim_next_private_work(&first, runtime.monty_test_controls.1.as_ref()),
        store.claim_next_private_work(&second, runtime.monty_test_controls.1.as_ref())
    );
    let mut claims = [a.unwrap(), b.unwrap()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    assert_eq!(claims.len(), 1);
    let claim = std::sync::Arc::new(claims.pop().unwrap());
    assert_eq!(claim.request().work_id(), work);
    let driver = &runtime.monty_test_controls.0;
    let waiter = driver
        .private_completion_waiter(claim.attempt().run_id)
        .unwrap();
    let (exit, delivered) = tokio::time::timeout(
        std::time::Duration::from_millis(capture.policy().response_timeout_millis),
        async { tokio::join!(driver.drive_private(claim.clone()), waiter.wait()) },
    )
    .await
    .expect("real phase and post-Factory native delivery must complete");
    exit.unwrap();
    assert!(delivered.unwrap().internal_completion.is_some());
    let wire = AckCutTransport::start(
        rig.url.expose_secret(),
        vec![AckCutRule::after_bind(
            1,
            vec![
                id.as_bytes().to_vec(),
                b"component-review-phase-confirmation/1".to_vec(),
            ],
            vec![],
            AckBoundary::Commit,
        )],
    )
    .await
    .unwrap();
    wire.arm(1).unwrap();
    let confirmed = crate::review_work_confirmation::confirm_catalogue_phase_using_write_pool(
        owner, id, &wire.pool,
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(wire.cut_count(), 1);
    assert_eq!(confirmed["q1_qualified"], true);
    wire.shutdown().await.unwrap();
    // The completed waiter has been consumed and both its delivery slot and
    // settled Factory host have been released. Replay is therefore refused by
    // the absent original host, before another native admission can be made.
    assert!(
        !driver
            .private_completion_live(claim.attempt().run_id)
            .unwrap()
    );
    let repeated = driver.drive_private(claim).await.unwrap_err();
    let brassclaw_turns::run_profile::AgentLoopDriverError::Failed { reason_kind } = repeated
    else {
        panic!("replay must be refused by original producer custody");
    };
    assert_eq!(reason_kind, "private_original_host_unavailable");
    let after=rig.pool.get().await.unwrap().query_one("SELECT w.private_request_bytes,p.definition_bytes,c.confirmation_bytes,e.evidence_bytes,
        (SELECT count(*) FROM brassclaw_turns WHERE validator_submission_id=$1),
        (SELECT count(*) FROM reborn_validator_q1_runs WHERE submission_id=$1),
        (SELECT count(*) FROM reborn_component_review_phase_confirmations WHERE submission_id=$1),
        (SELECT private_claim_attempts FROM brassclaw_turns WHERE work_id=$2)
        FROM brassclaw_turns w JOIN brassclaw_monty_private_preparations p USING(work_id)
        JOIN reborn_component_review_work_confirmations c ON c.submission_id=w.validator_submission_id
        JOIN reborn_validator_q1_runs r ON r.submission_id=w.validator_submission_id AND r.review_phase='original'
        JOIN reborn_component_review_evidence e USING(evidence_id) WHERE w.work_id=$1",&[&id,&work]).await.unwrap();
    assert_eq!(
        (
            after.get::<_, String>(0),
            after.get::<_, String>(1),
            after.get::<_, String>(2),
            after.get::<_, String>(3)
        ),
        before
    );
    assert_eq!(
        (
            after.get::<_, i64>(4),
            after.get::<_, i64>(5),
            after.get::<_, i64>(6),
            after.get::<_, i64>(7)
        ),
        (2, 2, 1, 1)
    );
    let cancelled = review_draft(capture.original().clone());
    let cancelled_id = cancelled.submission_id();
    crate::queued_review_submission::create(
        &rig.pool,
        scope(owner),
        &cancelled,
        &crate::pg_review_submission_io::SubmissionIo::compatibility().unwrap(),
        None,
    )
    .await
    .unwrap();
    owner.prepare_catalogue_q1(cancelled_id).await.unwrap();
    let prepared = owner
        .prepare_catalogue_phase_work(cancelled_id)
        .await
        .unwrap()
        .unwrap();
    let cancelled_work = prepared.request.work_id();
    let request = ClaimRunRequest {
        runner_id: TurnRunnerId::new(),
        lease_token: TurnLeaseToken::new(),
        scope_filter: None,
    };
    let claim = std::sync::Arc::new(
        store
            .claim_next_private_work(&request, runtime.monty_test_controls.1.as_ref())
            .await
            .unwrap()
            .unwrap(),
    );
    assert_eq!(claim.request().work_id(), cancelled_work);
    let pause = driver.pause_private_before_submit(claim.attempt().run_id);
    let waiter = driver
        .private_completion_waiter(claim.attempt().run_id)
        .unwrap();
    let cancellation = async {
        pause.reached.notified().await;
        store.cancel_private_work(cancelled_work).await.unwrap();
        pause.release.notify_one();
    };
    let (drive, ()) = tokio::time::timeout(
        std::time::Duration::from_millis(capture.policy().response_timeout_millis),
        async { tokio::join!(driver.drive_private(claim), cancellation) },
    )
    .await
    .expect("actual phase pre-submit cancellation must settle");
    drive.unwrap();
    let completion = waiter.wait().await.unwrap();
    assert!(matches!(
        completion.exit,
        brassclaw_turns::LoopExit::Cancelled(_)
    ));
    assert!(completion.internal_completion.is_none());
    let row=rig.pool.get().await.unwrap().query_one("SELECT a.started_at IS NULL,a.private_submission_intent_at IS NULL,
        t.terminal_bytes::jsonb->'completion'->>'completion_origin',
        (SELECT count(*) FROM reborn_validator_q1_runs WHERE submission_id=$1),
        (SELECT count(*) FROM reborn_component_review_phase_confirmations WHERE submission_id=$1)
        FROM brassclaw_monty_task_admissions a JOIN brassclaw_monty_private_terminals t USING(run_id)
        WHERE a.run_id=$2",&[&cancelled_id,&cancelled_work]).await.unwrap();
    assert!(row.get::<_, bool>(0));
    assert!(row.get::<_, bool>(1));
    assert_eq!(row.get::<_, &str>(2), "never_submitted");
    assert_eq!((row.get::<_, i64>(3), row.get::<_, i64>(4)), (0, 0));
    runtime.shutdown().await.unwrap();
}
