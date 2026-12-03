#![cfg(test)]

//! Real retained old/new class-23 workflows. Structural observations confer no approval.
use super::{observation_exchange, observation_runtime};
use crate::pg_review_admission_source::{ValidatorReceiptProfile, ValidatorReceiptSubject};
use brassclaw_engine::{
    executor::{
        retained_recipe::{RetainedProgram, RetainedRecipeExecution, RetainedTaskContext},
        retained_source::InspectedRetainedProgram,
    },
    memory::{
        retained_inputs::prepare_retained_unbound_program,
        retained_instruction::{WorkflowClass, compile_retained_recipe},
        retained_validator::RetainedValidatorCoverage,
        typed_bindings::PreparedReference,
    },
};
use brassclaw_monty_host::{
    process::{ProcessBoundary, WorkerCommand},
    transport_actor::TransportOwner,
};
use brassclaw_skills::{
    component_revision::{ComponentRevisionDraft, REVISION_LIMITS, RetainedComponentSnapshot},
    global_bootstrap_components::packaged_component_id,
    review_submission_store::{PgReviewSubmissionStore, ReviewSubmissionDraft, selection},
    revision_store::PgComponentRevisionStore,
    validator_components::{
        catalogue_references_draft, catalogue_structure_draft, review_subject_reader_draft,
        structural_validator_recipe_id,
    },
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};
use uuid::Uuid;

fn original_drafts() -> Vec<ComponentRevisionDraft> {
    // Actual pre-successor constructor data. Replace only the supplied body with
    // its actual original production body; the serialization baseline's generic
    // body is deliberately NOT a runnable subject-aware checking fixture.
    let baseline: Value = serde_json::from_str(include_str!(
        "../../brassclaw_skills/tests/fixtures/structural_recipe_constructor_v1.json"
    ))
    .unwrap();
    baseline["classes"]["23"]["drafts"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(index, bytes)| {
            let mut value: Value = serde_json::from_str(bytes.as_str().unwrap()).unwrap();
            if index == 0 {
                value["document"]["content"] =
                    json!(crate::builtin_bootstrap::PC_VALIDATOR_CLASS_23_BODY);
            }
            ComponentRevisionDraft::from_json(&value.to_string()).unwrap()
        })
        .collect()
}

async fn inspect(
    drafts: Vec<ComponentRevisionDraft>,
    store: &PgComponentRevisionStore,
) -> Arc<InspectedRetainedProgram> {
    let root = structural_validator_recipe_id(23);
    let mut revisions = Vec::new();
    for draft in drafts {
        let reference = store.retain_packaged_draft(&draft).await.unwrap();
        revisions.push(
            store
                .read_revision(reference.uuid, reference.version)
                .await
                .unwrap(),
        );
    }
    let snapshot = Arc::new(RetainedComponentSnapshot::new(&[root], revisions).unwrap());
    let program = prepare_retained_unbound_program(
        compile_retained_recipe(
            snapshot,
            root,
            "validator-class-23",
            WorkflowClass::Deterministic,
        )
        .unwrap(),
    )
    .unwrap();
    Arc::new(
        InspectedRetainedProgram::inspect(
            RetainedProgram::Unbound(Arc::new(program)),
            observation_runtime::worker(),
        )
        .await
        .unwrap(),
    )
}

async fn retain_subject(
    pool: &Arc<brassclaw_pg::PgPool>,
    child_ref: brassclaw_skills::association_contract::ComponentRevisionRef,
    program: &InspectedRetainedProgram,
    groups: Value,
) -> (
    brassclaw_skills::review_submission_store::RetainedValidatorSubject,
    selection::RetainedValidatorSelection,
) {
    let child = child_ref.uuid;
    let id = Uuid::new_v4();
    let candidate = ComponentRevisionDraft::from_json(&json!({"format":"component-revision/1","uuid":Uuid::new_v4(),"class_code":23,
        "document":{"name":"Catalogue","description":"Documentation","version":"1","overview_doc":"Quotes '\"\n{{vars.code}} host.forbidden() are data",
            "task_groups":groups,
            "child_component_ids":[child],"intent_index":{"pass":true},"override_prompt_creation":false,"prior_knowledge_content":null},
        "dependencies":[child],"association":null}).to_string()).unwrap();
    PgReviewSubmissionStore::new(pool.clone())
        .submit(
            &ReviewSubmissionDraft::new(
                id,
                "catalogue-review-fixture",
                candidate,
                None,
                vec![child_ref],
            )
            .unwrap(),
        )
        .await
        .unwrap();
    let mut client = pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
        .start()
        .await
        .unwrap();
    let subject =
        PgReviewSubmissionStore::read_validator_subject_in_transaction(&tx, id, REVISION_LIMITS)
            .await
            .unwrap()
            .unwrap();
    let bytes =
        RetainedValidatorCoverage::selection_bytes(&subject, program, REVISION_LIMITS).unwrap();
    selection::retain_in_transaction(&tx, &bytes, REVISION_LIMITS)
        .await
        .unwrap();
    let saved = selection::read_preparation_in_transaction(&tx, id, REVISION_LIMITS)
        .await
        .unwrap()
        .unwrap();
    tx.commit().await.unwrap();
    drop(client);
    (subject, saved)
}

#[tokio::test]
async fn catalogue_workflow_preserves_original_selections_and_observes_reference_successor() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let store = PgComponentRevisionStore::new(rig.pool.clone());
    let legacy = inspect(original_drafts(), &store).await;
    let root = structural_validator_recipe_id(23);
    let old_selection = legacy
        .program()
        .inputs()
        .instruction()
        .retained_selection()
        .unwrap()
        .exact_bytes()
        .to_owned();
    let child = Uuid::new_v4();
    let child_draft = ComponentRevisionDraft::from_json(&json!({"format":"component-revision/1","uuid":child,"class_code":23,
        "document":{"name":"Child catalogue","description":"Retained context","version":"1","overview_doc":"Child metadata","task_groups":[],"child_component_ids":[]},"dependencies":[],"association":null}).to_string()).unwrap();
    let child_ref = store.stage(&child_draft, 0).await.unwrap();
    let old_groups = json!([{"group_name":"read","recipe_ids":["documented-recipe-name"]}]);
    let valid_groups = json!([{"group_name":"read","description":"Child catalogue documentation"}]);
    let invalid_groups = json!([{"group_name":"same"},{"group_name":"same"}]);
    // Seal actual old selections before the successor or operator draft exists.
    let legacy_positive = retain_subject(&rig.pool, child_ref, &legacy, old_groups.clone()).await;
    let legacy_negative =
        retain_subject(&rig.pool, child_ref, &legacy, invalid_groups.clone()).await;
    let mut operator: Value = serde_json::from_str(
        legacy
            .program()
            .inputs()
            .instruction()
            .snapshot()
            .revisions()[&root]
            .draft()
            .exact_bytes(),
    )
    .unwrap();
    operator["document"]["description"] = json!("Operator draft, never selected by this package");
    let operator = ComponentRevisionDraft::from_json(&operator.to_string()).unwrap();
    let operator_ref = store.stage(&operator, 1).await.unwrap();
    // Actual accepted two-rule factory output, captured before its successor.
    // Its names remain documentation under its original selection; do not
    // rebuild that graph by deleting a rule from today's canonical factory.
    let two_rule_original: Value = serde_json::from_str(include_str!(
        "../../brassclaw_skills/tests/fixtures/catalogue_structural_constructor_v2.json"
    ))
    .unwrap();
    let mut two_rule_drafts: Vec<_> = two_rule_original["drafts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| ComponentRevisionDraft::from_json(&value.to_string()).unwrap())
        .collect();
    two_rule_drafts.extend([
        catalogue_structure_draft(packaged_component_id("validator:catalogue-structure")).unwrap(),
        review_subject_reader_draft(packaged_component_id("validator:review-subject-reader"))
            .unwrap(),
    ]);
    let two_rule = inspect(two_rule_drafts, &store).await;
    let two_rule_positive =
        retain_subject(&rig.pool, child_ref, &two_rule, old_groups.clone()).await;
    let two_rule_negative =
        retain_subject(&rig.pool, child_ref, &two_rule, invalid_groups.clone()).await;
    let mut drafts = crate::builtin_bootstrap::validator_recipe_drafts_for_class(23).unwrap();
    drafts.push(
        catalogue_references_draft(packaged_component_id("validator:catalogue-references"))
            .unwrap(),
    );
    drafts.push(
        catalogue_structure_draft(packaged_component_id("validator:catalogue-structure")).unwrap(),
    );
    drafts.push(
        review_subject_reader_draft(packaged_component_id("validator:review-subject-reader"))
            .unwrap(),
    );
    let successor = inspect(drafts, &store).await;
    assert_ne!(
        old_selection,
        successor
            .program()
            .inputs()
            .instruction()
            .retained_selection()
            .unwrap()
            .exact_bytes()
    );
    assert_eq!(
        store
            .read_revision(root, operator_ref.version)
            .await
            .unwrap()
            .draft()
            .exact_bytes(),
        operator.exact_bytes()
    );
    let head = store.read_allocation_head(root).await.unwrap();
    let old_again = inspect(original_drafts(), &store).await;
    assert_eq!(store.read_allocation_head(root).await.unwrap(), head);
    assert_eq!(
        old_again
            .program()
            .inputs()
            .instruction()
            .retained_selection()
            .unwrap()
            .exact_bytes(),
        old_selection
    );

    rig.configure_runtime_memory(brassclaw_product_workflow::MontyMemoryMode::Manual)
        .await;
    let settings = brassclaw_product_workflow::MontyVmSettingsStore::get(
        &crate::pg_monty_vm_settings::PgMontyVmSettingsStore::new(
            rig.pool.clone(),
            "default",
            "default",
        ),
        "default",
        "default",
    )
    .await
    .unwrap();
    // The same captured executor conversion used by contained qualification.
    // Parser-utility limits cannot configure the global executor allocator.
    let executor =
        crate::global_monty_startup::ControlledExecutorConfiguration::new(&settings).unwrap();
    let (mut owner, ready) = TransportOwner::start(
        observation_runtime::worker(),
        executor.contained_hold_boot(),
        executor.process(),
        executor.actor(),
    )
    .await
    .unwrap();
    let transport = owner.client();
    let mut progress = observation_exchange(&transport, WorkerCommand::Admit {key:ready.work_waits[0].1,
        task:json!({"conversation_id":"catalogue-observation","message_id":"original","run_id":"original","turn_id":"original","user_input":"typed original","history":[]})}).await;
    let task = progress.admitted_task.unwrap();
    while let Some(ProcessBoundary::ControlYield { key }) = progress.boundary {
        progress = observation_exchange(&transport, WorkerCommand::ResumeControl { key }).await;
    }
    let Some(ProcessBoundary::HostCall { name, key, .. }) = progress.boundary else {
        panic!("live fixture parent required")
    };
    assert_eq!(name, "validation_hold");
    observation_exchange(&transport, WorkerCommand::Defer { key }).await;
    let mut parent = RetainedTaskContext::new(task);
    let parent = parent.open(&transport).await.unwrap();

    let successor_positive = retain_subject(&rig.pool, child_ref, &successor, valid_groups).await;
    let successor_negative = retain_subject(&rig.pool, child_ref, &successor, invalid_groups).await;
    let successor_missing = retain_subject(&rig.pool, child_ref, &successor, old_groups).await;
    for ((subject, saved), expected_pass, expected_rules) in [
        (legacy_positive, true, 1),
        (legacy_negative, true, 1),
        (two_rule_positive, true, 2),
        (two_rule_negative, false, 2),
        (successor_positive, true, 3),
        (successor_negative, false, 3),
        (successor_missing, false, 3),
    ] {
        // Restore from actual persisted original, never today's allocation head.
        let restored = RetainedValidatorCoverage::restore_preparation(&saved).unwrap();
        let inspected = Arc::new(
            InspectedRetainedProgram::inspect(
                RetainedProgram::Tools(Arc::new(restored)),
                observation_runtime::worker(),
            )
            .await
            .unwrap(),
        );
        let coverage =
            RetainedValidatorCoverage::from_inputs(inspected.program().inputs()).unwrap();
        assert_eq!(coverage.rules().len(), expected_rules);
        if expected_rules == 2 {
            assert_eq!(coverage.rules()["catalogue_structure"], "0:1");
            assert_eq!(coverage.rules()["structural_presence"], "0:2");
            assert_eq!(coverage.aggregate_step(), "0:4");
            assert_eq!(coverage.receipt_step(), "0:5");
        }
        if expected_rules == 3 {
            assert_eq!(coverage.rules()["catalogue_workflow_references"], "0:2");
            assert_eq!(coverage.rules()["structural_presence"], "0:3");
            assert_eq!(coverage.aggregate_step(), "0:5");
            assert_eq!(coverage.receipt_step(), "0:6");
        }
        let inputs = coverage
            .subject_task_inputs(&subject, inspected.program().inputs(), REVISION_LIMITS)
            .unwrap();
        let mut execution = RetainedRecipeExecution::new_child_for_behavioral_validation(
            task,
            parent,
            inspected.clone(),
        )
        .unwrap();
        let mut results: BTreeMap<String, Value> = BTreeMap::new();
        // Native acceptance drives this fixed selected fixture; production
        // sequencing remains in Monty. Resolve actual retained data edges.
        for step in inspected
            .program()
            .inputs()
            .instruction()
            .ordered()
            .step_order()
        {
            let supplied: serde_json::Map<String, Value> =
                inspected.program().inputs().layout().steps()[step]
                    .iter()
                    .map(|(name, reference)| {
                        let value = match reference {
                            PreparedReference::Input { name } => inputs[name].clone(),
                            PreparedReference::Constant { value } => value.clone(),
                            PreparedReference::Result { step_id, path } => {
                                assert!(
                                    path.is_empty(),
                                    "this selected workflow consumes whole results"
                                );
                                results.get(step_id).unwrap().clone()
                            }
                        };
                        (name.clone(), value)
                    })
                    .collect();
            if coverage.rules().values().any(|rule| rule == step) {
                assert_eq!(supplied["subject_json"], json!(subject.value().to_string()));
            }
            let value = execution
                .run_step(&transport, step, &Value::Object(supplied), None)
                .await
                .unwrap();
            results.insert(step.clone(), value);
        }
        assert!(execution.is_complete());
        let receipt = results[coverage.receipt_step()].as_str().unwrap();
        let observe = |receipt: &str| {
            ValidatorReceiptSubject {
                subject: &subject,
                selection: &saved,
                inspected: &inspected,
                coverage: &coverage,
                limits: REVISION_LIMITS,
            }
            .observe(
                ValidatorReceiptProfile::Structural,
                receipt,
                &inspected,
                &execution,
            )
        };
        let (observed, verified) = observe(receipt).unwrap();
        assert_eq!(verified, results);
        assert_eq!(observed.report()["aggregation"]["pass"], expected_pass);
        if !expected_pass {
            assert_eq!(
                results[&coverage.rules()["structural_presence"]]["ok"],
                true
            );
            let failed = observed.report()["aggregation"]["errors"]
                .as_array()
                .unwrap();
            assert!(!failed.is_empty());
            assert!(
                failed
                    .iter()
                    .any(|result| result["rule_id"] == "catalogue_structure"
                        || result["rule_id"] == "catalogue_workflow_references")
            );
            if results[&coverage.rules()["catalogue_structure"]]["ok"] == false
                && expected_rules == 3
            {
                assert_eq!(
                    results[&coverage.rules()["catalogue_workflow_references"]]["ok"],
                    false
                );
            }
        }
        assert_eq!(observed.report()["q1_qualification"], false);
        assert_eq!(observed.report()["semantic_approval"], false);
        let mut changed: Value = serde_json::from_str(receipt).unwrap();
        changed["results"]
            .as_object_mut()
            .unwrap()
            .remove(coverage.rules().values().next().unwrap());
        assert!(
            observe(&changed.to_string()).is_err(),
            "missing rule or changed raw receipt cannot become a verdict"
        );
        let mut changed = results.clone();
        changed.get_mut(coverage.aggregate_step()).unwrap()["pass"] = json!(!expected_pass);
        assert!(
            coverage
                .observe_subject(&subject, &saved, &execution, &changed, REVISION_LIMITS)
                .is_err()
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
    owner.request_termination();
    owner.join().await.unwrap();
    drop(owner);
    drop(rig);
}
