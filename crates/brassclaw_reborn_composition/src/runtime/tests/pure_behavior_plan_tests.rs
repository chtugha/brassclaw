//! Actual operator facade -> immutable plan -> existing Case Work/native/Factory
//! settlement. A complete case comparison still grants no Q1/Q2/approval.
use super::*;
#[path = "pure_q1_phase_tests.rs"]
mod q1_phase;
use brassclaw_product_workflow::{PureBehaviorCase, SubmitPureBehaviorPlanRequest};
use std::{collections::BTreeMap, sync::Arc};

fn candidate(id: Uuid) -> String {
    crate::bootstrap_validator_approval::original_pure_fixture_candidate(id)
        .unwrap()
        .exact_bytes()
        .to_owned()
}
async fn request(runtime: &RebornRuntime, submission: Uuid) -> SubmitPureBehaviorPlanRequest {
    request_for(
        runtime,
        submission,
        "def inclusive(inputs):\n    return inputs['value'] <= 5\n",
    )
    .await
}
async fn request_for(
    runtime: &RebornRuntime,
    submission: Uuid,
    expected_source: &str,
) -> SubmitPureBehaviorPlanRequest {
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
        expected_source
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
async fn native_original_pure_checking_workflow_authenticates_cases_and_restores_without_replay() {
    use tokio_postgres::IsolationLevel;
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let runtime = start(&rig, home.path()).await;
    let api = product_api(&runtime);
    let mut originals = Vec::new();
    let mut candidates = Vec::new();
    for key in [
        "matching",
        "wrong-expectation",
        "missing-valid-category",
        "two-exports",
        "missing-export",
    ] {
        let component = Uuid::new_v4();
        let fixture = crate::bootstrap_validator_approval::original_pure_fixture_candidate_for(
            key, component,
        )
        .unwrap();
        let (submission, _) =
            original_source_bytes(&runtime, component, fixture.exact_bytes().to_owned()).await;
        candidates.push(component);
        let mut planned = request_for(
            &runtime,
            submission,
            fixture.document()["content"].as_str().unwrap(),
        )
        .await;
        let valid = &mut planned.exports.get_mut("inclusive").unwrap()[0];
        if key == "wrong-expectation" {
            valid.expected = json!({"kind":"return","value":false});
        }
        if key == "missing-valid-category" {
            valid.categories = vec!["boundary".into()];
        }
        if key == "two-exports" {
            let mut other = planned.exports["inclusive"].clone();
            other[0].expected = json!({"kind":"return","value":false});
            planned.exports.insert("above".into(), other);
        }
        let view = api
            .submit_pure_behavior_plan(caller(&runtime), planned, None)
            .await
            .unwrap();
        let mut waiters = Vec::new();
        for case in &view.cases {
            // Refused inputs never create candidate Work.
            if !case.binding_rejected {
                let case = Uuid::parse_str(&case.case_id).unwrap();
                waiters.push(
                    runtime
                        .monty_test_controls
                        .0
                        .private_completion_waiter(TurnRunId::from_uuid(case))
                        .unwrap(),
                );
            }
        }
        api.admit_pure_behavior_plan_cases(caller(&runtime), &view.plan_id)
            .await
            .unwrap();
        for waiter in waiters {
            tokio::time::timeout(WATCHDOG, waiter.wait())
                .await
                .unwrap()
                .unwrap();
        }
        let plan_id = Uuid::parse_str(&view.plan_id).unwrap();
        let input = tokio::time::timeout(WATCHDOG, async {
            loop {
                if let Some(input) = runtime
                    .installed_catalogue
                    .original_pure_behavior_inputs(plan_id)
                    .await
                    .unwrap()
                {
                    break input;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        originals.push((key.to_owned(), Arc::new(input)));
    }
    let catalogue = &runtime.installed_catalogue;
    let base = crate::bootstrap_validator_approval::SessionInput {
        pool: rig.pool.clone(),
        worker: catalogue.worker_image.clone(),
        root: catalogue.root_definition.clone(),
        executor: catalogue.startup_executor.clone(),
        preparation: catalogue.capture_task_preparation().await.unwrap(),
        storage: catalogue.resource_store_settings.clone(),
        application_checksum: hex::encode(catalogue._image.checksum()),
    };
    let count = || async {
        rig.pool
            .get()
            .await
            .unwrap()
            .query_one("SELECT count(*) FROM brassclaw_monty_task_admissions", &[])
            .await
            .unwrap()
            .get::<_, i64>(0)
    };
    let before = count().await;
    let proof = catalogue
        .behavior_checkers
        .qualify_original_cases(
            base.clone(),
            &catalogue.checker_prerequisites,
            originals.clone(),
        )
        .await
        .unwrap();
    let after = count().await;
    let profile = proof.profile().retained();
    let descriptor: Value = serde_json::from_str(profile.descriptor()).unwrap();
    assert_eq!(descriptor["format"], "pure-q1-checking-profile/1");
    assert_eq!(descriptor["literal_origin"], "provisioning");
    assert_eq!(descriptor["original_origin"], "native-development");
    assert_eq!(descriptor["original_workflow"].as_array().unwrap().len(), 5);
    assert!(
        !descriptor["checking_functions"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let limits = crate::pg_review_admission_source::validator_input_limits(&base.preparation);
    crate::bootstrap_validator_approval::require_pure_profile_wire(profile.descriptor(), limits)
        .unwrap();
    for key in [
        "checking_functions",
        "literal_workflow",
        "original_workflow",
    ] {
        let mut changed = descriptor.clone();
        changed[key] = json!([]);
        assert!(
            crate::bootstrap_validator_approval::require_pure_profile_wire(
                &changed.to_string(),
                limits
            )
            .is_err()
        );
    }
    let mut changed = descriptor.clone();
    changed["contract_bytes"] = json!("Source-only is not full checking");
    assert!(
        crate::bootstrap_validator_approval::require_pure_profile_wire(
            &changed.to_string(),
            limits
        )
        .is_err()
    );
    let program = profile.program();
    let selection = program.inputs().instruction().retained_selection().unwrap();
    assert!(
        profile
            .matches(selection.exact_bytes(), &catalogue.worker_image)
            .unwrap()
    );
    assert!(
        !profile
            .matches("different retained selection", &catalogue.worker_image)
            .unwrap()
    );
    assert_eq!(
        after,
        before + 5,
        "only five actual fixed checking workflows were admitted; no candidate Case replays"
    );
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    for (_, input) in &originals {
        input.verify(&tx).await.unwrap();
    }
    proof
        .verify_in_transaction(
            &tx,
            &catalogue.checker_prerequisites,
            &catalogue.behavior_checkers,
        )
        .await
        .unwrap();
    assert_eq!(
        tx.query_one(
            "SELECT count(*) FROM reborn_pure_component_approvals WHERE root_id=ANY($1)",
            &[&candidates]
        )
        .await
        .unwrap()
        .get::<_, i64>(0),
        0,
        "actual checking fixture execution grants no candidate approval"
    );
    tx.commit().await.unwrap();
    drop(client);
    let mut swapped = originals.clone();
    let first = swapped[0].1.clone();
    swapped[0].1 = swapped[1].1.clone();
    swapped[1].1 = first;
    assert!(
        catalogue
            .behavior_checkers
            .qualify_original_cases(base.clone(), &catalogue.checker_prerequisites, swapped)
            .await
            .is_err(),
        "an authenticated different plan cannot supply the controlled fixture's expected inputs"
    );
    assert_eq!(count().await, after);
    let profile_ref = profile.reference();
    let profile_bytes = profile.descriptor().to_owned();
    let restored = catalogue
        .behavior_checkers
        .qualify_original_cases(base, &catalogue.checker_prerequisites, originals.clone())
        .await
        .unwrap();
    assert_eq!(
        count().await,
        after,
        "original checking qualification restores without reexecution"
    );
    assert_eq!(restored.profile().retained().reference(), profile_ref);
    assert_eq!(restored.profile().retained().descriptor(), profile_bytes);
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    restored
        .verify_in_transaction(
            &tx,
            &catalogue.checker_prerequisites,
            &catalogue.behavior_checkers,
        )
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let tx = client
        .build_transaction()
        .read_only(true)
        .start()
        .await
        .unwrap();
    assert!(
        originals[0].1.verify(&tx).await.is_err(),
        "original verification requires one coherent snapshot"
    );
    tx.commit().await.unwrap();
    drop(client);
    runtime.shutdown().await.unwrap();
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
    let plan_id = Uuid::parse_str(&view.plan_id).unwrap();
    assert!(
        runtime
            .installed_catalogue
            .original_pure_behavior_inputs(plan_id)
            .await
            .unwrap()
            .is_none(),
        "pending original cases cannot create complete inputs"
    );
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
    let original_inputs = runtime
        .installed_catalogue
        .original_pure_behavior_inputs(plan_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        original_inputs.inputs()["original_plan_json"],
        settled.plan_bytes
    );
    assert_eq!(
        original_inputs.inputs()["plan_json"],
        comparison_inputs["plan_json"]
    );
    assert_eq!(
        original_inputs.inputs()["observations_json"],
        comparison_inputs["observations_json"]
    );
    let original_references: Value = serde_json::from_str(original_inputs.references()).unwrap();
    assert_eq!(
        original_references["format"],
        "complete-original-pure-case-set/1"
    );
    assert_eq!(original_references["plan"]["id"], json!(plan_id));
    assert_eq!(
        original_references["plan"]["checksum"],
        settled.plan_checksum
    );
    assert_eq!(original_references["cases"].as_array().unwrap().len(), 1);
    assert_eq!(original_references["cases"][0]["id"], json!(valid));
    let client = rig.pool.get().await.unwrap();
    let pins = client.query_one(
        "SELECT c.checksum,s.checksum FROM reborn_original_pure_cases c JOIN reborn_original_pure_case_settlements s USING(case_id) WHERE c.case_id=$1",
        &[&valid],
    ).await.unwrap();
    assert_eq!(
        original_references["cases"][0]["original_checksum"],
        hex::encode(pins.get::<_, Vec<u8>>(0))
    );
    assert_eq!(
        original_references["cases"][0]["settlement_checksum"],
        hex::encode(pins.get::<_, Vec<u8>>(1))
    );
    assert_eq!(
        original_references["source_delivery"],
        serde_json::to_value(original_inputs.source().delivery_reference()).unwrap()
    );
    assert_eq!(
        original_references["source_confirmation"],
        serde_json::to_value(original_inputs.source().confirmation_reference()).unwrap()
    );
    drop(client);
    let inspected =
        crate::validator_component_tests::pure_behavior_workflow::inspected_program().await;
    let phase_bytes = brassclaw_engine::memory::retained_validator::RetainedValidatorCoverage::phase_preparation_bytes(
        original_inputs.source().subject(), &inspected, original_inputs.plan().preparation().original(),
    ).unwrap();
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
        .start()
        .await
        .unwrap();
    use brassclaw_skills::review_submission_store::selection::{self, ReviewSelectionPhase};
    selection::retain_phase_in_transaction(
        &tx,
        ReviewSelectionPhase::Q1,
        &phase_bytes,
        original_inputs.plan().preparation().original(),
    )
    .await
    .unwrap();
    let saved = selection::read_phase_in_transaction(
        &tx,
        submission,
        ReviewSelectionPhase::Q1,
        brassclaw_skills::component_revision::REVISION_LIMITS,
    )
    .await
    .unwrap()
    .unwrap();
    assert!(
        saved.source_qualification().is_none(),
        "a passive preparation is not qualification"
    );
    tx.commit().await.unwrap();
    drop(client);
    let checked = crate::validator_component_tests::pure_behavior_workflow::evaluate_original(
        inspected,
        &original_inputs,
        &saved,
    )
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
    let original_again = runtime
        .installed_catalogue
        .original_pure_behavior_inputs(plan_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(original_again.inputs(), original_inputs.inputs());
    assert_eq!(original_again.references(), original_inputs.references());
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
async fn native_original_behavior_inputs_bound_the_full_escaped_plan_carrier() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let runtime = start(&rig, home.path()).await;
    let component = Uuid::new_v4();
    let (submission, _) = original_source_bytes(&runtime, component, candidate(component)).await;
    let api = product_api(&runtime);
    let settings = runtime.webui_monty_settings_store();
    let current = settings.get("default", "default").await.unwrap();
    let mut limits = current.execution_limits;
    limits.max_value_bytes = 2 * 1024 * 1024;
    let update = serde_json::from_value(json!({
        "expected_revision":current.revision,"execution_limits":limits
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
    let captured = crate::pg_review_admission_source::validator_input_limits(&preparation);
    assert_eq!(captured.max_bytes, 2 * 1024 * 1024);
    let mut request = request(&runtime, submission).await;
    // The independently authored plan fits its own captured two-MiB envelope.
    // Escaping that original again in the four-string checking carrier does
    // not fit. Three-string operator comparison remains valid and unchanged.
    request.exports.get_mut("inclusive").unwrap()[0].explanation = "\"".repeat(600_000);
    let plan = api
        .submit_pure_behavior_plan(caller(&runtime), request.clone(), None)
        .await
        .unwrap();
    assert!(plan.plan_bytes.len() < captured.max_bytes);
    assert!(serde_json::to_string(&plan.plan_bytes).unwrap().len() > captured.max_bytes);
    let plan_id = Uuid::parse_str(&plan.plan_id).unwrap();
    let valid = Uuid::parse_str(&plan.cases[0].case_id).unwrap();
    let waiter = runtime
        .monty_test_controls
        .0
        .private_completion_waiter(TurnRunId::from_uuid(valid))
        .unwrap();
    api.admit_pure_behavior_plan_cases(caller(&runtime), &plan.plan_id)
        .await
        .unwrap();
    tokio::time::timeout(WATCHDOG, waiter.wait())
        .await
        .unwrap()
        .unwrap();
    let settled = tokio::time::timeout(WATCHDOG, async {
        loop {
            let view = api
                .get_pure_behavior_plan(caller(&runtime), &plan.plan_id)
                .await
                .unwrap();
            if view.comparison_inputs.is_some() {
                break view;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert_eq!(settled.plan_bytes, plan.plan_bytes);
    assert!(
        runtime
            .installed_catalogue
            .original_pure_behavior_inputs(plan_id)
            .await
            .is_err()
    );
    assert_eq!(
        api.submit_pure_behavior_plan(caller(&runtime), request, None)
            .await
            .unwrap()
            .plan_bytes,
        plan.plan_bytes
    );
    let client = rig.pool.get().await.unwrap();
    let invocations: i64 = client
        .query_one(
            "SELECT count(*) FROM brassclaw_monty_tool_invocations WHERE run_id=$1",
            &[&valid],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        invocations, 1,
        "carrier refusal never replays the original case"
    );
    let approvals: i64 = client
        .query_one(
            "SELECT count(*) FROM reborn_pure_component_approvals WHERE root_id=$1",
            &[&component],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(approvals, 0);
    let phase: i64 = client.query_one(
        "SELECT count(*) FROM reborn_component_validator_selections WHERE submission_id=$1 AND phase='q1'",
        &[&submission],
    ).await.unwrap().get(0);
    assert_eq!(
        phase, 0,
        "capacity refusal supplies no phase preparation or verdict"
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
