//! Actual selected five-step retained checking Recipe. Fixture data here is
//! deliberately not an authenticated plan or candidate approval. The separate
//! original-plan PG consumer supplies genuine originals to the same helper.
#![cfg(all(test, feature = "skills-db"))]

use super::{observation_exchange, observation_runtime};
use brassclaw_engine::{
    executor::{
        retained_recipe::{RetainedProgram, RetainedRecipeExecution, RetainedTaskContext},
        retained_source::InspectedRetainedProgram,
    },
    memory::{
        retained_inputs::prepare_retained_unbound_program,
        retained_instruction::{WorkflowClass, compile_retained_recipe},
        retained_validator::{
            OriginalValidatorInputView, RetainedValidatorCoverage, ValidatorInputFingerprint,
        },
        typed_bindings::PreparedReference,
    },
};
use brassclaw_monty_host::{
    process::{ProcessBoundary, ProcessLimits, RecipeCommand, RecipeEvent, WorkerCommand},
    transport_actor::TransportOwner,
};
use brassclaw_skills::{
    component_revision::{ComponentRevisionDraft, REVISION_LIMITS, RetainedComponentSnapshot},
    global_bootstrap_components::packaged_component_id,
    review_submission_store::{RetainedValidatorSubject, selection::RetainedValidatorSelection},
    validator_components::{
        pure_behavior_comparison_draft, pure_behavior_workflow_drafts, pure_behavior_workflow_id,
        review_subject_reader_draft,
    },
    value_contract::ContractLimits,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};
use uuid::Uuid;

pub(crate) async fn inspected_program() -> Arc<InspectedRetainedProgram> {
    let mut drafts = pure_behavior_workflow_drafts().unwrap();
    drafts.push(
        brassclaw_skills::validator_components::aggregate_draft(
            brassclaw_skills::validator_components::python_pure_structure_aggregate_id(),
        )
        .unwrap(),
    );
    drafts.push(
        pure_behavior_comparison_draft(packaged_component_id("validator:pure-behavior-comparison"))
            .unwrap(),
    );
    drafts.push(
        review_subject_reader_draft(packaged_component_id("validator:review-subject-reader"))
            .unwrap(),
    );
    let snapshot = Arc::new(
        RetainedComponentSnapshot::new(
            &[pure_behavior_workflow_id()],
            drafts
                .into_iter()
                .map(|d| d.at_version(1).unwrap())
                .collect(),
        )
        .unwrap(),
    );
    let program = prepare_retained_unbound_program(
        compile_retained_recipe(
            snapshot,
            pure_behavior_workflow_id(),
            "original-pure-behavior",
            WorkflowClass::Deterministic,
        )
        .unwrap(),
    )
    .unwrap();
    let inspected = Arc::new(
        InspectedRetainedProgram::inspect(
            RetainedProgram::Unbound(Arc::new(program)),
            observation_runtime::worker(),
        )
        .await
        .unwrap(),
    );
    for name in [
        "validator:pure-behavior-plan",
        "validator:pure-behavior-guarded-comparison",
    ] {
        let pure = inspected
            .pure_component(packaged_component_id(name))
            .unwrap();
        assert_eq!(
            pure.components().len(),
            3,
            "checker plus unchanged comparator/subject reader, with no candidate code or Tool binding"
        );
    }
    let coverage = RetainedValidatorCoverage::from_inputs(inspected.program().inputs()).unwrap();
    assert_eq!(coverage.rules().len(), 2);
    assert_eq!(coverage.rules()["python_pure_behavior_plan"], "0:1");
    assert_eq!(coverage.rules()["python_pure_behavior_comparison"], "0:2");
    assert_eq!(coverage.aggregate_step(), "0:4");
    assert_eq!(coverage.receipt_step(), "0:5");
    inspected
}

pub(crate) async fn evaluate(cases: Vec<Value>) -> Vec<Result<BTreeMap<String, Value>, String>> {
    run(inspected_program().await, cases, None).await
}

pub(crate) async fn evaluate_original(
    inspected: Arc<InspectedRetainedProgram>,
    original: &crate::pure_behavior_review::OriginalInputs,
    saved: &RetainedValidatorSelection,
) -> Vec<Result<BTreeMap<String, Value>, String>> {
    run(
        inspected,
        vec![original.inputs().clone()],
        Some((original.source().subject(), saved, original.limits())),
    )
    .await
}

async fn run(
    inspected: Arc<InspectedRetainedProgram>,
    cases: Vec<Value>,
    original: Option<(
        &RetainedValidatorSubject,
        &RetainedValidatorSelection,
        ContractLimits,
    )>,
) -> Vec<Result<BTreeMap<String, Value>, String>> {
    let coverage = RetainedValidatorCoverage::from_inputs(inspected.program().inputs()).unwrap();
    let data_limits = original.map_or(REVISION_LIMITS, |(_, _, limits)| limits);
    let settings = brassclaw_host_api::MontyExecutionLimits::default();
    let source = "import asyncio\nasync def observe():\n    task = await host.await_next_task(0)\n    host.enter_task(task['task_token'])\n    await host.validation_hold(task['task_token'])\nasyncio.run(observe())\n";
    let mut boot = observation_runtime::boot(source);
    boot.bounds.workers = 1;
    boot.bounds.values = crate::live_monty_settings::execution_bounds(settings).unwrap();
    boot.aliases.insert("validation_hold".into());
    boot.adapter_reserve_bytes = crate::live_monty_settings::adapter_reserve(settings).unwrap();
    let frame = crate::live_monty_settings::ipc_frame(settings).unwrap();
    // This is a retained executor, not a parser utility. Keep the fixture's
    // independent VM heap and both IPC frame reserves, as the real controlled
    // executor does; utility_worker_memory_bytes is not its physical budget.
    let process = ProcessLimits {
        hard_memory_bytes: frame
            .checked_mul(2)
            .and_then(|bytes| bytes.checked_add(boot.adapter_reserve_bytes))
            .and_then(|bytes| bytes.checked_add(boot.heap_settings.unwrap().max_vm_bytes))
            .unwrap(),
        max_frame_bytes: frame,
        response_timeout: crate::live_monty_settings::hosting_deadlines(settings)
            .unwrap()
            .response_timeout,
    };
    let actor = crate::live_monty_settings::actor_limits(settings).unwrap();
    let (mut owner, ready) =
        TransportOwner::start(observation_runtime::worker(), boot, process, actor)
            .await
            .unwrap();
    let transport = owner.client();
    let mut progress=observation_exchange(&transport,WorkerCommand::Admit{key:ready.work_waits[0].1,task:json!({"conversation_id":"pure-plan-data-check","message_id":"independent-fixture","run_id":"independent-fixture","turn_id":"independent-fixture","user_input":"typed fixture data","history":[]})}).await;
    let task = progress.admitted_task.unwrap();
    while let Some(ProcessBoundary::ControlYield { key }) = progress.boundary {
        progress = observation_exchange(&transport, WorkerCommand::ResumeControl { key }).await;
    }
    let Some(ProcessBoundary::HostCall { name, key, .. }) = progress.boundary else {
        panic!("actual fixture parent required")
    };
    assert_eq!(name, "validation_hold");
    observation_exchange(&transport, WorkerCommand::Defer { key }).await;
    let mut parent = RetainedTaskContext::new(task);
    let parent = parent.open(&transport).await.unwrap();
    let mut outputs = Vec::new();
    for input in cases {
        let inputs = if let Some((subject, _, _)) = original {
            coverage
                .original_subject_task_inputs(
                    OriginalValidatorInputView {
                        subject,
                        inputs: &input,
                    },
                    inspected.program().inputs(),
                    data_limits,
                )
                .unwrap()
        } else {
            inspected
                .program()
                .inputs()
                .bind_task_inputs_with_limits(&input, data_limits)
                .unwrap()
        };
        let mut execution = RetainedRecipeExecution::new_child_for_behavioral_validation(
            task,
            parent,
            inspected.clone(),
        )
        .unwrap();
        let mut results: BTreeMap<String, Value> = BTreeMap::new();
        let mut refusal = None;
        assert!(coverage.observe(&execution, &results, data_limits).is_err());
        // This is the explicitly selected native acceptance fixture. Product
        // sequencing remains in Monty; no production Rust checking loop is added.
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
                    .map(|(name, edge)| {
                        let value = match edge {
                            PreparedReference::Input { name } => inputs[name].clone(),
                            PreparedReference::Constant { value } => value.clone(),
                            PreparedReference::Result { step_id, path } => {
                                assert!(path.is_empty());
                                results[step_id].clone()
                            }
                        };
                        (name.clone(), value)
                    })
                    .collect();
            match execution
                .run_step(&transport, step, &Value::Object(supplied), None)
                .await
            {
                Ok(value) => {
                    results.insert(step.clone(), value);
                }
                Err(error) => {
                    refusal = Some(error.to_string());
                    break;
                }
            }
        }
        if let Some(reason) = refusal {
            assert!(!execution.is_complete());
            assert!(coverage.observe(&execution, &results, data_limits).is_err());
            outputs.push(Err(reason));
        } else {
            let observed = coverage.observe(&execution, &results, data_limits).unwrap();
            assert_eq!(observed.report()["q1_qualification"], false);
            assert_eq!(observed.report()["semantic_approval"], false);
            let receipt: Value =
                serde_json::from_str(results[coverage.receipt_step()].as_str().unwrap()).unwrap();
            assert_eq!(receipt["format"], "validator-structural-receipt/1");
            let actual: serde_json::Map<String, Value> = results
                .iter()
                .filter(|(step, _)| *step != coverage.receipt_step())
                .map(|(step, value)| (step.clone(), value.clone()))
                .collect();
            assert_eq!(receipt["results"], Value::Object(actual));
            let mut changed = results.clone();
            changed.get_mut("0:2").unwrap()["ok"] = json!(true);
            changed.get_mut("0:2").unwrap()["errors"] = json!(["forged result"]);
            assert!(coverage.observe(&execution, &changed, data_limits).is_err());
            let mut missing = results.clone();
            missing.remove("0:1");
            assert!(coverage.observe(&execution, &missing, data_limits).is_err());
            if let Some((subject, saved, _)) = original {
                let view = || OriginalValidatorInputView {
                    subject,
                    inputs: &input,
                };
                let observed = coverage
                    .observe_original_subject(view(), saved, &execution, &results, data_limits)
                    .unwrap();
                assert_eq!(observed.report()["q1_qualification"], false);
                assert_eq!(observed.report()["semantic_approval"], false);
                let fingerprints = execution
                    .observations()
                    .iter()
                    .map(|(step, actual)| {
                        (
                            step.clone(),
                            ValidatorInputFingerprint {
                                checksum: actual.input_checksum(),
                                limits: actual.data_limits(),
                            },
                        )
                    })
                    .collect::<BTreeMap<_, _>>();
                coverage
                    .verify_original_subject_input_fingerprints(
                        view(),
                        saved,
                        inspected.program(),
                        &results,
                        &fingerprints,
                        data_limits,
                    )
                    .unwrap();
                assert!(
                    coverage
                        .observe_subject(subject, saved, &execution, &results, data_limits)
                        .is_err()
                );
                let mut changed = input.clone();
                let mut observations = changed["observations_json"].as_str().unwrap().to_owned();
                observations.push(' ');
                changed["observations_json"] = json!(observations);
                let changed_view = || OriginalValidatorInputView {
                    subject,
                    inputs: &changed,
                };
                assert!(
                    coverage
                        .observe_original_subject(
                            changed_view(),
                            saved,
                            &execution,
                            &results,
                            data_limits,
                        )
                        .is_err()
                );
                assert!(
                    coverage
                        .verify_original_subject_input_fingerprints(
                            changed_view(),
                            saved,
                            inspected.program(),
                            &results,
                            &fingerprints,
                            data_limits,
                        )
                        .is_err()
                );
                let mut incomplete = fingerprints;
                incomplete.remove("0:1");
                assert!(
                    coverage
                        .verify_original_subject_input_fingerprints(
                            view(),
                            saved,
                            inspected.program(),
                            &results,
                            &incomplete,
                            data_limits,
                        )
                        .is_err()
                );
                let mut swapped = input.clone();
                swapped["subject_json"] =
                    json!(format!(" {}", input["subject_json"].as_str().unwrap()));
                assert!(
                    coverage
                        .original_subject_task_inputs(
                            OriginalValidatorInputView {
                                subject,
                                inputs: &swapped
                            },
                            inspected.program().inputs(),
                            data_limits,
                        )
                        .is_err(),
                    "equivalent substituted subject bytes differ from the canonical original"
                );
            }
            outputs.push(Ok(results));
        }
        // Release this actual fixture child before the next independent case;
        // neither task counts nor original effects are reset or replayed.
        let context = match execution
            .latest_snapshot()
            .unwrap()
            .recipe
            .as_ref()
            .unwrap()
        {
            RecipeEvent::Progress { context, .. }
            | RecipeEvent::Failed {
                context: Some(context),
                ..
            } => *context,
            _ => panic!("actual child boundary required"),
        };
        let released = observation_exchange(
            &transport,
            WorkerCommand::Recipe {
                command: RecipeCommand::CancelContext { context },
            },
        )
        .await;
        let Some(RecipeEvent::Released { contexts, .. }) = released.recipe else {
            panic!("actual child release required")
        };
        assert_eq!(contexts.len(), 1);
        assert_eq!(contexts[0].context, context);
    }
    owner.request_termination();
    owner.join().await.unwrap();
    outputs
}

fn fixture() -> Value {
    let candidate = Uuid::new_v4();
    let submission = Uuid::new_v4();
    let draft=ComponentRevisionDraft::from_json(&json!({"format":"component-revision/1","uuid":candidate,"class_code":22,"dependencies":[],"association":null,
        "document":{"content":"def first(inputs):\n    return inputs['value'] <= 5\n\ndef second(inputs):\n    return inputs['value'] <= 5\n",
        "preload":{"format":"python-preload/2","exports":{"first":{"symbol":"first","parameters":["inputs"],"mapping":true},"second":{"symbol":"second","parameters":["inputs"],"mapping":true}},"private_functions":{},"constants":[],"imports":[],"dependencies":[],"default_export":"first"}}}).to_string()).unwrap();
    let reference = json!({"uuid":candidate,"class_code":22,"version":1,"checksum":hex::encode(draft.clone().at_version(1).unwrap().reference().checksum)});
    let subject = json!({"format":"component-validator-subject/1","submission_id":submission,"actor":"independent-checking-data-fixture","subject_bytes":"fixture data, not a stored submission","subject_checksum":"a".repeat(64),
        "candidate":{"reference":reference,"revision_bytes":draft.exact_bytes(),"revision":serde_json::from_str::<Value>(draft.exact_bytes()).unwrap()},"dependencies":[],"base_comparison":null});
    let mut requests = serde_json::Map::new();
    let mut exports = serde_json::Map::new();
    let mut native = Vec::new();
    let mut observations = Vec::new();
    for (export, value) in [("first", 5), ("second", 6)] {
        let result = json!({"kind":"return","value":value<=5});
        let case_id = format!("{export}-valid");
        requests.insert(export.into(),json!([
            {"categories":["valid","boundary"],"explanation":"Independent inclusive-boundary expectation; semantic adequacy is still a human decision","inputs":{"value":value},"expected":result},
            {"categories":["invalid"],"explanation":"The native binding refuses explicit null","inputs":{"value":null},"expected":{"kind":"input_rejection"}}]));
        exports.insert(
            export.into(),
            json!([{"case_id":case_id,"inputs":{"value":value},"expected":result}]),
        );
        native.push(json!({"id":case_id,"export":export,"ordinal":0,"inputs":{"value":value},"bound_inputs":{"value":value}}));
        native.push(json!({"id":format!("{export}-invalid"),"export":export,"ordinal":1,"inputs":{"value":null},"bound_inputs":null}));
        observations.push(
            json!({"case_id":case_id,"export":export,"inputs":{"value":value},"outcome":result}),
        );
    }
    let original = json!({"format":"original-pure-behavior-plan/1","request":{"plan_id":Uuid::new_v4(),"submission_id":submission,"source_view_checksum":"b".repeat(64),"exports":requests},"reviewer":"independent-fixture-author","source_view_bytes":json!({"format":"pure-behavior-source-view/1","subject":subject}).to_string(),"preparation_bytes":"fixture only","preparation_checksum":"c".repeat(64),"cases":native});
    let plan = json!({"format":"pure-behavior-plan/1","subject_checksum":subject["subject_checksum"],"candidate":reference,"exports":exports});
    let observed = json!({"format":"pure-behavior-observations/1","subject_checksum":subject["subject_checksum"],"candidate":reference,"cases":observations});
    json!({"subject_json":subject.to_string(),"original_plan_json":original.to_string(),"plan_json":plan.to_string(),"observations_json":observed.to_string()})
}
fn change(input: &Value, key: &str, edit: impl FnOnce(&mut Value)) -> Value {
    let mut next = input.clone();
    let mut data: Value = serde_json::from_str(next[key].as_str().unwrap()).unwrap();
    edit(&mut data);
    next[key] = json!(data.to_string());
    next
}
#[tokio::test]
async fn native_fixed_pure_workflow_checks_plans_before_comparison_without_approval() {
    let base = fixture();
    let mut inputs = vec![base.clone()];
    let mut expected = vec![Some((true, true))];
    for mode in 0..7 {
        let case = change(&base, "original_plan_json", |p| {
            let c = &mut p["request"]["exports"]["first"][0];
            match mode {
                0 => c["categories"] = json!(["boundary"]),
                1 => c["categories"] = json!(["valid"]),
                2 => c["categories"] = json!(["valid", "boundary", "unknown"]),
                3 => c["categories"] = json!(["valid", "valid", "boundary"]),
                4 => c["explanation"] = json!("  "),
                5 => c["categories"] = json!(["valid", "boundary", "invalid_not_applicable"]),
                _ => {
                    p["request"]["exports"]["first"][1]["expected"] =
                        json!({"kind":"return","value":null})
                }
            }
        });
        inputs.push(case);
        expected.push(Some((false, false)));
    }
    // Missing public-export coverage is a complete negative plan diagnostic;
    // the comparator would refuse this shape if called instead of guarded.
    let missing = change(&base, "original_plan_json", |p| {
        p["request"]["exports"]
            .as_object_mut()
            .unwrap()
            .remove("second");
        p["cases"]
            .as_array_mut()
            .unwrap()
            .retain(|c| c["export"] != "second");
    });
    let missing = change(&missing, "plan_json", |p| {
        p["exports"].as_object_mut().unwrap().remove("second");
    });
    inputs.push(missing);
    expected.push(Some((false, false)));
    // A malformed expectation must be a negative plan, not an exception which
    // could be mistaken for a candidate execution failure.
    let bad = change(&base, "original_plan_json", |p| {
        p["request"]["exports"]["first"][0]["expected"] =
            json!({"kind":"result_contract_violation","value":true})
    });
    let bad = change(&bad, "plan_json", |p| {
        p["exports"]["first"][0]["expected"] =
            json!({"kind":"result_contract_violation","value":true})
    });
    inputs.push(bad);
    expected.push(Some((false, false)));
    for kind in ["typed", "output_defect"] {
        inputs.push(change(&base, "observations_json", |p| {
            p["cases"][0]["outcome"] = if kind == "typed" {
                json!({"kind":"return","value":1})
            } else {
                json!({"kind":"result_contract_violation","value":true})
            }
        }));
        expected.push(Some((true, false)));
    }
    // Whole-input binding refusal is data, never a candidate invocation.
    let raw = change(&base, "original_plan_json", |p| {
        p["request"]["exports"]["first"][1]["inputs"] = json!([]);
        p["cases"][1]["inputs"] = json!([]);
    });
    inputs.push(raw);
    expected.push(Some((true, true)));
    for kind in 0..6 {
        inputs.push(match kind {
            0=>change(&base,"original_plan_json",|p|p["cases"][0]["inputs"]["value"]=json!(true)),
            1=>change(&base,"original_plan_json",|p|{let duplicate=p["cases"][0].clone();p["cases"].as_array_mut().unwrap().push(duplicate);}),
            2=>change(&base,"subject_json",|p|p["actor"]=json!("different-original")),
            3=>change(&base,"plan_json",|p|p["exports"]["first"][0]["expected"]["value"]=json!(false)),
            4=>change(&base,"observations_json",|p|p["cases"]=json!([])),
            _=>change(&base,"observations_json",|p|p["cases"][0]["outcome"]=json!({"kind":"python_exception","exception":{"format":"native-python-exception/1","class":"MemoryError","message":"resource failure"}})),
        });
        expected.push(None);
    }
    let outputs = evaluate(inputs).await;
    assert_eq!(outputs.len(), expected.len());
    for (index, (actual, wanted)) in outputs.into_iter().zip(expected).enumerate() {
        match wanted {
            Some((plan, comparison)) => {
                let actual = actual.unwrap_or_else(|e| panic!("case {index}: {e}"));
                assert_eq!(actual["0:1"]["ok"], plan, "case {index}");
                assert_eq!(actual["0:2"]["ok"], comparison, "case {index}");
                assert_eq!(actual["0:4"]["pass"], plan && comparison);
                if !plan {
                    assert_eq!(
                        actual["0:2"]["errors"],
                        json!([
                            "review plan is incomplete; candidate comparison was not performed"
                        ])
                    );
                }
            }
            None => assert!(
                actual.is_err(),
                "case {index}: malformed/technical input cannot produce a complete candidate verdict"
            ),
        }
    }
}
