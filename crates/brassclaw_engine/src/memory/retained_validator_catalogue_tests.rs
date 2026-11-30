//! Native reference checking on genuine sealed originals. No child is executed
//! or approved by being included in an inventory.
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use crate::{
    executor::{retained_recipe::RetainedProgram, retained_source::InspectedRetainedProgram},
    memory::{
        retained_inputs::prepare_retained_unbound_program,
        retained_instruction::{WorkflowClass, compile_retained_recipe},
    },
};
use brassclaw_monty_host::{
    process::installed_worker,
    utility::{self, UtilityLimits, UtilityOutput, UtilityRequest},
};
use brassclaw_skills::{
    association_contract::ComponentRevisionRef,
    component_revision::{ComponentRevisionDraft, REVISION_LIMITS, RetainedComponentSnapshot},
    global_bootstrap_components::packaged_component_id,
    review_submission_store::{PgReviewSubmissionStore, ReviewSubmissionDraft},
    revision_store::PgComponentRevisionStore,
    validator_components::{
        CATALOGUE_REFERENCES_SOURCE, CATALOGUE_STRUCTURE_SOURCE, REVIEW_SUBJECT_READER_SOURCE,
        catalogue_references_draft, catalogue_structure_draft, review_subject_reader_draft,
    },
    value_contract::{InputContract, ValueContract},
};
use serde_json::{Value, json};
use uuid::Uuid;

#[path = "../../../brassclaw_reborn/tests/common/native_pg.rs"]
mod native_pg;

fn closure(
    roots: &[Uuid],
    stored: &BTreeMap<Uuid, (ComponentRevisionDraft, ComponentRevisionRef)>,
) -> Vec<ComponentRevisionRef> {
    let mut pending = roots.to_vec();
    let mut selected = BTreeSet::new();
    while let Some(id) = pending.pop() {
        if selected.insert(id) {
            pending.extend(stored[&id].0.dependencies());
        }
    }
    selected.into_iter().map(|id| stored[&id].1).collect()
}

#[tokio::test]
async fn native_catalogue_references_resolve_only_exact_original_child_recipe_names() {
    let rig = native_pg::NativePostgres::start().await;
    let revisions = PgComponentRevisionStore::new(rig.pool.clone());
    let checker =
        catalogue_references_draft(packaged_component_id("validator:catalogue-references"))
            .unwrap();
    let structure =
        catalogue_structure_draft(packaged_component_id("validator:catalogue-structure")).unwrap();
    let reader =
        review_subject_reader_draft(packaged_component_id("validator:review-subject-reader"))
            .unwrap();
    let original: Value = serde_json::from_str(include_str!(
        "../../../brassclaw_skills/tests/fixtures/catalogue_structural_constructor_v2.json"
    ))
    .unwrap();
    let mut context_drafts: Vec<_> = original["drafts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| ComponentRevisionDraft::from_json(&value.to_string()).unwrap())
        .collect();
    context_drafts.extend([structure.clone(), reader.clone()]);
    let mut stored = BTreeMap::new();
    for draft in context_drafts {
        let reference = revisions.retain_packaged_draft(&draft).await.unwrap();
        stored.insert(draft.uuid(), (draft, reference));
    }
    // Two distinct real Recipe definitions with identical source-like names.
    // Only immutable identity/name changes; complete actual original workflows
    // and their real checker dependencies are preserved, without approval.
    let name = "Ü host.forbidden() {{vars.code}} ' \"";
    let mut recipes = Vec::new();
    for _ in 0..2 {
        let id = Uuid::new_v4();
        let mut value = original["drafts"][4].clone();
        value["uuid"] = json!(id);
        value["document"]["name"] = json!(name);
        let draft = ComponentRevisionDraft::from_json(&value.to_string()).unwrap();
        let reference = revisions.stage(&draft, 0).await.unwrap();
        stored.insert(id, (draft, reference));
        recipes.push(id);
    }
    let wrapper = Uuid::new_v4();
    let wrong_class = Uuid::new_v4();
    for (id, children, dependencies, label) in [
        (
            wrapper,
            vec![recipes[0]],
            vec![recipes[0]],
            "Wrapper catalogue",
        ),
        (wrong_class, vec![], vec![], name),
    ] {
        let draft = ComponentRevisionDraft::from_json(&json!({"format":"component-revision/1","uuid":id,"class_code":23,
            "document":{"name":label,"description":"Original child context","version":"1","overview_doc":"Metadata",
                "task_groups":[],"child_component_ids":children},"dependencies":dependencies,"association":null}).to_string()).unwrap();
        let reference = revisions.stage(&draft, 0).await.unwrap();
        stored.insert(id, (draft, reference));
    }

    // Qualify the actual preload/export graph with the same typed predecessor
    // edge used by the production canonical validator, without a Tool binding.
    let fixture = Uuid::new_v4();
    let recipe = ComponentRevisionDraft::from_json(&json!({"format":"component-revision/1","uuid":fixture,"class_code":21,
        "document":{"variants":[{"variant_key":"selected","step_link":"0:1-0:E","intent_examples":[],"variable_patterns":[]}],
            "step_descriptions":[{"desc_idx":0,"label":"Original inventory checks","yaml_source":"","steps":[
                {"stepnumber":1,"knowledge":"orchestrator","goal":"Check original structure","content":"","type":"component","include":[structure.uuid()]},
                {"stepnumber":2,"knowledge":"orchestrator","goal":"Check original inventory references","content":"","type":"component","include":[checker.uuid()]}
            ]}],"input_layouts":{"selected":{"format":"recipe-input-layout/1","task_inputs":structure.document()["input_contract"],"steps":{
                "0:1":{"subject_json":{"kind":"task_input","reference":"{{vars.subject_json}}"}},
                "0:2":{"subject_json":{"kind":"task_input","reference":"{{vars.subject_json}}"},"structure":{"kind":"result","step_id":"0:1","path":[]}}
            }}},"invocations":{"selected":{"0:1":"check_review_catalogue_structure","0:2":"check_review_catalogue_references"}}},
        "dependencies":[structure.uuid(),checker.uuid()],"association":null}).to_string()).unwrap();
    let snapshot = Arc::new(
        RetainedComponentSnapshot::new(
            &[fixture],
            vec![
                recipe.at_version(1).unwrap(),
                structure.clone().at_version(1).unwrap(),
                checker.clone().at_version(1).unwrap(),
                reader.at_version(1).unwrap(),
            ],
        )
        .unwrap(),
    );
    let program = prepare_retained_unbound_program(
        compile_retained_recipe(snapshot, fixture, "selected", WorkflowClass::Deterministic)
            .unwrap(),
    )
    .unwrap();
    let worker = installed_worker().unwrap();
    let inspected =
        InspectedRetainedProgram::inspect(RetainedProgram::Unbound(Arc::new(program)), &worker)
            .await
            .unwrap();
    assert!(inspected.pure_component(checker.uuid()).is_ok());
    assert_eq!(
        inspected.invocation("0:2"),
        Some("result = check_review_catalogue_references(inputs=inputs)")
    );

    let cases = [
        (
            "exact source-like name",
            true,
            vec![recipes[0]],
            vec![recipes[0]],
            vec![name],
            false,
        ),
        (
            "empty documented group",
            true,
            vec![],
            vec![],
            vec![],
            false,
        ),
        (
            "metadata child without Recipe names",
            true,
            vec![wrong_class],
            vec![wrong_class],
            vec![],
            false,
        ),
        (
            "missing name",
            false,
            vec![recipes[0]],
            vec![recipes[0]],
            vec!["absent"],
            false,
        ),
        (
            "wrong class",
            false,
            vec![wrong_class],
            vec![wrong_class],
            vec![name],
            false,
        ),
        (
            "one class-qualified Recipe",
            true,
            vec![recipes[0], wrong_class],
            vec![recipes[0], wrong_class],
            vec![name],
            false,
        ),
        (
            "ambiguous name",
            false,
            recipes.clone(),
            recipes.clone(),
            vec![name],
            false,
        ),
        (
            "context-only Recipe is not a member",
            false,
            vec![wrong_class],
            vec![wrong_class, recipes[0]],
            vec![name],
            false,
        ),
        (
            "transitive-only Recipe is not a member",
            false,
            vec![wrapper],
            vec![wrapper],
            vec![name],
            false,
        ),
        (
            "transitive child needs direct dependency",
            false,
            vec![recipes[0]],
            vec![wrapper],
            vec![name],
            false,
        ),
        (
            "actual failed structure prerequisite",
            false,
            vec![recipes[0]],
            vec![recipes[0]],
            vec![name],
            true,
        ),
    ];
    let submissions = PgReviewSubmissionStore::new(rig.pool.clone());
    let mut encoded = Vec::new();
    for (_, _, members, dependencies, names, invalid_structure) in &cases {
        let id = Uuid::new_v4();
        let candidate = ComponentRevisionDraft::from_json(&json!({"format":"component-revision/1","uuid":Uuid::new_v4(),"class_code":23,
            "document":{"name":"Catalogue","description":"Original inventory","version":"1","overview_doc":"Only data",
                "task_groups":if *invalid_structure {json!([{"group_name":"same"},{"group_name":"same"}])} else {json!([{"group_name":"workflows","recipe_ids":names}])},
                "child_component_ids":members,"intent_index":{"unqualified":"host.forbidden()"}},"dependencies":dependencies,"association":null}).to_string()).unwrap();
        submissions
            .submit(
                &ReviewSubmissionDraft::new(
                    id,
                    "native-inventory-review",
                    candidate,
                    None,
                    closure(dependencies, &stored),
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
        inspected
            .program()
            .inputs()
            .bind_task_inputs(&value)
            .unwrap();
        encoded.push(value);
        tx.commit().await.unwrap();
    }
    let limits = UtilityLimits::from_execution(Default::default()).unwrap();
    let UtilityOutput::Evaluated {value,stdout} = utility::execute(&worker,UtilityRequest::Evaluate {
        source:format!("{REVIEW_SUBJECT_READER_SOURCE}\n{CATALOGUE_STRUCTURE_SOURCE}\n{CATALOGUE_REFERENCES_SOURCE}\ndef inspect_original(case):\n    structure = check_review_catalogue_structure(case)\n    references = check_review_catalogue_references({{\"subject_json\": case[\"subject_json\"], \"structure\": structure}})\n    return {{\"structure\": structure, \"references\": references}}\n[inspect_original(case) for case in cases]\n"),
        inputs:BTreeMap::from([("cases".into(),json!(encoded))]),bounds:limits.bounds,max_compute_time:limits.process.response_timeout,
    },limits.process).await.unwrap() else {panic!("actual native original checks required")};
    assert!(stdout.is_empty());
    let input =
        InputContract::from_value(&checker.document()["input_contract"], REVISION_LIMITS).unwrap();
    let output =
        ValueContract::result_from_value(&checker.document()["result_contract"], REVISION_LIMITS)
            .unwrap();
    let actual = value.as_array().unwrap();
    assert_eq!(actual.len(), cases.len());
    for ((result, (label, expected, _, _, _, _)), original_input) in
        actual.iter().zip(&cases).zip(&encoded)
    {
        input.bind(&json!({"subject_json":original_input["subject_json"],"structure":result["structure"]})).unwrap();
        output.validate(&result["references"]).unwrap();
        assert_eq!(
            result["references"]["rule_id"],
            "catalogue_workflow_references"
        );
        assert_eq!(result["references"]["ok"], *expected, "{label}: {result}");
        assert_eq!(
            result["references"]["errors"]
                .as_array()
                .unwrap()
                .is_empty(),
            *expected
        );
    }
    assert_eq!(
        rig.pool
            .get()
            .await
            .unwrap()
            .query_one("SELECT count(*) FROM reborn_pure_component_approvals", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
}
