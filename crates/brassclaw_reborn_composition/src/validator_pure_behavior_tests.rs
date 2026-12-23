//! Actual retained definition inspection and native execution of the reusable
//! comparison function. Fixture data here does not authenticate case provenance.
#![cfg(all(test, feature = "skills-db"))]

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use brassclaw_engine::{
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
    component_revision::{ComponentRevisionDraft, REVISION_LIMITS, RetainedComponentSnapshot},
    global_bootstrap_components::packaged_component_id,
    validator_components::{
        PURE_BEHAVIOR_COMPARISON_SOURCE, REVIEW_SUBJECT_READER_SOURCE,
        pure_behavior_comparison_draft, review_subject_reader_draft,
    },
    value_contract::{InputContract, ValueContract},
};
use serde_json::{Value, json};
use uuid::Uuid;

pub(crate) async fn evaluate(cases: Vec<Value>) -> Vec<Value> {
    let checker =
        pure_behavior_comparison_draft(packaged_component_id("validator:pure-behavior-comparison"))
            .unwrap();
    let reader =
        review_subject_reader_draft(packaged_component_id("validator:review-subject-reader"))
            .unwrap();
    let recipe = Uuid::new_v4();
    let document = checker.document();
    let bindings: serde_json::Map<_, _> = ["subject_json", "plan_json", "observations_json"]
        .into_iter()
        .map(|name| {
            (
                name.to_owned(),
                json!({"kind":"task_input","reference":format!("{{{{vars.{name}}}}}")}),
            )
        })
        .collect();
    let workflow = ComponentRevisionDraft::from_json(&json!({
        "format":"component-revision/1","uuid":recipe,"class_code":21,
        "document":{
            "variants":[{"variant_key":"selected","step_link":"0:1-0:E","intent_examples":[],"variable_patterns":[]}],
            "step_descriptions":[{"desc_idx":0,"label":"Compare original Pure cases","yaml_source":"","steps":[
                {"stepnumber":1,"knowledge":"orchestrator","goal":"Compare every planned original case","content":"","type":"component","include":[checker.uuid()]}
            ]}],"input_layouts":{"selected":{"format":"recipe-input-layout/1","task_inputs":document["input_contract"],"steps":{"0:1":bindings}}}
        },"dependencies":[checker.uuid()],"association":null
    }).to_string()).unwrap();
    let snapshot = Arc::new(
        RetainedComponentSnapshot::new(
            &[recipe],
            vec![
                workflow.at_version(1).unwrap(),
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
    let inspected =
        InspectedRetainedProgram::inspect(RetainedProgram::Unbound(Arc::new(program)), &worker)
            .await
            .unwrap();
    let pure = inspected.pure_component(checker.uuid()).unwrap();
    assert_eq!(pure.components().len(), 2);
    assert_eq!(pure.export_invocations().len(), 1);
    assert_eq!(
        inspected.invocation("0:1"),
        Some("result = compare_review_pure_behavior(inputs=inputs)")
    );
    let inputs = InputContract::from_value(&document["input_contract"], REVISION_LIMITS).unwrap();
    let bound = cases
        .iter()
        .map(|case| Value::Object(inputs.bind(case).unwrap()))
        .collect::<Vec<_>>();
    let limits = UtilityLimits::from_execution(Default::default()).unwrap();
    // Runtime data remains injected typed values. This development wrapper
    // preserves actual refusals separately from the function's negative result.
    let source = format!(
        "{REVIEW_SUBJECT_READER_SOURCE}\n{PURE_BEHAVIOR_COMPARISON_SOURCE}\ndef run_cases(cases):\n    results = []\n    for case in cases:\n        try:\n            results.append(compare_review_pure_behavior(case))\n        except ValueError as error:\n            results.append({{'refused':str(error)}})\n    return results\nrun_cases(cases)\n"
    );
    let UtilityOutput::Evaluated { value, stdout } = utility::execute(
        &worker,
        UtilityRequest::Evaluate {
            source,
            inputs: BTreeMap::from([("cases".into(), json!(bound))]),
            bounds: limits.bounds,
            max_compute_time: Duration::from_secs(10),
        },
        limits.process,
    )
    .await
    .unwrap() else {
        panic!("actual native behavior comparison required")
    };
    assert!(stdout.is_empty());
    let values = value.as_array().unwrap().clone();
    assert_eq!(values.len(), cases.len());
    let output =
        ValueContract::result_from_value(&document["result_contract"], REVISION_LIMITS).unwrap();
    for value in &values {
        if value.get("refused").is_none() {
            output.validate(value).unwrap();
            assert_eq!(value["rule_id"], "python_pure_behavior_comparison");
        }
    }
    values
}

#[tokio::test]
async fn native_pure_behavior_comparison_checks_complete_typed_original_cases() {
    let candidate = Uuid::new_v4();
    let draft = ComponentRevisionDraft::from_json(&json!({
        "format":"component-revision/1","uuid":candidate,"class_code":22,"dependencies":[],"association":null,
        "document":{"content":"def first(inputs):\n    return inputs['value']\n\ndef second(inputs):\n    return inputs['value']\n",
            "preload":{"format":"python-preload/2","exports":{
                "first":{"symbol":"first","parameters":["inputs"],"mapping":true},
                "second":{"symbol":"second","parameters":["inputs"],"mapping":true}},
                "private_functions":{},"constants":[],"imports":[],"dependencies":[],"default_export":"first"}}
    }).to_string()).unwrap();
    let reference = json!({"uuid":candidate,"class_code":22,"version":1,"checksum":hex::encode(draft.clone().at_version(1).unwrap().reference().checksum)});
    let subject = json!({"format":"installation-validator-subject/1","subject_id":candidate,"subject_bytes":"independent comparison fixture","subject_checksum":"a".repeat(64),
        "candidate":{"reference":reference,"revision_bytes":draft.exact_bytes(),"revision":serde_json::from_str::<Value>(draft.exact_bytes()).unwrap()},"dependencies":[],"base_comparison":null});
    let returned = json!({"kind":"return","value":{"values":[1,null,true,1.0],"missing":{}}});
    let exception = json!({"kind":"python_exception","exception":{"format":"native-python-exception/1","class":"ValueError","message":"domain invalid"}});
    let plan = json!({"format":"pure-behavior-plan/1","subject_checksum":subject["subject_checksum"],"candidate":reference,
        "exports":{"first":[{"case_id":"first-valid","inputs":{"value":1},"expected":returned}],
            "second":[{"case_id":"second-invalid","inputs":{"value":-1},"expected":exception}]}});
    let observed = json!({"format":"pure-behavior-observations/1","subject_checksum":subject["subject_checksum"],"candidate":reference,
        "cases":[{"case_id":"second-invalid","export":"second","inputs":{"value":-1},"outcome":exception},
            {"case_id":"first-valid","export":"first","inputs":{"value":1},"outcome":returned}]});
    let encode = |plan: &Value, observations: &Value| json!({"subject_json":subject.to_string(),"plan_json":plan.to_string(),"observations_json":observations.to_string()});
    let mut cases = vec![encode(&plan, &observed)];
    let mut wanted =
        vec![json!({"rule_id":"python_pure_behavior_comparison","ok":true,"errors":[]})];
    // Genuine typed-data mismatches, including nested bool/int/float and missing
    // versus null, must never inherit Python's permissive equality.
    for replacement in [json!(false), json!(1.0), json!(null), json!("1")] {
        let mut changed = observed.clone();
        changed["cases"][1]["inputs"]["value"] = replacement;
        cases.push(encode(&plan, &changed));
        wanted.push(json!({"rule_id":"python_pure_behavior_comparison","ok":false,"errors":["case first-valid: original inputs differ"]}));
    }
    for replacement in [
        json!([true, null, true, 1.0]),
        json!([1, null, 1, 1.0]),
        json!([1, null, true, 1]),
        json!([1, null, true]),
        json!([1, null, true, 1.0, 0]),
    ] {
        let mut changed = observed.clone();
        changed["cases"][1]["outcome"]["value"]["values"] = replacement;
        cases.push(encode(&plan, &changed));
        wanted.push(json!({"rule_id":"python_pure_behavior_comparison","ok":false,"errors":["case first-valid: actual outcome differs from the review expectation"]}));
    }
    let mut changed = observed.clone();
    changed["cases"][1]["outcome"]["value"]["missing"] = json!({"extra":null});
    cases.push(encode(&plan, &changed));
    wanted.push(json!({"rule_id":"python_pure_behavior_comparison","ok":false,"errors":["case first-valid: actual outcome differs from the review expectation"]}));
    let mut changed = observed.clone();
    changed["cases"][1]["outcome"] = json!({"kind":"result_contract_violation","value":1});
    cases.push(encode(&plan, &changed));
    wanted.push(json!({"rule_id":"python_pure_behavior_comparison","ok":false,"errors":["case first-valid: candidate result violates its original contract"]}));
    let mut changed = observed.clone();
    changed["cases"][0]["outcome"]["exception"]["class"] = json!("TypeError");
    cases.push(encode(&plan, &changed));
    wanted.push(json!({"rule_id":"python_pure_behavior_comparison","ok":false,"errors":["case second-invalid: actual outcome differs from the review expectation"]}));
    let mut zero_plan = plan.clone();
    zero_plan["exports"]["first"][0]["inputs"]["value"] = json!(0.0);
    zero_plan["exports"]["first"][0]["expected"]["value"] = json!(-0.0);
    let mut zero_observed = observed.clone();
    zero_observed["cases"][1]["inputs"]["value"] = json!(-0.0);
    zero_observed["cases"][1]["outcome"]["value"] = json!(0.0);
    cases.push(encode(&zero_plan, &zero_observed));
    wanted.push(json!({"rule_id":"python_pure_behavior_comparison","ok":false,"errors":[
        "case first-valid: original inputs differ", "case first-valid: actual outcome differs from the review expectation"]}));
    let mut rejected = Vec::new();
    let mut p = plan.clone();
    p["exports"]["second"] = json!([]);
    rejected.push((p, observed.clone()));
    let mut p = plan.clone();
    p["exports"].as_object_mut().unwrap().remove("second");
    rejected.push((p, observed.clone()));
    let mut p = plan.clone();
    p["exports"]["second"][0]["case_id"] = json!("first-valid");
    rejected.push((p, observed.clone()));
    let mut p = plan.clone();
    p["exports"]["first"][0]["expected"] = json!({"kind":"result_contract_violation","value":1});
    rejected.push((p, observed.clone()));
    let mut p = plan.clone();
    p["subject_checksum"] = json!("b".repeat(64));
    rejected.push((p, observed.clone()));
    let mut p = plan.clone();
    p["candidate"]["version"] = json!(2);
    rejected.push((p, observed.clone()));
    let mut o = observed.clone();
    o["cases"] = json!([]);
    rejected.push((plan.clone(), o));
    let mut o = observed.clone();
    o["cases"].as_array_mut().unwrap().pop();
    rejected.push((plan.clone(), o));
    let mut o = observed.clone();
    o["cases"]
        .as_array_mut()
        .unwrap()
        .push(observed["cases"][0].clone());
    rejected.push((plan.clone(), o));
    let mut o = observed.clone();
    o["cases"][0]["case_id"] = json!("foreign");
    rejected.push((plan.clone(), o));
    let mut o = observed.clone();
    o["candidate"]["checksum"] = json!("b".repeat(64));
    rejected.push((plan.clone(), o));
    for kind in ["MemoryError", "TimeoutError", "RecursionError"] {
        let mut o = observed.clone();
        o["cases"][0]["outcome"]["exception"]["class"] = json!(kind);
        rejected.push((plan.clone(), o));
    }
    let comparisons = wanted.len();
    cases.extend(rejected.iter().map(|(p, o)| encode(p, o)));
    let mut raw_refusals = 0;
    for field in ["plan_json", "observations_json"] {
        for token in ["NaN", "Infinity", "-Infinity", "18446744073709551616"] {
            let mut input = encode(&plan, &observed);
            // JSON strings are the actual public data interface. Value cannot
            // represent NaN/Infinity, so do not silently turn these into null.
            let malformed = input[field].as_str().unwrap().replacen(
                "\"value\":1",
                &format!("\"value\":{token}"),
                1,
            );
            assert_ne!(malformed, input[field].as_str().unwrap());
            input[field] = json!(malformed);
            cases.push(input);
            raw_refusals += 1;
        }
    }
    let actual = evaluate(cases).await;
    assert_eq!(actual[..comparisons], wanted);
    assert_eq!(actual.len(), comparisons + rejected.len() + raw_refusals);
    for result in &actual[comparisons..] {
        assert!(
            result["refused"]
                .as_str()
                .is_some_and(|text| !text.is_empty()),
            "{result}"
        );
    }
}
