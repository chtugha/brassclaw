//! Independent invalid-input expectations for the checking exports. These are
//! fixture data, not stored authored subjects, candidate approvals or executions.
use super::*;

fn boundary_subject(
    subject: &Value,
    name: &str,
    mutate: impl FnOnce(&mut Value),
) -> Result<Value, RebornBuildError> {
    let mut value = subject.clone();
    mutate(&mut value);
    // Keep byte/reference consistency even for deliberately invalid declarations.
    // A fresh data identity prevents different fixture payloads sharing an ID.
    for slot in ["candidate", "function_partner"] {
        let entry = if slot == "candidate" {
            &mut value[slot]
        } else {
            &mut value[slot]["component"]
        };
        let bytes = entry["revision"].to_string();
        entry["reference"]["checksum"] = json!(evidence::checksum(&bytes));
        entry["revision_bytes"] = json!(bytes);
    }
    let namespace = subject["subject_id"]
        .as_str()
        .and_then(|id| Uuid::parse_str(id).ok())
        .ok_or_else(|| invalid("function boundary fixture identity missing"))?;
    let original = json!({"format":"function-checker-boundary-data/1","case":name,
        "candidate":value["candidate"],"partner":value["function_partner"],"dependencies":value["dependencies"]}).to_string();
    value["subject_id"] = json!(Uuid::new_v5(&namespace, original.as_bytes()));
    value["subject_checksum"] = json!(evidence::checksum(&original));
    value["subject_bytes"] = json!(original);
    Ok(value)
}

pub(super) fn cases(
    subject: &Value,
    facts: &Value,
    profile: &Value,
) -> Result<(Vec<Case>, Vec<Case>), RebornBuildError> {
    // The canonical baseline has the Skill as primary and code as partner.
    if subject["candidate"]["reference"]["class_code"] != 1 {
        return Err(invalid("Skill-primary boundary fixture required"));
    }
    let mut interfaces = Vec::new();
    for (name, field, replacement, diagnostic) in [
        (
            "format",
            "format",
            json!("skill-interface/unknown"),
            "skill.interface: format or implementing identity differs",
        ),
        (
            "implementation",
            "python_code_uuid",
            json!(Uuid::nil()),
            "skill.interface: format or implementing identity differs",
        ),
        (
            "inputs",
            "inputs",
            json!({}),
            "skill.interface.inputs: differs from the exact usage association",
        ),
        (
            "result",
            "result",
            json!({"type":"integer","checks":[]}),
            "skill.interface.result: differs from the exact usage association",
        ),
        (
            "failure",
            "failure",
            json!({}),
            "skill.interface.failure: differs from the exact usage association",
        ),
        (
            "empty_exports",
            "exports",
            json!({}),
            "skill.interface.exports: nonempty public interface required",
        ),
        (
            "foreign_dependency",
            "dependencies",
            json!(["foreign"]),
            "skill.interface.dependencies: undeclared or duplicate reference",
        ),
        (
            "duplicate_dependency",
            "dependencies",
            json!(["foreign", "foreign"]),
            "skill.interface.dependencies: undeclared or duplicate reference",
        ),
        (
            "dependency_type",
            "dependencies",
            json!(42),
            "skill.interface.dependencies: distinct named declarations required",
        ),
        (
            "foreign_private",
            "private_symbols",
            json!(["foreign"]),
            "skill.interface.private_symbols: undeclared or duplicate reference",
        ),
        (
            "private_type",
            "private_symbols",
            json!([false]),
            "skill.interface.private_symbols: distinct named declarations required",
        ),
    ] {
        let value = boundary_subject(subject, name, |value| {
            value["candidate"]["revision"]["document"]["interface"][field] = replacement
        })?;
        interfaces.push(case(
            format!("interface_boundary_{name}"),
            sources_input(&value),
            rule("skill_interface", &[diagnostic]),
        ));
    }
    for (name, document_field, replacement, diagnostic) in [
        (
            "missing_interface",
            "interface",
            Value::Null,
            "skill.interface: complete closed declaration required",
        ),
        (
            "body_type",
            "body",
            json!(42),
            "skill.body: nonblank usage prose required",
        ),
    ] {
        let value = boundary_subject(subject, name, |value| {
            value["candidate"]["revision"]["document"][document_field] = replacement
        })?;
        interfaces.push(case(
            format!("interface_boundary_{name}"),
            sources_input(&value),
            rule("skill_interface", &[diagnostic]),
        ));
    }
    let value = boundary_subject(subject, "unknown_field", |value| {
        value["candidate"]["revision"]["document"]["interface"]["approved"] = json!(true)
    })?;
    interfaces.push(case(
        "interface_boundary_unknown_field",
        sources_input(&value),
        rule(
            "skill_interface",
            &["skill.interface: complete closed declaration required"],
        ),
    ));
    let value = boundary_subject(subject, "signature", |value| {
        value["candidate"]["revision"]["document"]["interface"]["exports"]["publish_turn_reply"]
            ["parameters"] = json!(["other"]);
    })?;
    interfaces.push(case(
        "interface_boundary_signature",
        sources_input(&value),
        rule(
            "skill_interface",
            &["skill.interface.exports: name or exact declared signature differs"],
        ),
    ));
    let value = boundary_subject(subject, "implementation_shape", |value| {
        value["function_partner"]["component"]["revision"]["document"]["preload"]["constants"] =
            Value::Null;
    })?;
    interfaces.push(case(
        "interface_boundary_implementation_shape",
        sources_input(&value),
        rule(
            "skill_interface",
            &["implementation.preload: complete declaration required"],
        ),
    ));

    let input = json!({"subject_json":subject.to_string(),"inventory_json":facts.to_string(),"profile":profile,
        "graph":rule("python_graph",&[]),"interface":rule("skill_interface",&[])});
    let mut targets = Vec::new();
    for field in ["graph", "interface"] {
        let mut invalid = input.clone();
        invalid[field]["rule_id"] = json!("foreign");
        targets.push(stop(
            &format!("target_boundary_{field}_identity"),
            invalid,
            "actual selected graph and Skill interface rule results required",
        ));
        let mut negative = input.clone();
        negative[field] = rule(
            if field == "graph" {
                "python_graph"
            } else {
                "skill_interface"
            },
            &["observed prerequisite failure"],
        );
        targets.push(case(
            format!("target_boundary_{field}_negative"),
            negative,
            rule(
                "skill_call_targets",
                &["skill_call_targets: valid original graph and Skill interface required"],
            ),
        ));
    }
    let mut invalid = input.clone();
    let mut wire = facts.clone();
    wire["format"] = json!("python-source-inventory/unknown");
    invalid["inventory_json"] = json!(wire.to_string());
    targets.push(stop(
        "target_boundary_inventory_format",
        invalid,
        "original function subject/native inventory and selected profile required",
    ));
    let mut invalid = input;
    invalid["profile"]["format"] = json!("retained-python-profile/unknown");
    targets.push(stop(
        "target_boundary_profile_format",
        invalid,
        "original function subject/native inventory and selected profile required",
    ));
    Ok((interfaces, targets))
}
