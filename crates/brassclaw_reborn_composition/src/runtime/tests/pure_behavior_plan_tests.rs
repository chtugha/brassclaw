//! Actual operator facade -> immutable plan -> existing Case Work/native/Factory
//! settlement. A complete case comparison still grants no Q1/Q2/approval.
use super::*;
use brassclaw_product_workflow::{PureBehaviorCase, SubmitPureBehaviorPlanRequest};
use std::collections::BTreeMap;

fn candidate(id: Uuid) -> String {
    json!({"format":"component-revision/1","uuid":id,"class_code":22,"dependencies":[],"association":null,
        "document":{"name":"Planned original boundary","description":"Return whether value is at most five",
        "content":"def inclusive(inputs):\n    return inputs['value'] <= 5\n",
        "input_contract":{"value":{"type":"integer","required":false,"default":5,"checks":[]}},
        "result_contract":{"type":"boolean"},"includes":[],"dependency_registry":null,
        "preload":{"format":"python-preload/2","exports":{"inclusive":{"symbol":"inclusive","parameters":["inputs"],"mapping":true}},
        "private_functions":{},"constants":[],"imports":[],"dependencies":[],"default_export":"inclusive"}}}).to_string()
}
async fn request(runtime: &RebornRuntime, submission: Uuid) -> SubmitPureBehaviorPlanRequest {
    let view = product_api(runtime)
        .prepare_pure_behavior_plan(caller(runtime), &submission.to_string())
        .await
        .unwrap();
    assert_eq!(view.submission_id, submission.to_string());
    assert_eq!(
        hex::encode(crate::private_work_definition::checksum(
            &view.source_view_bytes
        )),
        view.source_view_checksum
    );
    let source: Value = serde_json::from_str(&view.source_view_bytes).unwrap();
    assert_eq!(
        source["subject"]["candidate"]["revision"]["document"]["content"],
        "def inclusive(inputs):\n    return inputs['value'] <= 5\n"
    );
    SubmitPureBehaviorPlanRequest {
        plan_id: Uuid::new_v4().to_string(),
        submission_id: submission.to_string(),
        source_view_checksum: view.source_view_checksum,
        exports: BTreeMap::from([(
            "inclusive".into(),
            vec![
                PureBehaviorCase {
                    categories: vec!["valid".into(), "boundary".into()],
                    explanation:
                        "Missing value uses the declared default at the inclusive boundary".into(),
                    inputs: json!({}),
                    expected: json!({"kind":"return","value":true}),
                },
                PureBehaviorCase {
                    categories: vec!["invalid".into()],
                    explanation: "Explicit null is invalid and must not receive the default".into(),
                    inputs: json!({"value":null}),
                    expected: json!({"kind":"input_rejection"}),
                },
            ],
        )]),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_original_behavior_plan_binds_operator_view_and_real_settled_cases() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let runtime = start(&rig, home.path()).await;
    let revision_store = brassclaw_skills::revision_store::PgComponentRevisionStore::new(
        runtime.installed_catalogue.pool.clone(),
    );
    let mut checking_ids = Vec::new();
    for draft in brassclaw_skills::validator_components::pure_behavior_workflow_drafts().unwrap() {
        let retained = revision_store.read_revision(draft.uuid(), 1).await.unwrap();
        assert_eq!(
            retained.draft().exact_bytes(),
            draft.exact_bytes(),
            "ordinary runtime retained the exact private checking definitions"
        );
        checking_ids.push(draft.uuid());
    }
    let private_approvals: i64 = rig
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT count(*) FROM reborn_pure_component_approvals WHERE root_id=ANY($1)",
            &[&checking_ids],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        private_approvals, 0,
        "retaining private checking drafts creates no approval"
    );
    let component = Uuid::new_v4();
    let (submission, _) = original_source_bytes(&runtime, component, candidate(component)).await;
    let api = product_api(&runtime);
    let request = request(&runtime, submission).await;
    let before: i64 = rig
        .pool
        .get()
        .await
        .unwrap()
        .query_one("SELECT count(*) FROM reborn_pure_component_approvals", &[])
        .await
        .unwrap()
        .get(0);
    let view = api
        .submit_pure_behavior_plan(caller(&runtime), request.clone(), None)
        .await
        .unwrap();
    assert!(view.comparison_inputs.is_none());
    assert_eq!(view.cases.len(), 2);
    assert!(view.cases.iter().all(|c| !c.admitted && !c.settled));
    assert!(!view.cases[0].binding_rejected);
    assert!(view.cases[1].binding_rejected);
    let original: Value = serde_json::from_str(&view.plan_bytes).unwrap();
    assert_eq!(original["reviewer"], caller(&runtime).user_id.to_string());
    assert_eq!(original["cases"][0]["inputs"], json!({}));
    assert_eq!(original["cases"][0]["bound_inputs"], json!({"value":5}));
    assert_eq!(original["cases"][1]["bound_inputs"], Value::Null);
    let mut changed = request.clone();
    changed.exports.get_mut("inclusive").unwrap()[0].expected =
        json!({"kind":"return","value":false});
    assert!(
        api.submit_pure_behavior_plan(caller(&runtime), changed, None)
            .await
            .is_err()
    );
    let mut other = caller(&runtime);
    other.user_id = brassclaw_host_api::UserId::new("another-reviewer").unwrap();
    assert!(
        api.submit_pure_behavior_plan(other, request.clone(), None)
            .await
            .is_err()
    );
    let mut wrong_scope = caller(&runtime);
    wrong_scope.tenant_id = brassclaw_host_api::TenantId::new("foreign").unwrap();
    assert!(
        api.get_pure_behavior_plan(wrong_scope, &view.plan_id)
            .await
            .is_err()
    );
    let rejected = Uuid::parse_str(&view.cases[1].case_id).unwrap();
    assert!(
        submit_case(
            &runtime,
            rejected,
            submission,
            "inclusive",
            &json!({"value":null})
        )
        .await
        .is_err()
    );
    let valid = Uuid::parse_str(&view.cases[0].case_id).unwrap();
    let waiter = runtime
        .monty_test_controls
        .0
        .private_completion_waiter(TurnRunId::from_uuid(valid))
        .unwrap();
    api.admit_pure_behavior_plan_cases(caller(&runtime), &view.plan_id)
        .await
        .unwrap();
    tokio::time::timeout(WATCHDOG, waiter.wait())
        .await
        .unwrap()
        .unwrap();
    let settled = tokio::time::timeout(WATCHDOG, async {
        loop {
            let current = api
                .get_pure_behavior_plan(caller(&runtime), &view.plan_id)
                .await
                .unwrap();
            if current.comparison_inputs.is_some() {
                break current;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert_eq!(settled.plan_bytes, view.plan_bytes);
    assert_eq!(settled.plan_checksum, view.plan_checksum);
    assert!(settled.cases[0].admitted && settled.cases[0].settled);
    assert!(!settled.cases[1].admitted && !settled.cases[1].settled);
    let comparison_inputs = settled.comparison_inputs.unwrap();
    let compared =
        crate::validator_pure_behavior_tests::evaluate(vec![comparison_inputs.clone()]).await;
    assert_eq!(
        compared,
        vec![json!({"rule_id":"python_pure_behavior_comparison","ok":true,"errors":[]})]
    );
    let mut original_inputs = comparison_inputs;
    original_inputs
        .as_object_mut()
        .unwrap()
        .insert("original_plan_json".into(), json!(settled.plan_bytes));
    let checked =
        crate::validator_component_tests::pure_behavior_workflow::evaluate(vec![original_inputs])
            .await;
    assert_eq!(checked.len(), 1);
    let results = checked.into_iter().next().unwrap().unwrap();
    assert_eq!(results["0:1"]["ok"], true);
    assert_eq!(results["0:2"]["ok"], true);
    assert_eq!(results["0:4"]["pass"], true);
    // The full selected checking graph consumes genuine originals as data.
    // Neither it nor its fixture observation is a full-Q1/approval writer.
    // Narrow today's acknowledged data policy below the original plan carrier.
    // Historical retry/readback must keep its original capture and observations.
    let settings = runtime.webui_monty_settings_store();
    let current = settings.get("default", "default").await.unwrap();
    let mut limits = current.execution_limits;
    limits.max_value_bytes = 1024;
    assert!(view.plan_bytes.len() > 1024);
    let update = serde_json::from_value(
        json!({"expected_revision":current.revision,"execution_limits":limits}),
    )
    .unwrap();
    settings
        .upsert("default", "default", &update)
        .await
        .unwrap();
    // Admission and exact retries never repeat the successful child.
    assert_eq!(
        api.submit_pure_behavior_plan(caller(&runtime), request, None)
            .await
            .unwrap()
            .plan_bytes,
        view.plan_bytes
    );
    assert_eq!(
        api.admit_pure_behavior_plan_cases(caller(&runtime), &view.plan_id)
            .await
            .unwrap()
            .plan_bytes,
        view.plan_bytes
    );
    let client = rig.pool.get().await.unwrap();
    assert_eq!(
        client
            .query_one(
                "SELECT count(*) FROM brassclaw_monty_tool_invocations WHERE run_id=$1",
                &[&valid]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
    assert_eq!(
        client
            .query_one(
                "SELECT count(*) FROM brassclaw_monty_tool_invocations WHERE run_id=$1",
                &[&rejected]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
    assert_eq!(
        client
            .query_one(
                "SELECT count(*) FROM brassclaw_turns WHERE work_id=$1",
                &[&rejected]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
    assert_eq!(
        client
            .query_one("SELECT count(*) FROM reborn_pure_component_approvals", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        before
    );
    drop(client);
    runtime.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_original_behavior_plan_refuses_borrowed_cases_and_conflicting_plans() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let runtime = start(&rig, home.path()).await;
    let component = Uuid::new_v4();
    let (submission, _) = original_source_bytes(&runtime, component, candidate(component)).await;
    let api = product_api(&runtime);
    let mut request = request(&runtime, submission).await;
    let plan = Uuid::parse_str(&request.plan_id).unwrap();
    let key = serde_json::to_string(&json!(["pure-behavior-plan-case/1", "inclusive", 0])).unwrap();
    let existing = Uuid::new_v5(&plan, key.as_bytes());
    one_case_with_inputs(&runtime, submission, "inclusive", json!({}), existing).await;
    assert!(
        api.submit_pure_behavior_plan(caller(&runtime), request.clone(), None)
            .await
            .is_err()
    );
    assert_eq!(
        rig.pool
            .get()
            .await
            .unwrap()
            .query_one(
                "SELECT count(*) FROM reborn_pure_behavior_plans WHERE plan_id=$1",
                &[&plan]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
    request.plan_id = Uuid::new_v4().to_string();
    let mut wrong_view = request.clone();
    wrong_view.source_view_checksum = "0".repeat(64);
    assert!(
        api.submit_pure_behavior_plan(caller(&runtime), wrong_view, None)
            .await
            .is_err()
    );
    let mut conflict = request.clone();
    conflict.exports.get_mut("inclusive").unwrap()[0].expected =
        json!({"kind":"return","value":false});
    let (a, b) = tokio::join!(
        api.submit_pure_behavior_plan(caller(&runtime), request.clone(), None),
        api.submit_pure_behavior_plan(caller(&runtime), conflict.clone(), None)
    );
    assert_ne!(
        a.is_ok(),
        b.is_ok(),
        "exactly one original expectation set must win"
    );
    let winner = if let Ok(view) = a { view } else { b.unwrap() };
    assert_eq!(
        api.get_pure_behavior_plan(caller(&runtime), &winner.plan_id)
            .await
            .unwrap()
            .plan_bytes,
        winner.plan_bytes
    );
    let mut second = request.clone();
    second.plan_id = Uuid::new_v4().to_string();
    assert!(
        api.submit_pure_behavior_plan(caller(&runtime), second, None)
            .await
            .is_err()
    );
    let mut client = rig.pool.get().await.unwrap();
    let tx = client.transaction().await.unwrap();
    assert!(
        tx.execute(
            "UPDATE reborn_pure_behavior_plans SET reviewer='forged' WHERE plan_id=$1",
            &[&Uuid::parse_str(&winner.plan_id).unwrap()]
        )
        .await
        .is_err()
    );
    tx.rollback().await.unwrap();
    drop(client);
    runtime.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_original_behavior_plan_capacity_refusal_never_becomes_invalid_input_evidence() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let runtime = start(&rig, home.path()).await;
    let component = Uuid::new_v4();
    let mut revision: Value = serde_json::from_str(&candidate(component)).unwrap();
    revision["document"]["input_contract"]["padding"] = json!({
        "type":"list","required":false,"default":vec![0;256],
        "items":{"type":"integer"},"checks":[]
    });
    let (submission, _) = original_source_bytes(&runtime, component, revision.to_string()).await;
    let api = product_api(&runtime);
    let request = request(&runtime, submission).await;
    let settings = runtime.webui_monty_settings_store();
    let before = settings.get("default", "default").await.unwrap();
    let original_limits = before.execution_limits;
    let mut narrower = original_limits;
    narrower.max_value_nodes = 128;
    let update = serde_json::from_value(json!({
        "expected_revision":before.revision,"execution_limits":narrower
    }))
    .unwrap();
    settings
        .upsert("default", "default", &update)
        .await
        .unwrap();
    let preparation = runtime
        .installed_catalogue
        .capture_task_preparation()
        .await
        .unwrap();
    let limits = crate::pg_review_admission_source::validator_input_limits(&preparation);
    // The full submitted envelope fits. Materializing a schema's declared
    // default exceeds the captured node budget: this is a technical refusal.
    let envelope = serde_json::to_string(&request).unwrap();
    brassclaw_skills::value_contract::strict_json(&envelope, limits).unwrap();
    let mut oversized = request.clone();
    oversized.exports.get_mut("inclusive").unwrap()[0].inputs = json!({"value":vec![0;1024]});
    assert!(
        brassclaw_skills::value_contract::strict_json(
            &serde_json::to_string(&oversized).unwrap(),
            limits
        )
        .is_err()
    );
    for refused in [oversized, request.clone()] {
        assert!(
            api.submit_pure_behavior_plan(caller(&runtime), refused, None)
                .await
                .is_err()
        );
    }
    // A lower captured depth must reject both recursive input and expectation
    // through the direct facade, before metadata/case evidence can be retained.
    let current = settings.get("default", "default").await.unwrap();
    let mut shallow = original_limits;
    shallow.max_value_depth = 8;
    let update = serde_json::from_value(json!({
        "expected_revision":current.revision,"execution_limits":shallow
    }))
    .unwrap();
    settings
        .upsert("default", "default", &update)
        .await
        .unwrap();
    let nested = (0..16).fold(Value::Null, |value, _| json!([value]));
    for expectation in [false, true] {
        let mut deep = request.clone();
        let entry = &mut deep.exports.get_mut("inclusive").unwrap()[0];
        if expectation {
            entry.expected = nested.clone();
        } else {
            entry.inputs = json!({"value":nested});
        }
        assert!(
            api.submit_pure_behavior_plan(caller(&runtime), deep, None)
                .await
                .is_err()
        );
    }
    let id = Uuid::parse_str(&request.plan_id).unwrap();
    let client = rig.pool.get().await.unwrap();
    assert_eq!(
        client
            .query_one(
                "SELECT count(*) FROM reborn_pure_behavior_plans WHERE plan_id=$1",
                &[&id]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
    assert_eq!(
        client
            .query_one(
                "SELECT count(*) FROM reborn_original_pure_cases WHERE submission_id=$1",
                &[&submission]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
    drop(client);
    let current = settings.get("default", "default").await.unwrap();
    let update = serde_json::from_value(json!({
        "expected_revision":current.revision,"execution_limits":original_limits
    }))
    .unwrap();
    settings
        .upsert("default", "default", &update)
        .await
        .unwrap();
    // Neither failed submission retained false binding evidence or a Case.
    // With sufficient acknowledged resources, the same request binds normally.
    let accepted = api
        .submit_pure_behavior_plan(caller(&runtime), request, None)
        .await
        .unwrap();
    assert!(!accepted.cases[0].binding_rejected);
    assert!(accepted.cases[1].binding_rejected);
    assert!(accepted.cases.iter().all(|c| !c.admitted && !c.settled));
    let original: Value = serde_json::from_str(&accepted.plan_bytes).unwrap();
    assert_eq!(
        original["cases"][0]["bound_inputs"]["padding"]
            .as_array()
            .unwrap()
            .len(),
        256
    );
    runtime.shutdown().await.unwrap();
}
