//! Independent inputs/oracles for the existing contained qualification owner.
//! These are checking-function cases, never candidate approval or child execution.
use super::*;
use cases::{Case, case, make_specs, rule, stop};
use serde::Serialize;
use std::io::{self, Write};

const STRUCTURE: &str = "catalogue_structure";
const REFERENCES: &str = "catalogue_workflow_references";
const PRESENCE: &str = "structural_presence";

pub(super) fn entry(id: Uuid, class: i16, document: Value, dependencies: Vec<Uuid>) -> Value {
    let revision = json!({"format":"component-revision/1","uuid":id,"class_code":class,
        "document":document,"dependencies":dependencies,"association":null});
    let bytes = revision.to_string();
    json!({"reference":{"uuid":id,"class_code":class,"version":1,
        "checksum":evidence::checksum(&bytes)},"revision_bytes":bytes,"revision":revision})
}
pub(super) fn subject(document: Value, children: Vec<Value>, declared: Vec<Uuid>) -> Value {
    let id = packaged_component_id("validator:catalogue-qualification:fixture-data");
    // A literal checking-function fixture is not an original submitted candidate.
    // Even internally consistent revision bytes confer no host approval.
    let bytes = "catalogue checking-function fixture data; no candidate approval";
    json!({"format":"installation-validator-subject/1","subject_id":id,
        "subject_bytes":bytes,"subject_checksum":evidence::checksum(bytes),
        "candidate":entry(id,23,document,declared),"dependencies":children,"base_comparison":null})
}
pub(super) fn document() -> Value {
    json!({"name":"Catalogue fixture","description":"Literal fixture data",
        "version":"1","overview_doc":"Documentary inventory",
        "task_groups":[],"child_component_ids":[]})
}
fn structure_input(document: Value) -> Value {
    json!({"subject_json":subject(document, vec![], vec![]).to_string()})
}
fn structure_cases() -> Result<Vec<Case>, RebornBuildError> {
    let mut values = vec![case(
        "documentary",
        structure_input(document()),
        rule(STRUCTURE, &[]),
    )];
    let mut rich = document();
    rich["task_groups"] = json!([{"group_name":"quoted Ü🙂","description":"Overview"},
        {"group_name":"legacy","summary":"Older documentation form"}]);
    rich["intent_index"] = json!({"{{vars.x}}\n'": ["opaque data"]});
    rich["prior_knowledge_content"] = Value::Null;
    rich["override_prompt_creation"] = json!(false);
    values.push(case(
        "documentary_forms",
        structure_input(rich),
        rule(STRUCTURE, &[]),
    ));
    let mut empty_description = document();
    empty_description["description"] = json!("");
    values.push(case(
        "stored_empty_description",
        structure_input(empty_description),
        rule(STRUCTURE, &[]),
    ));
    for (name, value) in [
        ("description_null", Value::Null),
        ("description_boolean", json!(false)),
    ] {
        let mut candidate = document();
        candidate["description"] = value;
        values.push(case(
            name,
            structure_input(candidate),
            rule(
                STRUCTURE,
                &["catalogue.description: stored text contract required"],
            ),
        ));
    }
    for (index, (field, value, errors)) in [
        (
            "name",
            json!(" "),
            vec!["catalogue.name: nonblank text required"],
        ),
        (
            "version",
            json!(3),
            vec!["catalogue.version: nonblank text required"],
        ),
        (
            "overview_doc",
            Value::Null,
            vec!["catalogue.overview_doc: nonblank text required"],
        ),
        (
            "name",
            json!("Ü".repeat(257)),
            vec!["catalogue.name: exceeds stored column contract"],
        ),
        (
            "description",
            json!("x".repeat(1025)),
            vec!["catalogue.description: stored text contract required"],
        ),
        (
            "task_groups",
            json!({}),
            vec!["catalogue.task_groups: list required"],
        ),
        (
            "task_groups",
            json!([{"group_name":"g"},{"group_name":"g"}]),
            vec!["catalogue.task_groups: duplicate group name"],
        ),
        (
            "task_groups",
            json!([{"group_name":"g","recipe_ids":["r","r"]}]),
            vec!["catalogue.task_groups: duplicate Recipe name"],
        ),
        (
            "child_component_ids",
            json!([Uuid::nil()]),
            vec!["catalogue.child_component_ids: distinct non-self UUIDs required"],
        ),
        (
            "preload",
            json!({}),
            vec!["catalogue.document: executable component fields are not catalogue columns"],
        ),
        (
            "override_prompt_creation",
            json!(1),
            vec!["catalogue.override_prompt_creation: boolean required"],
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let mut candidate = document();
        candidate[field] = value;
        values.push(case(
            format!("invalid_{index}"),
            structure_input(candidate),
            rule(STRUCTURE, &errors),
        ));
    }
    let mut boundary = document();
    boundary["name"] = json!("Ü".repeat(256));
    boundary["description"] = json!("x".repeat(1024));
    values.push(case(
        "stored_column_boundary",
        structure_input(boundary),
        rule(STRUCTURE, &[]),
    ));
    // V033's steps, V079's validator target and canonical typed declarations are not
    // Catalogue columns, even when empty. Actual declarations remain data;
    // expected errors are independent of the function being qualified.
    let recipe = crate::builtin_bootstrap::validator_recipe_drafts_for_class(22)
        .map_err(invalid)?
        .into_iter()
        .find(|draft| draft.class_code() == 21)
        .ok_or_else(|| invalid("canonical checking Recipe missing"))?;
    for (field, actual) in actual_recipe_declarations(recipe.document())? {
        let empty = if field == "steps" {
            json!([])
        } else {
            json!({})
        };
        for (kind, value) in [("empty", empty), ("actual", actual)] {
            let mut candidate = document();
            candidate[field] = value;
            values.push(case(
                format!("{kind}_recipe_{field}"),
                structure_input(candidate),
                rule(
                    STRUCTURE,
                    &["catalogue.document: executable component fields are not catalogue columns"],
                ),
            ));
        }
    }
    Ok(values)
}

/// Literal fixture data from the actual canonical Recipe, never an invocation
/// or a checker oracle. Both function and consuming-workflow cases use it.
pub(super) fn actual_recipe_declarations(
    document: &Value,
) -> Result<[(&'static str, Value); 4], RebornBuildError> {
    let steps = document["step_descriptions"][0]["steps"]
        .as_array()
        .filter(|steps| !steps.is_empty())
        .ok_or_else(|| invalid("actual canonical Recipe step fixture missing"))?;
    let layouts = document["input_layouts"]
        .as_object()
        .filter(|layouts| !layouts.is_empty())
        .ok_or_else(|| invalid("actual canonical Recipe input layout fixture missing"))?;
    let coverage = document["validator_coverage"]
        .as_object()
        .filter(|coverage| !coverage.is_empty())
        .ok_or_else(|| invalid("actual canonical Recipe coverage fixture missing"))?;
    let target = document["validates_class_code"]
        .as_i64()
        .ok_or_else(|| invalid("actual canonical Recipe validator target missing"))?;
    Ok([
        ("steps", Value::Array(steps.clone())),
        ("input_layouts", Value::Object(layouts.clone())),
        ("validator_coverage", Value::Object(coverage.clone())),
        ("validates_class_code", json!(target)),
    ])
}

fn reference_cases() -> Vec<Case> {
    let child = packaged_component_id("validator:catalogue-qualification:child");
    let other = packaged_component_id("validator:catalogue-qualification:other");
    let named = |id, class, name: &str| entry(id, class, json!({"name":name}), vec![]);
    let input = |children: Vec<Value>, direct: Vec<Uuid>, declared: Vec<Uuid>, name: &str| {
        let mut document = document();
        document["child_component_ids"] = json!(direct);
        document["task_groups"] = json!([{"group_name":"inventory","recipe_ids":[name]}]);
        json!({"subject_json":subject(document,children,declared).to_string(),"structure":rule(STRUCTURE,&[])})
    };
    let valid = input(
        vec![named(child, 21, "recipe")],
        vec![child],
        vec![child],
        "recipe",
    );
    let mut negative = valid.clone();
    negative["structure"] = rule(STRUCTURE, &["actual prior negative"]);
    let mut foreign = valid.clone();
    foreign["structure"] = rule("foreign", &[]);
    vec![
        case("exact", valid, rule(REFERENCES, &[])),
        case(
            "source_like_name",
            input(
                vec![named(child, 21, "'\nÜ🙂 {{vars.x}}")],
                vec![child],
                vec![child],
                "'\nÜ🙂 {{vars.x}}",
            ),
            rule(REFERENCES, &[]),
        ),
        case(
            "missing_name",
            input(
                vec![named(child, 21, "recipe")],
                vec![child],
                vec![child],
                "other",
            ),
            rule(
                REFERENCES,
                &[
                    "catalogue.task_groups: referenced Recipe name is missing from the original child inventory: other",
                ],
            ),
        ),
        case(
            "wrong_class",
            input(
                vec![named(child, 22, "recipe")],
                vec![child],
                vec![child],
                "recipe",
            ),
            rule(
                REFERENCES,
                &["catalogue.task_groups: referenced name is not a Recipe child: recipe"],
            ),
        ),
        case(
            "ambiguous",
            input(
                vec![named(child, 21, "recipe"), named(other, 21, "recipe")],
                vec![child, other],
                vec![child, other],
                "recipe",
            ),
            rule(
                REFERENCES,
                &[
                    "catalogue.task_groups: referenced Recipe name is ambiguous in the original child inventory: recipe",
                ],
            ),
        ),
        case(
            "same_name_nonrecipe_context",
            input(
                vec![named(child, 21, "recipe"), named(other, 22, "recipe")],
                vec![child, other],
                vec![child, other],
                "recipe",
            ),
            rule(REFERENCES, &[]),
        ),
        case(
            "undeclared",
            input(
                vec![named(child, 21, "recipe")],
                vec![child],
                vec![],
                "recipe",
            ),
            rule(
                REFERENCES,
                &[
                    "catalogue.child_component_ids: direct member is not a declared retained dependency",
                ],
            ),
        ),
        case(
            "transitive_only",
            input(
                vec![named(child, 21, "recipe")],
                vec![],
                vec![child],
                "recipe",
            ),
            rule(
                REFERENCES,
                &[
                    "catalogue.task_groups: referenced Recipe name is missing from the original child inventory: recipe",
                ],
            ),
        ),
        case(
            "negative_prerequisite",
            negative,
            rule(
                REFERENCES,
                &["catalogue references: valid original catalogue structure required"],
            ),
        ),
        stop(
            "foreign_prerequisite",
            foreign,
            "actual catalogue structure result required",
        ),
    ]
}
fn checks(negative: bool) -> Value {
    json!([
        rule(
            STRUCTURE,
            if negative {
                &["actual diagnostic"]
            } else {
                &[]
            }
        ),
        rule(REFERENCES, &[]),
        rule(PRESENCE, &[])
    ])
}
fn collection_input(negative: bool) -> Value {
    let values = checks(negative);
    json!({STRUCTURE:values[0],REFERENCES:values[1],PRESENCE:values[2]})
}
fn aggregation(negative: bool) -> Value {
    if negative {
        json!({"pass":false,"errors":[{"rule_id":STRUCTURE,"errors":["actual diagnostic"]}]})
    } else {
        json!({"pass":true,"errors":[]})
    }
}
fn collector_cases() -> Vec<Case> {
    let mut foreign = collection_input(false);
    foreign[STRUCTURE]["rule_id"] = json!("foreign");
    vec![
        case("all_rules", collection_input(false), checks(false)),
        case("negative_preserved", collection_input(true), checks(true)),
        stop("foreign_rule", foreign, "validator_rule_identity_invalid"),
    ]
}
fn aggregate_cases() -> Vec<Case> {
    let input =
        |checks: Value, required: Value| json!({"checks":checks,"required_rule_ids":required});
    let required = json!([STRUCTURE, REFERENCES, PRESENCE]);
    let mut contradictory = checks(false);
    contradictory[0]["errors"] = json!(["contradiction"]);
    vec![
        case(
            "positive",
            input(checks(false), required.clone()),
            aggregation(false),
        ),
        case(
            "negative",
            input(checks(true), required.clone()),
            aggregation(true),
        ),
        stop(
            "missing_rule",
            input(json!([rule(STRUCTURE, &[])]), required.clone()),
            "validator_rule_coverage_incomplete",
        ),
        stop(
            "duplicate_rule",
            input(
                json!([rule(STRUCTURE, &[]), rule(STRUCTURE, &[])]),
                required.clone(),
            ),
            "validator_rule_identity_invalid",
        ),
        stop(
            "foreign_rule",
            input(json!([rule("foreign", &[])]), required.clone()),
            "validator_rule_identity_invalid",
        ),
        stop(
            "contradiction",
            input(contradictory, required),
            "validator_rule_result_contradictory",
        ),
        stop(
            "duplicate_required",
            input(checks(false), json!([STRUCTURE, STRUCTURE])),
            "validator_required_rule_invalid",
        ),
    ]
}

// Independent serializer spacing for ASCII literal receipt cases. The native
// function is never called to obtain its oracle; key order inside input values
// is the same serde map order actually transported by the existing fixture API.
struct ReceiptSpacing;
impl serde_json::ser::Formatter for ReceiptSpacing {
    fn begin_array_value<W: ?Sized + Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        if first {
            Ok(())
        } else {
            writer.write_all(b", ")
        }
    }
    fn begin_object_key<W: ?Sized + Write>(
        &mut self,
        writer: &mut W,
        first: bool,
    ) -> io::Result<()> {
        if first {
            Ok(())
        } else {
            writer.write_all(b", ")
        }
    }
    fn begin_object_value<W: ?Sized + Write>(&mut self, writer: &mut W) -> io::Result<()> {
        writer.write_all(b": ")
    }
}
pub(super) fn literal_json(value: &Value) -> Result<String, RebornBuildError> {
    let mut bytes = Vec::new();
    value
        .serialize(&mut serde_json::Serializer::with_formatter(
            &mut bytes,
            ReceiptSpacing,
        ))
        .map_err(invalid)?;
    String::from_utf8(bytes).map_err(invalid)
}
fn receipt_cases() -> Result<Vec<Case>, RebornBuildError> {
    [false,true].into_iter().map(|negative| {
        let rules = checks(negative);
        let input = json!({"rule_result":rules[0],"rule_result_1":rules[1],
            "rule_result_2":rules[2],"collect_result":rules,"aggregate":aggregation(negative)});
        let receipt = format!("{{\"format\": \"validator-structural-receipt/1\", \"results\": {{\"0:1\": {}, \"0:2\": {}, \"0:3\": {}, \"0:4\": {}, \"0:5\": {}}}}}",
            literal_json(&input["rule_result"])?,literal_json(&input["rule_result_1"])?,literal_json(&input["rule_result_2"])?,literal_json(&input["collect_result"])?,literal_json(&input["aggregate"])?);
        Ok(case(if negative {"negative_receipt"} else {"positive_receipt"},input,json!(receipt)))
    }).collect()
}

pub(super) fn specs() -> Result<Vec<Spec>, RebornBuildError> {
    let mut drafts = crate::builtin_bootstrap::validator_check_drafts()
        .into_iter()
        .collect::<Result<Vec<_>, _>>()
        .map_err(invalid)?;
    drafts
        .extend(crate::builtin_bootstrap::validator_recipe_drafts_for_class(23).map_err(invalid)?);
    drafts.push(encoder_draft()?);
    let all = drafts
        .into_iter()
        .map(|draft| (draft.uuid(), draft))
        .collect::<BTreeMap<_, _>>();
    let galleries = [
        structure_cases()?,
        reference_cases(),
        collector_cases(),
        aggregate_cases(),
        receipt_cases()?,
    ];
    let subjects = catalogue_checker_ids()
        .into_iter()
        .zip(galleries)
        .zip(["rule", "rule", "checks", "aggregation", "encoded_text"])
        .map(|((id, values), kind)| {
            Ok((
                all.get(&id)
                    .ok_or_else(|| invalid("canonical catalogue checker missing"))?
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
