//! Actual queued public Pure authoring through Source, Case, W and Factory.
//! Q1 never supplies semantic human Q2, authored approval or publication.
use super::*;
use tokio_postgres::IsolationLevel;

#[path = "pure_upgrade_review_tests.rs"]
mod upgrade_tests;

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
    let confirmed = tokio::time::timeout(WATCHDOG, async {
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
    .await;
    match confirmed {
        Ok(value) => value,
        Err(error) => {
            // Preserve the actual failed workflow state for CI diagnosis. This
            // read cannot admit/replay Work, manufacture Q1 or extend WATCHDOG.
            let state = tokio::time::timeout(Duration::from_secs(5), async {
                let mut client = crate::pg_transaction_client::TransactionClient::from_client(
                    runtime.installed_catalogue.pool.get().await.map_err(|e| e.to_string())?,
                );
                let tx = client.build_transaction()
                    .isolation_level(IsolationLevel::RepeatableRead).read_only(true)
                    .start().await.map_err(|e| e.to_string())?;
                let row = tx.query_one(r#"
SELECT json_build_object(
 'plans',(SELECT json_agg(p.plan_id) FROM reborn_pure_behavior_plans p WHERE p.submission_id=$1),
 'cases',(SELECT json_agg(json_build_object(
    'id',pc.case_id,'ordinal',pc.ordinal,'inputs',pc.inputs_bytes::jsonb,
    'bound_inputs',pc.bound_inputs_bytes::jsonb,'status',w.status,
    'cancel_revision',w.private_cancel_revision,
    'execution',EXISTS(SELECT 1 FROM reborn_original_pure_case_executions e WHERE e.case_id=pc.case_id),
    'observation',EXISTS(SELECT 1 FROM reborn_original_pure_case_observations o WHERE o.case_id=pc.case_id),
    'settlement',EXISTS(SELECT 1 FROM reborn_original_pure_case_settlements s WHERE s.case_id=pc.case_id),
    'failures',(SELECT json_agg(json_build_object('phase',f.phase,'failure',f.failure_bytes::jsonb->'failure'))
        FROM reborn_original_pure_case_failures f WHERE f.case_id=pc.case_id)
  ) ORDER BY pc.export,pc.ordinal)
  FROM reborn_pure_behavior_plan_cases pc JOIN reborn_pure_behavior_plans p USING(plan_id)
  LEFT JOIN brassclaw_turns w ON w.work_id=pc.case_id AND w.record_kind='private_work'
  WHERE p.submission_id=$1),
 'phase_work',(SELECT json_agg(json_build_object('id',w.work_id,'status',w.status,
    'terminal',w.private_terminal_checksum IS NOT NULL)) FROM brassclaw_turns w
    WHERE w.validator_submission_id=$1 AND w.record_kind='private_work')
)
"#, &[&id]).await.map_err(|e| e.to_string())?;
                let state: Value = row.get(0);
                tx.commit().await.map_err(|e| e.to_string())?;
                client.recycle_after_commit();
                Ok::<Value, String>(state)
            }).await;
            panic!(
                "actual queued Pure W and Factory confirmation must complete: {error}; retained state: {state:?}"
            );
        }
    }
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

/// Consume the actual B1 reference in one repeatable-read metadata transaction.
/// Stored JSON is comparison data here; only the existing strict reader creates
/// the opaque value. This does not publish or execute a new task graph.
async fn assert_verified_original(
    runtime: &RebornRuntime,
    id: Uuid,
    expected: &brassclaw_product_workflow::ComponentReviewDecisionReceipt,
) {
    use sha2::Digest;
    let mut client = runtime.installed_catalogue.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    let retained =
        brassclaw_skills::review_submission_store::PgReviewSubmissionStore::read_in_transaction(
            &tx, id,
        )
        .await
        .unwrap()
        .unwrap();
    let verified = crate::pg_pure_component_approval::inspect_verified_original_pure_decision(
        &tx,
        &retained,
        Some(&runtime.installed_catalogue),
        None,
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(
        serde_json::to_value(verified.receipt()).unwrap(),
        serde_json::to_value(expected).unwrap()
    );
    match (expected.approval_id.as_deref(), verified.own_approval()) {
        (Some(id), Some(own)) => {
            use brassclaw_skills::retained_selection_contract::OwnApprovalReference;
            let id = Uuid::parse_str(id).unwrap();
            assert!(own.belongs_to(&tx));
            assert_eq!(own.approval_id(), id);
            assert_eq!(own.root(), retained.candidate);
            assert_eq!(own.submission_id(), retained.id);
            assert_eq!(own.decision_id().to_string(), expected.decision_id);
            assert_eq!(hex::encode(own.subject_checksum()), retained.checksum);
            assert_eq!(own.original_context(), retained.dependencies.as_slice());
            assert_eq!(
                own.profile(),
                brassclaw_skills::retained_selection_contract::ApprovalProfile::PureOwn
            );
            assert_eq!(own.record_profile(), "standalone-pure/1");
            assert_eq!(
                own.validation_mode(),
                brassclaw_skills::association_contract::ValidationMode::Authored
            );
            assert_eq!(own.exports().collect::<Vec<_>>(), vec!["inclusive"]);
            let stored: String = tx.query_one("SELECT approval_bytes FROM reborn_component_own_approvals WHERE approval_id=$1", &[&id]).await.unwrap().get(0);
            assert_eq!(
                own.approval_checksum(),
                <[u8; 32]>::from(sha2::Sha256::digest(stored.as_bytes()))
            );
            let stored: Value = serde_json::from_str(&stored).unwrap();
            assert_eq!(stored["interface_bytes"], own.interface_bytes());
            assert_eq!(
                stored["interface_checksum"],
                hex::encode(own.interface_checksum())
            );
            assert_eq!(
                own.interface_checksum(),
                <[u8; 32]>::from(sha2::Sha256::digest(own.interface_bytes().as_bytes()))
            );
            assert_eq!(
                stored["decision_checksum"],
                hex::encode(own.decision_checksum())
            );
            assert_eq!(
                stored["phase_confirmation_checksum"],
                hex::encode(own.phase_confirmation_checksum())
            );
            assert_eq!(
                stored["phase_qualification_checksum"],
                hex::encode(own.phase_qualification_checksum())
            );
            // Resolve by the passive selection entry alone, without supplying
            // the GET's already loaded subject or native proof. The B1 owner
            // must read and authenticate the exact retained originals itself.
            let entry = json!({"root":own.root(),"approval_id":own.approval_id(),
                "approval_checksum":hex::encode(own.approval_checksum()),
                "subject_checksum":hex::encode(own.subject_checksum())});
            let wanted = OwnApprovalReference::from_value(own.root().uuid, &entry).unwrap();
            let resolved = crate::pg_pure_component_approval::resolve_original_pure_own_reference(
                &tx,
                &wanted,
                &runtime.installed_catalogue,
                None,
                None,
            )
            .await
            .unwrap();
            assert_eq!(
                serde_json::to_value(resolved.receipt()).unwrap(),
                serde_json::to_value(expected).unwrap()
            );
            let exact = resolved.own_approval().unwrap();
            assert!(exact.belongs_to(&tx));
            assert_eq!(exact.root(), own.root());
            assert_eq!(exact.interface_bytes(), own.interface_bytes());
            assert_eq!(exact.original_context(), own.original_context());
            drop(resolved);
            // Every changed pin is structurally valid, yet none identifies
            // this approval. A passive parser must not mint checked authority.
            let mut checksum = own.root().checksum;
            checksum[0] ^= 1;
            let mut approval_checksum = own.approval_checksum();
            approval_checksum[0] ^= 1;
            let mut subject_checksum = own.subject_checksum();
            subject_checksum[0] ^= 1;
            for (path, replacement) in [
                ("/root/uuid", json!(Uuid::new_v4())),
                ("/root/version", json!(own.root().version + 1)),
                ("/root/class_code", json!(21)),
                ("/root/checksum", json!(checksum)),
                ("/approval_id", json!(Uuid::new_v4())),
                ("/approval_checksum", json!(hex::encode(approval_checksum))),
                ("/subject_checksum", json!(hex::encode(subject_checksum))),
            ] {
                let mut wrong = entry.clone();
                *wrong.pointer_mut(path).unwrap() = replacement;
                let key = serde_json::from_value(wrong["root"]["uuid"].clone()).unwrap();
                let wrong = OwnApprovalReference::from_value(key, &wrong).unwrap();
                assert!(
                    crate::pg_pure_component_approval::resolve_original_pure_own_reference(
                        &tx,
                        &wrong,
                        &runtime.installed_catalogue,
                        None,
                        None,
                    )
                    .await
                    .is_err(),
                    "changed {path} cannot resolve an exact own approval"
                );
            }
        }
        (None, None) => {}
        _ => panic!("a rejection or receipt cannot construct an own approval"),
    }
    // Drop the borrowed proof before closing its actual metadata snapshot.
    drop(verified);
    tx.commit().await.unwrap();
}

/// Genuine Source/plan/Case/Factory/full-Q1 followed by an authenticated
/// product decision. No fixture manufactures state 2 or a positive Q1 record.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_original_pure_human_decisions_are_atomic_and_restore_without_replay() {
    use brassclaw_pg::test_support::{AckBoundary, AckCutRule, AckCutTransport};
    use brassclaw_product_workflow::{
        ComponentReviewDecision as Decision, ComponentReviewDecisionRequest,
    };
    use secrecy::ExposeSecret;
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let runtime = start(&rig, home.path()).await;
    let api = product_api(&runtime);
    let mut originals = Vec::new();
    for (key, action, superseded) in [
        ("matching", Decision::Approve, false),
        ("matching", Decision::Reject, false),
        ("wrong-expectation", Decision::Approve, false),
        ("matching", Decision::Approve, true),
    ] {
        eprintln!("original Pure human decision {key} {action:?}");
        let (id, component, plan_request) = queued(&runtime, key).await;
        let pending = api
            .get_component_review_submission(caller(&runtime), &id.to_string())
            .await
            .unwrap()
            .human_review
            .unwrap();
        let mut request = ComponentReviewDecisionRequest {
            decision_id: Uuid::new_v4().to_string(),
            review_checksum: pending.review_checksum,
            decision: action,
            semantic_review: if action == Decision::Approve {
                "Controlled review fixture: inclusive(inputs) returns inputs['value'] <= 5, with integer value defaulting to 5 and a boolean result. The exact body and original plan have no Tool effects or additional public exports. This test note exercises retention, not a real human semantic judgment.".into()
            } else {
                "Controlled rejection fixture for inclusive(inputs) and its value <= 5 behavior; revise the component and submit a new original. This test note exercises retention, not a real human semantic judgment.".into()
            },
        };
        assert!(
            api.decide_component_review(caller(&runtime), &id.to_string(), request.clone(), None)
                .await
                .is_err(),
            "Source or pending Cases cannot replace full Q1"
        );
        let plan = api
            .submit_pure_behavior_plan(caller(&runtime), plan_request, None)
            .await
            .unwrap();
        api.admit_pure_behavior_plan_cases(caller(&runtime), &plan.plan_id)
            .await
            .unwrap();
        let q1 = confirmation(&runtime, id).await;
        if key == "wrong-expectation" {
            assert_eq!(q1["q1_qualified"], false);
            let failed = api
                .get_component_review_submission(caller(&runtime), &id.to_string())
                .await
                .unwrap()
                .human_review
                .unwrap();
            request.review_checksum = failed.review_checksum;
            assert!(
                api.decide_component_review(caller(&runtime), &id.to_string(), request, None)
                    .await
                    .is_err()
            );
            let row=rig.pool.get().await.unwrap().query_one("SELECT (SELECT count(*) FROM reborn_component_human_decisions WHERE submission_id=$1),(SELECT count(*) FROM reborn_component_own_approvals WHERE submission_id=$1),state,counter FROM reborn_validation_queue WHERE component_id=$2",&[&id,&component]).await.unwrap();
            assert_eq!(
                (
                    row.get::<_, i64>(0),
                    row.get::<_, i64>(1),
                    row.get::<_, i16>(2),
                    row.get::<_, i32>(3)
                ),
                (0, 0, 1, 0)
            );
            continue;
        }
        assert_eq!(q1["q1_qualified"], true);
        // A displayed pre-Q1 view remains stale even after genuine full Q1.
        assert!(
            api.decide_component_review(caller(&runtime), &id.to_string(), request.clone(), None)
                .await
                .is_err()
        );
        let view = api
            .get_component_review_submission(caller(&runtime), &id.to_string())
            .await
            .unwrap()
            .human_review
            .unwrap();
        assert!(view.gates.q2_decision_supported);
        request.review_checksum = view.review_checksum;
        let mut other = caller(&runtime);
        other.project_id = Some(brassclaw_host_api::ProjectId::new("foreign-pure-review").unwrap());
        assert!(
            api.decide_component_review(other, &id.to_string(), request.clone(), None)
                .await
                .is_err()
        );
        for empty in [" ", "\u{2003}"] {
            let mut changed = request.clone();
            changed.semantic_review = empty.into();
            assert!(
                api.decide_component_review(caller(&runtime), &id.to_string(), changed, None)
                    .await
                    .is_err()
            );
        }

        let before = actual_counts(&runtime).await;
        if superseded {
            // Allocate an actual immutable successor through the revision
            // owner. The old exact positive Q1 cannot approve an older head.
            let mut client = rig.pool.get().await.unwrap();
            let tx = client
                .build_transaction()
                .isolation_level(IsolationLevel::RepeatableRead)
                .start()
                .await
                .unwrap();
            let original = brassclaw_skills::review_submission_store::PgReviewSubmissionStore::read_in_transaction(&tx, id)
                .await.unwrap().unwrap();
            let draft = original
                .snapshot
                .revisions()
                .get(&component)
                .unwrap()
                .draft();
            let successor =
                brassclaw_skills::revision_store::PgComponentRevisionStore::stage_in_transaction(
                    &tx,
                    draft,
                    original.candidate.version,
                )
                .await
                .unwrap();
            assert_eq!(successor.version, original.candidate.version + 1);
            tx.commit().await.unwrap();
            drop(client);
            assert!(
                api.decide_component_review(caller(&runtime), &id.to_string(), request, None)
                    .await
                    .is_err()
            );
            assert_eq!(actual_counts(&runtime).await, before);
            let row = rig.pool.get().await.unwrap().query_one(
                "SELECT (SELECT count(*) FROM reborn_component_human_decisions WHERE submission_id=$1),(SELECT count(*) FROM reborn_component_own_approvals WHERE submission_id=$1),state,counter FROM reborn_validation_queue WHERE component_id=$2",
                &[&id,&component],
            ).await.unwrap();
            assert_eq!(
                (
                    row.get::<_, i64>(0),
                    row.get::<_, i64>(1),
                    row.get::<_, i16>(2),
                    row.get::<_, i32>(3)
                ),
                (0, 0, 2, 0)
            );
            continue;
        }
        if action == Decision::Approve {
            // Genuine SQL failure after the human row INSERT must roll it back
            // together with own approval and the mutable legacy projection.
            rig.pool.get().await.unwrap().batch_execute(&format!("ALTER TABLE reborn_component_own_approvals ADD CONSTRAINT refuse_human_fixture CHECK(component_id<>'{component}'::uuid) NOT VALID")).await.unwrap();
            assert!(
                api.decide_component_review(
                    caller(&runtime),
                    &id.to_string(),
                    request.clone(),
                    None
                )
                .await
                .is_err()
            );
            let row=rig.pool.get().await.unwrap().query_one("SELECT (SELECT count(*) FROM reborn_component_human_decisions WHERE submission_id=$1),(SELECT count(*) FROM reborn_component_own_approvals WHERE submission_id=$1),q.state,q.counter,c.validation_status FROM reborn_validation_queue q JOIN reborn_python_code c ON c.id=q.component_id WHERE c.id=$2",&[&id,&component]).await.unwrap();
            assert_eq!(
                (
                    row.get::<_, i64>(0),
                    row.get::<_, i64>(1),
                    row.get::<_, i16>(2),
                    row.get::<_, i32>(3),
                    row.get::<_, String>(4)
                ),
                (0, 0, 2, 0, "pending".into())
            );
            rig.pool.get().await.unwrap().batch_execute("ALTER TABLE reborn_component_own_approvals DROP CONSTRAINT refuse_human_fixture").await.unwrap();
        }
        // Cut the actual PostgreSQL COMMIT acknowledgement after the exact
        // human-decision INSERT. No production reply-loss seam or fake result.
        let wire = AckCutTransport::start(
            rig.url.expose_secret(),
            vec![AckCutRule::after_bind(
                1,
                vec![
                    Uuid::parse_str(&request.decision_id)
                        .unwrap()
                        .as_bytes()
                        .to_vec(),
                    b"component-human-decision/1".to_vec(),
                ],
                vec![],
                AckBoundary::Commit,
            )],
        )
        .await
        .unwrap();
        let wire_api = brassclaw_product_workflow::RebornServices::new(
            runtime.webui_thread_service(),
            runtime.webui_turn_coordinator(),
        )
        .with_recipe_store(Arc::new(
            crate::pg_recipe_store::PgRecipeStoreFacade::new(
                wire.pool.clone(),
                runtime.thread_scope.tenant_id.as_str(),
                runtime.thread_scope.agent_id.as_str(),
            )
            .with_catalogue(runtime.installed_catalogue.clone()),
        ));
        let mut reviewer = caller(&runtime);
        reviewer.user_id = brassclaw_host_api::UserId::new("pure-human-reviewer").unwrap();
        wire.arm(1).unwrap();
        let result = wire_api
            .decide_component_review(reviewer.clone(), &id.to_string(), request.clone(), None)
            .await;
        assert_eq!(wire.cut_count(), 1);
        drop(wire_api);
        wire.shutdown().await.unwrap();
        let accepted = result.unwrap();
        assert_eq!(accepted.decision, action);
        assert_eq!(accepted.approval_id.is_some(), action == Decision::Approve);
        assert!(!accepted.catalogue_activated);
        assert_verified_original(&runtime, id, &accepted).await;
        if action == Decision::Approve {
            // A later allocation does not erase the approved original. Exact
            // retry below and reference resolution after restart must keep it.
            let mut client = rig.pool.get().await.unwrap();
            let tx = client
                .build_transaction()
                .isolation_level(IsolationLevel::RepeatableRead)
                .start()
                .await
                .unwrap();
            let original = brassclaw_skills::review_submission_store::PgReviewSubmissionStore::read_in_transaction(&tx, id)
                .await.unwrap().unwrap();
            let successor =
                brassclaw_skills::revision_store::PgComponentRevisionStore::stage_in_transaction(
                    &tx,
                    original.snapshot.revisions()[&component].draft(),
                    original.candidate.version,
                )
                .await
                .unwrap();
            assert_eq!(successor.version, original.candidate.version + 1);
            tx.commit().await.unwrap();
        }
        assert!(
            api.decide_component_review(caller(&runtime), &id.to_string(), request.clone(), None)
                .await
                .is_err(),
            "an original author cannot impersonate the distinct human reviewer on retry"
        );
        assert_eq!(
            actual_counts(&runtime).await,
            before,
            "decision/readback never executes Cases or Q1 again and never writes legacy closure approval"
        );
        let retry = api
            .decide_component_review(reviewer.clone(), &id.to_string(), request.clone(), None)
            .await
            .unwrap();
        assert_eq!(
            serde_json::to_value(&retry).unwrap(),
            serde_json::to_value(&accepted).unwrap()
        );
        let row=rig.pool.get().await.unwrap().query_one("SELECT (SELECT count(*) FROM reborn_component_human_decisions WHERE submission_id=$1),(SELECT count(*) FROM reborn_component_own_approvals WHERE submission_id=$1),(SELECT count(*) FROM reborn_component_graduation_receipts WHERE component_id=$2),(SELECT state FROM reborn_validation_queue WHERE component_id=$2),(SELECT counter FROM reborn_validation_queue WHERE component_id=$2),validation_status FROM reborn_python_code WHERE id=$2",&[&id,&component]).await.unwrap();
        assert_eq!(row.get::<_, i64>(0), 1);
        assert_eq!(row.get::<_, i64>(1), i64::from(action == Decision::Approve));
        assert_eq!(row.get::<_, i64>(2), i64::from(action == Decision::Approve));
        assert_eq!(
            row.get::<_, Option<i16>>(3),
            if action == Decision::Approve {
                None
            } else {
                Some(3)
            }
        );
        assert_eq!(
            row.get::<_, Option<i32>>(4),
            if action == Decision::Approve {
                None
            } else {
                Some(1)
            }
        );
        assert_eq!(
            row.get::<_, String>(5),
            if action == Decision::Approve {
                "validated"
            } else {
                "pending"
            }
        );
        let mut changed = request.clone();
        changed.semantic_review.push_str(" changed");
        assert!(
            api.decide_component_review(reviewer.clone(), &id.to_string(), changed, None)
                .await
                .is_err()
        );
        let mut changed = request.clone();
        changed.decision_id = Uuid::new_v4().to_string();
        assert!(
            api.decide_component_review(reviewer.clone(), &id.to_string(), changed, None)
                .await
                .is_err(),
            "one terminal human decision per original"
        );
        let historical = api
            .get_component_review_submission(caller(&runtime), &id.to_string())
            .await
            .unwrap();
        assert_eq!(
            historical.receipt.review_status,
            if action == Decision::Approve {
                "human_approved"
            } else {
                "human_rejected"
            }
        );
        assert_eq!(
            serde_json::to_value(historical.human_decision.unwrap()).unwrap(),
            serde_json::to_value(&accepted).unwrap()
        );
        assert!(!historical.human_review.unwrap().gates.q2_decision_supported);
        originals.push((
            id,
            reviewer,
            request,
            serde_json::to_value(accepted).unwrap(),
        ));
    }
    let counts = actual_counts(&runtime).await;
    runtime.shutdown().await.unwrap();
    drop(api);
    let runtime = start(&rig, home.path()).await;
    let api = product_api(&runtime);
    for (id, reviewer, request, expected) in originals {
        let historical = api
            .get_component_review_submission(caller(&runtime), &id.to_string())
            .await
            .unwrap();
        assert_eq!(
            serde_json::to_value(historical.human_decision.unwrap()).unwrap(),
            expected
        );
        let restored = api
            .decide_component_review(reviewer, &id.to_string(), request, None)
            .await
            .unwrap();
        assert_verified_original(&runtime, id, &restored).await;
        assert_eq!(serde_json::to_value(restored).unwrap(), expected);
    }
    assert_eq!(actual_counts(&runtime).await, counts);
    runtime.shutdown().await.unwrap();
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
        assert_eq!(human.gates.q2_decision_supported, passed);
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
