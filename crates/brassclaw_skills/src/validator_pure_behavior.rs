//! Reusable comparison of an independent plan with original Pure case data.
//! Draft retention grants neither plan provenance nor complete behavioral Q1.
use serde_json::json;
use uuid::Uuid;

use crate::{
    component_revision::{ComponentRevisionDraft, REVISION_LIMITS, RevisionError},
    global_bootstrap_components::packaged_component_id,
    value_contract::{InputContract, ValueContract},
};

pub const PURE_BEHAVIOR_COMPARISON_SOURCE: &str = include_str!("validator_pure_behavior.py");

pub fn pure_behavior_comparison_draft(id: Uuid) -> Result<ComponentRevisionDraft, RevisionError> {
    let reader = packaged_component_id("validator:review-subject-reader");
    if id.is_nil() || id == reader {
        return Err(RevisionError::Invalid(
            "distinct behavior comparison identity required",
        ));
    }
    let text = json!({"type":"string","required":true,"checks":[]});
    let draft = ComponentRevisionDraft::from_json(&json!({
        "format":"component-revision/1","uuid":id,"class_code":22,
        "document":{
            "name":"compare-review-pure-behavior",
            "description":"Compare a separate pure-behavior-plan/1 with complete original settled-case projections for a standalone PythonCode subject. Require exactly every declared public export and nonempty distinct planned cases, matching immutable subject/candidate, actual export and typed inputs. Compare exact return or native Python exception data without bool/integer/float coercion; output-contract defects always fail and resource-origin exceptions are technical failures. Malformed, incomplete, duplicate, foreign or extra cases fail rather than disappearing from aggregation. The surrounding trusted review Recipe/owner must authenticate the plan provenance, every native case settlement and the actual component result. Case labels/counts and this data comparison do not prove semantic adequacy, valid/invalid/boundary coverage, full class Q1, human Q2, approval or activation. No candidate execution, host call, source substitution, Tool permission or persistence occurs here.",
            "consumer_tags":["05:validator"],"content":PURE_BEHAVIOR_COMPARISON_SOURCE,
            "includes":[],"dependency_registry":null,
            "input_contract":{"subject_json":text,"plan_json":text,"observations_json":text},
            "result_contract":super::rule_contract(),
            "preload":{"format":"python-preload/2","exports":{
                "compare_review_pure_behavior":{"symbol":"compare_review_pure_behavior","parameters":["inputs"],"mapping":true}
            },"private_functions":{"_pure_behavior_data":["value"],"_pure_behavior_equal":["left","right"],"_pure_behavior_outcome":["value","expected"]},
                "constants":[],"imports":["json"],"dependencies":[reader],"default_export":"compare_review_pure_behavior"}
        },"dependencies":[reader],"association":null
    }).to_string())?;
    InputContract::from_value(&draft.document()["input_contract"], REVISION_LIMITS)?;
    ValueContract::result_from_value(&draft.document()["result_contract"], REVISION_LIMITS)?;
    Ok(draft)
}
