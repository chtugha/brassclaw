//! Actual original-bound Pure upgrades; mutable legacy projection and retained
//! immutable approvals have separate lifetimes. No catalogue activation claim.
use super::*;
use brassclaw_product_workflow::{
    ComponentReviewDecision, ComponentReviewDecisionReceipt, ComponentReviewDecisionRequest,
    ComponentRevisionSelection, PureBehaviorCase, SubmitComponentReviewRequest,
};

type Original = (
    Uuid,
    ComponentReviewDecisionReceipt,
    Option<SubmitComponentReviewRequest>,
);

/// Genuine old/new approved originals from the workflow below. The same UUID
/// can have distinct exact historical approvals; a batch never chooses latest.
async fn assert_original_batch(runtime: &RebornRuntime, originals: &[Original]) {
    use brassclaw_skills::retained_selection_contract::OwnApprovalReference;
    let before = actual_counts(runtime).await;
    let mut client = runtime.installed_catalogue.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    let mut entries = Vec::new();
    for (_, receipt, _) in originals {
        let Some(id) = receipt.approval_id.as_deref() else {
            continue;
        };
        let id = Uuid::parse_str(id).unwrap();
        // These are only passive request selectors. The actual B1 resolver
        // must independently authenticate every original, without supplied Q1.
        let row = tx.query_one("SELECT approval_bytes,checksum FROM reborn_component_own_approvals WHERE approval_id=$1", &[&id]).await.unwrap();
        let value: Value = serde_json::from_str(&row.get::<_, String>(0)).unwrap();
        let entry = json!({"root":value["root"],"approval_id":id,
            "approval_checksum":row.get::<_,String>(1),
            "subject_checksum":value["subject_checksum"]});
        let root = serde_json::from_value(entry["root"]["uuid"].clone()).unwrap();
        entries.push(OwnApprovalReference::from_value(root, &entry).unwrap());
    }
    assert_eq!(entries.len(), 3, "two approved v1s and one approved v2");
    assert!(entries.iter().enumerate().any(|(i, a)| {
        entries[i + 1..]
            .iter()
            .any(|b| a.root().uuid == b.root().uuid && a.root().version != b.root().version)
    }));
    let mut repeated = entries.clone();
    repeated.reverse();
    repeated.extend(entries.clone());
    let checked = crate::pg_pure_component_approval::resolve_original_pure_own_references(
        &tx,
        &repeated,
        &runtime.installed_catalogue,
        None,
        None,
    )
    .await
    .unwrap();
    assert_eq!(checked.len(), entries.len());
    for expected in &entries {
        let own = checked[&expected.approval_id()].own_approval().unwrap();
        assert!(own.belongs_to(&tx));
        assert_eq!(own.root(), expected.root());
        assert_eq!(own.approval_checksum(), expected.approval_checksum());
        assert_eq!(own.subject_checksum(), expected.subject_checksum());
        assert_eq!(own.exports().collect::<Vec<_>>(), vec!["inclusive"]);
    }
    drop(checked);
    let first = &entries[0];
    let mut different_subject = first.subject_checksum();
    different_subject[0] ^= 1;
    for (field, replacement) in [
        ("approval_id", json!(Uuid::new_v4())),
        ("subject_checksum", json!(hex::encode(different_subject))),
    ] {
        let mut wrong = first.to_value().unwrap();
        wrong[field] = replacement;
        let wrong = OwnApprovalReference::from_value(first.root().uuid, &wrong).unwrap();
        let mut mixed = entries.clone();
        mixed.push(wrong);
        assert!(
            crate::pg_pure_component_approval::resolve_original_pure_own_references(
                &tx,
                &mixed,
                &runtime.installed_catalogue,
                None,
                None,
            )
            .await
            .is_err(),
            "missing or conflicting {field} refuses the entire batch"
        );
    }
    assert!(
        crate::pg_pure_component_approval::resolve_original_pure_own_references(
            &tx,
            &[],
            &runtime.installed_catalogue,
            None,
            None,
        )
        .await
        .unwrap()
        .is_empty()
    );
    tx.commit().await.unwrap();
    assert_eq!(
        actual_counts(runtime).await,
        before,
        "batch reads never execute Q1/Cases"
    );
}

fn with_pool(
    runtime: &RebornRuntime,
    pool: Arc<brassclaw_pg::PgPool>,
) -> brassclaw_product_workflow::RebornServices {
    brassclaw_product_workflow::RebornServices::new(
        runtime.webui_thread_service(),
        runtime.webui_turn_coordinator(),
    )
    .with_recipe_store(Arc::new(
        crate::pg_recipe_store::PgRecipeStoreFacade::new(
            pool,
            runtime.thread_scope.tenant_id.as_str(),
            runtime.thread_scope.agent_id.as_str(),
        )
        .with_catalogue(runtime.installed_catalogue.clone()),
    ))
}

async fn qualify(runtime: &RebornRuntime, id: Uuid, plan: SubmitPureBehaviorPlanRequest) {
    let api = product_api(runtime);
    let plan = api
        .submit_pure_behavior_plan(caller(runtime), plan, None)
        .await
        .unwrap();
    api.admit_pure_behavior_plan_cases(caller(runtime), &plan.plan_id)
        .await
        .unwrap();
    assert_eq!(confirmation(runtime, id).await["q1_qualified"], true);
}

async fn decision_request(
    runtime: &RebornRuntime,
    id: Uuid,
    action: ComponentReviewDecision,
    bound: u8,
) -> ComponentReviewDecisionRequest {
    let view = product_api(runtime)
        .get_component_review_submission(caller(runtime), &id.to_string())
        .await
        .unwrap()
        .human_review
        .unwrap();
    ComponentReviewDecisionRequest {
        decision_id: Uuid::new_v4().to_string(),
        review_checksum: view.review_checksum,
        decision: action,
        semantic_review: format!(
            "Controlled upgrade fixture: inclusive(inputs) returns inputs['value'] <= {bound}; integer value defaults to 5, result is boolean and no Tool is called. This note tests original retention, not actual human semantic judgment."
        ),
    }
}

async fn wait_source(runtime: &RebornRuntime, id: Uuid) {
    tokio::time::timeout(WATCHDOG, async {
        loop {
            let view = product_api(runtime)
                .get_component_review_submission(caller(runtime), &id.to_string())
                .await
                .unwrap();
            if matches!(
                view.work.as_ref().map(|w| &w.status),
                Some(ReviewWorkStatus::StructuralObservationsConfirmed)
            ) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("actual successor Source must confirm before its plan");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_original_pure_upgrades_preserve_live_and_approved_originals() {
    use brassclaw_pg::test_support::{AckBoundary, AckCutRule, AckCutTransport};
    use secrecy::ExposeSecret;
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let runtime = start(&rig, home.path()).await;
    let api = product_api(&runtime);
    let mut originals: Vec<Original> = Vec::new();
    for action in [
        ComponentReviewDecision::Approve,
        ComponentReviewDecision::Reject,
    ] {
        let (first, component, plan) = queued(&runtime, "matching").await;
        qualify(&runtime, first, plan).await;
        let first_request =
            decision_request(&runtime, first, ComponentReviewDecision::Approve, 5).await;
        let first_receipt = api
            .decide_component_review(caller(&runtime), &first.to_string(), first_request, None)
            .await
            .unwrap();
        assert_verified_original(&runtime, first, &first_receipt).await;
        let mut client = rig.pool.get().await.unwrap();
        let tx = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .unwrap();
        let original = brassclaw_skills::review_submission_store::PgReviewSubmissionStore::read_in_transaction(&tx, first).await.unwrap().unwrap();
        let mut candidate: Value = serde_json::from_str(
            original.snapshot.revisions()[&component]
                .draft()
                .exact_bytes(),
        )
        .unwrap();
        let old_body = candidate["document"]["content"]
            .as_str()
            .unwrap()
            .to_owned();
        let new_body = "def inclusive(inputs):\n    return inputs['value'] <= 6\n";
        candidate["document"]["content"] = json!(new_body);
        let base = ComponentRevisionSelection {
            uuid: component.to_string(),
            class_code: 22,
            version: original.candidate.version,
            checksum: hex::encode(original.candidate.checksum),
        };
        tx.commit().await.unwrap();
        drop(client);
        let successor = Uuid::new_v4();
        let request = SubmitComponentReviewRequest {
            queue_ids: vec![],
            create_queue_project: Some("pure-phase".into()),
            submission_id: successor.to_string(),
            candidate_bytes: candidate.to_string(),
            expected_previous_version: Some(base.version),
            base: Some(base),
            dependencies: vec![],
            function_partner: None,
        };
        // All failed authoring attempts must leave the live row and allocation
        // intact, without a residual queue or an acknowledged original.
        for mode in [
            "missing-head",
            "foreign-project",
            "unsupported-projection",
            "system-label",
        ] {
            let mut wrong = request.clone();
            wrong.submission_id = Uuid::new_v4().to_string();
            match mode {
                "missing-head" => wrong.expected_previous_version = None,
                "foreign-project" => wrong.create_queue_project = Some("foreign".into()),
                "unsupported-projection" => {
                    let mut changed = candidate.clone();
                    changed["document"]["consumer_tags"] =
                        json!(["02:orchestrator", "05:validator"]);
                    wrong.candidate_bytes = changed.to_string();
                }
                "system-label" => {
                    let mut changed = candidate.clone();
                    changed["document"]["source"] = json!("system");
                    wrong.candidate_bytes = changed.to_string();
                }
                _ => unreachable!(),
            }
            assert!(
                api.submit_component_review(caller(&runtime), wrong, None)
                    .await
                    .is_err(),
                "{mode}"
            );
            let row = rig.pool.get().await.unwrap().query_one("SELECT c.content,c.validation_status,h.last_version,(SELECT count(*) FROM reborn_validation_queue WHERE component_id=c.id) FROM reborn_python_code c JOIN reborn_component_revision_heads h ON h.component_id=c.id WHERE c.id=$1", &[&component]).await.unwrap();
            assert_eq!(row.get::<_, String>(0), old_body);
            assert_eq!(row.get::<_, String>(1), "validated");
            assert_eq!(row.get::<_, i64>(2), 1);
            assert_eq!(row.get::<_, i64>(3), 0);
        }
        // Cut the actual authoring COMMIT acknowledgement after retaining the
        // original queue request. Recovery must read that same original, not
        // allocate or queue a second successor.
        let wire = AckCutTransport::start(
            rig.url.expose_secret(),
            vec![AckCutRule::after_bind(
                1,
                vec![successor.as_bytes().to_vec(), b"create_queue".to_vec()],
                vec![],
                AckBoundary::Commit,
            )],
        )
        .await
        .unwrap();
        let wire_api = with_pool(&runtime, wire.pool.clone());
        wire.arm(1).unwrap();
        let submitted = wire_api
            .submit_component_review(caller(&runtime), request.clone(), None)
            .await;
        assert_eq!(wire.cut_count(), 1);
        drop(wire_api);
        wire.shutdown().await.unwrap();
        let submitted = submitted.unwrap();
        assert_eq!(submitted.candidate.version, 2);
        let row = rig.pool.get().await.unwrap().query_one("SELECT c.content,c.validation_status,q.proposed_payload,q.state FROM reborn_python_code c JOIN reborn_validation_queue q ON q.component_id=c.id WHERE c.id=$1", &[&component]).await.unwrap();
        assert_eq!(row.get::<_, String>(0), old_body);
        assert_eq!(row.get::<_, String>(1), "validated");
        assert_eq!(row.get::<_, Value>(2)["content"], new_body);
        assert_eq!(row.get::<_, i16>(3), 1);
        wait_source(&runtime, successor).await;
        let premature = decision_request(&runtime, successor, action, 6).await;
        assert!(
            api.decide_component_review(caller(&runtime), &successor.to_string(), premature, None)
                .await
                .is_err(),
            "a successor's Source cannot replace its own full Q1"
        );
        let mut plan = request_for(&runtime, successor, new_body).await;
        let cases = plan.exports.get_mut("inclusive").unwrap();
        for (value, expected) in [(6, true), (7, false)] {
            cases.push(PureBehaviorCase {
                categories: vec!["valid".into(), "boundary".into()],
                explanation: format!("Successor's actual inclusive boundary: {value}"),
                inputs: json!({"value":value}),
                expected: json!({"kind":"return","value":expected}),
            });
        }
        qualify(&runtime, successor, plan).await;
        let request_q2 = decision_request(&runtime, successor, action, 6).await;
        let before = actual_counts(&runtime).await;
        if action == ComponentReviewDecision::Approve {
            // Genuine apply failure rolls the new human/own rows back too.
            rig.pool.get().await.unwrap().batch_execute(&format!("ALTER TABLE reborn_python_code ADD CONSTRAINT refuse_successor_fixture CHECK(id<>'{component}'::uuid OR content NOT LIKE '%<= 6%') NOT VALID")).await.unwrap();
            assert!(
                api.decide_component_review(
                    caller(&runtime),
                    &successor.to_string(),
                    request_q2.clone(),
                    None
                )
                .await
                .is_err()
            );
            let row=rig.pool.get().await.unwrap().query_one("SELECT c.content,q.state,(SELECT count(*) FROM reborn_component_human_decisions WHERE submission_id=$2) FROM reborn_python_code c JOIN reborn_validation_queue q ON q.component_id=c.id WHERE c.id=$1", &[&component,&successor]).await.unwrap();
            assert_eq!(row.get::<_, String>(0), old_body);
            assert_eq!(row.get::<_, i16>(1), 2);
            assert_eq!(row.get::<_, i64>(2), 0);
            rig.pool
                .get()
                .await
                .unwrap()
                .batch_execute(
                    "ALTER TABLE reborn_python_code DROP CONSTRAINT refuse_successor_fixture",
                )
                .await
                .unwrap();
        }
        let wire = AckCutTransport::start(
            rig.url.expose_secret(),
            vec![AckCutRule::after_bind(
                1,
                vec![
                    Uuid::parse_str(&request_q2.decision_id)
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
        let wire_api = with_pool(&runtime, wire.pool.clone());
        wire.arm(1).unwrap();
        let accepted = wire_api
            .decide_component_review(
                caller(&runtime),
                &successor.to_string(),
                request_q2.clone(),
                None,
            )
            .await;
        assert_eq!(wire.cut_count(), 1);
        drop(wire_api);
        wire.shutdown().await.unwrap();
        let accepted = accepted.unwrap();
        assert_eq!(
            accepted.approval_id.is_some(),
            action == ComponentReviewDecision::Approve
        );
        assert_verified_original(&runtime, first, &first_receipt).await;
        assert_verified_original(&runtime, successor, &accepted).await;
        let row=rig.pool.get().await.unwrap().query_one("SELECT c.content,c.validation_status,(SELECT state FROM reborn_validation_queue WHERE component_id=c.id),(SELECT counter FROM reborn_validation_queue WHERE component_id=c.id) FROM reborn_python_code c WHERE c.id=$1", &[&component]).await.unwrap();
        assert_eq!(
            row.get::<_, String>(0),
            if action == ComponentReviewDecision::Approve {
                new_body
            } else {
                &old_body
            }
        );
        assert_eq!(row.get::<_, String>(1), "validated");
        assert_eq!(
            row.get::<_, Option<i16>>(2),
            if action == ComponentReviewDecision::Approve {
                None
            } else {
                Some(3)
            }
        );
        assert_eq!(
            row.get::<_, Option<i32>>(3),
            if action == ComponentReviewDecision::Approve {
                None
            } else {
                Some(1)
            }
        );
        let retry = api
            .submit_component_review(caller(&runtime), request.clone(), None)
            .await
            .unwrap();
        assert_eq!(retry.candidate.version, 2);
        let retry = api
            .decide_component_review(caller(&runtime), &successor.to_string(), request_q2, None)
            .await
            .unwrap();
        assert_eq!(
            serde_json::to_value(&retry).unwrap(),
            serde_json::to_value(&accepted).unwrap()
        );
        assert_eq!(
            actual_counts(&runtime).await,
            before,
            "upgrade retry/readback never re-executes Q1/Cases"
        );
        originals.push((first, first_receipt, None));
        originals.push((successor, accepted, Some(request)));
    }
    assert_original_batch(&runtime, &originals).await;
    let before = actual_counts(&runtime).await;
    runtime.shutdown().await.unwrap();
    drop(api);
    let runtime = start(&rig, home.path()).await;
    assert_original_batch(&runtime, &originals).await;
    for (id, receipt, request) in originals {
        assert_verified_original(&runtime, id, &receipt).await;
        if let Some(request) = request {
            let restored = product_api(&runtime)
                .submit_component_review(caller(&runtime), request, None)
                .await
                .unwrap();
            assert_eq!(restored.candidate.version, 2);
        }
    }
    assert_eq!(actual_counts(&runtime).await, before);
    runtime.shutdown().await.unwrap();
}
