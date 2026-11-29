//! Actual retained subjects, declared preload graph and native checking export.
//! These observations do not approve candidates or activate a class-23 route.
#![cfg(feature = "skills-db")]
use std::{collections::BTreeMap, sync::Arc};

use brassclaw_engine::{
    executor::{retained_recipe::RetainedProgram, retained_source::InspectedRetainedProgram},
    memory::{
        retained_inputs::prepare_retained_unbound_program,
        retained_instruction::{WorkflowClass, compile_retained_recipe},
    },
};
use brassclaw_host_api::{
    MontyExecutionLimits,
    task_preparation::{PreparationOrigin, RetainedPreparation},
};
use brassclaw_monty_host::{
    process::installed_worker,
    utility::{self, UtilityLimits, UtilityOutput, UtilityRequest},
};
use brassclaw_skills::{
    component_revision::{ComponentRevisionDraft, REVISION_LIMITS, RetainedComponentSnapshot},
    global_bootstrap_components::packaged_component_id,
    review_submission_store::{
        PgReviewSubmissionStore, PreparedReviewContext, ReviewSubmissionDraft,
    },
    revision_store::PgComponentRevisionStore,
    validator_components::{
        CATALOGUE_STRUCTURE_SOURCE, REVIEW_SUBJECT_READER_SOURCE, catalogue_structure_draft,
        review_subject_reader_draft,
    },
    value_contract::{InputContract, ValueContract},
};
use serde_json::{Value, json};
use uuid::Uuid;

#[path = "../../brassclaw_reborn/tests/common/native_pg.rs"]
mod native_pg;

fn document(child: Uuid) -> Value {
    json!({"name":"Catalogue","description":"Documented domain","version":"1.0",
        "overview_doc":"Übersicht: quotes '\" and host.forbidden() are prose\n{{vars.code}}",
        "task_groups":[{"group_name":"read","description":"Reading","audit":{"preload":"data only"}}],
        "child_component_ids":[child],"intent_index":{"command":"host.forbidden()"},
        "prior_knowledge_content":null,"override_prompt_creation":false})
}

#[tokio::test]
async fn native_catalogue_rule_checks_real_retained_metadata_without_execution_or_approval() {
    let rig = native_pg::NativePostgres::start().await;
    let revisions = PgComponentRevisionStore::new(rig.pool.clone());
    let child = Uuid::new_v4();
    let child_draft = ComponentRevisionDraft::from_json(&json!({
        "format":"component-revision/1","uuid":child,"class_code":23,
        "document":{"name":"Child catalogue","description":"Context, not an approval candidate",
            "version":"1.0","overview_doc":"Nested metadata","task_groups":[],"child_component_ids":[]},
        "dependencies":[],"association":null
    }).to_string()).unwrap();
    let child_reference = revisions.stage(&child_draft, 0).await.unwrap();
    let checker =
        catalogue_structure_draft(packaged_component_id("validator:catalogue-structure")).unwrap();
    let reader =
        review_subject_reader_draft(packaged_component_id("validator:review-subject-reader"))
            .unwrap();
    let recipe = Uuid::new_v4();
    let recipe_draft = ComponentRevisionDraft::from_json(&json!({
        "format":"component-revision/1","uuid":recipe,"class_code":21,
        "document":{"variants":[{"variant_key":"selected","step_link":"0:1-0:E","intent_examples":[],"variable_patterns":[]}],
            "step_descriptions":[{"desc_idx":0,"label":"Private metadata checking fixture","yaml_source":"","steps":[{
                "stepnumber":1,"knowledge":"orchestrator","goal":"Inspect retained catalogue metadata","content":"","type":"component","include":[checker.uuid()]}]}],
            "input_layouts":{"selected":{"format":"recipe-input-layout/1","task_inputs":checker.document()["input_contract"],
                "steps":{"0:1":{"subject_json":{"kind":"task_input","reference":"{{vars.subject_json}}"}}}}}},
        "dependencies":[checker.uuid()],"association":null
    }).to_string()).unwrap();
    let snapshot = Arc::new(
        RetainedComponentSnapshot::new(
            &[recipe],
            vec![
                recipe_draft.at_version(1).unwrap(),
                checker.clone().at_version(1).unwrap(),
                reader.at_version(1).unwrap(),
            ],
        )
        .unwrap(),
    );
    let program = prepare_retained_unbound_program(
        compile_retained_recipe(snapshot, recipe, "selected", WorkflowClass::Deterministic)
            .unwrap(),
    )
    .unwrap();
    let worker = installed_worker().unwrap();
    let policy = MontyExecutionLimits::default(); // explicit isolated fixture, no effective instance exists
    let limits = UtilityLimits::from_execution(policy).unwrap();
    let inspected = InspectedRetainedProgram::inspect_with_limits(
        RetainedProgram::Unbound(Arc::new(program)),
        &worker,
        limits,
    )
    .await
    .unwrap();
    assert!(inspected.pure_component(checker.uuid()).is_ok());
    assert_eq!(
        inspected.invocation("0:1"),
        Some("result = check_review_catalogue_structure(inputs=inputs)")
    );
    let input =
        InputContract::from_value(&checker.document()["input_contract"], REVISION_LIMITS).unwrap();
    let output =
        ValueContract::result_from_value(&checker.document()["result_contract"], REVISION_LIMITS)
            .unwrap();
    let preparation =
        RetainedPreparation::encode(1, PreparationOrigin::AcknowledgedStartup, policy).unwrap();

    let base = document(child);
    let mut cases = vec![("canonical", true, base.clone())];
    let mut empty = base.clone();
    empty["task_groups"] = json!([]);
    empty["child_component_ids"] = json!([]);
    cases.push(("real empty grouping", true, empty));
    let mut summary = base.clone();
    summary["task_groups"] = json!([{"group_name":"file-management","summary":"Local recipes","recipe_ids":["recipe-read-file","recipe-write-file"]}]);
    cases.push(("existing summary and names", true, summary));
    let mut uppercase = base.clone();
    uppercase["child_component_ids"] = json!([child.to_string().to_uppercase()]);
    cases.push(("UUID identity case", true, uppercase));
    for (field, bad) in [
        ("name", Value::Null),
        ("name", json!(" \n")),
        ("name", json!(false)),
        ("description", Value::Null),
        ("description", json!(42)),
        ("version", json!("")),
        ("version", json!(false)),
        ("overview_doc", json!(" \n")),
        ("task_groups", Value::Null),
        ("task_groups", json!({})),
        ("task_groups", json!([false])),
        ("task_groups", json!([{"group_name":" "}])),
        (
            "task_groups",
            json!([{"group_name":"x"},{"group_name":"x"}]),
        ),
        ("task_groups", json!([{"group_name":"x","summary":null}])),
        (
            "task_groups",
            json!([{"group_name":"x","description":false}]),
        ),
        (
            "task_groups",
            json!([{"group_name":"x","recipe_ids":false}]),
        ),
        (
            "task_groups",
            json!([{"group_name":"x","recipe_ids":["x","x"]}]),
        ),
        (
            "task_groups",
            json!([{"group_name":"x","recipe_ids":["x",false]}]),
        ),
        ("child_component_ids", Value::Null),
        ("child_component_ids", json!([false])),
        ("child_component_ids", json!(["host.forbidden()"])),
        (
            "child_component_ids",
            json!(["00000000-0000-0000-0000-00000000000z"]),
        ),
        ("child_component_ids", json!([Uuid::nil()])),
        ("child_component_ids", json!([Uuid::new_v4()])),
        (
            "child_component_ids",
            json!([child, child.to_string().to_uppercase()]),
        ),
        ("prior_knowledge_content", json!(false)),
        ("override_prompt_creation", json!(0)),
    ] {
        let mut changed = base.clone();
        changed[field] = bad;
        cases.push((field, false, changed));
    }
    for field in [
        "name",
        "description",
        "version",
        "overview_doc",
        "task_groups",
        "child_component_ids",
    ] {
        let mut changed = base.clone();
        changed.as_object_mut().unwrap().remove(field);
        changed["q1_qualified"] = json!(true); // candidate flags cannot replace actual required data
        cases.push(("missing field with forged pass flag", false, changed));
    }
    for field in [
        "content",
        "preload",
        "input_contract",
        "result_contract",
        "invocations",
        "step_descriptions",
        "variants",
    ] {
        let mut changed = base.clone();
        changed[field] = json!("host.forbidden()");
        cases.push(("executable metadata", false, changed));
    }
    // V053 limits are characters, not UTF-8 bytes. Exercise both real boundaries.
    for (field, maximum) in [("name", 256), ("description", 1024)] {
        for extra in [0, 1] {
            let mut changed = base.clone();
            changed[field] = json!("Ü".repeat(maximum + extra));
            cases.push(("actual stored character boundary", extra == 0, changed));
        }
    }
    cases.push(("self child", false, base.clone()));
    let mut encoded = Vec::new();
    let submissions = PgReviewSubmissionStore::new(rig.pool.clone());
    for (label, _, document) in &cases {
        let id = Uuid::new_v4();
        let candidate_id = Uuid::new_v4();
        let mut document = document.clone();
        if *label == "self child" {
            document["child_component_ids"] = json!([candidate_id]);
        }
        let candidate = ComponentRevisionDraft::from_json_with_preparation(
            &json!({
                "format":"component-revision/1","uuid":candidate_id,"class_code":23,
                "document":document,"dependencies":[child],"association":null,
            })
            .to_string(),
            Some(&preparation),
        )
        .unwrap();
        submissions
            .submit(
                &ReviewSubmissionDraft::new_prepared(
                    id,
                    "catalogue-rule-fixture",
                    candidate,
                    None,
                    vec![child_reference],
                    PreparedReviewContext {
                        expected_previous_version: 0,
                        partner: None,
                        preparation: preparation.clone(),
                    },
                )
                .unwrap(),
            )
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
        let subject = PgReviewSubmissionStore::read_validator_subject_in_transaction(
            &tx,
            id,
            REVISION_LIMITS,
        )
        .await
        .unwrap()
        .unwrap();
        let value = json!({"subject_json":subject.value().to_string()});
        encoded.push(Value::Object(input.bind(&value).unwrap()));
        tx.commit().await.unwrap();
    }
    let UtilityOutput::Evaluated {value,stdout}=utility::execute(&worker,UtilityRequest::Evaluate {
        source:format!("{REVIEW_SUBJECT_READER_SOURCE}\n{CATALOGUE_STRUCTURE_SOURCE}\n[check_review_catalogue_structure(inputs=case) for case in cases]\n"),
        inputs:BTreeMap::from([("cases".into(),json!(encoded))]),bounds:limits.bounds,
        max_compute_time:limits.process.response_timeout,
    },limits.process).await.unwrap() else {panic!("actual native check results required")};
    assert!(stdout.is_empty());
    let actual = value.as_array().unwrap();
    assert_eq!(actual.len(), cases.len());
    for (observed, (name, wanted, _)) in actual.iter().zip(cases) {
        output.validate(observed).unwrap();
        assert_eq!(observed["rule_id"], "catalogue_structure");
        assert_eq!(observed["ok"].as_bool(), Some(wanted), "{name}: {observed}");
        assert_eq!(observed["errors"].as_array().unwrap().is_empty(), wanted);
    }
    let client = rig.pool.get().await.unwrap();
    assert_eq!(
        client
            .query_one("SELECT count(*) FROM reborn_pure_component_approvals", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
}
