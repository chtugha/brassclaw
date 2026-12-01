//! Actual qualified Source -> original observation writer -> settled reader.
//! Candidates are never invoked, and observations grant no Q1 or approval.
use super::*;
use crate::pg_validator_q1_evidence::{ValidatorQ1EvidenceError, test_probe};
use brassclaw_pg::test_support::{AckBoundary, AckCutRule, AckCutTransport};
use secrecy::ExposeSecret;
use sha2::Digest;
use std::{sync::Arc, time::Duration};

#[path = "validator_native_read_custody_tests.rs"]
mod native_reads;

#[path = "private_result_transfer_capacity_tests.rs"]
mod result_transfers;

async fn execution_settings(
    runtime: &RebornRuntime,
    execution_limits: brassclaw_host_api::MontyExecutionLimits,
) {
    let settings = runtime.webui_monty_settings_store();
    let current = settings.get("default", "default").await.unwrap();
    settings
        .upsert(
            "default",
            "default",
            &serde_json::from_value(
                json!({"expected_revision":current.revision,"execution_limits":execution_limits}),
            )
            .unwrap(),
        )
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_source_evidence_preserves_large_real_diagnostics_and_original_policy() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let (runtime, _) = start(&rig, home.path()).await;
    let initial = runtime
        .webui_monty_settings_store()
        .get("default", "default")
        .await
        .unwrap();
    let mut limits = initial.execution_limits;
    limits.resource_store_timeout_millis = 10_000;
    limits.response_timeout_millis = 30_000;
    execution_settings(&runtime, limits).await;
    let frame = TestObservationFrame::capture(&runtime).await;
    let (id, component) = (Uuid::new_v4(), Uuid::new_v4());
    let probe = test_probe::observe(id);
    let mut review = OriginalReview::new(&runtime, &frame, id);
    let mut proposed = request(id, component, false);
    let mut document: Value = serde_json::from_str(&proposed.candidate_bytes).unwrap();
    // Every extra export genuinely violates three independent declaration
    // checks: reused symbol, repeated parameters and mapping without inputs.
    // Each actual diagnostic is at least 32 bytes; rules and aggregate retain
    // separate complete lists. Derive enough invalid entries to exceed the
    // historical evidence quota without padding or fabricating a report.
    let entries = REVISION_LIMITS.max_bytes / (2 * 3 * 32) + 1;
    for index in 0..entries {
        document["document"]["preload"]["exports"][format!("entry_{index}")] =
            json!({"symbol":"candidate","parameters":["bad","bad"],"mapping":true});
    }
    proposed.candidate_bytes = document.to_string();
    submit(&runtime, &frame, proposed).await.unwrap();
    assert_scope(&runtime, &frame, &mut review, component, false).await;
    assert!(
        probe.bytes().len() > REVISION_LIMITS.max_bytes,
        "actual native diagnostics must exceed eight MiB"
    );
    let evidence: Value = serde_json::from_str(probe.bytes()).unwrap();
    assert_eq!(evidence["succeeded"], false);
    assert_eq!(evidence["report"]["q1_qualification"], false);
    let original = probe.preparation().clone();
    limits.max_value_bytes = REVISION_LIMITS.max_bytes as u64;
    execution_settings(&runtime, limits).await;
    probe
        .persist_original(
            &rig.pool,
            runtime.installed_catalogue.resource_store_settings.as_ref(),
        )
        .await
        .unwrap();
    let mut client = rig.pool.get().await.unwrap();
    let row=client.query_one("SELECT evidence_bytes,checksum,preparation_bytes,preparation_checksum FROM reborn_component_review_evidence WHERE evidence_id=$1",&[&probe.id()]).await.unwrap();
    assert_eq!(row.get::<_, String>(0), probe.bytes());
    assert_eq!(row.get::<_, String>(1), probe.checksum());
    assert_eq!(row.get::<_, String>(2), original.bytes());
    assert_eq!(row.get::<_, String>(3), original.checksum());
    let bound: Vec<u8> = client
        .query_one(
            "SELECT outcome_preparation_checksum
        FROM brassclaw_monty_task_admissions WHERE run_id=$1",
            &[&id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(bound, hex::decode(original.checksum()).unwrap());
    let smaller = runtime
        .installed_catalogue
        .capture_task_preparation()
        .await
        .unwrap();
    for (bytes, checksum, kind, qualified) in [
        (Some(original.bytes()), None, "q1", false),
        (None, Some(original.checksum()), "q1", false),
        (
            Some(original.bytes()),
            Some(smaller.checksum()),
            "q1",
            false,
        ),
        (Some(smaller.bytes()), Some(smaller.checksum()), "q1", false),
        (
            Some(original.bytes()),
            Some(original.checksum()),
            "behavior",
            false,
        ),
        (
            Some(original.bytes()),
            Some(original.checksum()),
            "q1",
            true,
        ),
    ] {
        let id = Uuid::new_v4();
        let mut negative: Value = serde_json::from_str(probe.bytes()).unwrap();
        negative["evidence_id"] = json!(id);
        negative["kind"] = json!(kind);
        negative["report"]["q1_qualification"] = json!(qualified);
        let evidence = negative.to_string();
        let digest = hex::encode(sha2::Sha256::digest(evidence.as_bytes()));
        let error = client.execute("INSERT INTO reborn_component_review_evidence(evidence_id,evidence_bytes,checksum,preparation_bytes,preparation_checksum) VALUES($1,$2,$3,$4,$5)",
            &[&id,&evidence,&digest,&bytes,&checksum]).await.unwrap_err();
        let db = error.as_db_error().unwrap();
        assert_eq!(db.code(), &tokio_postgres::error::SqlState::CHECK_VIOLATION);
        assert_eq!(
            db.constraint(),
            Some("component_observation_original_capacity")
        );
    }
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    assert!(matches!(
        brassclaw_skills::review_evidence_store::read_legacy_in_transaction(
            &tx,
            probe.id(),
            REVISION_LIMITS.max_bytes
        )
        .await,
        Err(brassclaw_skills::review_evidence_store::EvidenceReadError::CapturedProfile)
    ));
    tx.commit().await.unwrap();
    drop(client);
    // The original Source was negative; persistence retry cannot dispatch a
    // parser again, produce a positive original, approve or graduate a candidate.
    assert_scope(&runtime, &frame, &mut review, component, false).await;
    assert!(read_positive(&runtime, &frame, id).await.is_none());
    // Fresh historical readers use the actual stored Work Preparation after
    // the operator lowered the live limit. No receipt or claim is reconstructed.
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    let context = brassclaw_turns::private_work::PrivateExecutionContext {
        tenant_id: runtime.thread_scope.tenant_id.clone(),
        agent_id: Some(runtime.thread_scope.agent_id.clone()),
        project_id: runtime.thread_scope.project_id.clone(),
        actor: Some(brassclaw_turns::TurnActor::new(
            runtime.actor_user_id.clone(),
        )),
    };
    let delivered =
        crate::pg_monty_admission::PgMontyAdmission::read_private_delivery(&tx, id, &context)
            .await
            .unwrap()
            .unwrap();
    assert_eq!(
        delivered.original().definition().preparation().bytes(),
        original.bytes()
    );
    assert!(
        crate::pg_monty_admission::validate_outcome(
            delivered.outcome(),
            true,
            delivered.original().request().run_id()
        )
        .is_err()
    );
    assert!(
        crate::pg_monty_admission::validate_private_outcome(
            delivered.outcome(),
            delivered.original().request().run_id(),
            &original
        )
        .is_ok()
    );
    assert!(matches!(
        crate::pg_monty_admission::PgMontyAdmission::read_private_terminal_status(
            &tx, id, &context
        )
        .await
        .unwrap(),
        Some(crate::pg_monty_admission::PrivateOriginalTerminalStatus::Successful)
    ));
    assert!(
        crate::private_work_definition::PrivateWorkDefinition::read_preparation(
            &tx,
            delivered.original().request(),
            [0; 32]
        )
        .await
        .is_err()
    );
    tx.commit().await.unwrap();
    drop(client);
    sql_capacity_boundaries(&runtime, &probe).await;
    execution_settings(&runtime, initial.execution_limits).await;
    runtime.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_source_observation_recovers_ack_rollback_and_bounded_same_pool_readback() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    rig.configure_runtime_memory(MontyMemoryMode::Manual).await;
    let id = Uuid::new_v4();
    let transport = AckCutTransport::start(
        rig.url.expose_secret(),
        vec![AckCutRule::after_bind(
            1,
            vec![
                b"\"format\":\"component-review-evidence/1\"".to_vec(),
                b"\"kind\":\"q1\"".to_vec(),
                format!("\"submission_id\":\"{id}\"").into_bytes(),
            ],
            vec![],
            AckBoundary::Commit,
        )],
    )
    .await
    .unwrap();
    let pool = Arc::new(
        brassclaw_pg::pool::build_pool_with_max_size(transport.connection_string(), 1).unwrap(),
    );
    let home = tempfile::tempdir().unwrap();
    let runtime = Box::pin(crate::build_reborn_runtime(
        crate::RebornRuntimeInput::from_services(
            crate::RebornBuildInput::postgres_with_reborn_home(
                "source-evidence-custody",
                (*pool).clone(),
                rig.url.clone(),
                home.path().to_path_buf(),
            )
            .with_runtime_policy(crate::local_dev_runtime_policy().unwrap()),
        ),
    ))
    .await
    .unwrap();
    let root_identity = runtime.global_monty_owner.client().root_identity();
    let frame = TestObservationFrame::capture(&runtime).await;
    let probe = test_probe::observe(id);
    let mut review = OriginalReview::new(&runtime, &frame, id);
    let first_pid: i32 = pool
        .get()
        .await
        .unwrap()
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    transport.arm(1).unwrap();
    let component = Uuid::new_v4();
    submit(&runtime, &frame, request(id, component, false))
        .await
        .unwrap();
    assert_scope(&runtime, &frame, &mut review, component, true).await;
    assert_eq!(
        transport.cut_count(),
        1,
        "actual observation COMMIT ACK must be lost"
    );
    let replacement_pid: i32 = pool
        .get()
        .await
        .unwrap()
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    assert_ne!(first_pid, replacement_pid);
    let policy = runtime.installed_catalogue.resource_store_settings.as_ref();
    probe.persist_original(&pool, policy).await.unwrap();
    let client = rig.pool.get().await.unwrap();
    assert_eq!(
        client
            .query_one(
                "SELECT count(*) FROM reborn_validator_q1_runs WHERE submission_id=$1",
                &[&id]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
    drop(client);

    // Publish and exercise live storage bounds while this runtime is healthy.
    // The later failed native original is metadata-repair-only; repairing its
    // observation must not depend on reopening execution or live publication.
    let mut direct = rig.pool.get().await.unwrap();
    let initial = runtime
        .webui_monty_settings_store()
        .get("default", "default")
        .await
        .unwrap();
    let mut reduced = initial.execution_limits;
    reduced.resource_store_timeout_millis = 50;
    execution_settings(&runtime, reduced).await;
    let lock = direct.transaction().await.unwrap();
    lock.batch_execute("LOCK TABLE reborn_component_review_evidence IN ACCESS EXCLUSIVE MODE")
        .await
        .unwrap();
    let result = tokio::time::timeout(
        Duration::from_secs(5),
        probe.persist_original(&pool, policy),
    )
    .await
    .expect("write and readback stay bounded");
    assert!(matches!(result, Err(ValidatorQ1EvidenceError::Unresolved)));
    lock.rollback().await.unwrap();
    execution_settings(&runtime, initial.execution_limits).await;
    probe.persist_original(&pool, policy).await.unwrap();

    // A genuinely rejected INSERT is not a negative candidate verdict. Retain
    // the actual native original for metadata-only repair after removing fault.
    let rejected = Uuid::new_v4();
    let rejected_probe = test_probe::observe(rejected);
    direct.batch_execute(&format!("CREATE SEQUENCE component_observation_fault_calls;
        CREATE FUNCTION reject_component_observation() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
        IF (NEW.evidence_bytes::jsonb->>'submission_id')='{rejected}' THEN
        PERFORM nextval('component_observation_fault_calls'); RAISE EXCEPTION 'deliberate observation rollback' USING ERRCODE='23514';
        END IF; RETURN NEW; END $$;
        CREATE TRIGGER reject_component_observation BEFORE INSERT ON reborn_component_review_evidence FOR EACH ROW EXECUTE FUNCTION reject_component_observation()")).await.unwrap();
    let waiter = runtime
        .monty_test_controls
        .0
        .private_completion_waiter(brassclaw_turns::TurnRunId::from_uuid(rejected))
        .unwrap();
    submit(&runtime, &frame, request(rejected, Uuid::new_v4(), false))
        .await
        .unwrap();
    let completed = tokio::time::timeout(frame.duration(), waiter.wait())
        .await
        .expect("actual failed native completion");
    assert!(
        matches!(&completed,
        Err(brassclaw_turns::run_profile::AgentLoopDriverError::Failed { reason_kind })
        if reason_kind == "validator_inventory_storage_unavailable"),
        "actual storage failure must reach this same Work: {:?}",
        completed.as_ref().map(|_| ())
    );
    let owner = runtime.global_monty_owner.ownership_check();
    assert!(
        !owner.is_closed(),
        "one failed metadata write must not close the global VM: {:?}",
        owner.test_terminal_facts()
    );
    assert_eq!(
        direct
            .query_one(
                "SELECT last_value FROM component_observation_fault_calls",
                &[]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
    assert!(!direct.query_one("SELECT EXISTS(SELECT 1 FROM reborn_component_review_evidence WHERE evidence_id=$1)",&[&rejected_probe.id()]).await.unwrap().get::<_,bool>(0));
    direct.batch_execute("DROP TRIGGER reject_component_observation ON reborn_component_review_evidence; DROP FUNCTION reject_component_observation(); DROP SEQUENCE component_observation_fault_calls").await.unwrap();
    rejected_probe
        .persist_original(&pool, policy)
        .await
        .unwrap();
    assert_eq!(direct.query_one("SELECT count(*) FROM reborn_component_review_work_confirmations WHERE submission_id=$1",&[&rejected]).await.unwrap().get::<_,i64>(0),0,"metadata repair cannot fabricate successful native settlement");
    assert_eq!(
        direct
            .query_one(
                "SELECT count(*) FROM reborn_validator_q1_runs WHERE submission_id=$1",
                &[&rejected]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
    assert_eq!(
        direct
            .query_one(
                "SELECT count(*) FROM brassclaw_monty_tool_invocations WHERE run_id=ANY($1)",
                &[&vec![id, rejected]]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        2,
        "metadata retry cannot replay either parser"
    );

    drop(direct);
    let follow_up = Uuid::new_v4();
    let follow_up_component = Uuid::new_v4();
    let follow_up_frame = TestObservationFrame::capture(&runtime).await;
    let mut follow_up_review = OriginalReview::new(&runtime, &follow_up_frame, follow_up);
    submit(
        &runtime,
        &follow_up_frame,
        request(follow_up, follow_up_component, false),
    )
    .await
    .unwrap();
    assert_scope(
        &runtime,
        &follow_up_frame,
        &mut follow_up_review,
        follow_up_component,
        true,
    )
    .await;
    assert_eq!(
        runtime.global_monty_owner.client().root_identity(),
        root_identity
    );
    let attempts: Vec<i16> = rig.pool.get().await.unwrap().query_one(
        "SELECT array_agg(attempt_count) FROM brassclaw_monty_tool_invocations WHERE run_id=ANY($1)",
        &[&vec![id, rejected, follow_up]],
    ).await.unwrap().get(0);
    assert_eq!(attempts, vec![1, 1, 1], "each actual parser runs once");
    preserve_legacy_profile_through_upgrade(&probe).await;
    runtime.shutdown().await.unwrap_or_else(|error| {
        eprintln!(
            "Source observation rollback lifecycle {}",
            json!({"stage":"shutdown_failed", "original":rejected,
                "owner_closed":owner.is_closed(),"owner":owner.test_terminal_facts()})
        );
        panic!("original native runtime did not shut down cleanly: {error}");
    });
    pool.close();
    transport.shutdown().await.unwrap();
}

async fn preserve_legacy_profile_through_upgrade(probe: &test_probe::Probe) {
    // The twelve-field envelope is unchanged. Copy actual observed bytes via
    // the real predecessor DDL; this proves storage-profile preservation only,
    // not terminal/native settlement in this separate migration fixture.
    let rig = crate::runtime::test_pg::pg_rig_at_version(219).await;
    let client = rig.pool.get().await.unwrap();
    client.execute("INSERT INTO reborn_component_review_evidence(evidence_id,evidence_bytes,checksum) VALUES($1,$2,$3)",&[&probe.id(),&probe.bytes(),&probe.checksum()]).await.unwrap();
    let recorded: String = client
        .query_one(
            "SELECT recorded_at::text FROM reborn_component_review_evidence WHERE evidence_id=$1",
            &[&probe.id()],
        )
        .await
        .unwrap()
        .get(0);
    drop(client);
    brassclaw_pg::migrations::run_migrations(&rig.pool)
        .await
        .unwrap();
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    let (bytes, checksum) = brassclaw_skills::review_evidence_store::read_legacy_in_transaction(
        &tx,
        probe.id(),
        REVISION_LIMITS.max_bytes,
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(bytes, probe.bytes());
    assert_eq!(checksum, probe.checksum());
    let row=tx.query_one("SELECT recorded_at::text,preparation_bytes IS NULL AND preparation_checksum IS NULL FROM reborn_component_review_evidence WHERE evidence_id=$1",&[&probe.id()]).await.unwrap();
    assert_eq!(row.get::<_, String>(0), recorded);
    assert!(row.get::<_, bool>(1));
    assert_eq!(
        tx.query_one(
            "SELECT count(*) FROM reborn_validator_q1_runs WHERE evidence_id=$1",
            &[&probe.id()]
        )
        .await
        .unwrap()
        .get::<_, i64>(0),
        0,
        "storage fixture fabricates no native task or run"
    );
    tx.commit().await.unwrap();
}

async fn sql_capacity_boundaries(runtime: &RebornRuntime, probe: &test_probe::Probe) {
    // Explicitly non-native negative SQL fixtures test resource arithmetic.
    // They have no run row and cannot authenticate an execution or approval.
    let mut record: Value = serde_json::from_str(probe.bytes()).unwrap();
    record["evidence_id"] = json!(Uuid::new_v4());
    record["succeeded"] = json!(false);
    record["report"]["scope"] = json!("sql-capacity-fixture");
    record["report"]["escaping"] = json!("quoted \"text\", slash \\, newline\n, UTF-8 ß");
    let size = record.to_string().len();
    for (maximum, accepted) in [(size, true), (size - 1, false)] {
        let mut limits = runtime
            .webui_monty_settings_store()
            .get("default", "default")
            .await
            .unwrap()
            .execution_limits;
        limits.max_value_bytes = u64::try_from(maximum).unwrap();
        execution_settings(runtime, limits).await;
        let preparation = runtime
            .installed_catalogue
            .capture_task_preparation()
            .await
            .unwrap();
        let id = Uuid::new_v4();
        record["evidence_id"] = json!(id);
        let bytes = record.to_string();
        assert_eq!(bytes.len(), size);
        let checksum = hex::encode(sha2::Sha256::digest(bytes.as_bytes()));
        let client = runtime.installed_catalogue.pool.get().await.unwrap();
        let result = client.execute("INSERT INTO reborn_component_review_evidence(evidence_id,evidence_bytes,checksum,preparation_bytes,preparation_checksum) VALUES($1,$2,$3,$4,$5)",
            &[&id,&bytes,&checksum,&preparation.bytes(),&preparation.checksum()]).await;
        if accepted {
            assert_eq!(result.unwrap(), 1);
            assert_eq!(client.query_one("SELECT evidence_bytes FROM reborn_component_review_evidence WHERE evidence_id=$1",&[&id]).await.unwrap().get::<_,String>(0),bytes);
            assert_eq!(
                client
                    .query_one(
                        "SELECT count(*) FROM reborn_validator_q1_runs WHERE evidence_id=$1",
                        &[&id]
                    )
                    .await
                    .unwrap()
                    .get::<_, i64>(0),
                0
            );
        } else {
            let error = result.unwrap_err();
            let db = error.as_db_error().unwrap();
            assert_eq!(db.code(), &tokio_postgres::error::SqlState::CHECK_VIOLATION);
            assert_eq!(
                db.constraint(),
                Some("component_observation_original_capacity")
            );
        }
    }
}
