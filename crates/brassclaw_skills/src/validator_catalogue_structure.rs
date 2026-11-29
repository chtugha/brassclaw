//! One reusable catalogue-data check, not a complete class-23 Q1 or approval.
use crate::component_revision::{ComponentRevisionDraft, REVISION_LIMITS, RevisionError};
use serde_json::json;
use uuid::Uuid;

pub const CATALOGUE_STRUCTURE_SOURCE: &str = include_str!("validator_catalogue_structure.py");

pub fn catalogue_structure_draft(id: Uuid) -> Result<ComponentRevisionDraft, RevisionError> {
    let reader = crate::global_bootstrap_components::packaged_component_id(
        "validator:review-subject-reader",
    );
    if id == reader {
        return Err(RevisionError::Invalid(
            "distinct catalogue rule identity required",
        ));
    }
    let draft = ComponentRevisionDraft::from_json(&json!({
        "format":"component-revision/1","uuid":id,"class_code":22,
        "document":{"name":"check-review-catalogue-structure",
            "description":"Check the actual class-23 catalogue text/group/child metadata in a complete retained subject. Preserve both current task-group forms and opaque audit metadata. Child UUIDs need distinct exact retained context; membership supplies no approval. Recipe names remain documentation, never UUIDs or matching commands. Reject executable component declarations. This invokes no candidate, Tool or model and establishes neither semantic/workflow coherence, complete class Q1, human Q2 nor activation.",
            "content":CATALOGUE_STRUCTURE_SOURCE,"includes":[],"dependency_registry":null,
            "consumer_tags":["05:validator"],
            "input_contract":{"subject_json":{"type":"string","required":true,"checks":[]}},
            "result_contract":super::rule_contract(),
            "preload":{"format":"python-preload/2","exports":{
                "check_review_catalogue_structure":{"symbol":"check_review_catalogue_structure","parameters":["inputs"],"mapping":true}},
                "private_functions":{"_validator_catalogue_uuid":["value"]},
                "constants":["_CATALOGUE_NAME_MAX_CHARS","_CATALOGUE_DESCRIPTION_MAX_CHARS"],
                "imports":[],"dependencies":[reader],"default_export":"check_review_catalogue_structure"}},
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
