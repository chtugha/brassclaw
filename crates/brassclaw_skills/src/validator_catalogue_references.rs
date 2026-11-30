//! Exact catalogue inventory references; not child approval or complete Q1.
use crate::component_revision::{ComponentRevisionDraft, REVISION_LIMITS, RevisionError};
use serde_json::json;
use uuid::Uuid;

pub const CATALOGUE_REFERENCES_SOURCE: &str = include_str!("validator_catalogue_references.py");

pub fn catalogue_references_draft(id: Uuid) -> Result<ComponentRevisionDraft, RevisionError> {
    let reader = crate::global_bootstrap_components::packaged_component_id(
        "validator:review-subject-reader",
    );
    if id.is_nil() || id == reader {
        return Err(RevisionError::Invalid(
            "distinct catalogue reference rule identity required",
        ));
    }
    let mut structure = super::rule_contract();
    structure["required"] = json!(true);
    let draft = ComponentRevisionDraft::from_json(&json!({
        "format":"component-revision/1","uuid":id,"class_code":22,
        "document":{"name":"check-review-catalogue-references",
            "description":"Check the original class-23 child inventory after its actual catalogue_structure result. Each direct child must be a declared retained dependency. Resolve optional task-group recipe_ids as exact Recipe names among those direct original children; reject missing, wrong-class and ambiguous names without using current rows, intent matching or transitive-only context. Metadata-only groups remain supported; opaque intent_index is nonexecuting audit data. The trusted observer must bind both rule inputs to the same sealed subject and the actual predecessor result. Membership neither approves nor executes children and this rule supplies no full Q1, human Q2 or activation.",
            "content":CATALOGUE_REFERENCES_SOURCE,"includes":[],"dependency_registry":null,
            "consumer_tags":["05:validator"],
            "input_contract":{"subject_json":{"type":"string","required":true,"checks":[]},"structure":structure},
            "result_contract":super::rule_contract(),
            "preload":{"format":"python-preload/2","exports":{
                "check_review_catalogue_references":{"symbol":"check_review_catalogue_references","parameters":["inputs"],"mapping":true}},
                "private_functions":{},"constants":[],"imports":[],"dependencies":[reader],"default_export":"check_review_catalogue_references"}},
        "dependencies":[reader],"association":null
    }).to_string())?;
    crate::value_contract::InputContract::from_value(
        &draft.document()["input_contract"],
        REVISION_LIMITS,
    )?;
    crate::value_contract::ValueContract::result_from_value(
        &draft.document()["result_contract"],
        REVISION_LIMITS,
    )?;
    Ok(draft)
}
