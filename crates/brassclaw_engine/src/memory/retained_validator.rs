//! Pinned validator coverage declarations, checked against actual retained IBS.
//! This proves preparation consistency, not approval, semantic coverage or Q1.
use std::collections::{BTreeMap, BTreeSet};

use brassclaw_skills::validator_components::{ValidatorCoverageDeclaration, ValidatorSubjectKind};
use serde_json::{Value, json};

use super::{retained_inputs::RetainedRecipeInputs, typed_bindings::PreparedReference};

#[cfg(feature = "skills-db")]
#[path = "retained_validator_subject.rs"]
mod subject;
#[cfg(feature = "skills-db")]
pub use subject::{
    ObservedInstallationValidatorChecks, ObservedSubjectValidatorChecks,
    OriginalValidatorInputView, ValidatorInputFingerprint,
};

/// Exact route and rule-to-step selection from the checksummed Recipe revision.
/// Required IDs are not taken from a reviewed candidate or a runtime pass JSON.
pub struct RetainedValidatorCoverage {
    class_code: i32,
    subject_kind: ValidatorSubjectKind,
    rules: BTreeMap<String, String>,
    aggregate_step: String,
    collection_step: String,
    receipt_step: String,
    selection_checksum: [u8; 32],
}

#[cfg(feature = "skills-db")]
struct SelectionSubject<'a> {
    candidate: brassclaw_skills::association_contract::ComponentRevisionRef,
    submission_id: uuid::Uuid,
    checksum: &'a str,
    function_review: bool,
}

/// Actual completed checking observations, never semantic approval, a Q1
/// qualification, a durable task receipt or permission to activate/dispatch.
/// Only comparison with executor-owned observations can construct this value.
pub struct ObservedValidatorChecks {
    report: Value,
}
impl ObservedValidatorChecks {
    /// Sensitive audit data for the review owner, not model-visible context.
    pub fn report(&self) -> &Value {
        &self.report
    }
}
impl RetainedValidatorCoverage {
    /// Rebuild the exact selected variant and typed bindings from verified
    /// retained revisions. Full byte comparison includes order and approval
    /// references; malformed/reordered manifests never become executable feeds.
    /// This still supplies no approval, loaded Tool artifact or dispatch grant.
    #[cfg(feature = "skills-db")]
    pub fn restore_preparation(
        saved: &brassclaw_skills::review_submission_store::selection::RetainedValidatorSelection,
    ) -> Result<super::retained_tools::RetainedToolProgram, &'static str> {
        Self::restore_preparation_core(
            saved.snapshot(),
            saved.selection(),
            saved.validator_bytes(),
            saved.parsing_limits(),
        )
    }
    #[cfg(feature = "skills-db")]
    pub fn restore_installation_preparation(
        saved:&brassclaw_skills::review_submission_store::installation::RetainedInstallationValidatorSelection,
    ) -> Result<super::retained_tools::RetainedToolProgram, &'static str> {
        Self::restore_preparation_core(
            saved.snapshot(),
            saved.selection(),
            saved.validator_bytes(),
            saved.parsing_limits(),
        )
    }
    #[cfg(feature = "skills-db")]
    fn restore_preparation_core(
        snapshot: std::sync::Arc<brassclaw_skills::component_revision::RetainedComponentSnapshot>,
        selection: &Value,
        validator_bytes: &str,
        limits: brassclaw_skills::value_contract::ContractLimits,
    ) -> Result<super::retained_tools::RetainedToolProgram, &'static str> {
        use super::{
            retained_instruction::{WorkflowClass, compile_retained_recipe},
            retained_tools::prepare_retained_tool_program,
        };
        let root = selection["recipe"]["uuid"]
            .as_str()
            .and_then(|value| uuid::Uuid::parse_str(value).ok())
            .ok_or("retained validator root missing")?;
        let variant = selection["variant"]["variant_key"]
            .as_str()
            .ok_or("retained validator variant missing")?;
        let class = match selection["workflow_class"].as_str() {
            Some("deterministic") => WorkflowClass::Deterministic,
            Some("requires_model") => WorkflowClass::RequiresModel,
            _ => return Err("retained validator workflow class invalid"),
        };
        let mut instruction = compile_retained_recipe(snapshot, root, variant, class)
            .map_err(|_| "retained validator compilation failed")?;
        if let Some(pins) = selection.get("association_approvals") {
            instruction.association_approvals = serde_json::from_value(pins.clone())
                .map_err(|_| "retained validator approval references invalid")?;
        }
        let program = prepare_retained_tool_program(instruction)
            .map_err(|_| "retained validator bindings invalid")?;
        Self::from_inputs(program.inputs())?;
        if program
            .inputs()
            .instruction()
            .retained_selection_with_limits(limits)
            .map_err(|_| "restored validator selection cannot be retained")?
            .exact_bytes()
            != validator_bytes
        {
            return Err("retained validator selection differs from typed IBS");
        }
        Ok(program)
    }

    /// Exact durable preparation bytes from a sealed subject and the actual
    /// inspected selection. This is not evidence of activation or permission;
    /// the review owner must establish both before admitting execution.
    #[cfg(feature = "skills-db")]
    pub fn selection_bytes(
        subject: &brassclaw_skills::review_submission_store::RetainedValidatorSubject,
        inspected: &crate::executor::retained_source::InspectedRetainedProgram,
        limits: brassclaw_skills::value_contract::ContractLimits,
    ) -> Result<String, &'static str> {
        Self::selection_bytes_with_qualification(subject, inspected, None, limits)
    }

    /// The pins are passive data. The owning qualification reader must verify
    /// their original native proof under the admission transaction before use.
    #[cfg(feature = "skills-db")]
    pub fn qualified_source_selection_bytes(
        subject: &brassclaw_skills::review_submission_store::RetainedValidatorSubject,
        inspected: &crate::executor::retained_source::InspectedRetainedProgram,
        qualification: &brassclaw_skills::review_submission_store::selection::SourceQualification,
        limits: brassclaw_skills::value_contract::ContractLimits,
    ) -> Result<String, &'static str> {
        qualification
            .validate()
            .map_err(|_| "invalid source qualification pins")?;
        Self::selection_bytes_with_qualification(subject, inspected, Some(qualification), limits)
    }

    /// Encode the small original selection from the immutable owner's checked
    /// subject. The caller must retain it in that same transaction; full typed
    /// validator input is constructed separately before any Ready seal.
    #[cfg(feature = "skills-db")]
    pub fn qualified_source_selection_for_checked_subject(
        checked: &brassclaw_skills::review_submission_store::CheckedReviewSubmission<'_, '_>,
        inspected: &crate::executor::retained_source::InspectedRetainedProgram,
        qualification: &brassclaw_skills::review_submission_store::selection::SourceQualification,
        limits: brassclaw_skills::value_contract::ContractLimits,
    ) -> Result<String, &'static str> {
        qualification
            .validate()
            .map_err(|_| "invalid source qualification pins")?;
        let subject = checked.subject();
        Self::selection_for_identity(
            SelectionSubject {
                candidate: subject.candidate,
                submission_id: subject.id,
                checksum: &subject.checksum,
                function_review: subject.function_partner.is_some(),
            },
            inspected,
            Some(qualification),
            limits,
        )
    }

    /// Retain a proposed later Q1 graph separately from the original Source.
    /// This envelope grants no qualification, execution or approval. The actual
    /// captured policy bounds the complete escaped envelope before allocation.
    #[cfg(feature = "skills-db")]
    pub fn phase_preparation_bytes(
        subject: &brassclaw_skills::review_submission_store::RetainedValidatorSubject,
        inspected: &crate::executor::retained_source::InspectedRetainedProgram,
        preparation: &brassclaw_host_api::task_preparation::RetainedPreparation,
    ) -> Result<String, &'static str> {
        use brassclaw_common::json::{count_json_bytes, write_json};
        use brassclaw_skills::review_submission_store::preparation_value_limits;

        preparation.require_canonical()?;
        let limits = preparation_value_limits(preparation)
            .map_err(|_| "invalid phase preparation limits")?;
        Self::from_inputs(inspected.program().inputs())?.require_subject(subject)?;
        let selection = inspected
            .program()
            .inputs()
            .instruction()
            .retained_selection_with_limits(limits)
            .map_err(|_| "phase validator selection cannot be retained")?;
        let checksum: String = selection
            .checksum()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        #[derive(serde::Serialize)]
        struct Envelope<'a> {
            format: &'static str,
            scope: &'static str,
            phase: &'static str,
            submission_id: &'a Value,
            subject_checksum: &'a Value,
            candidate: &'a Value,
            validator_selection_bytes: &'a str,
            validator_selection_checksum: &'a str,
            preparation_bytes: &'a str,
            preparation_checksum: &'a str,
        }
        let value = subject.value();
        let envelope = Envelope {
            format: "component-validator-selection/4",
            scope: "phase-preparation-only",
            phase: "q1",
            submission_id: &value["submission_id"],
            subject_checksum: &value["subject_checksum"],
            candidate: &value["candidate"]["reference"],
            validator_selection_bytes: selection.exact_bytes(),
            validator_selection_checksum: &checksum,
            preparation_bytes: preparation.bytes(),
            preparation_checksum: preparation.checksum(),
        };
        let length = count_json_bytes(
            &envelope,
            Some(u64::try_from(limits.max_bytes).map_err(|_| "phase preparation limit overflow")?),
        )
        .map_err(|_| "phase preparation exceeds owner policy")?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(
                usize::try_from(length).map_err(|_| "phase preparation size overflow")?,
            )
            .map_err(|_| "phase preparation allocation unavailable")?;
        write_json(&mut bytes, &envelope).map_err(|_| "phase preparation encoding failed")?;
        let bytes = String::from_utf8(bytes).map_err(|_| "phase preparation encoding invalid")?;
        brassclaw_skills::value_contract::strict_json(&bytes, limits)
            .map_err(|_| "phase preparation exceeds owner policy")?;
        Ok(bytes)
    }

    #[cfg(feature = "skills-db")]
    fn selection_bytes_with_qualification(
        subject: &brassclaw_skills::review_submission_store::RetainedValidatorSubject,
        inspected: &crate::executor::retained_source::InspectedRetainedProgram,
        qualification: Option<
            &brassclaw_skills::review_submission_store::selection::SourceQualification,
        >,
        limits: brassclaw_skills::value_contract::ContractLimits,
    ) -> Result<String, &'static str> {
        Self::selection_for_identity(
            SelectionSubject {
                candidate: subject.candidate(),
                submission_id: subject.submission_id(),
                checksum: subject.subject_checksum(),
                function_review: subject.is_function_review(),
            },
            inspected,
            qualification,
            limits,
        )
    }

    #[cfg(feature = "skills-db")]
    fn selection_for_identity(
        subject: SelectionSubject<'_>,
        inspected: &crate::executor::retained_source::InspectedRetainedProgram,
        qualification: Option<
            &brassclaw_skills::review_submission_store::selection::SourceQualification,
        >,
        limits: brassclaw_skills::value_contract::ContractLimits,
    ) -> Result<String, &'static str> {
        let coverage = Self::from_inputs(inspected.program().inputs())?;
        coverage.require_subject_identity(subject.candidate.class_code, subject.function_review)?;
        let (format, scope) = match (
            coverage.subject_kind,
            qualification.map(|pins| pins.profile.as_str()),
        ) {
            (ValidatorSubjectKind::Component, None) => {
                ("component-validator-selection/1", "preparation-only")
            }
            (ValidatorSubjectKind::Component, Some("pure_source_structure"))
                if coverage.class_code == 22 =>
            {
                (
                    "component-validator-selection/2",
                    "qualified-pure-source-prerequisite",
                )
            }
            (ValidatorSubjectKind::Function, Some("function_source_structure")) => (
                "component-validator-selection/3",
                "qualified-function-source-prerequisite",
            ),
            _ => return Err("source qualification profile differs from selected subject"),
        };
        let selection = inspected
            .program()
            .inputs()
            .instruction()
            .retained_selection_with_limits(limits)
            .map_err(|_| "validator selection cannot be retained")?;
        let checksum: String = selection
            .checksum()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let candidate_checksum: String = subject
            .candidate
            .checksum
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let mut value = json!({"format":format,
            "submission_id":subject.submission_id,
            "subject_checksum":subject.checksum,
            "candidate":{"uuid":subject.candidate.uuid,"class_code":subject.candidate.class_code,
                "version":subject.candidate.version,"checksum":candidate_checksum},
            "validator_selection_bytes":selection.exact_bytes(),
            "validator_selection_checksum":checksum,"scope":scope});
        if let Some(qualification) = qualification {
            value["qualification"] = serde_json::to_value(qualification)
                .map_err(|_| "invalid source qualification pins")?;
        }
        brassclaw_skills::value_contract::validate_data_bounds(&value, limits)
            .map_err(|_| "validator selection exceeds owner policy")?;
        Ok(value.to_string())
    }

    /// Check the complete coherent generation, including validator metadata
    /// without its expected tag. This is selection consistency, not approval
    /// or dispatch. Each class/subject kind has one selected private entry point.
    pub fn validate_catalogue<'a>(
        inputs: impl IntoIterator<Item = &'a RetainedRecipeInputs>,
    ) -> Result<(), &'static str> {
        let mut classes = BTreeSet::new();
        for inputs in inputs {
            let instruction = inputs.instruction();
            let document = instruction.snapshot().revisions()[&instruction.recipe().uuid]
                .draft()
                .document();
            let declared = document.get("validates_class_code").is_some()
                || document.get("validator_coverage").is_some()
                || document["consumer_tags"]
                    .as_array()
                    .is_some_and(|tags| tags.contains(&json!("05:validator")));
            if declared {
                let coverage = Self::from_inputs(inputs)?;
                if !classes.insert((coverage.class_code, coverage.subject_kind)) {
                    return Err("ambiguous validator class route");
                }
            }
        }
        Ok(())
    }

    /// `validator_coverage` is supported immutable revision-document metadata,
    /// not an added legacy Recipe INSERT field. This initial contract covers the
    /// runner's supported flat occurrence layout; it grants no execution access.
    pub fn from_inputs(inputs: &RetainedRecipeInputs) -> Result<Self, &'static str> {
        let instruction = inputs.instruction();
        let document = instruction.snapshot().revisions()[&instruction.recipe().uuid]
            .draft()
            .document();
        let class_code = document["validates_class_code"]
            .as_i64()
            .and_then(|value| i32::try_from(value).ok())
            .filter(|value| matches!(value, 0 | 1 | 2 | 3 | 13 | 21 | 22 | 23))
            .ok_or("supported validator class required")?;
        let tags = document["consumer_tags"]
            .as_array()
            .ok_or("private validator tags required")?;
        if tags.as_slice() != [json!("05:validator")]
            || !instruction.variant().intent_examples.is_empty()
        {
            return Err("validator entry must remain private");
        }
        let declaration =
            ValidatorCoverageDeclaration::from_value(&document["validator_coverage"], class_code)?;
        let (subject_kind, declared_rules, aggregate_step, receipt_step) = declaration.into_parts();
        let order: BTreeMap<_, _> = instruction
            .ordered()
            .step_order()
            .iter()
            .filter(|step| inputs.contracts().contains_key(*step))
            .enumerate()
            .map(|(position, step)| (step.as_str(), position))
            .collect();
        let aggregate_position = *order
            .get(aggregate_step.as_str())
            .ok_or("selected aggregation step required")?;
        let mut rules = BTreeMap::new();
        let mut required = Vec::new();
        for rule in declared_rules {
            let (rule_id, step_id) = rule.into_parts();
            let position = *order
                .get(step_id.as_str())
                .ok_or("required rule step is outside selected workflow")?;
            if position >= aggregate_position {
                return Err("rule must precede aggregation");
            }
            // A constant output label alone does not prove a rule actually ran.
            // These recursive contracts ensure its complete concrete result is
            // checked before the trusted execution owner counts it.
            let component = inputs.components()[&step_id];
            let result = &instruction.snapshot().revisions()[&component.uuid]
                .draft()
                .document()["result_contract"];
            if !rule_result_shape(result) {
                return Err("rule result contract is incomplete");
            }
            required.push(json!(rule_id));
            rules.insert(rule_id, step_id);
        }
        let aggregate = inputs
            .layout()
            .steps()
            .get(&aggregate_step)
            .ok_or("aggregation input layout required")?;
        let Some(PreparedReference::Constant { value }) = aggregate.get("required_rule_ids") else {
            return Err("required rules must be pinned Recipe constants");
        };
        if value != &Value::Array(required) {
            return Err("aggregation coverage differs from declaration");
        }
        let Some(PreparedReference::Result { step_id, path }) = aggregate.get("checks") else {
            return Err("aggregation must consume an executed collection step");
        };
        if !path.is_empty()
            || order
                .get(step_id.as_str())
                .is_none_or(|position| *position >= aggregate_position)
        {
            return Err("aggregation collection must be a complete prior result");
        }
        let collection = inputs
            .layout()
            .steps()
            .get(step_id)
            .ok_or("rule collection layout required")?;
        let collected: BTreeSet<_> = collection
            .values()
            .filter_map(|reference| match reference {
                PreparedReference::Result { step_id, path } if path.is_empty() => {
                    Some(step_id.as_str())
                }
                _ => None,
            })
            .collect();
        if collection.len() != rules.len()
            || collected.len() != rules.len()
            || rules.iter().any(|(rule, step)| {
                !matches!(collection.get(rule), Some(PreparedReference::Result { step_id, path })
                    if step_id == step && path.is_empty())
            })
        {
            return Err("collection must bind every complete rule result under its pinned rule ID");
        }
        let collection_position = order[step_id.as_str()];
        if rules
            .values()
            .any(|rule_step| order[rule_step.as_str()] >= collection_position)
        {
            return Err("collection must follow every required rule step");
        }
        let collection_component = inputs.components()[step_id];
        let collection_result = &instruction.snapshot().revisions()[&collection_component.uuid]
            .draft()
            .document()["result_contract"];
        if !nonnullable_kind(collection_result, "list")
            || !rule_result_shape(&collection_result["items"])
        {
            return Err("collection result contract is incomplete");
        }
        let component = inputs.components()[&aggregate_step];
        let result = &instruction.snapshot().revisions()[&component.uuid]
            .draft()
            .document()["result_contract"];
        if !aggregate_result_shape(result) {
            return Err("aggregation result contract is incomplete");
        }
        // Validate receipt_step: must be present in the ordered step list,
        // come after aggregate_step, and have a string result contract.
        let receipt_position = *order
            .get(receipt_step.as_str())
            .ok_or("selected receipt step required")?;
        if receipt_position <= aggregate_position {
            return Err("receipt step must follow aggregation");
        }
        let receipt_component = inputs
            .components()
            .get(receipt_step.as_str())
            .ok_or("receipt step component missing")?;
        let receipt_result = &instruction.snapshot().revisions()[&receipt_component.uuid]
            .draft()
            .document()["result_contract"];
        if !nonnullable_kind(receipt_result, "string") {
            return Err("receipt step result contract must be string");
        }
        Ok(Self {
            class_code,
            subject_kind,
            rules,
            aggregate_step,
            collection_step: step_id.clone(),
            receipt_step,
            selection_checksum: instruction
                .retained_selection()
                .map_err(|_| "validator selection cannot be retained")?
                .checksum(),
        })
    }

    /// Bind complete concrete results to the actual selected executor. Values
    /// alone, a success-shaped aggregate, or an incomplete/failed execution are
    /// insufficient. The owner still verifies approval, class-subject identity,
    /// attempt freshness and actual task settlement before any Q1 write.
    pub fn observe(
        &self,
        execution: &crate::executor::retained_recipe::RetainedRecipeExecution,
        results: &BTreeMap<String, Value>,
        limits: brassclaw_skills::value_contract::ContractLimits,
    ) -> Result<ObservedValidatorChecks, &'static str> {
        use crate::executor::retained_recipe::typed_value_checksum_with_limits;
        let inspected = execution.inspected_program();
        let instruction = inspected.program().inputs().instruction();
        if instruction
            .retained_selection()
            .map_err(|_| "executed selection cannot be retained")?
            .checksum()
            != self.selection_checksum
            || !execution.is_complete()
            || execution.transport_failure().is_some()
        {
            return Err("validator execution is incomplete or differs from selection");
        }
        let expected: Vec<_> = inspected
            .program()
            .program()
            .steplist
            .iter()
            .map(|step| step.step_id.as_str())
            .collect();
        if execution.observation_order().is_none_or(|order| {
            order
                .iter()
                .map(String::as_str)
                .ne(expected.iter().copied())
        }) || results.len() != expected.len()
            || execution.observations().len() != expected.len()
        {
            return Err("complete ordered executor observations required");
        }
        for step in &expected {
            let value = results.get(*step).ok_or("executed result missing")?;
            let observed = execution
                .observations()
                .get(*step)
                .ok_or("executor observation missing")?;
            if !observed.settled()
                || observed.failure().is_some()
                || observed.observation_error().is_some()
                || observed.result_checksum()
                    != Some(
                        typed_value_checksum_with_limits(value, observed.data_limits())
                            .map_err(|_| "result fingerprint cannot be verified")?,
                    )
            {
                return Err("result differs from successful executor observation");
            }
        }
        let report = self.result_summary(results, &expected, limits)?;
        Ok(ObservedValidatorChecks { report })
    }
    /// Deterministic summary check for trusted immutable recorded facts. This
    /// returns data only, never an Observed* seal, Q1 or component approval.
    #[cfg(feature = "skills-db")]
    pub fn recorded_result_summary(
        &self,
        program: &super::retained_tools::RetainedToolProgram,
        results: &BTreeMap<String, Value>,
        limits: brassclaw_skills::value_contract::ContractLimits,
    ) -> Result<Value, &'static str> {
        if program
            .inputs()
            .instruction()
            .retained_selection()
            .map_err(|_| "recorded selection invalid")?
            .checksum()
            != self.selection_checksum
        {
            return Err("recorded selection differs");
        }
        let order = program
            .program()
            .steplist
            .iter()
            .map(|s| s.step_id.as_str())
            .collect::<Vec<_>>();
        if results.len() != order.len() || order.iter().any(|step| !results.contains_key(*step)) {
            return Err("complete recorded results required");
        }
        self.result_summary(results, &order, limits)
    }
    fn result_summary(
        &self,
        results: &BTreeMap<String, Value>,
        expected: &[&str],
        limits: brassclaw_skills::value_contract::ContractLimits,
    ) -> Result<Value, &'static str> {
        let collected = results[&self.collection_step]
            .as_array()
            .filter(|values| values.len() == self.rules.len())
            .ok_or("complete observed rule collection required")?;
        let mut seen = BTreeSet::new();
        let mut errors = Vec::new();
        for check in collected {
            let rule = check["rule_id"]
                .as_str()
                .ok_or("observed rule label required")?;
            let step = self.rules.get(rule).ok_or("unselected rule observed")?;
            if !seen.insert(rule) || check != &results[step] {
                return Err("rule result differs from its selected execution step");
            }
            let ok = check["ok"]
                .as_bool()
                .ok_or("observed rule boolean required")?;
            let diagnostics = check["errors"]
                .as_array()
                .ok_or("observed diagnostics required")?;
            if ok != diagnostics.is_empty()
                || diagnostics
                    .iter()
                    .any(|value| value.as_str().is_none_or(str::is_empty))
            {
                return Err("observed rule result is contradictory");
            }
            if !ok {
                errors.push(json!({"rule_id":rule,"errors":diagnostics}));
            }
        }
        let aggregation = json!({"pass":errors.is_empty(),"errors":errors});
        if results[&self.aggregate_step] != aggregation {
            return Err("aggregation differs from observed rule results");
        }
        let report = json!({"format":"observed-validator-checks/1",
            "selection_checksum":self.selection_checksum.iter().map(|byte| format!("{byte:02x}")).collect::<String>(),
            "class_code":self.class_code,"executed_steps":expected,
            "rules":collected,"aggregation":aggregation,
            "scope":"selected-validator-execution","semantic_approval":false,
            "q1_qualification":false});
        brassclaw_skills::value_contract::validate_data_bounds(&report, limits)
            .map_err(|_| "observation report exceeds owner policy")?;
        Ok(report)
    }
    pub fn class_code(&self) -> i32 {
        self.class_code
    }
    /// Compare against the sealed full subject reader, never a runtime class
    /// label supplied by the candidate. Selection approval remains separate.
    #[cfg(feature = "skills-db")]
    pub fn require_subject(
        &self,
        subject: &brassclaw_skills::review_submission_store::RetainedValidatorSubject,
    ) -> Result<(), &'static str> {
        self.require_subject_view(subject::SubjectView::Authored(subject))
    }
    #[cfg(feature = "skills-db")]
    fn require_subject_view(&self, subject: subject::SubjectView<'_>) -> Result<(), &'static str> {
        self.require_subject_identity(subject.candidate().class_code, subject.is_function_review())
    }
    #[cfg(feature = "skills-db")]
    fn require_subject_identity(
        &self,
        class_code: i32,
        function_review: bool,
    ) -> Result<(), &'static str> {
        if function_review && self.subject_kind != ValidatorSubjectKind::Function {
            return Err("single-class validator does not cover the complete function subject");
        }
        if !function_review && self.subject_kind == ValidatorSubjectKind::Function {
            return Err("function validator requires the complete retained function subject");
        }
        if class_code != self.class_code {
            return Err("validator route differs from retained subject class");
        }
        Ok(())
    }
    pub fn rules(&self) -> &BTreeMap<String, String> {
        &self.rules
    }
    pub fn aggregate_step(&self) -> &str {
        &self.aggregate_step
    }
    /// The step whose result is the JSON receipt string for `verify_receipt`.
    pub fn receipt_step(&self) -> &str {
        &self.receipt_step
    }
}

fn rule_result_shape(value: &Value) -> bool {
    closed_required_fields(
        value,
        &[("rule_id", "string"), ("ok", "boolean"), ("errors", "list")],
    ) && nonnullable_kind(&value["fields"]["errors"]["items"], "string")
}

fn aggregate_result_shape(value: &Value) -> bool {
    closed_required_fields(value, &[("pass", "boolean"), ("errors", "list")])
        && closed_required_fields(
            &value["fields"]["errors"]["items"],
            &[("rule_id", "string"), ("errors", "list")],
        )
        && nonnullable_kind(
            &value["fields"]["errors"]["items"]["fields"]["errors"]["items"],
            "string",
        )
}

fn nonnullable_kind(value: &Value, kind: &str) -> bool {
    value["type"] == kind && value.get("nullable").is_none_or(|value| value == false)
}

fn closed_required_fields(value: &Value, expected: &[(&str, &str)]) -> bool {
    nonnullable_kind(value, "object")
        && value["allow_extra_fields"] == false
        && value["fields"].as_object().is_some_and(|fields| {
            fields.len() == expected.len()
                && expected.iter().all(|(name, kind)| {
                    fields.get(*name).is_some_and(|field| {
                        field["required"] == true && nonnullable_kind(field, kind)
                    })
                })
        })
}

#[cfg(test)]
#[path = "retained_validator_contract_tests.rs"]
mod contract_tests;

#[cfg(all(test, feature = "skills-db"))]
#[path = "retained_validator_catalogue_tests.rs"]
mod catalogue_tests;
