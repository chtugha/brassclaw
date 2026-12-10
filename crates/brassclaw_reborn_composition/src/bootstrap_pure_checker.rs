//! Closed own-checker subjects. This module supplies fixtures and checked scopes
//! to the existing installation session; it is not an ordinary Pure reader.
use super::*;
use brassclaw_skills::component_revision::ComponentRevisionDraft;

#[path = "bootstrap_case_encoder.rs"]
pub(super) mod case_encoder;
#[path = "bootstrap_pure_checker_fixtures.rs"]
mod cases;

#[path = "bootstrap_pure_behavior_cases.rs"]
mod behavior_cases;
#[path = "bootstrap_pure_behavior_workflow.rs"]
mod behavior_workflow;
#[cfg(test)]
pub(crate) use behavior_workflow::originals::{
    fixture_candidate as original_pure_fixture_candidate,
    fixture_candidate_for as original_pure_fixture_candidate_for,
};
pub(crate) use behavior_workflow::profile::{
    Original as QualifiedPureProfile, require_descriptor as require_pure_profile_wire,
};
#[path = "bootstrap_catalogue_checker_cases.rs"]
mod catalogue_cases;
#[path = "bootstrap_catalogue_workflow.rs"]
pub(super) mod catalogue_workflow;
pub(crate) use catalogue_workflow::QualifiedCatalogueCheckSet;
pub(crate) use catalogue_workflow::profile::Original as QualifiedCatalogueProfile;
pub(crate) use catalogue_workflow::profile::require_descriptor as require_catalogue_profile_wire;
pub(crate) use catalogue_workflow::profile::verify_pin_rows as verify_catalogue_profile_pins;
#[path = "bootstrap_pure_source_cases.rs"]
mod source_gallery;
#[cfg(test)]
#[path = "bootstrap_pure_checker_tests.rs"]
mod tests;
pub(crate) use source_gallery::source_cases as pure_source_cases;

pub(super) const ENCODER_SLOTS: [&str; 5] = ["text", "sources", "rule", "checks", "aggregation"];
pub(super) fn encoder_id() -> Uuid {
    packaged_component_id("validator:pure-qualification:fixture-encoder")
}
fn witness_id() -> Uuid {
    packaged_component_id("validator:pure-qualification:reader-witness")
}
fn reader_id() -> Uuid {
    packaged_component_id("validator:review-subject-reader")
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum Scope {
    Function,
    Support,
    Instrument,
    ShippedFunction,
    ShippedInstrument,
    CatalogueWorkflow,
    CatalogueOriginalWorkflow,
    PureBehaviorWorkflow,
    PureOriginalWorkflow,
}
impl Scope {
    fn name(self) -> &'static str {
        match self {
            Self::Function => "installation-own-checker-function",
            Self::Support => "installation-private-reader-support",
            Self::Instrument => "installation-pure-fixture-instrument",
            Self::ShippedFunction => "installation-shipped-pure-r1-function",
            Self::ShippedInstrument => "installation-shipped-pure-r1-instrument",
            Self::CatalogueWorkflow => "installation-catalogue-checking-workflow-only",
            Self::CatalogueOriginalWorkflow => {
                "installation-catalogue-original-checking-workflow-only"
            }
            Self::PureBehaviorWorkflow => "installation-pure-behavior-checking-workflow-only",
            Self::PureOriginalWorkflow => "installation-pure-original-checking-workflow-only",
        }
    }
    fn format(self, stage: &str) -> String {
        let prefix = match self {
            Self::Function => "pure-checker-function",
            Self::Support => "pure-checker-support",
            Self::Instrument => "pure-checker-fixture",
            Self::ShippedFunction => "shipped-pure-r1-function",
            Self::ShippedInstrument => "shipped-pure-r1-instrument",
            Self::CatalogueWorkflow => "catalogue-checking-workflow",
            Self::CatalogueOriginalWorkflow => "catalogue-original-checking-workflow",
            Self::PureBehaviorWorkflow => "pure-behavior-checking-workflow",
            Self::PureOriginalWorkflow => "pure-original-checking-workflow",
        };
        format!("{prefix}-{stage}/1")
    }
}

#[derive(Clone)]
pub(super) struct Profile {
    scope: Scope,
    subject: Uuid,
    drafts: BTreeMap<Uuid, ComponentRevisionDraft>,
    expected: BTreeMap<String, BTreeMap<String, Value>>,
    pub(super) prerequisites: Vec<RecordRef>,
    native_inputs: Vec<(RecordRef, String)>,
    pure_original: Option<Arc<crate::pure_behavior_review::OriginalInputs>>,
}
impl Profile {
    fn require_original_pure_input(&self, claim: &Claim) -> Result<(), RebornBuildError> {
        match (&self.pure_original, self.is_original_behavior_workflow()) {
            (Some(original), true)
                if claim.suites.len() == 1
                    && claim.suites[0].task_input()? == *original.inputs() =>
            {
                Ok(())
            }
            (None, false) => Ok(()),
            _ => Err(invalid(
                "original Pure workflow inputs differ from actual task binding",
            )),
        }
    }
    pub(super) fn is_workflow(&self) -> bool {
        matches!(
            self.scope,
            Scope::CatalogueWorkflow
                | Scope::CatalogueOriginalWorkflow
                | Scope::PureBehaviorWorkflow
                | Scope::PureOriginalWorkflow
        )
    }
    pub(super) fn is_behavior_workflow(&self) -> bool {
        matches!(
            self.scope,
            Scope::PureBehaviorWorkflow | Scope::PureOriginalWorkflow
        )
    }
    pub(super) fn is_original_behavior_workflow(&self) -> bool {
        matches!(self.scope, Scope::PureOriginalWorkflow)
    }
    pub(super) fn require_workflow_program(
        &self,
        program: &RetainedToolProgram,
    ) -> Result<(), RebornBuildError> {
        match self.scope {
            Scope::PureBehaviorWorkflow | Scope::PureOriginalWorkflow => {
                behavior_workflow::require_program(program)
            }
            Scope::CatalogueWorkflow | Scope::CatalogueOriginalWorkflow => {
                catalogue_workflow::require_program(program)
            }
            _ => Err(invalid("checking workflow scope required")),
        }
    }
    pub(super) fn uses_original_policy(&self) -> bool {
        self.is_shipped()
            || matches!(
                self.scope,
                Scope::CatalogueOriginalWorkflow | Scope::PureOriginalWorkflow
            )
    }
    pub(super) fn scope_name(&self) -> &'static str {
        self.scope.name()
    }
    fn interface(&self, document: &Value, dependencies: &BTreeSet<Uuid>) -> Value {
        if self.is_workflow() {
            json!({"variants":document["variants"],"steps":document["step_descriptions"],
                "layouts":document["input_layouts"],"invocations":document["invocations"],
                "coverage":document["validator_coverage"],"dependencies":dependencies})
        } else {
            json!({"preload":document["preload"],"inputs":document.get("input_contract"),
                "result":document.get("result_contract"),"dependencies":dependencies})
        }
    }
    pub(super) fn shipped(
        subject: Uuid,
        drafts: BTreeMap<Uuid, ComponentRevisionDraft>,
        expected: BTreeMap<String, BTreeMap<String, Value>>,
        instrument: bool,
    ) -> Self {
        Self {
            scope: if instrument {
                Scope::ShippedInstrument
            } else {
                Scope::ShippedFunction
            },
            subject,
            drafts,
            expected,
            prerequisites: Vec::new(),
            native_inputs: Vec::new(),
            pure_original: None,
        }
    }
    pub(super) fn is_shipped(&self) -> bool {
        matches!(
            self.scope,
            Scope::ShippedFunction | Scope::ShippedInstrument
        )
    }
    pub(super) fn record_domain(&self) -> &'static str {
        if self.is_original_behavior_workflow() {
            "pure-original-checking-workflow"
        } else if self.is_behavior_workflow() {
            "pure-behavior-checking-workflow"
        } else if matches!(self.scope, Scope::CatalogueOriginalWorkflow) {
            "catalogue-original-checking-workflow"
        } else if self.is_shipped() {
            "shipped-pure-r1"
        } else if self.is_workflow() {
            "catalogue-checking-workflow"
        } else {
            "pure-checker"
        }
    }
    pub(super) async fn verify_native_inputs(
        &self,
        tx: &Transaction<'_>,
    ) -> Result<(), RebornBuildError> {
        match (&self.pure_original, self.is_original_behavior_workflow()) {
            // The original Source owner verifies its own prerequisite Contexts;
            // box this boundary to keep their shared async verification finite.
            (Some(original), true) => Box::pin(original.verify(tx)).await?,
            (None, false) => (),
            _ => return Err(invalid("original Pure workflow input scope differs")),
        }
        for (original, bytes) in &self.native_inputs {
            if matches!(self.scope, Scope::CatalogueOriginalWorkflow) {
                catalogue_workflow::originals::verify_input(tx, original, bytes).await?;
                continue;
            }
            let stored = evidence::read_evidence(tx, original.id)
                .await?
                .ok_or_else(|| invalid("original native fixture facts missing"))?;
            if stored != *bytes || reference(original.id, &stored) != *original {
                return Err(invalid("original native fixture facts changed"));
            }
        }
        Ok(())
    }
    pub(super) fn subject_id(&self) -> Uuid {
        self.subject
    }
    pub(super) fn requires_subject(&self, subject: Uuid) -> bool {
        self.drafts.contains_key(&subject)
    }

    pub(super) fn components(&self, claim: &Claim) -> Result<Vec<Reference>, RebornBuildError> {
        let mut pending = vec![self.subject];
        let mut seen = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if seen.insert(id) {
                pending.extend(
                    self.drafts
                        .get(&id)
                        .ok_or_else(|| invalid("pure subject dependency missing"))?
                        .dependencies(),
                );
            }
        }
        seen.into_iter()
            .map(|id| {
                claim
                    .components
                    .iter()
                    .find(|r| r.uuid == id)
                    .cloned()
                    .ok_or_else(|| invalid("pure subject revision missing"))
            })
            .collect()
    }
    pub(super) fn subject(&self, claim: &Claim) -> Result<Reference, RebornBuildError> {
        self.components(claim)?
            .into_iter()
            .find(|r| r.uuid == self.subject)
            .ok_or_else(|| invalid("pure qualification subject missing"))
    }
    pub(super) fn claim_bytes(
        &self,
        claim: &Claim,
        limits: Option<ContractLimits>,
    ) -> Result<String, RebornBuildError> {
        self.require_original_pure_input(claim)?;
        let subject = &self.drafts[&self.subject];
        let document = subject.document();
        let interface = self.interface(document, subject.dependencies());
        // Native owners expose exact bytes/digests, not fictitious record UUIDs.
        // The winning reservation supplies execution_request_id separately.
        let pin = |value: Value| {
            let bytes = value.to_string();
            json!({"checksum":evidence::checksum(&bytes),"bytes":bytes})
        };
        let base = json!({"execution_context":claim,
            "instruments":claim.components.iter().filter(|r| r.uuid == encoder_id() || r.uuid == witness_id()
                || (self.is_shipped() && super::shipped::is_instrument(r.uuid))).collect::<Vec<_>>(),
            "suites":pin(json!({"variants":claim.suites,"expected_returns":self.expected})),
            "original_native_fixture_inputs":self.native_inputs.iter().map(|(r,_)|r).collect::<Vec<_>>(),
            "factory_checksum":evidence::checksum(include_str!("bootstrap_pure_checker.rs")),
            "fixtures_checksum":evidence::checksum(include_str!("bootstrap_pure_checker_fixtures.rs")),
            "source_gallery_checksum":evidence::checksum(include_str!("bootstrap_pure_source_cases.rs"))});
        let mut value = json!({"format":self.scope.format("claim"),"scope":self.scope.name(),"base":base,
            "subject_closure":self.components(claim)?,"private_signatures":pin(document["preload"]["private_functions"].clone()),
            "prerequisites":self.prerequisites});
        if let Some(original) = &self.pure_original {
            value["original_pure_checking_inputs"] = original.qualification_reference();
            value["original_pure_fixture_source_checksum"] = json!(evidence::checksum(
                include_str!("bootstrap_pure_original_workflow.rs")
            ));
            value["original_pure_input_owner_checksum"] = json!(evidence::checksum(include_str!(
                "pure_behavior_case_set.rs"
            )));
        }
        if self.is_workflow() {
            let source = if self.is_behavior_workflow() {
                include_str!("bootstrap_pure_behavior_workflow.rs")
            } else {
                include_str!("bootstrap_catalogue_workflow.rs")
            };
            value["workflow_fixture_source_checksum"] = json!(evidence::checksum(source));
        }
        if function_checker_ids().contains(&self.subject) {
            value["joint_fixture_sources"] = json!({
                "gallery_checksum":evidence::checksum(include_str!("bootstrap_function_source_cases.rs")),
                "boundary_factory_checksum":evidence::checksum(include_str!("bootstrap_function_checker_cases.rs")),
            });
        }
        if catalogue_checker_ids().contains(&self.subject) {
            value["catalogue_fixture_source_checksum"] = json!(evidence::checksum(include_str!(
                "bootstrap_catalogue_checker_cases.rs"
            )));
        }
        if self.is_shipped() {
            value["shipped_factory_checksum"] =
                json!(evidence::checksum(include_str!("bootstrap_shipped_r1.rs")));
            value["record_owner_checksum"] = json!(evidence::checksum(include_str!(
                "bootstrap_shipped_r1_policy.rs"
            )));
        }
        if matches!(self.scope, Scope::Support) {
            let witness = &self.drafts[&claim.root.uuid];
            let doc = witness.document();
            let interface = json!({"preload":doc["preload"],"inputs":doc["input_contract"],"result":doc["result_contract"],"dependencies":witness.dependencies()});
            value["support"] = json!(self.subject(claim)?);
            value["imports"] = document["preload"]["imports"].clone();
            value["constants"] = document["preload"]["constants"].clone();
            value["witness"] = json!(claim.root);
            value["witness_interface_checksum"] = json!(evidence::checksum(&interface.to_string()));
        } else if self.is_workflow() {
            value["root"] = json!(self.subject(claim)?);
            value["interface_checksum"] = json!(evidence::checksum(&interface.to_string()));
            value["workflow_coverage"] = document["validator_coverage"].clone();
            value
                .as_object_mut()
                .ok_or_else(|| invalid("workflow claim missing"))?
                .remove("private_signatures");
        } else {
            value["root"] = json!(self.subject(claim)?);
            value["interface_checksum"] = json!(evidence::checksum(&interface.to_string()));
            value["exports"] = pin(document["preload"]["exports"].clone());
        }
        if let Some(limits) = limits {
            brassclaw_skills::value_contract::validate_data_bounds(&value, limits)
                .map_err(invalid)?;
        }
        Ok(value.to_string())
    }
    pub(super) fn verify_source(
        &self,
        context: &Context,
        proof: &SourceProof,
        bytes: &str,
    ) -> Result<(RecordRef, BTreeMap<String, String>), RebornBuildError> {
        self.require_original_pure_input(&context.claim)?;
        if proof.format != context.format("source")
            || proof.operation != context.op()
            || proof.root != context.claim.root
        {
            return Err(invalid("pure qualification original source differs"));
        }
        let program = context.source_program()?;
        let snapshot = program.inputs().instruction().snapshot();
        let rooted = snapshot
            .select_roots(&[context.claim.root.uuid])
            .map_err(invalid)?;
        let closure: Vec<Reference> = rooted
            .revisions()
            .values()
            .map(|r| r.reference().into())
            .collect();
        if closure != proof.closure
            || proof.sources.len()
                != context
                    .claim
                    .components
                    .iter()
                    .filter(|r| r.class_code == 22)
                    .count()
        {
            return Err(invalid(
                "pure qualification complete source closure differs",
            ));
        }
        for revision in snapshot
            .revisions()
            .values()
            .filter(|r| r.reference().class_code == 22)
        {
            let id = revision.reference().uuid;
            let expected = self
                .drafts
                .get(&id)
                .ok_or_else(|| invalid("undeclared pure fixture component"))?;
            if expected.exact_bytes() != revision.draft().exact_bytes() {
                return Err(invalid("pure fixture artifact bytes differ"));
            }
            let facts: SourceStructure = serde_json::from_value(
                proof
                    .sources
                    .get(&id)
                    .ok_or_else(|| invalid("pure fixture native source missing"))?
                    .clone(),
            )
            .map_err(invalid)?;
            let doc = revision.draft().document();
            let declaration =
                brassclaw_engine::executor::retained_preload::PreloadDeclaration::parse(
                    doc,
                    revision.draft().dependencies(),
                )
                .map_err(invalid)?
                .ok_or_else(|| invalid("pure fixture preload missing"))?;
            let functions = declaration
                .exports
                .values()
                .map(|e| (e.symbol.clone(), e.parameters.clone()))
                .chain(declaration.private_functions.clone())
                .collect::<BTreeMap<_, _>>();
            let preload = facts
                .preload
                .as_ref()
                .ok_or_else(|| invalid("pure fixture load has effects"))?;
            if !facts.direct_host_calls.is_empty()
                || facts.relative_imports
                || facts.host_value_references != 0
                || !facts.reserved_name_references.is_empty()
                || facts.source_checksum
                    != evidence::checksum(
                        doc["content"]
                            .as_str()
                            .ok_or_else(|| invalid("pure fixture source absent"))?,
                    )
                || functions != preload.functions
                || declaration
                    .constants
                    .iter()
                    .cloned()
                    .collect::<BTreeSet<_>>()
                    != preload.constants
                || declaration.imports.iter().cloned().collect::<BTreeSet<_>>() != facts.imports
            {
                return Err(invalid("pure fixture actual definition facts differ"));
            }
        }
        let root = &snapshot.revisions()[&context.claim.root.uuid];
        if self.is_workflow() {
            self.require_workflow_program(program)?;
            if !proof.exports.is_empty() {
                return Err(invalid("Recipe workflow has no Python export"));
            }
            return Ok((reference(context.id("source"), bytes), BTreeMap::new()));
        }
        let preload = brassclaw_engine::executor::retained_preload::PreloadDeclaration::parse(
            root.draft().document(),
            root.draft().dependencies(),
        )
        .map_err(invalid)?
        .ok_or_else(|| invalid("pure fixture root exports missing"))?;
        let exports = preload
            .exports
            .keys()
            .map(|name| {
                Ok((
                    name.clone(),
                    preload
                        .invocation(name, &root.draft().document()["input_contract"])
                        .map_err(invalid)?,
                ))
            })
            .collect::<Result<BTreeMap<_, _>, RebornBuildError>>()?;
        if proof.exports != exports {
            return Err(invalid("pure entire export selection differs"));
        }
        Ok((reference(context.id("source"), bytes), exports))
    }
    pub(super) fn verify_results(
        &self,
        suite: &Suite,
        results: &BTreeMap<String, Value>,
    ) -> Result<(), RebornBuildError> {
        let expected = self
            .expected
            .get(&suite.variant)
            .ok_or_else(|| invalid("pure fixture oracle missing"))?;
        for (step, wanted) in expected {
            let (_, ordinal) = step
                .split_once(':')
                .ok_or_else(|| invalid("pure fixture oracle step invalid"))?;
            let (description, _) = suite.steps[0]
                .id
                .split_once(':')
                .ok_or_else(|| invalid("pure fixture step invalid"))?;
            let actual = results
                .get(&format!("{description}:{ordinal}"))
                .ok_or_else(|| invalid("pure fixture actual result missing"))?;
            // Compare canonical typed fingerprints too: JSON's numeric equality
            // is not permission to erase integer/number representation.
            if let Some(expected) = wanted.get("native_grammar").and_then(Value::as_bool) {
                if actual["rule_id"] != "recursive_contract"
                    || actual["ok"] != expected
                    || actual["errors"]
                        .as_array()
                        .is_none_or(|errors| errors.is_empty() != expected)
                {
                    return Err(invalid(
                        "actual recursive grammar differs from independent native reader",
                    ));
                }
                continue;
            }
            if actual != wanted
                || typed_value_checksum_with_limits(actual, REVISION_LIMITS).map_err(invalid)?
                    != typed_value_checksum_with_limits(wanted, REVISION_LIMITS).map_err(invalid)?
            {
                return Err(invalid(format!(
                    "pure fixture {} result differs at {step}",
                    suite.variant
                )));
            }
        }
        Ok(())
    }
    pub(super) fn report(
        &self,
        context: &Context,
        qualified: &Qualified,
    ) -> Result<Value, RebornBuildError> {
        let subject = &self.drafts[&self.subject];
        let document = subject.document();
        let interface = self.interface(document, subject.dependencies());
        let mut report = json!({"format":self.scope.format("report"),"scope":self.scope.name(),
            "claim":context.reservation,
            "source":qualified.source,"executions":qualified.completed,"outcome":"qualified","diagnostics":[]});
        if matches!(self.scope, Scope::Support) {
            report["support"] =
                serde_json::to_value(self.subject(&context.claim)?).map_err(invalid)?;
            report["witness"] = serde_json::to_value(&context.claim.root).map_err(invalid)?;
            report["private_signatures"] = document["preload"]["private_functions"].clone();
            let observations = context.claim.suites.iter().zip(&qualified.completed).filter_map(|(suite,execution)| {
                let input=&suite.steps[0].constants;
                let operation=input["operation"].as_str()?;
                let symbol=match operation { "entry"=>"_validator_review_entry", "base"=>"_validator_review_base", "subject"=>"_validator_review_subject", _=>return None };
                Some(json!({"private_symbol":symbol,"parameters":document["preload"]["private_functions"].get(symbol),
                    "input":input,"return_observation":if suite.python_stop {Value::Null} else {json!(execution)},
                    "failure_observation":if suite.python_stop {json!(execution)} else {Value::Null},
                    "instrument":context.claim.root,"execution":execution}))
            }).collect::<Vec<_>>();
            report["private_observations"] = json!(observations);
        } else if self.is_workflow() {
            report["root"] = json!(self.subject(&context.claim)?);
            report["interface_checksum"] = json!(evidence::checksum(&interface.to_string()));
            report["workflow_coverage"] = document["validator_coverage"].clone();
            report["cases"] = json!(context.claim.suites);
            report["expected_step_returns"] = json!(self.expected);
        } else {
            report["root"] =
                serde_json::to_value(self.subject(&context.claim)?).map_err(invalid)?;
            report["interface_checksum"] = json!(evidence::checksum(&interface.to_string()));
            report["export_coverage"] = json!(context.claim.suites);
            report["helper_coverage"] = json!({"private_signatures":document["preload"]["private_functions"],"expected_returns":self.expected});
        }
        Ok(report)
    }

    pub(super) fn approves_function(&self) -> bool {
        matches!(self.scope, Scope::Function | Scope::ShippedFunction)
    }
}

fn draft(
    id: Uuid,
    export: &str,
    source: &str,
    inputs: Value,
    dependencies: Vec<Uuid>,
) -> Result<ComponentRevisionDraft, RebornBuildError> {
    ComponentRevisionDraft::from_json(&json!({"format":"component-revision/1","uuid":id,"class_code":22,
        "document":{"name":export,"description":"Private closed installation fixture instrument, no product approval or command.",
        "content":source,"input_contract":inputs,"result_contract":{"type":"string","checks":[]},
        "preload":{"format":"python-preload/2","exports":{export:{"symbol":export,"parameters":["inputs"],"mapping":true}},
        "private_functions":{},"constants":[],"imports":["json"],"dependencies":dependencies,"default_export":export}},
        "dependencies":dependencies,"association":null}).to_string()).map_err(invalid)
}
pub(super) fn encoder_draft() -> Result<ComponentRevisionDraft, RebornBuildError> {
    let text = json!({"type":"string","checks":[]});
    let rule = cases::rule_contract();
    let diagnostic = json!({"type":"object","checks":[],"allow_extra_fields":false,"fields":{
        "rule_id":{"type":"string","required":true,"checks":[]},
        "errors":{"type":"list","required":true,"checks":[],"items":text}}});
    let mut inputs = json!({"kind":{"type":"string","required":true,"checks":[]},"step_id":{"type":"string","required":true,"checks":[]}});
    for (name, mut schema) in [
        ("text", text.clone()),
        (
            "sources",
            json!({"type":"object","checks":[],"fields":{},"allow_extra_fields":true,"extra_fields":text}),
        ),
        ("rule", rule.clone()),
        ("checks", json!({"type":"list","checks":[],"items":rule})),
        (
            "aggregation",
            json!({"type":"object","checks":[],"allow_extra_fields":false,"fields":{
            "pass":{"type":"boolean","required":true,"checks":[]},"errors":{"type":"list","required":true,"checks":[],"items":diagnostic}}}),
        ),
    ] {
        schema["required"] = json!(false);
        schema["nullable"] = json!(true);
        schema["default"] = Value::Null;
        inputs[name] = schema;
    }
    draft(
        encoder_id(),
        "encode_pure_fixture_result",
        crate::builtin_bootstrap::PURE_FIXTURE_ENCODER_SEED,
        inputs,
        vec![],
    )
}
fn witness_draft() -> Result<ComponentRevisionDraft, RebornBuildError> {
    let input = json!({"type":"string","required":true,"checks":[]});
    draft(
        witness_id(),
        "observe_private_review_reader",
        crate::builtin_bootstrap::PURE_READER_WITNESS_SEED,
        json!({"operation":input,"subject_json":input,"entry_json":input,"base_json":input}),
        vec![reader_id()],
    )
}

pub(crate) struct CheckedPureCheckerClosure {
    storage: Arc<dyn brassclaw_resources::PgResourceStoreSettingsSource>,
    deployment: Option<crate::shipped_validation::Components>,
    contexts: Vec<Arc<Context>>,
    structural: CheckedStructuralHelpers,
}
impl CheckedPureCheckerClosure {
    pub(crate) fn require_program(
        &self,
        program: &RetainedToolProgram,
    ) -> Result<(), RebornBuildError> {
        if let Some(deployment) = &self.deployment {
            return deployment.require_program(program);
        }
        let graph = program.inputs().instruction().snapshot();
        for context in &self.contexts {
            let profile = context
                .profile
                .as_ref()
                .ok_or_else(|| invalid("pure checker subject scope missing"))?;
            if matches!(profile.scope, Scope::Instrument) {
                continue;
            }
            for expected in profile.components(&context.claim)? {
                let actual = graph.revisions().get(&expected.uuid).ok_or_else(|| {
                    invalid("W lacks an independently qualified checker/support revision")
                })?;
                if Reference::from(actual.reference()) != expected {
                    return Err(invalid(
                        "W checker/support revision differs from own qualification",
                    ));
                }
            }
        }
        Ok(())
    }
    pub(crate) async fn proof_references(
        &self,
        tx: &Transaction<'_>,
    ) -> Result<Vec<Value>, RebornBuildError> {
        self.verified_references(tx).await
    }
    pub(crate) async fn verify_in_transaction(
        &self,
        tx: &Transaction<'_>,
    ) -> Result<(), RebornBuildError> {
        self.verified_references(tx).await.map(|_| ())
    }
    // References escape only after every predicate in this complete invocation
    // has passed under the supplied snapshot. Nothing is cached between calls.
    async fn verified_references(
        &self,
        tx: &Transaction<'_>,
    ) -> Result<Vec<Value>, RebornBuildError> {
        if let Some(deployment) = &self.deployment {
            self.structural.verify_in_transaction(tx).await?;
            return Ok(vec![
                io::bounded_for(
                    self.storage.as_ref(),
                    "pure_shipped_original",
                    deployment.id(),
                    deployment.verify(tx),
                )
                .await?,
            ]);
        }
        let first = self
            .contexts
            .first()
            .ok_or_else(|| invalid("complete own pure checker closure required"))?;
        io::bounded_for(
            first.storage.as_ref(),
            "pure_original_snapshot",
            first.claim.root.uuid,
            evidence::require_coherent(tx),
        )
        .await?;
        #[cfg(all(test, feature = "skills-db"))]
        crate::pg_review_submission_io::projection_phase("structural_prerequisites", None);
        let original = self.structural.verify_with_receipt(tx).await?;
        let expected = [
            encoder_id(),
            reader_id(),
            packaged_component_id("validator:preload-definition"),
            packaged_component_id("validator:recursive-contract"),
            packaged_component_id("validator:python-pure-structure:collect"),
            packaged_component_id("validator:python-pure-structure:aggregate"),
            packaged_component_id("validator:python-pure-structure:receipt"),
            packaged_component_id("validator:subject-sources"),
            packaged_component_id("validator:python-definitions"),
            packaged_component_id("validator:python-contracts"),
            packaged_component_id("validator:python-graph"),
            packaged_component_id("validator:python-pure-calls"),
        ];
        if self.contexts.len() != expected.len() {
            return Err(invalid("complete own pure checker closure required"));
        }
        let mut previous: Vec<(&Profile, RecordRef)> = Vec::new();
        for (context, subject) in self.contexts.iter().zip(expected) {
            #[cfg(all(test, feature = "skills-db"))]
            crate::pg_review_submission_io::projection_phase(
                "own_checker_context",
                self.contexts
                    .iter()
                    .position(|selected| Arc::ptr_eq(selected, context)),
            );
            let profile = context
                .profile
                .as_ref()
                .ok_or_else(|| invalid("pure subject scope missing"))?;
            let root = if subject == reader_id() {
                witness_id()
            } else {
                subject
            };
            let scope = if subject == reader_id() {
                Scope::Support
            } else if subject == encoder_id() {
                Scope::Instrument
            } else {
                Scope::Function
            };
            if profile.subject != subject
                || context.claim.root.uuid != root
                || profile.scope.name() != scope.name()
            {
                return Err(invalid("pure function/support/instrument scopes differ"));
            }
            let mut required = vec![original.clone()];
            required.extend(
                previous
                    .iter()
                    .filter(|(p, _)| profile.drafts.contains_key(&p.subject))
                    .map(|(_, r)| r.clone()),
            );
            if required != profile.prerequisites {
                return Err(invalid("pure exact prerequisite evidence differs"));
            }
            let proof = io::bounded_for(
                context.storage.as_ref(),
                "pure_original_qualification",
                context.claim.root.uuid,
                context.verify_final(tx),
            )
            .await?;
            previous.push((profile, proof));
        }
        previous
            .into_iter()
            .map(|(_, proof)| serde_json::to_value(proof).map_err(invalid))
            .collect()
    }
}

pub(crate) async fn qualify(
    base: SessionInput,
    prerequisites: &CheckedStructuralHelpers,
) -> Result<CheckedPureCheckerClosure, RebornBuildError> {
    if crate::shipped_validation::transferring() {
        let tool = packaged_component_id("validator:inspection:tool");
        let usage = crate::source_inspection_components::usage_ids(tool, true);
        let mut drafts = crate::builtin_bootstrap::validator_check_drafts()
            .into_iter()
            .collect::<Result<Vec<_>, _>>()
            .map_err(invalid)?;
        // Only the checking functions required by W, not a test encoder or
        // an unrelated class/Skill checker, form this exact reused closure.
        let required = [
            "validator:preload-definition",
            "validator:recursive-contract",
            "validator:review-subject-reader",
            "validator:subject-sources",
            "validator:python-definitions",
            "validator:python-contracts",
            "validator:python-graph",
            "validator:python-pure-calls",
        ]
        .map(packaged_component_id);
        drafts.retain(|d| required.contains(&d.uuid()));
        drafts.extend(
            brassclaw_skills::validator_components::python_pure_structure_drafts(
                usage,
                crate::builtin_bootstrap::VALIDATOR_PURE_STRUCTURE_RECEIPT_SEED,
                serde_json::to_value(brassclaw_engine::executor::retained_profile::profile())
                    .map_err(invalid)?,
            )
            .map_err(invalid)?
            .into_iter()
            .filter(|d| d.class_code() == 22),
        );
        let deployment = crate::shipped_validation::Components::install(base.pool, drafts).await?;
        return Ok(CheckedPureCheckerClosure {
            storage: base.storage.clone(),
            contexts: Vec::new(),
            deployment: Some(deployment),
            structural: CheckedStructuralHelpers {
                storage: prerequisites.storage.clone(),
                contexts: Vec::new(),
                deployment: prerequisites.deployment.clone(),
            },
        });
    }
    // E01 remains an actual prerequisite. Source presence or a caller flag cannot
    // manufacture its checked completion.
    let mut client = io::bounded_for(
        base.storage.as_ref(),
        "pure_checker_prerequisites_acquire",
        fixtures::receipt_id(),
        io::acquire(&base.pool),
    )
    .await?;
    let tx = io::bounded_for(
        base.storage.as_ref(),
        "pure_checker_prerequisites_begin",
        fixtures::receipt_id(),
        async {
            client
                .build_transaction()
                .isolation_level(IsolationLevel::RepeatableRead)
                .read_only(true)
                .start()
                .await
                .map_err(invalid)
        },
    )
    .await?;
    let receipt = prerequisites.verify_with_receipt(&tx).await?;
    io::bounded_for(
        base.storage.as_ref(),
        "pure_checker_prerequisites_commit",
        fixtures::receipt_id(),
        async { tx.commit().await.map_err(invalid) },
    )
    .await?;
    client.recycle_after_commit();
    drop(client);
    let mut specs = cases::specs(&base).await?;
    for spec in &mut specs {
        let profile = spec
            .profile
            .as_mut()
            .ok_or_else(|| invalid("pure fixture profile missing"))?;
        Arc::make_mut(profile).prerequisites.push(receipt.clone());
    }
    Ok(CheckedPureCheckerClosure {
        storage: base.storage.clone(),
        deployment: None,
        contexts: qualify_specs(base, specs).await?,
        structural: CheckedStructuralHelpers {
            storage: prerequisites.storage.clone(),
            deployment: None,
            contexts: prerequisites.contexts.clone(),
        },
    })
}

/// The additional independently checked functions for joint source inspection.
/// This is an extension of the same contained qualification owner, never a
/// replacement or weaker interpretation of the complete historical Pure proof.
pub(crate) struct CheckedFunctionCheckerClosure {
    checked: CheckedCheckerExtension,
}

/// Independent checking functions and the fixed literal checking-data workflow.
/// This authenticates no original candidate phase or complete-Q1 profile.
pub(crate) struct CheckedPureBehaviorCheckerClosure {
    checked: CheckedCheckerExtension,
    workflow: behavior_workflow::CheckedWorkflow,
    original: Option<CheckedOriginalPureWorkflow>,
}
/// Original-backed checking qualification, still separate from candidate Q1.
pub(crate) struct CheckedOriginalPureWorkflow {
    checked: behavior_workflow::originals::CheckedOriginalWorkflow,
    profile: behavior_workflow::profile::Original,
}
impl CheckedOriginalPureWorkflow {
    pub(crate) async fn verify_in_transaction(
        &self,
        tx: &Transaction<'_>,
        pure: &CheckedPureCheckerClosure,
        behavior: &CheckedPureBehaviorCheckerClosure,
    ) -> Result<(), RebornBuildError> {
        let functions = behavior.checked.proof_references(tx, pure).await?;
        self.checked
            .verify(tx, &behavior.checked, pure, &functions)
            .await?;
        self.profile.verify(tx).await
    }
    #[cfg(test)]
    pub(crate) fn profile(&self) -> &behavior_workflow::profile::Original {
        &self.profile
    }
}
impl CheckedPureBehaviorCheckerClosure {
    pub(crate) fn profile_program(&self) -> Option<Arc<RetainedToolProgram>> {
        self.original
            .as_ref()
            .map(|original| original.profile.program())
    }
    pub(crate) async fn qualified_profile(
        &self,
        tx: &Transaction<'_>,
        worker: &PackagedExecutableImage,
        validator_bytes: &str,
    ) -> Result<Option<&QualifiedPureProfile>, RebornBuildError> {
        let Some(original) = &self.original else {
            return Ok(None);
        };
        if !original.profile.matches(validator_bytes, worker)? {
            return Ok(None);
        }
        original.profile.verify(tx).await?;
        Ok(Some(&original.profile))
    }
    #[cfg(test)]
    pub(crate) async fn qualify_original_cases(
        &self,
        base: SessionInput,
        pure: &CheckedPureCheckerClosure,
        cases: Vec<(String, Arc<crate::pure_behavior_review::OriginalInputs>)>,
    ) -> Result<CheckedOriginalPureWorkflow, RebornBuildError> {
        let checked =
            behavior_workflow::originals::qualify(base.clone(), &self.checked, pure, cases).await?;
        let profile = behavior_workflow::profile::prepare(
            &base,
            pure,
            &self.checked,
            &self.workflow,
            &checked,
        )
        .await?;
        Ok(CheckedOriginalPureWorkflow { checked, profile })
    }
    pub(crate) async fn verify_in_transaction(
        &self,
        tx: &Transaction<'_>,
        pure: &CheckedPureCheckerClosure,
    ) -> Result<(), RebornBuildError> {
        let functions = self.checked.proof_references(tx, pure).await?;
        self.workflow
            .verify(tx, pure, &self.checked, &functions)
            .await?;
        if let Some(original) = &self.original {
            original.verify_in_transaction(tx, pure, self).await?;
        }
        Ok(())
    }
}

/// Independent checking functions and the distinct complete checking profile.
/// Neither is a candidate verdict, phase execution or dispatch permission.
pub(crate) struct CheckedCatalogueCheckerClosure {
    checked: CheckedCheckerExtension,
    workflow: catalogue_workflow::CheckedWorkflow,
    profile: QualifiedCatalogueProfile,
}
impl CheckedCatalogueCheckerClosure {
    pub(crate) fn profile_program(&self) -> Arc<RetainedToolProgram> {
        self.profile.program()
    }
    pub(crate) async fn qualified_profile(
        &self,
        tx: &Transaction<'_>,
        worker: &PackagedExecutableImage,
        validator_bytes: &str,
    ) -> Result<Option<&QualifiedCatalogueProfile>, RebornBuildError> {
        if !self.profile.matches(validator_bytes, worker)? {
            return Ok(None);
        }
        self.profile.verify(tx).await?;
        Ok(Some(&self.profile))
    }
    pub(crate) async fn qualified_check_set(
        &self,
        tx: &Transaction<'_>,
        pure: &CheckedPureCheckerClosure,
        worker_image: &PackagedExecutableImage,
        validator_bytes: &str,
    ) -> Result<Option<QualifiedCatalogueCheckSet>, RebornBuildError> {
        self.workflow
            .qualified_check_set(tx, pure, &self.checked, worker_image, validator_bytes)
            .await
    }

    pub(crate) async fn verify_in_transaction(
        &self,
        tx: &Transaction<'_>,
        pure: &CheckedPureCheckerClosure,
    ) -> Result<(), RebornBuildError> {
        let functions = self.checked.proof_references(tx, pure).await?;
        self.workflow
            .verify(tx, pure, &self.checked, &functions)
            .await?;
        self.profile.verify(tx).await
    }
}

#[derive(Clone, Copy)]
enum CheckerExtensionKind {
    FunctionSource,
    Catalogue,
    PureBehavior,
}
impl CheckerExtensionKind {
    fn subjects(self) -> Vec<Uuid> {
        match self {
            Self::FunctionSource => function_checker_ids().to_vec(),
            Self::Catalogue => catalogue_checker_ids().to_vec(),
            Self::PureBehavior => pure_behavior_checker_ids().to_vec(),
        }
    }
}
struct CheckedCheckerExtension {
    kind: CheckerExtensionKind,
    storage: Arc<dyn brassclaw_resources::PgResourceStoreSettingsSource>,
    deployment: Option<crate::shipped_validation::Components>,
    contexts: Vec<Arc<Context>>,
    inherited: Vec<RecordRef>,
}
fn function_checker_ids() -> [Uuid; 4] {
    [
        "skill-interface",
        "skill-call-targets",
        "function-source:collect",
        "function-source:receipt",
    ]
    .map(|part| packaged_component_id(&format!("validator:{part}")))
}
fn catalogue_checker_ids() -> [Uuid; 5] {
    use brassclaw_skills::validator_components as components;
    [
        packaged_component_id("validator:catalogue-structure"),
        packaged_component_id("validator:catalogue-references"),
        components::structural_validator_collect_id(23),
        components::structural_validator_aggregate_id(23),
        components::structural_validator_receipt_id(23),
    ]
}
fn pure_behavior_checker_ids() -> [Uuid; 5] {
    [
        "comparison",
        "plan",
        "guarded-comparison",
        "collect",
        "receipt",
    ]
    .map(|part| packaged_component_id(&format!("validator:pure-behavior-{part}")))
}
impl CheckedFunctionCheckerClosure {
    pub(crate) fn require_program(
        &self,
        program: &RetainedToolProgram,
        pure: &CheckedPureCheckerClosure,
    ) -> Result<(), RebornBuildError> {
        let (_, binding) = crate::validator_inventory_review::require_inventory_binding(program)?;
        let graph = program.inputs().instruction().snapshot();
        let mut qualified = BTreeMap::new();
        if let Some(deployment) = &pure.deployment {
            for reference in deployment.selected_references(program)? {
                qualified.insert(reference.uuid, Reference::from(reference));
            }
        } else {
            for context in &pure.contexts {
                let profile = context
                    .profile
                    .as_ref()
                    .ok_or_else(|| invalid("inherited checker scope missing"))?;
                if matches!(profile.scope, Scope::Instrument) {
                    continue;
                }
                for reference in profile.components(&context.claim)? {
                    qualified.insert(reference.uuid, reference);
                }
            }
        }
        if let Some(deployment) = &self.checked.deployment {
            deployment.require_program(program)?;
            for reference in deployment.selected_references(program)? {
                qualified.insert(reference.uuid, Reference::from(reference));
            }
        } else {
            for context in &self.checked.contexts {
                let profile = context
                    .profile
                    .as_ref()
                    .ok_or_else(|| invalid("function checker scope missing"))?;
                for reference in profile.components(&context.claim)? {
                    qualified.insert(reference.uuid, reference);
                }
            }
        }
        for revision in graph.revisions().values() {
            if revision.reference().class_code == 21
                || binding.combination().contains(&revision.reference())
            {
                continue;
            }
            if qualified.get(&revision.reference().uuid)
                != Some(&Reference::from(revision.reference()))
            {
                return Err(invalid(
                    "function workflow contains an unqualified or changed checking revision",
                ));
            }
        }
        for id in function_checker_ids() {
            if !graph.revisions().contains_key(&id) {
                return Err(invalid("complete function checker extension required"));
            }
        }
        Ok(())
    }
    pub(crate) async fn proof_references(
        &self,
        tx: &Transaction<'_>,
        pure: &CheckedPureCheckerClosure,
    ) -> Result<Vec<Value>, RebornBuildError> {
        self.checked.proof_references(tx, pure).await
    }
}
impl CheckedCheckerExtension {
    async fn proof_references(
        &self,
        tx: &Transaction<'_>,
        pure: &CheckedPureCheckerClosure,
    ) -> Result<Vec<Value>, RebornBuildError> {
        let mut inherited = pure.proof_references(tx).await?;
        if let Some(deployment) = &self.deployment {
            inherited.push(
                io::bounded_for(
                    self.storage.as_ref(),
                    "checker_extension_shipped",
                    deployment.id(),
                    deployment.verify(tx),
                )
                .await?,
            );
            return Ok(inherited);
        }
        let original = inherited
            .iter()
            .cloned()
            .map(serde_json::from_value)
            .collect::<Result<Vec<RecordRef>, _>>()
            .map_err(invalid)?;
        let subjects = self.kind.subjects();
        if original != self.inherited || self.contexts.len() != subjects.len() {
            return Err(invalid("checker extension inherited qualification differs"));
        }
        let mut previous: Vec<(&Profile, RecordRef)> = Vec::new();
        for (context, subject) in self.contexts.iter().zip(subjects) {
            let profile = context
                .profile
                .as_ref()
                .ok_or_else(|| invalid("checker extension profile missing"))?;
            let mut required = self.inherited.clone();
            required.extend(
                previous
                    .iter()
                    .filter(|(profile, _)| {
                        context
                            .profile
                            .as_ref()
                            .is_some_and(|p| p.requires_subject(profile.subject))
                    })
                    .map(|(_, reference)| reference.clone()),
            );
            if profile.subject != subject
                || context.claim.root.uuid != subject
                || !matches!(profile.scope, Scope::Function)
                || profile.prerequisites != required
            {
                return Err(invalid(
                    "checker extension exact subject/prerequisites differ",
                ));
            }
            let proof = io::bounded_for(
                self.storage.as_ref(),
                "checker_extension_original",
                subject,
                context.verify_final(tx),
            )
            .await?;
            inherited.push(serde_json::to_value(&proof).map_err(invalid)?);
            previous.push((profile, proof));
        }
        Ok(inherited)
    }
}

pub(crate) async fn qualify_function(
    base: SessionInput,
    pure: &CheckedPureCheckerClosure,
) -> Result<CheckedFunctionCheckerClosure, RebornBuildError> {
    Ok(CheckedFunctionCheckerClosure {
        checked: qualify_extension(base, pure, CheckerExtensionKind::FunctionSource).await?,
    })
}
pub(crate) async fn qualify_catalogue(
    base: SessionInput,
    pure: &CheckedPureCheckerClosure,
) -> Result<CheckedCatalogueCheckerClosure, RebornBuildError> {
    let checked = qualify_extension(base.clone(), pure, CheckerExtensionKind::Catalogue).await?;
    let workflow = catalogue_workflow::qualify(base.clone(), &checked, pure).await?;
    let profile = workflow.complete_profile(&base, pure, &checked).await?;
    Ok(CheckedCatalogueCheckerClosure {
        checked,
        workflow,
        profile,
    })
}
pub(crate) async fn qualify_pure_behavior(
    base: SessionInput,
    pure: &CheckedPureCheckerClosure,
) -> Result<CheckedPureBehaviorCheckerClosure, RebornBuildError> {
    let checked = qualify_extension(base.clone(), pure, CheckerExtensionKind::PureBehavior).await?;
    let workflow = behavior_workflow::qualify(base.clone(), &checked, pure).await?;
    let original = if crate::shipped_validation::transferring() {
        let original =
            behavior_workflow::originals::qualify(base.clone(), &checked, pure, vec![]).await?;
        let profile =
            behavior_workflow::profile::prepare(&base, pure, &checked, &workflow, &original)
                .await?;
        Some(CheckedOriginalPureWorkflow {
            checked: original,
            profile,
        })
    } else {
        None
    };
    Ok(CheckedPureBehaviorCheckerClosure {
        checked,
        workflow,
        original,
    })
}
async fn qualify_extension(
    base: SessionInput,
    pure: &CheckedPureCheckerClosure,
    kind: CheckerExtensionKind,
) -> Result<CheckedCheckerExtension, RebornBuildError> {
    let subjects = kind.subjects();
    if crate::shipped_validation::transferring() {
        let mut drafts = crate::builtin_bootstrap::validator_check_drafts()
            .into_iter()
            .collect::<Result<Vec<_>, _>>()
            .map_err(invalid)?;
        match kind {
            CheckerExtensionKind::FunctionSource => drafts.extend(
                brassclaw_skills::validator_components::function_source_drafts(
                    crate::source_inspection_components::usage_ids(
                        packaged_component_id("validator:inspection:tool"),
                        true,
                    ),
                    1,
                    serde_json::to_value(brassclaw_engine::executor::retained_profile::profile())
                        .map_err(invalid)?,
                )
                .map_err(invalid)?
                .into_iter()
                .filter(|draft| subjects.contains(&draft.uuid())),
            ),
            CheckerExtensionKind::Catalogue => drafts.extend(
                crate::builtin_bootstrap::validator_recipe_drafts_for_class(23).map_err(invalid)?,
            ),
            CheckerExtensionKind::PureBehavior => {
                // The shared builtin inventory already contains the comparator.
                // Select this exact canonical family once, without duplicates.
                drafts = behavior_cases::drafts()?.into_values().collect();
            }
        }
        drafts.retain(|draft| subjects.contains(&draft.uuid()));
        if drafts.len() != subjects.len()
            || drafts
                .iter()
                .map(|draft| draft.uuid())
                .collect::<BTreeSet<_>>()
                != subjects.iter().copied().collect()
        {
            return Err(invalid("complete canonical checker extension required"));
        }
        let deployment = crate::shipped_validation::Components::install(base.pool, drafts).await?;
        return Ok(CheckedCheckerExtension {
            kind,
            storage: base.storage,
            deployment: Some(deployment),
            contexts: Vec::new(),
            inherited: Vec::new(),
        });
    }
    let identity = subjects[0];
    let mut client = io::bounded_for(
        base.storage.as_ref(),
        "checker_extension_prerequisites_acquire",
        identity,
        io::acquire(&base.pool),
    )
    .await?;
    let tx = io::bounded_for(
        base.storage.as_ref(),
        "checker_extension_prerequisites_begin",
        identity,
        async {
            client
                .build_transaction()
                .isolation_level(IsolationLevel::RepeatableRead)
                .read_only(true)
                .start()
                .await
                .map_err(invalid)
        },
    )
    .await?;
    // Each complete original/proof bounds its own SQL. A whole qualification
    // gallery is not one resource-store exchange.
    let inherited = pure
        .proof_references(&tx)
        .await?
        .into_iter()
        .map(serde_json::from_value)
        .collect::<Result<Vec<RecordRef>, _>>()
        .map_err(invalid)?;
    io::bounded_for(
        base.storage.as_ref(),
        "checker_extension_prerequisites_commit",
        identity,
        async { tx.commit().await.map_err(invalid) },
    )
    .await?;
    client.recycle_after_commit();
    drop(client);
    let mut specs = match kind {
        CheckerExtensionKind::FunctionSource => cases::function_specs(&base).await?,
        CheckerExtensionKind::Catalogue => catalogue_cases::specs()?,
        CheckerExtensionKind::PureBehavior => behavior_cases::specs()?,
    };
    if specs
        .iter()
        .map(|spec| spec.candidate.uuid())
        .collect::<Vec<_>>()
        != subjects
    {
        return Err(invalid("checker extension fixture roots differ"));
    }
    for spec in &mut specs {
        let profile = spec
            .profile
            .as_mut()
            .ok_or_else(|| invalid("checker extension fixture scope missing"))?;
        Arc::make_mut(profile).prerequisites = inherited.clone();
    }
    let storage = base.storage.clone();
    let contexts = qualify_specs(base, specs).await?;
    Ok(CheckedCheckerExtension {
        kind,
        storage,
        deployment: None,
        contexts,
        inherited,
    })
}
