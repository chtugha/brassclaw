//! Actual queued public Pure authoring through Source, Case, W and Factory.
//! Q1 never supplies semantic human Q2, authored approval or publication.
use super::*;
use tokio_postgres::IsolationLevel;

async fn queued(runtime: &RebornRuntime, key: &str) -> (Uuid, Uuid, SubmitPureBehaviorPlanRequest) {
    let component = Uuid::new_v4();
    let fixture =
        crate::bootstrap_validator_approval::original_pure_fixture_candidate_for(key, component)
            .unwrap();
    // The independent Source fixture has no legacy authoring projection.
    // Queued authoring requires every V206 field, including explicit nulls;
    // each candidate also needs its own name in the shared project scope.
    let mut candidate: Value = serde_json::from_str(fixture.exact_bytes()).unwrap();
    let document = candidate["document"].as_object_mut().unwrap();
    document.extend(
        json!({"name":format!("q1-pure-{component}"),"prior_knowledge_content":null,
            "override_prompt_creation":false,"consumer_tags":["02:orchestrator"],
            "intent_examples":null,"similarity_parent_id":null,"replaces_id":null,
            "parent_version":null,"source":"authored"})
        .as_object()
        .unwrap()
        .clone(),
    );
    let (submission, _) = original_source_bytes_in_queue(
        runtime,
        component,
        candidate.to_string(),
        Some("pure-phase".into()),
    )
    .await;
    let mut request = request_for(
        runtime,
        submission,
        fixture.document()["content"].as_str().unwrap(),
    )
    .await;
    if key == "wrong-expectation" {
        request.exports.get_mut("inclusive").unwrap()[0].expected =
            json!({"kind":"return","value":false});
    }
    if key == "missing-valid-category" {
        request.exports.get_mut("inclusive").unwrap()[0].categories = vec!["boundary".into()];
    }
    if key == "two-exports" {
        let mut other = request.exports["inclusive"].clone();
        other[0].expected = json!({"kind":"return","value":false});
        request.exports.insert("above".into(), other);
    }
    (submission, component, request)
}
async fn confirmation(runtime: &RebornRuntime, id: Uuid) -> Value {
    tokio::time::timeout(WATCHDOG, async {
        loop {
            let mut client = runtime.installed_catalogue.pool.get().await.unwrap();
            let tx = client
                .build_transaction()
                .isolation_level(IsolationLevel::RepeatableRead)
                .read_only(true)
                .start()
                .await
                .unwrap();
            let result = crate::review_work_confirmation::read_catalogue_phase(
                &tx,
                id,
                &runtime.installed_catalogue,
            )
            .await
            .unwrap();
            tx.commit().await.unwrap();
            drop(client);
            if let Some(value) = result {
                return value;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("actual queued Pure W and Factory confirmation must complete")
}
async fn actual_counts(runtime: &RebornRuntime) -> (i64, i64, i64) {
    let row = runtime
        .installed_catalogue
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT (SELECT count(*) FROM brassclaw_monty_task_admissions),
        (SELECT count(*) FROM reborn_original_pure_case_executions),
        (SELECT count(*) FROM reborn_pure_component_approvals)",
            &[],
        )
        .await
        .unwrap();
    (row.get(0), row.get(1), row.get(2))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_queued_pure_q1_uses_actual_originals_and_restores_both_verdicts_without_replay() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let runtime = start(&rig, home.path()).await;
    let api = product_api(&runtime);
    let mut originals = Vec::new();
    for key in [
        "matching",
        "wrong-expectation",
        "missing-valid-category",
        "two-exports",
        "missing-export",
    ] {
        eprintln!("queued Pure phase {key}");
        let (id, component, request) = queued(&runtime, key).await;
        let owner = &runtime.installed_catalogue;
        let pending = api
            .get_component_review_submission(caller(&runtime), &id.to_string())
            .await
            .unwrap()
            .human_review
            .unwrap();
        assert_eq!(
            pending.gates.status,
            brassclaw_product_workflow::ComponentHumanReviewStatus::OriginalInputsPending
        );
        assert_eq!(
            pending.gates.queue,
            brassclaw_product_workflow::ComponentHumanReviewQueueStatus::Q1PendingExact
        );
        assert!(!pending.gates.q2_decision_supported);
        // Positive Source alone cannot issue this later Q1 selection/binding.
        owner.prepare_catalogue_q1(id).await.unwrap();
        let row=rig.pool.get().await.unwrap().query_one("SELECT count(*) FROM reborn_component_review_phase_qualifications WHERE submission_id=$1",&[&id]).await.unwrap();
        assert_eq!(row.get::<_, i64>(0), 0);
        let plan = api
            .submit_pure_behavior_plan(caller(&runtime), request, None)
            .await
            .unwrap();
        owner.prepare_catalogue_q1(id).await.unwrap();
        let row=rig.pool.get().await.unwrap().query_one("SELECT count(*) FROM reborn_component_review_phase_qualifications WHERE submission_id=$1",&[&id]).await.unwrap();
        assert_eq!(
            row.get::<_, i64>(0),
            0,
            "pending accepted Cases cannot qualify a phase"
        );
        api.admit_pure_behavior_plan_cases(caller(&runtime), &plan.plan_id)
            .await
            .unwrap();
        let record = confirmation(&runtime, id).await;
        let passed = matches!(key, "matching" | "two-exports");
        assert_eq!(record["scope"], "qualified-pure-q1");
        assert_eq!(record["checks_succeeded"], passed);
        assert_eq!(record["q1_qualified"], passed);
        assert_eq!(record["complete"], true);
        assert_eq!(record["human_q2"], false);
        assert_eq!(record["activation"], false);
        assert_eq!(record["errors"].as_array().unwrap().is_empty(), passed);
        let mut client = rig.pool.get().await.unwrap();
        let tx = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .start()
            .await
            .unwrap();
        let phase = crate::catalogue_review_preparation::read_phase_original(&tx, id, owner)
            .await
            .unwrap()
            .unwrap();
        assert!(phase.inputs().pure().is_some());
        let mut foreign = phase.execution_context(owner).unwrap().unwrap();
        foreign.actor = Some(brassclaw_turns::TurnActor::new(
            brassclaw_host_api::UserId::new("foreign-pure-author").unwrap(),
        ));
        let wrong = brassclaw_turns::private_work::PrivateWorkRequest::V1 {
            work_id: phase.work_id(),
            run_id: TurnRunId::from_uuid(phase.work_id()),
            original: phase.original_ref(),
            context: foreign,
            original_preparation_checksum: Some(crate::private_work_definition::checksum(
                phase.preparation().bytes(),
            )),
            original_workflow_checksum: Some(crate::private_work_definition::checksum(
                phase.selection().validator_bytes(),
            )),
        };
        assert!(phase.require_request(owner, &wrong).is_err());
        let view = crate::review_phase_inspection::inspect(&tx, id, Some(owner))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            view.qualification_binding.unwrap().scope,
            "pure-q1-preparation-binding"
        );
        assert_eq!(
            view.checker_prerequisite.unwrap().scope,
            "pure-behavior-checking-only"
        );
        assert_eq!(view.work.unwrap().q1_qualified, passed);
        let row=tx.query_one("SELECT q.state,q.validation_errors,c.validation_status,
            (SELECT count(*) FROM brassclaw_turns WHERE validator_submission_id=$1),
            (SELECT count(*) FROM reborn_component_review_work_confirmations WHERE submission_id=$1),
            (SELECT count(*) FROM reborn_validator_q1_runs WHERE submission_id=$1 AND review_phase='q1'),
            (SELECT count(*) FROM reborn_validator_q1_runs WHERE submission_id=$1 AND review_phase='original'),
            (SELECT count(*) FROM reborn_original_pure_case_executions e JOIN reborn_original_pure_cases c USING(case_id) WHERE c.submission_id=$1),
            p.binding_bytes FROM reborn_validation_queue q JOIN reborn_python_code c ON c.id=q.component_id
            JOIN reborn_component_review_phase_qualifications p ON p.submission_id=$1 WHERE q.component_id=$2",&[&id,&component]).await.unwrap();
        assert_eq!(row.get::<_, i16>(0), if passed { 2 } else { 1 });
        assert_eq!(row.get::<_, Vec<String>>(1).is_empty(), passed);
        assert_eq!(row.get::<_, &str>(2), "pending");
        assert_eq!(
            (
                row.get::<_, i64>(3),
                row.get::<_, i64>(4),
                row.get::<_, i64>(5),
                row.get::<_, i64>(6)
            ),
            (2, 1, 1, 1)
        );
        assert_eq!(
            row.get::<_, i64>(7),
            if key == "two-exports" { 2 } else { 1 }
        );
        let binding: Value = serde_json::from_str(row.get(8)).unwrap();
        assert_eq!(binding["format"], "pure-q1-preparation-binding/1");
        for field in ["plan", "source_confirmation", "source_delivery", "case_set"] {
            let mut changed = binding.clone();
            changed["original_pure_inputs"][field]["checksum"] = json!("00".repeat(32));
            let bytes = changed.to_string();
            let profile = Uuid::parse_str(binding["profile"]["id"].as_str().unwrap()).unwrap();
            tx.batch_execute("SAVEPOINT altered_pure_inputs")
                .await
                .unwrap();
            let error=tx.execute("INSERT INTO reborn_component_review_phase_qualifications(submission_id,phase,binding_bytes,checksum,profile_id) VALUES($1,'q1',$2,$3,$4)",
                &[&id,&bytes,&hex::encode(crate::private_work_definition::checksum(&bytes)),&profile]).await.unwrap_err();
            assert_eq!(
                error.code(),
                Some(&tokio_postgres::error::SqlState::CHECK_VIOLATION),
                "{error:?}"
            );
            tx.batch_execute("ROLLBACK TO SAVEPOINT altered_pure_inputs")
                .await
                .unwrap();
        }
        for (field, value) in [
            ("scope", json!("qualified-catalogue-q1")),
            ("checks_succeeded", json!(!passed)),
            ("human_q2", json!(true)),
        ] {
            let mut changed = record.clone();
            changed[field] = value;
            let bytes = changed.to_string();
            let checksum = crate::private_work_definition::checksum(&bytes);
            tx.batch_execute("SAVEPOINT altered_pure_verdict")
                .await
                .unwrap();
            let error=tx.execute("INSERT INTO reborn_component_review_phase_confirmations(submission_id,phase,work_id,delivery_checksum,confirmation_bytes,checksum)
                SELECT submission_id,phase,work_id,delivery_checksum,$2,$3 FROM reborn_component_review_phase_confirmations WHERE submission_id=$1",&[&id,&bytes,&&checksum[..]]).await.unwrap_err();
            assert_eq!(
                error.code(),
                Some(&tokio_postgres::error::SqlState::CHECK_VIOLATION),
                "{error:?}"
            );
            tx.batch_execute("ROLLBACK TO SAVEPOINT altered_pure_verdict")
                .await
                .unwrap();
        }
        tx.commit().await.unwrap();
        drop(client);
        let view = api
            .get_component_review_submission(caller(&runtime), &id.to_string())
            .await
            .unwrap();
        // Old clients may omit the added optional projection.
        let mut legacy = serde_json::to_value(&view).unwrap();
        legacy.as_object_mut().unwrap().remove("human_review");
        assert!(
            serde_json::from_value::<brassclaw_product_workflow::ComponentReviewSubmissionView>(
                legacy
            )
            .unwrap()
            .human_review
            .is_none()
        );
        let human = view.human_review.unwrap();
        use brassclaw_product_workflow::{
            ComponentHumanReviewQueueStatus as Queue, ComponentHumanReviewStatus as Human,
        };
        assert_eq!(
            human.gates.status,
            if passed {
                Human::QualifiedQ1Passed
            } else {
                Human::QualifiedQ1Failed
            }
        );
        assert_eq!(
            human.gates.queue,
            if passed {
                Queue::Q2PendingExact
            } else {
                Queue::Q1PendingExact
            }
        );
        assert!(!human.gates.q2_decision_supported);
        assert!(!human.gates.current_base_checked);
        assert!(human.gates.semantic_review_required);
        let exact: Value = serde_json::from_str(&human.review_bytes).unwrap();
        assert_eq!(exact["format"], "component-human-review/1");
        assert_eq!(exact["gates"], serde_json::to_value(&human.gates).unwrap());
        assert_eq!(
            exact["subject"]["candidate"]["reference"]["uuid"],
            component.to_string()
        );
        assert_eq!(
            exact["subject"]["subject_checksum"],
            view.receipt.subject_checksum
        );
        assert!(exact["checking_inputs"].is_object());
        let bound: Value =
            serde_json::from_str(exact["qualification_binding_bytes"].as_str().unwrap()).unwrap();
        assert_eq!(bound["format"], "pure-q1-preparation-binding/1");
        assert_eq!(
            serde_json::from_str::<Value>(exact["phase_confirmation_bytes"].as_str().unwrap())
                .unwrap(),
            record
        );
        let plan_bytes: Value =
            serde_json::from_str(exact["plan_bytes"].as_str().unwrap()).unwrap();
        assert_eq!(plan_bytes["request"]["plan_id"], plan.plan_id);
        use sha2::Digest;
        let mut digest = sha2::Sha256::new();
        digest.update(b"component-human-review/1\0");
        digest.update(human.review_bytes.as_bytes());
        assert_eq!(human.review_checksum, hex::encode(digest.finalize()));
        originals.push((id, component, record, human));
    }
    let before = actual_counts(&runtime).await;
    runtime.shutdown().await.unwrap();
    let restarted = start(&rig, home.path()).await;
    for (id, component, record, human) in originals {
        assert_eq!(confirmation(&restarted, id).await, record);
        assert_eq!(
            crate::review_work_confirmation::confirm_catalogue_phase(
                &restarted.installed_catalogue,
                id
            )
            .await
            .unwrap()
            .unwrap(),
            record
        );
        let api = product_api(&restarted);
        let restored = api
            .get_component_review_submission(caller(&restarted), &id.to_string())
            .await
            .unwrap()
            .human_review
            .unwrap();
        assert_eq!(restored.review_bytes, human.review_bytes);
        assert_eq!(restored.review_checksum, human.review_checksum);
        if human.gates.status
            == brassclaw_product_workflow::ComponentHumanReviewStatus::QualifiedQ1Passed
        {
            rig.pool.get().await.unwrap().execute("UPDATE reborn_python_code SET description='edited after Q1 before Q2 view' WHERE id=$1", &[&component]).await.unwrap();
            let changed = api
                .get_component_review_submission(caller(&restarted), &id.to_string())
                .await
                .unwrap()
                .human_review
                .unwrap();
            assert_eq!(
                changed.gates.status, human.gates.status,
                "historical Q1 survives mutable edits"
            );
            assert_eq!(
                changed.gates.queue,
                brassclaw_product_workflow::ComponentHumanReviewQueueStatus::Changed
            );
            assert_ne!(changed.review_checksum, human.review_checksum);
            let old: Value = serde_json::from_str(&human.review_bytes).unwrap();
            let new: Value = serde_json::from_str(&changed.review_bytes).unwrap();
            assert_eq!(old["subject"], new["subject"]);
            assert_eq!(old["checking_inputs"], new["checking_inputs"]);
            assert_eq!(
                old["phase_confirmation_bytes"],
                new["phase_confirmation_bytes"]
            );
        }
    }
    assert_eq!(
        actual_counts(&restarted).await,
        before,
        "restore and confirmation cannot reexecute Cases/checks or create approval"
    );
    restarted.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_queued_pure_phase_preserves_ack_cancel_stale_and_captured_policy() {
    use brassclaw_pg::test_support::{AckBoundary, AckCutRule, AckCutTransport};
    use brassclaw_turns::{
        PgTurnStateStore, TurnLeaseToken, TurnRunnerId, private_work::PrivateWorkStatus,
        run_profile::MontyTurnDriverPort, runner::ClaimRunRequest,
    };
    use secrecy::ExposeSecret;
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let runtime = start(&rig, home.path()).await;
    let api = product_api(&runtime);
    let mut plans = Vec::new();
    for mode in ["new-cap", "cancel", "stale", "confirmation-ack"] {
        let (id, component, request) = queued(&runtime, "matching").await;
        let plan = api
            .submit_pure_behavior_plan(caller(&runtime), request, None)
            .await
            .unwrap();
        plans.push((mode, id, component, plan));
    }
    // Source has genuinely finished; all Case and phase claims below remain
    // actual store/global-driver claims, with only discovery polling stopped.
    crate::runtime::test_pg::stop_worker_for_state_fixture(&runtime).await;
    let owner = &runtime.installed_catalogue;
    let driver = &runtime.monty_test_controls.0;
    let store = PgTurnStateStore::new(rig.pool.clone(), runtime.thread_scope.tenant_id.as_str());
    let claim_request = ClaimRunRequest {
        runner_id: TurnRunnerId::new(),
        lease_token: TurnLeaseToken::new(),
        scope_filter: None,
    };
    let mut source_case_counts = None;
    for (mode, id, component, plan) in plans {
        eprintln!("queued Pure custody {mode}");
        api.admit_pure_behavior_plan_cases(caller(&runtime), &plan.plan_id)
            .await
            .unwrap();
        for case in plan.cases.iter().filter(|case| !case.binding_rejected) {
            let case_id = Uuid::parse_str(&case.case_id).unwrap();
            let claim = Arc::new(
                store
                    .claim_next_private_work(&claim_request, runtime.monty_test_controls.1.as_ref())
                    .await
                    .unwrap()
                    .unwrap(),
            );
            assert_eq!(claim.request().work_id(), case_id);
            let waiter = driver
                .private_completion_waiter(claim.attempt().run_id)
                .unwrap();
            let (exit, delivered) = tokio::time::timeout(WATCHDOG, async {
                tokio::join!(driver.drive_private(claim), waiter.wait())
            })
            .await
            .unwrap();
            exit.unwrap();
            delivered.unwrap();
            assert!(
                crate::pure_case_settlement::settle(
                    &rig.pool,
                    case_id,
                    &context(&runtime),
                    &owner.source_review,
                    Duration::from_secs(10)
                )
                .await
                .unwrap()
                .is_some()
            );
        }
        if mode == "new-cap" {
            let settings = runtime
                .webui_monty_settings_store()
                .get("default", "default")
                .await
                .unwrap();
            let before = actual_counts(&runtime).await;
            let mut lower = settings.execution_limits;
            lower.max_value_bytes = 4096;
            super::super::behavior_aggregate::set_limits(&runtime, lower).await;
            assert!(
                owner.prepare_catalogue_q1(id).await.is_err(),
                "new Q1 preparation must fit its own smaller acknowledged capacity"
            );
            let count = rig.pool.get().await.unwrap().query_one(
                "SELECT count(*) FROM reborn_component_review_phase_qualifications WHERE submission_id=$1", &[&id]).await.unwrap();
            assert_eq!(count.get::<_, i64>(0), 0);
            assert_eq!(
                actual_counts(&runtime).await,
                before,
                "capacity refusal cannot replay Source or Cases"
            );
            super::super::behavior_aggregate::set_limits(&runtime, settings.execution_limits).await;
            continue;
        }
        owner.prepare_catalogue_q1(id).await.unwrap();
        let mut client = rig.pool.get().await.unwrap();
        let tx = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .unwrap();
        let original = crate::catalogue_review_preparation::read_phase_original(&tx, id, owner)
            .await
            .unwrap()
            .unwrap();
        tx.commit().await.unwrap();
        drop(client);
        if mode == "stale" {
            rig.pool.get().await.unwrap().execute("UPDATE reborn_python_code SET description='changed after retained Pure phase' WHERE id=$1",&[&component]).await.unwrap();
            assert!(owner.prepare_catalogue_phase_work(id).await.is_err());
            let row = rig
                .pool
                .get()
                .await
                .unwrap()
                .query_one(
                    "SELECT count(*) FROM brassclaw_turns WHERE work_id=$1",
                    &[&original.work_id()],
                )
                .await
                .unwrap();
            assert_eq!(row.get::<_, i64>(0), 0);
            continue;
        }
        let settings = runtime
            .webui_monty_settings_store()
            .get("default", "default")
            .await
            .unwrap();
        let mut lower = settings.execution_limits;
        lower.max_value_bytes = 128 * 1024;
        super::super::behavior_aggregate::set_limits(&runtime, lower).await;
        // Existing phase retains its original wider capture despite a later
        // lower setting. This does not transfer a newer cap into old originals.
        let wire = AckCutTransport::start(
            rig.url.expose_secret(),
            vec![AckCutRule::after_bind(
                1,
                vec![
                    original.work_id().as_bytes().to_vec(),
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
        assert_eq!(wire.cut_count(), 1);
        wire.shutdown().await.unwrap();
        assert_eq!(state.status, PrivateWorkStatus::Ready);
        super::super::behavior_aggregate::set_limits(&runtime, settings.execution_limits).await;
        let claim = Arc::new(
            store
                .claim_next_private_work(&claim_request, runtime.monty_test_controls.1.as_ref())
                .await
                .unwrap()
                .unwrap(),
        );
        assert_eq!(claim.request().work_id(), original.work_id());
        let waiter = driver
            .private_completion_waiter(claim.attempt().run_id)
            .unwrap();
        if mode == "cancel" {
            let pause = driver.pause_private_before_submit(claim.attempt().run_id);
            let cancellation = async {
                pause.reached.notified().await;
                store.cancel_private_work(original.work_id()).await.unwrap();
                pause.release.notify_one();
            };
            let (drive, ()) = tokio::time::timeout(WATCHDOG, async {
                tokio::join!(driver.drive_private(claim), cancellation)
            })
            .await
            .unwrap();
            drive.unwrap();
            let completion = tokio::time::timeout(WATCHDOG, waiter.wait())
                .await
                .unwrap()
                .unwrap();
            assert!(matches!(
                completion.exit,
                brassclaw_turns::LoopExit::Cancelled(_)
            ));
            assert!(completion.internal_completion.is_none());
            // A claimed cancellation is settled through its actual terminal;
            // Cancelled is the exit, not the post-Factory Work row state.
            // Re-reading/preparing this original must never enqueue it again.
            let before = actual_counts(&runtime).await;
            let retained = owner
                .prepare_catalogue_phase_work(id)
                .await
                .unwrap()
                .unwrap();
            assert_eq!(retained.status, PrivateWorkStatus::Settled);
            assert!(retained.cancellation_revision > 0);
            assert!(retained.terminal_checksum.is_some());
            assert!(
                crate::review_work_confirmation::confirm_catalogue_phase(owner, id)
                    .await
                    .unwrap()
                    .is_none()
            );
            assert_eq!(actual_counts(&runtime).await, before);
            assert!(
                store
                    .claim_next_private_work(&claim_request, runtime.monty_test_controls.1.as_ref())
                    .await
                    .unwrap()
                    .is_none()
            );
            let row=rig.pool.get().await.unwrap().query_one("SELECT a.started_at IS NULL,a.private_submission_intent_at IS NULL,
                t.terminal_bytes::jsonb->'completion'->>'completion_origin',
                (SELECT count(*) FROM reborn_component_review_phase_confirmations WHERE submission_id=$2),
                (SELECT count(*) FROM reborn_validator_q1_runs WHERE submission_id=$2 AND review_phase='q1')
                FROM brassclaw_monty_task_admissions a JOIN brassclaw_monty_private_terminals t USING(run_id)
                WHERE a.run_id=$1",&[&original.work_id(),&id]).await.unwrap();
            assert!(row.get::<_, bool>(0));
            assert!(row.get::<_, bool>(1));
            assert_eq!(row.get::<_, &str>(2), "never_submitted");
            assert_eq!((row.get::<_, i64>(3), row.get::<_, i64>(4)), (0, 0));
        } else {
            let (exit, delivered) = tokio::time::timeout(WATCHDOG, async {
                tokio::join!(driver.drive_private(claim), waiter.wait())
            })
            .await
            .unwrap();
            exit.unwrap();
            delivered.unwrap();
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
            // Existing confirmation owner owns uncertain COMMIT recovery.
            let result = crate::review_work_confirmation::confirm_catalogue_phase_using_write_pool(
                owner, id, &wire.pool,
            )
            .await;
            assert_eq!(wire.cut_count(), 1);
            wire.shutdown().await.unwrap();
            let record = result.unwrap().unwrap();
            assert_eq!(record["q1_qualified"], true);
            source_case_counts = Some((id, record, actual_counts(&runtime).await));
        }
    }
    let (id, record, before) = source_case_counts.unwrap();
    assert_eq!(
        crate::review_work_confirmation::confirm_catalogue_phase(owner, id)
            .await
            .unwrap()
            .unwrap(),
        record
    );
    assert_eq!(actual_counts(&runtime).await, before);
    runtime.shutdown().await.unwrap();
}
