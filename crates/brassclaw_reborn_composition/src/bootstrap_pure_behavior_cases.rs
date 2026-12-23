//! Independent checking-function data/oracles for the existing contained owner.
//! Literal fixtures authenticate no operator plan, native Case or candidate Q1.
use super::*;
use cases::{Case, case, make_specs, rule, stop};

const PLAN: &str = "python_pure_behavior_plan";
const COMPARISON: &str = "python_pure_behavior_comparison";

pub(super) fn drafts() -> Result<BTreeMap<Uuid, ComponentRevisionDraft>, RebornBuildError> {
    use brassclaw_skills::validator_components as c;
    let mut drafts = c::pure_behavior_workflow_drafts().map_err(invalid)?;
    drafts.extend([
        c::pure_behavior_comparison_draft(packaged_component_id(
            "validator:pure-behavior-comparison",
        ))
        .map_err(invalid)?,
        c::review_subject_reader_draft(reader_id()).map_err(invalid)?,
        c::aggregate_draft(c::python_pure_structure_aggregate_id()).map_err(invalid)?,
    ]);
    Ok(drafts.into_iter().map(|d| (d.uuid(), d)).collect())
}

struct Data {
    subject: Value,
    original: Value,
    plan: Value,
    observed: Value,
}
impl Data {
    fn new() -> Result<Self, RebornBuildError> {
        let candidate = packaged_component_id("validator:pure-behavior-fixture:candidate");
        let submission = packaged_component_id("validator:pure-behavior-fixture:submission");
        let draft = ComponentRevisionDraft::from_json(&json!({
            "format":"component-revision/1","uuid":candidate,"class_code":22,
            "dependencies":[],"association":null,"document":{
                "content":"def boundary(inputs):\n    return inputs['value'] <= 5\n",
                "preload":{"format":"python-preload/2","exports":{"boundary":{
                    "symbol":"boundary","parameters":["inputs"],"mapping":true}},
                    "private_functions":{},"constants":[],"imports":[],"dependencies":[],"default_export":"boundary"}}}
        ).to_string()).map_err(invalid)?;
        let reference = Reference::from(draft.clone().at_version(1).map_err(invalid)?.reference());
        let subject_bytes = "Independent checking-function fixture; not a stored review";
        let subject = json!({"format":"component-validator-subject/1","submission_id":submission,
            "actor":"checking-function-fixture","subject_bytes":subject_bytes,
            "subject_checksum":evidence::checksum(subject_bytes),"candidate":{
                "reference":reference,"revision_bytes":draft.exact_bytes(),
                "revision":serde_json::from_str::<Value>(draft.exact_bytes()).map_err(invalid)?},
            "dependencies":[],"base_comparison":null});
        let returned = json!({"kind":"return","value":true});
        let original = json!({"format":"original-pure-behavior-plan/1","request":{
            "plan_id":packaged_component_id("validator:pure-behavior-fixture:plan"),
            "submission_id":submission,"source_view_checksum":"b".repeat(64),
            "exports":{"boundary":[
                {"inputs":{"value":5},"expected":returned,"categories":["valid","boundary"],"explanation":"Inclusive boundary returns true"},
                {"inputs":{"value":null},"expected":{"kind":"input_rejection"},"categories":["invalid"],"explanation":"Explicit null must not be a valid invocation"}]}},
            "reviewer":"independent-fixture-author","source_view_bytes":json!({"format":"pure-behavior-source-view/1","subject":subject}).to_string(),
            "preparation_bytes":"checking fixture data only","preparation_checksum":"c".repeat(64),
            "cases":[{"id":"accepted","export":"boundary","ordinal":0,"inputs":{"value":5},"bound_inputs":{"value":5}},
                {"id":"rejected","export":"boundary","ordinal":1,"inputs":{"value":null},"bound_inputs":null}]});
        let plan = json!({"format":"pure-behavior-plan/1","subject_checksum":subject["subject_checksum"],
            "candidate":reference,"exports":{"boundary":[{"case_id":"accepted","inputs":{"value":5},"expected":returned}]}});
        let observed = json!({"format":"pure-behavior-observations/1","subject_checksum":subject["subject_checksum"],
            "candidate":reference,"cases":[{"case_id":"accepted","export":"boundary","inputs":{"value":5},"outcome":returned}]});
        Ok(Self {
            subject,
            original,
            plan,
            observed,
        })
    }
    fn comparison(&self) -> Value {
        json!({"subject_json":self.subject.to_string(),"plan_json":self.plan.to_string(),"observations_json":self.observed.to_string()})
    }
    fn plan(&self) -> Value {
        json!({"subject_json":self.subject.to_string(),"original_plan_json":self.original.to_string(),"plan_json":self.plan.to_string()})
    }
    fn guarded(&self, coverage: Value) -> Value {
        let mut input = self.comparison();
        input["coverage"] = coverage;
        input
    }
    fn workflow(&self) -> Value {
        let mut input = self.comparison();
        input["original_plan_json"] = json!(self.original.to_string());
        input
    }
}

/// Literal whole-workflow oracle. This is not an authenticated original plan.
pub(super) struct WorkflowCase {
    pub(super) input: Value,
    pub(super) expected: (Value, Value),
}
pub(super) fn workflow_cases() -> Result<Vec<WorkflowCase>, RebornBuildError> {
    let complete = |data: Data, plan: Value, comparison: Value| WorkflowCase {
        input: data.workflow(),
        expected: (plan, comparison),
    };
    let mut cases = vec![complete(
        Data::new()?,
        rule(PLAN, &[]),
        rule(COMPARISON, &[]),
    )];
    for (outcome, error) in [
        (
            json!({"kind":"return","value":1}),
            "case accepted: actual outcome differs from the review expectation",
        ),
        (
            json!({"kind":"result_contract_violation","value":true}),
            "case accepted: candidate result violates its original contract",
        ),
    ] {
        let mut data = Data::new()?;
        data.observed["cases"][0]["outcome"] = outcome;
        cases.push(complete(data, rule(PLAN, &[]), rule(COMPARISON, &[error])));
    }
    let skipped = "review plan is incomplete; candidate comparison was not performed";
    let mut incomplete = Data::new()?;
    incomplete.original["request"]["exports"]["boundary"][0]["categories"] = json!(["boundary"]);
    cases.push(complete(
        incomplete,
        rule(
            PLAN,
            &["export boundary: a genuinely accepted valid invocation is required"],
        ),
        rule(COMPARISON, &[skipped]),
    ));
    let mut missing = Data::new()?;
    missing.original["request"]["exports"] = json!({});
    missing.original["cases"] = json!([]);
    missing.plan["exports"] = json!({});
    cases.push(complete(
        missing,
        rule(
            PLAN,
            &["review plan must cover every original public export"],
        ),
        rule(COMPARISON, &[skipped]),
    ));
    let mut raw = Data::new()?;
    raw.original["request"]["exports"]["boundary"][1]["inputs"] = json!([]);
    raw.original["cases"][1]["inputs"] = json!([]);
    cases.push(complete(raw, rule(PLAN, &[]), rule(COMPARISON, &[])));
    let mut invalid = Data::new()?;
    let invalid_expected = json!({"kind":"result_contract_violation","value":true});
    invalid.original["request"]["exports"]["boundary"][0]["expected"] = invalid_expected.clone();
    invalid.plan["exports"]["boundary"][0]["expected"] = invalid_expected;
    cases.push(complete(
        invalid,
        rule(
            PLAN,
            &["export boundary: supported expected outcome required"],
        ),
        rule(COMPARISON, &[skipped]),
    ));
    let mut exception = Data::new()?;
    let outcome = json!({"kind":"python_exception","exception":{"format":"native-python-exception/1","class":"ValueError","message":"domain invalid"}});
    exception.original["request"]["exports"]["boundary"][0]["expected"] = outcome.clone();
    exception.plan["exports"]["boundary"][0]["expected"] = outcome.clone();
    exception.observed["cases"][0]["outcome"] = outcome;
    cases.push(complete(exception, rule(PLAN, &[]), rule(COMPARISON, &[])));
    Ok(cases)
}

fn comparison_cases() -> Result<Vec<Case>, RebornBuildError> {
    let base = Data::new()?;
    let mut values = vec![case(
        "matching_boundary",
        base.comparison(),
        rule(COMPARISON, &[]),
    )];
    // Both sides must carry exact recursively typed values, including extrema,
    // nested missing/null and integer/boolean/float distinctions.
    for (name, value) in [
        (
            "nested",
            json!({"quoted Ü🙂":[null,true,1,1.0],"missing":{}}),
        ),
        ("integer_extrema", json!([i64::MIN, u64::MAX])),
        ("signed_zero", json!(-0.0)),
    ] {
        let mut data = Data::new()?;
        let outcome = json!({"kind":"return","value":value});
        data.plan["exports"]["boundary"][0]["expected"] = outcome.clone();
        data.observed["cases"][0]["outcome"] = outcome;
        values.push(case(name, data.comparison(), rule(COMPARISON, &[])));
    }
    for (name, value) in [
        ("boolean_integer", json!(1)),
        ("boolean_float", json!(1.0)),
        ("boolean_null", Value::Null),
    ] {
        let mut data = Data::new()?;
        data.observed["cases"][0]["outcome"]["value"] = value;
        values.push(case(
            name,
            data.comparison(),
            rule(
                COMPARISON,
                &["case accepted: actual outcome differs from the review expectation"],
            ),
        ));
    }
    for (name, field, value, error) in [
        (
            "export",
            "export",
            json!("other"),
            "case accepted: original export differs",
        ),
        (
            "inputs",
            "inputs",
            json!({"value":5.0}),
            "case accepted: original inputs differ",
        ),
        (
            "result_contract",
            "outcome",
            json!({"kind":"result_contract_violation","value":true}),
            "case accepted: candidate result violates its original contract",
        ),
    ] {
        let mut data = Data::new()?;
        data.observed["cases"][0][field] = value;
        values.push(case(name, data.comparison(), rule(COMPARISON, &[error])));
    }
    let mut exception = Data::new()?;
    let outcome = json!({"kind":"python_exception","exception":{"format":"native-python-exception/1","class":"ValueError","message":"domain invalid"}});
    exception.plan["exports"]["boundary"][0]["expected"] = outcome.clone();
    exception.observed["cases"][0]["outcome"] = outcome;
    values.push(case(
        "matching_domain_exception",
        exception.comparison(),
        rule(COMPARISON, &[]),
    ));
    exception.observed["cases"][0]["outcome"]["exception"]["class"] = json!("MemoryError");
    values.push(stop(
        "resource_exception",
        exception.comparison(),
        "resource-origin exception is not behavior evidence",
    ));
    let mut missing = Data::new()?;
    missing.observed["cases"] = json!([]);
    values.push(stop(
        "missing_observation",
        missing.comparison(),
        "every planned Pure case observation required",
    ));
    let mut swapped = Data::new()?;
    swapped.plan["subject_checksum"] = json!("0".repeat(64));
    values.push(stop(
        "swapped_subject",
        swapped.comparison(),
        "behavior plan differs from original subject",
    ));
    let mut duplicate = Data::new()?;
    let first = duplicate.observed["cases"][0].clone();
    duplicate.observed["cases"]
        .as_array_mut()
        .ok_or_else(|| invalid("fixture cases missing"))?
        .push(first);
    values.push(stop(
        "duplicate_observation",
        duplicate.comparison(),
        "distinct original planned observations required",
    ));
    Ok(values)
}
fn plan_cases() -> Result<Vec<Case>, RebornBuildError> {
    let base = Data::new()?;
    let mut values = vec![case(
        "complete_boundary_and_refusal",
        base.plan(),
        rule(PLAN, &[]),
    )];
    for (name, field, value, error) in [
        (
            "missing_valid",
            "categories",
            json!(["boundary"]),
            "export boundary: a genuinely accepted valid invocation is required",
        ),
        (
            "missing_boundary",
            "categories",
            json!(["valid"]),
            "export boundary: accepted boundary coverage or explicit reviewed rationale is required",
        ),
        (
            "blank_rationale",
            "explanation",
            json!("  "),
            "export boundary: independent case rationale required",
        ),
        (
            "unknown_category",
            "categories",
            json!(["valid", "boundary", "unknown"]),
            "export boundary: distinct supported case categories required",
        ),
    ] {
        let mut data = Data::new()?;
        data.original["request"]["exports"]["boundary"][0][field] = value;
        values.push(case(name, data.plan(), rule(PLAN, &[error])));
    }
    let mut empty = Data::new()?;
    empty.original["request"]["exports"] = json!({});
    empty.original["cases"] = json!([]);
    empty.plan["exports"] = json!({});
    values.push(case(
        "missing_public_export",
        empty.plan(),
        rule(
            PLAN,
            &["review plan must cover every original public export"],
        ),
    ));
    let mut expectation = Data::new()?;
    let invalid_expected = json!({"kind":"result_contract_violation","value":true});
    expectation.original["request"]["exports"]["boundary"][0]["expected"] =
        invalid_expected.clone();
    expectation.plan["exports"]["boundary"][0]["expected"] = invalid_expected;
    values.push(case(
        "unsupported_expectation",
        expectation.plan(),
        rule(
            PLAN,
            &["export boundary: supported expected outcome required"],
        ),
    ));
    let mut raw = Data::new()?;
    raw.original["request"]["exports"]["boundary"][1]["inputs"] = json!([]);
    raw.original["cases"][1]["inputs"] = json!([]);
    values.push(case(
        "whole_input_refused_as_data",
        raw.plan(),
        rule(PLAN, &[]),
    ));
    let mut changed = Data::new()?;
    changed.original["cases"][0]["inputs"]["value"] = json!(true);
    values.push(stop(
        "changed_native_binding",
        changed.plan(),
        "original requested inputs differ from native binding",
    ));
    let mut changed = Data::new()?;
    changed.plan["exports"]["boundary"][0]["expected"]["value"] = json!(false);
    values.push(stop(
        "changed_projection",
        changed.plan(),
        "complete projected accepted-case plan required",
    ));
    Ok(values)
}
fn guarded_cases() -> Result<Vec<Case>, RebornBuildError> {
    let base = Data::new()?;
    let negative = "review plan is incomplete; candidate comparison was not performed";
    let mut values = vec![
        case(
            "positive_plan",
            base.guarded(rule(PLAN, &[])),
            rule(COMPARISON, &[]),
        ),
        case(
            "negative_plan",
            base.guarded(rule(PLAN, &["incomplete"])),
            rule(COMPARISON, &[negative]),
        ),
        stop(
            "wrong_rule",
            base.guarded(rule("other", &[])),
            "original plan rule result required",
        ),
    ];
    let mut contradiction = rule(PLAN, &[]);
    contradiction["errors"] = json!(["incomplete"]);
    values.push(stop(
        "contradictory_rule",
        base.guarded(contradiction),
        "consistent actual plan rule result required",
    ));
    // A negative preceding rule must not attempt to parse contradictory downstream
    // comparison strings or manufacture a positive skip.
    let mut blocked = base.guarded(rule(PLAN, &["incomplete"]));
    blocked["observations_json"] = json!("unparsed invalid JSON");
    values.push(case(
        "negative_does_not_compare",
        blocked,
        rule(COMPARISON, &[negative]),
    ));
    Ok(values)
}
fn collector_cases() -> Vec<Case> {
    let first = rule(COMPARISON, &[]);
    let second = rule(PLAN, &[]);
    let positive = json!({COMPARISON:first,PLAN:second});
    let mut negative = positive.clone();
    negative[PLAN] = rule(PLAN, &["incomplete"]);
    let mut wrong = positive.clone();
    wrong[PLAN]["rule_id"] = json!(COMPARISON);
    vec![
        case("complete", positive, json!([first, second])),
        case("negative", negative.clone(), json!([first, negative[PLAN]])),
        stop("wrong_identity", wrong, "validator_rule_identity_invalid"),
    ]
}
fn receipt_cases() -> Result<Vec<Case>, RebornBuildError> {
    [false,true].into_iter().map(|negative|{
        let plan=if negative {rule(PLAN,&["incomplete"])} else {rule(PLAN,&[])};
        let comparison=rule(COMPARISON,&[]);
        let checks=json!([comparison,plan]);
        let aggregation=if negative {json!({"pass":false,"errors":[{"rule_id":PLAN,"errors":["incomplete"]}]})} else {json!({"pass":true,"errors":[]})};
        let input=json!({"plan":plan,"comparison":comparison,"checks":checks,"aggregation":aggregation});
        let expected=catalogue_cases::literal_json(&json!({"format":"validator-structural-receipt/1","results":{"0:1":plan,"0:2":comparison,"0:3":checks,"0:4":aggregation}}))?;
        Ok(case(if negative {"negative"} else {"positive"},input,json!(expected)))
    }).collect()
}
pub(super) fn specs() -> Result<Vec<Spec>, RebornBuildError> {
    let mut all = drafts()?;
    let encoder = encoder_draft()?;
    all.insert(encoder.uuid(), encoder);
    let galleries = [
        comparison_cases()?,
        plan_cases()?,
        guarded_cases()?,
        collector_cases(),
        receipt_cases()?,
    ];
    let subjects = pure_behavior_checker_ids()
        .into_iter()
        .zip(galleries)
        .zip(["rule", "rule", "rule", "checks", "encoded_text"])
        .map(|((id, values), kind)| {
            Ok((
                all.get(&id)
                    .ok_or_else(|| invalid("canonical behavior checker missing"))?
                    .clone(),
                Scope::Function,
                id,
                values,
                kind,
            ))
        })
        .collect::<Result<Vec<_>, RebornBuildError>>()?;
    make_specs(&all, &[], subjects)
}
