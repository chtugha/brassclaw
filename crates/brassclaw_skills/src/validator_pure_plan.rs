//! Fixed private Pure plan/comparison checking graph. These drafts neither
//! authenticate originals nor grant complete Q1, semantic adequacy or approval.
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    component_revision::{ComponentRevisionDraft, REVISION_LIMITS, RevisionError},
    global_bootstrap_components::packaged_component_id,
    value_contract::{InputContract, ValueContract},
};

pub const PURE_BEHAVIOR_PLAN_SOURCE: &str = include_str!("validator_pure_plan.py");
pub const PURE_BEHAVIOR_GUARDED_COMPARISON_SOURCE: &str =
    include_str!("validator_pure_plan_comparison.py");
pub const PURE_BEHAVIOR_RULE_IDS: [&str; 2] = [
    "python_pure_behavior_plan",
    "python_pure_behavior_comparison",
];
fn id(part: &str) -> Uuid {
    packaged_component_id(&format!("validator:pure-behavior-{part}"))
}
fn text() -> Value {
    json!({"type":"string","required":true,"checks":[]})
}
fn checker(
    component: Uuid,
    export: &str,
    source: &str,
    description: &str,
    inputs: Value,
    imports: &[&str],
) -> Result<ComponentRevisionDraft, RevisionError> {
    let comparison = id("comparison");
    if component.is_nil() || component == comparison {
        return Err(RevisionError::Invalid(
            "distinct Pure checking identity required",
        ));
    }
    let draft = ComponentRevisionDraft::from_json(
        &json!({
            "format":"component-revision/1","uuid":component,"class_code":22,
            "document":{"name":export,"description":description,"consumer_tags":["05:validator"],
                "content":source,"includes":[],"dependency_registry":null,
                "input_contract":inputs,"result_contract":super::rule_contract(),
                "preload":{"format":"python-preload/2","exports":{
                    export:{"symbol":export,"parameters":["inputs"],"mapping":true}},
                    "private_functions":{},"constants":[],"imports":imports,
                    "dependencies":[comparison],"default_export":export}},
            "dependencies":[comparison],"association":null
        })
        .to_string(),
    )?;
    InputContract::from_value(&draft.document()["input_contract"], REVISION_LIMITS)?;
    ValueContract::result_from_value(&draft.document()["result_contract"], REVISION_LIMITS)?;
    Ok(draft)
}

/// The exact retained comparator dependency owns the declared data/equality/
/// outcome helpers and its subject-reader dependency. Reuse those symbols via
/// the supported dependency closure, without copying conflicting definitions,
/// changing the comparator bytes or exposing a new public helper export.
pub fn pure_behavior_plan_draft(component: Uuid) -> Result<ComponentRevisionDraft, RevisionError> {
    checker(
        component,
        "check_review_pure_plan",
        PURE_BEHAVIOR_PLAN_SOURCE,
        "Check complete original-pure-behavior-plan/1 review data for every original public standalone PythonCode export. Join every native binding observation to its exact requested input/ordinal and the complete accepted-case comparison projection. Require explicit valid, invalid and boundary coverage or a recorded not-applicable rationale where permitted; binding refusals must expect input_rejection and never pretend to execute a candidate. Missing coverage, contradictory labels, missing rationale and invalid expectations produce negative plan diagnostics. Malformed or swapped original data is refused. Reuse the exact comparator's declared private data/equality/outcome helpers and transitive subject reader. This checks necessary review data only: labels/counts and rationales do not prove semantic adequacy. The trusted owner must authenticate Source/plan/case custody and exact-view human review must establish meaningfulness. No candidate execution, host call, Q1/Q2, approval or activation.",
        json!({"subject_json":text(),"original_plan_json":text(),"plan_json":text()}),
        &["json"],
    )
}
pub fn pure_behavior_guarded_comparison_draft(
    component: Uuid,
) -> Result<ComponentRevisionDraft, RevisionError> {
    let mut rule = super::rule_contract();
    rule["required"] = json!(true);
    checker(
        component,
        "compare_review_pure_behavior_after_plan",
        PURE_BEHAVIOR_GUARDED_COMPARISON_SOURCE,
        "Consume the actual preceding python_pure_behavior_plan rule through the retained Recipe result edge. Refuse malformed/contradictory rule data. A negative plan emits an explicit negative comparison diagnostic stating that candidate comparison was not performed. A positive plan invokes the unchanged exact compare_review_pure_behavior dependency on all original subject/plan/observations data. Never invent a positive skip, execute the candidate, authenticate caller data or grant Q1/Q2, semantic adequacy, approval or activation.",
        json!({"subject_json":text(),"plan_json":text(),"observations_json":text(),"coverage":rule}),
        &[],
    )
}
pub fn pure_behavior_workflow_id() -> Uuid {
    id("workflow")
}

/// New workflow-owned drafts only. Resolve the unchanged comparator and subject
/// reader and the independently qualified generic Source aggregate through their
/// existing constructors/store. Keep historical private aggregate revisions and
/// old workflow pins intact. One fixed graph regardless of original Case count;
/// no native candidate invocations occur in this graph.
pub fn pure_behavior_workflow_drafts() -> Result<Vec<ComponentRevisionDraft>, RevisionError> {
    let plan = pure_behavior_plan_draft(id("plan"))?;
    let comparison = pure_behavior_guarded_comparison_draft(id("guarded-comparison"))?;
    let rule_ids = PURE_BEHAVIOR_RULE_IDS.map(str::to_owned);
    let collect = super::collect_draft(id("collect"), &rule_ids)?;
    let aggregate = super::aggregate_draft(super::python_pure_structure_aggregate_id())?;
    let mut rule = super::rule_contract();
    rule["required"] = json!(true);
    let mut aggregation = aggregate.document()["result_contract"].clone();
    aggregation["required"] = json!(true);
    let receipt_source = "def encode_pure_behavior_receipt(inputs):\n    import json\n    return json.dumps({'format':'validator-structural-receipt/1','results':{'0:1':inputs['plan'],'0:2':inputs['comparison'],'0:3':inputs['checks'],'0:4':inputs['aggregation']}})\n";
    let receipt = ComponentRevisionDraft::from_json(&json!({
        "format":"component-revision/1","uuid":id("receipt"),"class_code":22,
        "document":{"name":"encode-pure-behavior-receipt",
            "description":"Encode every actual selected plan/comparison/collection/aggregate result in the existing generic validator receipt map. No missing results, review verdict, approval or persistence is manufactured.",
            "content":receipt_source,"includes":[],"dependency_registry":null,
            "input_contract":{"plan":rule,"comparison":rule,"checks":{
                "type":"list","required":true,"checks":[],"items":super::rule_contract()},"aggregation":aggregation},
            "result_contract":{"type":"string"},
            "preload":{"format":"python-preload/2","exports":{"encode_pure_behavior_receipt":{
                "symbol":"encode_pure_behavior_receipt","parameters":["inputs"],"mapping":true}},
                "private_functions":{},"constants":[],"imports":["json"],"dependencies":[],"default_export":"encode_pure_behavior_receipt"}},
        "dependencies":[],"association":null
    }).to_string())?;
    InputContract::from_value(&receipt.document()["input_contract"], REVISION_LIMITS)?;
    ValueContract::result_from_value(&receipt.document()["result_contract"], REVISION_LIMITS)?;
    let input =
        |name: &str| json!({"kind":"task_input","reference":format!("{{{{vars.{name}}}}}")});
    let result = |step: &str| json!({"kind":"result","step_id":step,"path":[]});
    let steps = [(&plan,"Check original plan data"),(&comparison,"Compare actual original outcomes"),
        (&collect,"Collect both actual rule results"),(&aggregate,"Aggregate exact required rules"),
        (&receipt,"Encode complete actual results")].into_iter().enumerate().map(|(index,(draft,goal))|{
        json!({"stepnumber":index+1,"knowledge":"orchestrator","goal":goal,"content":"","type":"component","include":[draft.uuid()]})
    }).collect::<Vec<_>>();
    let workflow = ComponentRevisionDraft::from_json(&json!({
        "format":"component-revision/1","uuid":pure_behavior_workflow_id(),"class_code":21,
        "document":{"name":"check-original-pure-behavior",
            "description":"Private fixed review-data checking Recipe: original plan coverage, guarded unchanged comparison, exact collection/aggregation and complete receipt. Authenticate original Source/plan/case bindings before supplying data. Separate positive Source prerequisites, meaningful semantic review, full-Q1 qualification/settlement, human Q2 and approval/publication are required; this draft and its observations grant none. Not an ordinary intent/MCP workflow.",
            "validates_class_code":22,"consumer_tags":["05:validator"],
            "validator_coverage":{"format":"validator-coverage/1","rules":[
                {"rule_id":PURE_BEHAVIOR_RULE_IDS[0],"step_id":"0:1"},
                {"rule_id":PURE_BEHAVIOR_RULE_IDS[1],"step_id":"0:2"}],
                "aggregate_step":"0:4","receipt_step":"0:5"},
            "variants":[{"variant_key":"original-pure-behavior","step_link":"0:1-0:E","intent_examples":[],"variable_patterns":[]}],
            "step_descriptions":[{"desc_idx":0,"label":"Check original Pure behavior data","yaml_source":"","steps":steps}],
            "input_layouts":{"original-pure-behavior":{"format":"recipe-input-layout/1",
                "task_inputs":{"subject_json":text(),"original_plan_json":text(),"plan_json":text(),"observations_json":text()},
                "steps":{"0:1":{"subject_json":input("subject_json"),"original_plan_json":input("original_plan_json"),"plan_json":input("plan_json")},
                    "0:2":{"subject_json":input("subject_json"),"plan_json":input("plan_json"),"observations_json":input("observations_json"),"coverage":result("0:1")},
                    "0:3":{PURE_BEHAVIOR_RULE_IDS[0]:result("0:1"),PURE_BEHAVIOR_RULE_IDS[1]:result("0:2")},
                    "0:4":{"required_rule_ids":{"kind":"constant","value":PURE_BEHAVIOR_RULE_IDS},"checks":result("0:3")},
                    "0:5":{"plan":result("0:1"),"comparison":result("0:2"),"checks":result("0:3"),"aggregation":result("0:4")}}}},
            "invocations":{"original-pure-behavior":{"0:1":"check_review_pure_plan","0:2":"compare_review_pure_behavior_after_plan","0:3":"collect_validator_checks","0:4":"aggregate_validator_checks","0:5":"encode_pure_behavior_receipt"}}},
        "dependencies":[plan.uuid(),comparison.uuid(),collect.uuid(),aggregate.uuid(),receipt.uuid()],"association":null
    }).to_string())?;
    Ok(vec![plan, comparison, collect, receipt, workflow])
}
