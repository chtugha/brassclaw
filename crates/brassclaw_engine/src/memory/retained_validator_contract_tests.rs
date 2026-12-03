#![cfg(test)]

//! Exercise the actual retained Recipe/input preparation boundary. These are
//! schema regressions, not candidate execution or full-Q1 qualification.
use std::sync::Arc;

use brassclaw_skills::{
    component_revision::{ComponentRevisionDraft, RetainedComponentSnapshot},
    global_bootstrap_components::packaged_component_id,
    validator_components::{
        STRUCTURAL_PRESENCE_SOURCE, VALIDATOR_CLASS_CODES, catalogue_references_draft,
        catalogue_structure_draft, review_subject_reader_draft, structural_validator_aggregate_id,
        structural_validator_collect_id, structural_validator_receipt_id,
        structural_validator_recipe_drafts, structural_validator_recipe_id,
    },
};
use serde_json::{Value, json};
use uuid::Uuid;

use super::RetainedValidatorCoverage;
use crate::memory::{
    retained_inputs::prepare_retained_unbound_program,
    retained_instruction::{WorkflowClass, compile_retained_recipe},
};

fn canonical(class: i16) -> Vec<Value> {
    let mut drafts =
        structural_validator_recipe_drafts(class, "schema regression", STRUCTURAL_PRESENCE_SOURCE)
            .unwrap();
    if class == 23 {
        drafts.extend([
            catalogue_references_draft(packaged_component_id("validator:catalogue-references"))
                .unwrap(),
            catalogue_structure_draft(packaged_component_id("validator:catalogue-structure"))
                .unwrap(),
            review_subject_reader_draft(packaged_component_id("validator:review-subject-reader"))
                .unwrap(),
        ]);
    }
    drafts
        .iter()
        .map(|draft| serde_json::from_str(draft.exact_bytes()).unwrap())
        .collect()
}

fn document(drafts: &mut [Value], id: Uuid) -> &mut Value {
    &mut drafts
        .iter_mut()
        .find(|value| value["uuid"] == id.to_string())
        .unwrap()["document"]
}

fn coverage(drafts: Vec<Value>, class: i16) -> Result<RetainedValidatorCoverage, &'static str> {
    let root = structural_validator_recipe_id(class);
    let snapshot = RetainedComponentSnapshot::new(
        &[root],
        drafts
            .iter()
            .map(|value| {
                ComponentRevisionDraft::from_json(&value.to_string())
                    .unwrap()
                    .at_version(1)
                    .unwrap()
            })
            .collect(),
    )
    .unwrap();
    let instruction = compile_retained_recipe(
        Arc::new(snapshot),
        root,
        &format!("validator-class-{class}"),
        WorkflowClass::Deterministic,
    )
    .unwrap();
    // Every negative fixture must first remain a well-typed general Recipe.
    // Refusal must come from validator coverage, not an unrelated parser/edge.
    let program = prepare_retained_unbound_program(instruction).unwrap();
    RetainedValidatorCoverage::from_inputs(program.inputs())
}

#[test]
fn canonical_and_historical_validator_contracts_remain_preparable() {
    for class in VALIDATOR_CLASS_CODES {
        assert!(coverage(canonical(*class), *class).is_ok(), "class {class}");
    }
    let originals: Value = serde_json::from_str(include_str!(
        "../../../brassclaw_skills/tests/fixtures/structural_recipe_constructor_v1.json"
    ))
    .unwrap();
    for class in VALIDATOR_CLASS_CODES {
        let drafts = originals["classes"][class.to_string()]["drafts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|bytes| serde_json::from_str(bytes.as_str().unwrap()).unwrap())
            .collect();
        assert!(coverage(drafts, *class).is_ok(), "historical class {class}");
    }
    let original: Value = serde_json::from_str(include_str!(
        "../../../brassclaw_skills/tests/fixtures/catalogue_structural_constructor_v2.json"
    ))
    .unwrap();
    let mut drafts = original["drafts"].as_array().unwrap().clone();
    drafts.extend([
        serde_json::from_str(
            catalogue_structure_draft(packaged_component_id("validator:catalogue-structure"))
                .unwrap()
                .exact_bytes(),
        )
        .unwrap(),
        serde_json::from_str(
            review_subject_reader_draft(packaged_component_id("validator:review-subject-reader"))
                .unwrap()
                .exact_bytes(),
        )
        .unwrap(),
    ]);
    assert!(coverage(drafts, 23).is_ok(), "original two-rule class 23");
}

#[test]
fn recursively_incomplete_aggregate_diagnostics_are_not_validator_coverage() {
    let mutations = [
        ("/fields/errors/items", json!({"type":"string","checks":[]})),
        ("/fields/errors/items/nullable", json!(true)),
        ("/fields/errors/items/allow_extra_fields", json!(true)),
        ("/fields/errors/items/fields/rule_id/required", json!(false)),
        ("/fields/errors/items/fields/rule_id/nullable", json!(true)),
        ("/fields/errors/items/fields/errors/required", json!(false)),
        ("/fields/errors/items/fields/errors/nullable", json!(true)),
        (
            "/fields/errors/items/fields/errors/items",
            json!({"type":"boolean","checks":[]}),
        ),
        (
            "/fields/errors/items/fields/errors/items/nullable",
            json!(true),
        ),
    ];
    for (path, value) in mutations {
        let mut drafts = canonical(22);
        let mut result =
            document(&mut drafts, structural_validator_aggregate_id(22))["result_contract"].clone();
        // pointer_mut cannot insert an absent nullable property: split the last
        // object key and use normal Value indexing for that actual field.
        let (parent, field) = path.rsplit_once('/').unwrap();
        result.pointer_mut(parent).unwrap()[field] = value;
        if path.ends_with("/allow_extra_fields") {
            result.pointer_mut(parent).unwrap()["extra_fields"] =
                json!({"type":"string","checks":[]});
        }
        document(&mut drafts, structural_validator_aggregate_id(22))["result_contract"] =
            result.clone();
        result["required"] = json!(true);
        document(&mut drafts, structural_validator_receipt_id(22))["input_contract"]["aggregate"] =
            result;
        assert!(
            matches!(
                coverage(drafts, 22),
                Err("aggregation result contract is incomplete")
            ),
            "{path}"
        );
    }
}

#[test]
fn collector_must_return_complete_nonnullable_rule_results() {
    for mutation in ["list_nullable", "item_nullable", "wrong_item_type"] {
        let mut drafts = canonical(22);
        let mut result =
            document(&mut drafts, structural_validator_collect_id(22))["result_contract"].clone();
        match mutation {
            "list_nullable" => result["nullable"] = json!(true),
            "item_nullable" => result["items"]["nullable"] = json!(true),
            "wrong_item_type" => result["items"] = json!({"type":"string","checks":[]}),
            _ => unreachable!(),
        }
        document(&mut drafts, structural_validator_collect_id(22))["result_contract"] =
            result.clone();
        result["required"] = json!(true);
        document(&mut drafts, structural_validator_aggregate_id(22))["input_contract"]["checks"] =
            result.clone();
        document(&mut drafts, structural_validator_receipt_id(22))["input_contract"]["collect_result"] =
            result;
        assert!(
            matches!(
                coverage(drafts, 22),
                Err("collection result contract is incomplete")
            ),
            "{mutation}"
        );
    }
}

#[test]
fn nullable_receipt_is_not_the_required_string_contract() {
    let mut drafts = canonical(22);
    document(&mut drafts, structural_validator_receipt_id(22))["result_contract"]["nullable"] =
        json!(true);
    assert!(matches!(
        coverage(drafts, 22),
        Err("receipt step result contract must be string")
    ));
}
