//! Qualification of the actual canonical checking Recipe, not candidate-class Q1.
use super::*;
use brassclaw_engine::memory::{
    retained_validator::RetainedValidatorCoverage, typed_bindings::PreparedReference,
};
use brassclaw_skills::revision_store::SnapshotReadLimits;
use fixtures::{FixtureRuntimeInput, FixtureStep};

#[path = "bootstrap_catalogue_original_fixtures.rs"]
pub(super) mod originals;
#[path = "bootstrap_catalogue_profile.rs"]
pub(super) mod profile;

// Independent fixed fixture expectations, never candidate-derived answers.
const FIXTURE_RULES: [(&str, &str); 3] = [
    ("catalogue_structure", "check_review_catalogue_structure"),
    (
        "catalogue_workflow_references",
        "check_review_catalogue_references",
    ),
    ("structural_presence", "check_structural_presence"),
];
fn root_id() -> Uuid {
    brassclaw_skills::validator_components::structural_validator_recipe_id(23)
}
fn canonical() -> Result<BTreeMap<Uuid, ComponentRevisionDraft>, RebornBuildError> {
    let mut all = BTreeMap::new();
    let drafts = crate::builtin_bootstrap::validator_check_drafts()
        .into_iter()
        .collect::<Result<Vec<_>, _>>()
        .map_err(invalid)?;
    for draft in drafts
        .into_iter()
        .chain(crate::builtin_bootstrap::validator_recipe_drafts_for_class(23).map_err(invalid)?)
    {
        if all.insert(draft.uuid(), draft).is_some() {
            return Err(invalid("duplicate canonical checking component"));
        }
    }
    let mut selected = BTreeMap::new();
    let mut pending = vec![root_id()];
    while let Some(id) = pending.pop() {
        if selected.contains_key(&id) {
            continue;
        }
        let draft = all
            .get(&id)
            .ok_or_else(|| invalid("canonical checking dependency missing"))?;
        pending.extend(draft.dependencies());
        selected.insert(id, draft.clone());
    }
    Ok(selected)
}

/// Exact canonical topology and mandatory rules; no evidence or dispatch grant.
pub(crate) fn require_program(program: &RetainedToolProgram) -> Result<(), RebornBuildError> {
    let instruction = program.inputs().instruction();
    let expected = canonical()?;
    if instruction.recipe().uuid != root_id()
        || !program.bindings().is_empty()
        || instruction.snapshot().revisions().len() != expected.len()
    {
        return Err(invalid("exact zero-Tool Catalogue checking graph required"));
    }
    for (id, draft) in expected {
        if instruction
            .snapshot()
            .revisions()
            .get(&id)
            .is_none_or(|actual| actual.draft().exact_bytes() != draft.exact_bytes())
        {
            return Err(invalid(
                "Catalogue checking graph differs from canonical definitions",
            ));
        }
    }
    let rules =
        brassclaw_skills::validator_components::structural_validator_rules(23).map_err(invalid)?;
    let coverage = RetainedValidatorCoverage::from_inputs(program.inputs()).map_err(invalid)?;
    if coverage
        .rules()
        .keys()
        .map(String::as_str)
        .collect::<Vec<_>>()
        != rules.iter().map(|rule| rule.rule_id()).collect::<Vec<_>>()
    {
        return Err(invalid("complete mandatory Catalogue rules required"));
    }
    let components = program.inputs().components();
    let recipe = instruction.snapshot().revisions()[&root_id()]
        .draft()
        .document();
    let invocations = &recipe["invocations"][&instruction.variant().variant_key];
    for rule in &rules {
        let step = &coverage.rules()[rule.rule_id()];
        if components
            .get(step)
            .is_none_or(|reference| reference.uuid != rule.component())
            || invocations[step] != rule.export()
        {
            return Err(invalid("mandatory Catalogue rule/export differs"));
        }
    }
    Ok(())
}
fn steps(program: &RetainedToolProgram) -> Result<Vec<FixtureStep>, RebornBuildError> {
    require_program(program)?;
    let inputs = program.inputs();
    let instruction = inputs.instruction();
    let recipe = instruction.snapshot().revisions()[&root_id()]
        .draft()
        .document();
    let invocations = &recipe["invocations"][&instruction.variant().variant_key];
    instruction
        .ordered()
        .step_order()
        .iter()
        .map(|step| {
            let component = inputs
                .components()
                .get(step)
                .ok_or_else(|| invalid("checking step component missing"))?
                .uuid;
            let export = invocations[step]
                .as_str()
                .ok_or_else(|| invalid("checking step export missing"))?;
            let mut constants = serde_json::Map::new();
            let mut results = BTreeMap::new();
            for (name, source) in inputs
                .layout()
                .steps()
                .get(step)
                .ok_or_else(|| invalid("checking step bindings missing"))?
            {
                match source {
                    PreparedReference::Input { .. } => {} // Actual task bindings remain in the selected layout.
                    PreparedReference::Constant { value } => {
                        constants.insert(name.clone(), value.clone());
                    }
                    PreparedReference::Result { step_id, path } if path.is_empty() => {
                        results.insert(name.clone(), step_id.clone());
                    }
                    PreparedReference::Result { .. } => {
                        return Err(invalid(
                            "canonical checking profile requires complete result edges",
                        ));
                    }
                }
            }
            Ok(FixtureStep {
                id: step.clone(),
                component,
                export: export.into(),
                constants: Value::Object(constants),
                results,
            })
        })
        .collect()
}

/// The selected executable revisions must equal their own independent proof
/// subjects. Matching source bytes or membership in another root's closure is
/// insufficient, including for a different revision with identical bytes.
pub(super) fn require_checkers(
    program: &RetainedToolProgram,
    checked: &CheckedCheckerExtension,
    pure: &CheckedPureCheckerClosure,
) -> Result<(), RebornBuildError> {
    let mut qualified = BTreeMap::new();
    if let Some(deployment) = &checked.deployment {
        deployment.require_program(program)?;
        for reference in deployment.selected_references(program)? {
            qualified.insert(reference.uuid, Reference::from(reference));
        }
    } else {
        for context in &checked.contexts {
            qualified.insert(context.claim.root.uuid, context.claim.root.clone());
        }
    }
    if let Some(deployment) = &pure.deployment {
        for reference in deployment.selected_references(program)? {
            if reference.uuid == reader_id() {
                qualified.insert(reference.uuid, Reference::from(reference));
            }
        }
    } else {
        let context = pure
            .contexts
            .iter()
            .find(|context| {
                context.profile.as_ref().is_some_and(|profile| {
                    profile.subject == reader_id() && matches!(profile.scope, Scope::Support)
                })
            })
            .ok_or_else(|| invalid("independent private Reader qualification missing"))?;
        let reference = context
            .profile
            .as_ref()
            .ok_or_else(|| invalid("Reader qualification scope missing"))?
            .subject(&context.claim)?;
        qualified.insert(reference.uuid, reference);
    }
    let presence = brassclaw_skills::validator_components::structural_validator_pc_id(23);
    if let Some(deployment) = &pure.structural.deployment {
        for reference in deployment.selected_references(program)? {
            if reference.uuid == presence {
                qualified.insert(reference.uuid, Reference::from(reference));
            }
        }
    } else {
        let context = pure
            .structural
            .contexts
            .iter()
            .find(|context| context.claim.root.uuid == presence)
            .ok_or_else(|| invalid("independent presence qualification missing"))?;
        qualified.insert(presence, context.claim.root.clone());
    }
    for revision in program
        .inputs()
        .instruction()
        .snapshot()
        .revisions()
        .values()
        .filter(|revision| revision.reference().class_code == 22)
    {
        if qualified.get(&revision.reference().uuid) != Some(&Reference::from(revision.reference()))
        {
            return Err(invalid(
                "checking workflow selected an unqualified or changed checker/support revision",
            ));
        }
    }
    Ok(())
}

fn fixture_inputs() -> Result<Vec<(Value, Vec<Value>)>, RebornBuildError> {
    use cases::rule;
    let positive = vec![
        rule(FIXTURE_RULES[0].0, &[]),
        rule(FIXTURE_RULES[1].0, &[]),
        rule(FIXTURE_RULES[2].0, &[]),
    ];
    let mut malformed = catalogue_cases::document();
    malformed["task_groups"] = json!([{"group_name":"duplicate"},{"group_name":"duplicate"}]);
    let mut missing = catalogue_cases::document();
    missing["task_groups"] = json!([{"group_name":"named","recipe_ids":["missing"]}]);
    // Exercise a real complete packaged child definition as data, without
    // executing it or treating its inventory membership as approval.
    let child_drafts =
        crate::builtin_bootstrap::validator_recipe_drafts_for_class(22).map_err(invalid)?;
    let child = child_drafts
        .iter()
        .find(|draft| draft.class_code() == 21)
        .ok_or_else(|| invalid("actual child Recipe fixture missing"))?;
    let child_name = child.document()["name"]
        .as_str()
        .ok_or_else(|| invalid("actual child Recipe name missing"))?
        .to_owned();
    let entries = child_drafts
        .iter()
        .map(|draft| {
            Ok(catalogue_cases::entry(
                draft.uuid(),
                i16::try_from(draft.class_code()).map_err(invalid)?,
                draft.document().clone(),
                draft.dependencies().iter().copied().collect(),
            ))
        })
        .collect::<Result<Vec<_>, RebornBuildError>>()?;
    let mut with_child = catalogue_cases::document();
    with_child["child_component_ids"] = json!([child.uuid()]);
    with_child["task_groups"] = json!([{"group_name":"original","recipe_ids":[child_name]}]);
    let mut values = vec![
        (
            catalogue_cases::subject(catalogue_cases::document(), vec![], vec![]),
            positive.clone(),
        ),
        (
            catalogue_cases::subject(with_child, entries, vec![child.uuid()]),
            positive,
        ),
        (
            catalogue_cases::subject(malformed, vec![], vec![]),
            vec![
                rule(
                    FIXTURE_RULES[0].0,
                    &["catalogue.task_groups: duplicate group name"],
                ),
                rule(
                    FIXTURE_RULES[1].0,
                    &["catalogue references: valid original catalogue structure required"],
                ),
                rule(FIXTURE_RULES[2].0, &[]),
            ],
        ),
        (
            catalogue_cases::subject(missing, vec![], vec![]),
            vec![
                rule(FIXTURE_RULES[0].0, &[]),
                rule(
                    FIXTURE_RULES[1].0,
                    &[
                        "catalogue.task_groups: referenced Recipe name is missing from the original child inventory: missing",
                    ],
                ),
                rule(FIXTURE_RULES[2].0, &[]),
            ],
        ),
    ];
    for (field, data) in catalogue_cases::actual_recipe_declarations(child.document())? {
        let mut executable = catalogue_cases::document();
        executable[field] = data;
        values.push((
            catalogue_cases::subject(executable, vec![], vec![]),
            vec![
                rule(
                    FIXTURE_RULES[0].0,
                    &["catalogue.document: executable component fields are not catalogue columns"],
                ),
                rule(
                    FIXTURE_RULES[1].0,
                    &["catalogue references: valid original catalogue structure required"],
                ),
                rule(FIXTURE_RULES[2].0, &[]),
            ],
        ));
    }
    Ok(values)
}

async fn presence_proof(
    tx: &Transaction<'_>,
    pure: &CheckedPureCheckerClosure,
) -> Result<RecordRef, RebornBuildError> {
    if let Some(deployment) = &pure.structural.deployment {
        let value = io::bounded_for(
            pure.storage.as_ref(),
            "catalogue_presence_transfer",
            deployment.id(),
            deployment.verify(tx),
        )
        .await?;
        return serde_json::from_value(value).map_err(invalid);
    }
    let id = brassclaw_skills::validator_components::structural_validator_pc_id(23);
    let context = pure
        .structural
        .contexts
        .iter()
        .find(|context| context.claim.root.uuid == id)
        .ok_or_else(|| invalid("independent Catalogue presence qualification missing"))?;
    io::bounded_for(
        pure.storage.as_ref(),
        "catalogue_presence_original",
        id,
        context.verify_approval(tx),
    )
    .await
}

pub(super) struct CheckedWorkflow {
    storage: Arc<dyn brassclaw_resources::PgResourceStoreSettingsSource>,
    deployment: Option<crate::shipped_validation::Components>,
    program: Arc<RetainedToolProgram>,
    pub(super) contexts: Vec<Arc<Context>>,
    pub(super) original_contexts: Vec<Arc<Context>>,
    prerequisites: Vec<RecordRef>,
}

/// A checked validator graph and its original qualification references. This
/// does not observe a candidate, authorize a phase, establish full Q1 or grant
/// approval. The phase owner must additionally authenticate its unchanged
/// subject/queue, complete class contract and actual settled execution.
pub(crate) struct QualifiedCatalogueCheckSet {
    program: Arc<RetainedToolProgram>,
    checker_proofs: Vec<brassclaw_skills::review_submission_store::selection::SourceProofReference>,
    workflow_proofs:
        Vec<brassclaw_skills::review_submission_store::selection::SourceProofReference>,
    worker_checksum: [u8; 32],
    transferred_workflow: bool,
}
impl QualifiedCatalogueCheckSet {
    pub(crate) fn program(&self) -> Arc<RetainedToolProgram> {
        self.program.clone()
    }
    pub(crate) fn checker_proofs(
        &self,
    ) -> &[brassclaw_skills::review_submission_store::selection::SourceProofReference] {
        &self.checker_proofs
    }
    pub(crate) fn workflow_proofs(
        &self,
    ) -> &[brassclaw_skills::review_submission_store::selection::SourceProofReference] {
        &self.workflow_proofs
    }
    pub(crate) fn worker_checksum(&self) -> [u8; 32] {
        self.worker_checksum
    }
    /// Origin of the workflow proof only. Prerequisites keep their own origin;
    /// a mixed graph is not relabelled as having executed on this instance.
    pub(crate) fn transferred_workflow(&self) -> bool {
        self.transferred_workflow
    }
}
impl CheckedWorkflow {
    pub(super) async fn complete_profile(
        &self,
        base: &SessionInput,
        pure: &CheckedPureCheckerClosure,
        checked: &CheckedCheckerExtension,
    ) -> Result<profile::Original, RebornBuildError> {
        let selection = self
            .program
            .inputs()
            .instruction()
            .retained_selection()
            .map_err(invalid)?;
        let mut client = io::bounded_for(
            base.storage.as_ref(),
            "catalogue_profile_acquire",
            root_id(),
            io::acquire(&base.pool),
        )
        .await?;
        let tx = io::bounded_for(
            base.storage.as_ref(),
            "catalogue_profile_begin",
            root_id(),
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
        // Every existing original verifier retains its own bounded I/O. A
        // whole qualification walk is not one wire exchange with an invented
        // aggregate deadline; no native case is run by this restoration.
        let complete = self
            .qualified_check_set(&tx, pure, checked, &base.worker, selection.exact_bytes())
            .await?
            .ok_or_else(|| invalid("complete Catalogue checking selection missing"))?;
        io::bounded_for(
            base.storage.as_ref(),
            "catalogue_profile_commit",
            root_id(),
            async { tx.commit().await.map_err(invalid) },
        )
        .await?;
        client.recycle_after_commit();
        drop(client);
        // Release the coherent read before retaining the distinct original.
        profile::prepare(base, &complete).await
    }

    pub(super) async fn verify(
        &self,
        tx: &Transaction<'_>,
        pure: &CheckedPureCheckerClosure,
        checked: &CheckedCheckerExtension,
        functions: &[Value],
    ) -> Result<(), RebornBuildError> {
        self.proof_references(tx, pure, checked, functions)
            .await
            .map(|_| ())
    }

    async fn proof_references(
        &self,
        tx: &Transaction<'_>,
        pure: &CheckedPureCheckerClosure,
        checked: &CheckedCheckerExtension,
        functions: &[Value],
    ) -> Result<Vec<RecordRef>, RebornBuildError> {
        require_program(&self.program)?;
        require_checkers(&self.program, checked, pure)?;
        if let Some(deployment) = &self.deployment {
            deployment.require_program(&self.program)?;
            let proof = io::bounded_for(
                self.storage.as_ref(),
                "catalogue_workflow_transfer",
                deployment.id(),
                deployment.verify(tx),
            )
            .await?;
            return Ok(vec![serde_json::from_value(proof).map_err(invalid)?]);
        }
        let mut prerequisites = functions
            .iter()
            .cloned()
            .map(serde_json::from_value)
            .collect::<Result<Vec<RecordRef>, _>>()
            .map_err(invalid)?;
        prerequisites.push(presence_proof(tx, pure).await?);
        let fixtures = fixture_inputs()?;
        if prerequisites != self.prerequisites || self.contexts.len() != fixtures.len() {
            return Err(invalid(
                "complete original Catalogue workflow qualification required",
            ));
        }
        let mut proofs = Vec::with_capacity(self.contexts.len());
        for (context, (subject, rules)) in self.contexts.iter().zip(fixtures) {
            let profile = context
                .profile
                .as_ref()
                .ok_or_else(|| invalid("checking workflow scope missing"))?;
            if !profile.is_workflow()
                || profile.subject_id() != root_id()
                || context.claim.root.uuid != root_id()
                || context.claim.recipe
                    != Reference::from(self.program.inputs().instruction().recipe())
                || context.claim.suites.len() != 1
                || profile.prerequisites != self.prerequisites
            {
                return Err(invalid(
                    "Catalogue workflow original scope/prerequisites differ",
                ));
            }
            let suite = &context.claim.suites[0];
            let expected = expected_results(context.program(&suite.variant)?, &rules)?;
            if suite.task_input()? != json!({"subject_json":subject.to_string()})
                || profile.expected != BTreeMap::from([(suite.variant.clone(), expected)])
            {
                return Err(invalid(
                    "Catalogue workflow original fixture/oracle differs",
                ));
            }
            require_program(context.program(&suite.variant)?)?;
            require_checkers(context.program(&suite.variant)?, checked, pure)?;
            let proof = io::bounded_for(
                self.storage.as_ref(),
                "catalogue_workflow_original",
                root_id(),
                context.verify_final(tx),
            )
            .await?;
            proofs.push(proof);
        }
        // These are additional original-backed checking cases, not a
        // reinterpretation of the historical literal workflow proofs above.
        if self.original_contexts.len() != originals::KEYS.len() {
            return Err(invalid("complete native Catalogue original cases required"));
        }
        for (context, key) in self.original_contexts.iter().zip(originals::KEYS) {
            let profile = context
                .profile
                .as_ref()
                .ok_or_else(|| invalid("native Catalogue checking profile missing"))?;
            if !matches!(profile.scope, Scope::CatalogueOriginalWorkflow)
                || profile.prerequisites != self.prerequisites
                || profile.subject_id() != root_id()
                || context.claim.root.uuid != root_id()
                || context.claim.recipe
                    != Reference::from(self.program.inputs().instruction().recipe())
                || context.claim.suites.len() != 1
                || profile.native_inputs.len() != 1
            {
                return Err(invalid("native Catalogue checking scope/coverage differs"));
            }
            let (reference, bytes) = &profile.native_inputs[0];
            let original = originals::verify_input(tx, reference, bytes).await?;
            originals::require_identity(
                &original,
                key,
                &self.program,
                &context.claim.worker_checksum,
            )?;
            let suite = &context.claim.suites[0];
            if suite.task_input()? != json!({"subject_json":original.subject.to_string()})
                || profile.expected
                    != BTreeMap::from([(
                        suite.variant.clone(),
                        expected_results(&self.program, &original.expected)?,
                    )])
            {
                return Err(invalid("native Catalogue original input/oracle differs"));
            }
            require_program(context.program(&suite.variant)?)?;
            require_checkers(context.program(&suite.variant)?, checked, pure)?;
            proofs.push(
                io::bounded_for(
                    self.storage.as_ref(),
                    "catalogue_original_workflow",
                    root_id(),
                    context.verify_final(tx),
                )
                .await?,
            );
        }
        Ok(proofs)
    }

    pub(super) async fn qualified_check_set(
        &self,
        tx: &Transaction<'_>,
        pure: &CheckedPureCheckerClosure,
        checked: &CheckedCheckerExtension,
        worker_image: &PackagedExecutableImage,
        validator_bytes: &str,
    ) -> Result<Option<QualifiedCatalogueCheckSet>, RebornBuildError> {
        // Historical or unrelated preparations keep their original graph. This
        // owner can authenticate only its own retained checking workflow; do
        // not claim an older graph is invalid or replace it with today's one.
        if self
            .program
            .inputs()
            .instruction()
            .retained_selection()
            .map_err(invalid)?
            .exact_bytes()
            != validator_bytes
        {
            return Ok(None);
        }
        let worker_checksum = worker_image.checksum();
        let worker = hex::encode(worker_checksum);
        // Native originals are specific to their actual retained worker. The
        // separately checked provisioning branch inherits canonical shipped
        // validation and must never claim those tests ran on this instance.
        for context in self
            .contexts
            .iter()
            .chain(&self.original_contexts)
            .chain(&checked.contexts)
            .chain(&pure.contexts)
            .chain(&pure.structural.contexts)
        {
            if context.claim.worker_checksum != worker {
                return Err(invalid("Catalogue checker qualification worker differs"));
            }
        }
        let functions = checked.proof_references(tx, pure).await?;
        let workflows = self.proof_references(tx, pure, checked, &functions).await?;
        let checker_proofs = functions
            .into_iter()
            .map(serde_json::from_value)
            .collect::<Result<Vec<_>, _>>()
            .map_err(invalid)?;
        let workflow_proofs = workflows
            .into_iter()
            .map(|reference| {
                brassclaw_skills::review_submission_store::selection::SourceProofReference {
                    id: reference.id,
                    checksum: reference.checksum,
                }
            })
            .collect();
        Ok(Some(QualifiedCatalogueCheckSet {
            program: self.program.clone(),
            checker_proofs,
            workflow_proofs,
            worker_checksum,
            transferred_workflow: self.deployment.is_some(),
        }))
    }
}
fn expected_results(
    program: &RetainedToolProgram,
    rules: &[Value],
) -> Result<BTreeMap<String, Value>, RebornBuildError> {
    let coverage = RetainedValidatorCoverage::from_inputs(program.inputs()).map_err(invalid)?;
    let mut expected = BTreeMap::new();
    for ((id, _), rule) in FIXTURE_RULES.iter().zip(rules) {
        expected.insert(coverage.rules()[*id].clone(), rule.clone());
    }
    let binding = program
        .inputs()
        .layout()
        .steps()
        .get(coverage.aggregate_step())
        .and_then(|mapping| mapping.get("checks"))
        .ok_or_else(|| invalid("actual checking collector edge missing"))?;
    let PreparedReference::Result {
        step_id: collect,
        path,
    } = binding
    else {
        return Err(invalid("actual checking collector result required"));
    };
    if !path.is_empty() {
        return Err(invalid("whole checking collector result required"));
    }
    expected.insert(collect.clone(), json!(rules));
    let errors = rules
        .iter()
        .filter(|rule| rule["ok"] == false)
        .map(|rule| json!({"rule_id":rule["rule_id"],"errors":rule["errors"]}))
        .collect::<Vec<_>>();
    expected.insert(
        coverage.aggregate_step().into(),
        json!({"pass":errors.is_empty(),"errors":errors}),
    );
    Ok(expected)
}

async fn prepare_program(
    base: &SessionInput,
    drafts: &BTreeMap<Uuid, ComponentRevisionDraft>,
) -> Result<RetainedToolProgram, RebornBuildError> {
    let store = PgComponentRevisionStore::new(base.pool.clone());
    let mut references = Vec::new();
    for draft in drafts.values() {
        references.push(
            io::bounded_for(
                base.storage.as_ref(),
                "catalogue_workflow_definition",
                draft.uuid(),
                async { store.retain_packaged_draft(draft).await.map_err(invalid) },
            )
            .await?,
        );
    }
    // These drafts come only from canonical(). Ordinary installation loads
    // that exact shipped graph under its packaged profile, like the other
    // shipped readers; a lower admission cap for NEW graphs cannot invalidate
    // it on restart. Explicit development qualification keeps its captured cap.
    let graph_limits = if crate::shipped_validation::transferring() {
        SnapshotReadLimits::legacy_graph()
    } else {
        SnapshotReadLimits::captured(base.preparation.original()).map_err(invalid)?
    };
    let snapshot = Arc::new(
        io::bounded_for(
            base.storage.as_ref(),
            "catalogue_workflow_snapshot",
            root_id(),
            async {
                store
                    .read_exact(&[root_id()], &references, graph_limits)
                    .await
                    .map_err(|error| {
                        invalid(format!("canonical Catalogue checking snapshot: {error}"))
                    })
            },
        )
        .await?,
    );
    let recipe = drafts
        .get(&root_id())
        .ok_or_else(|| invalid("canonical checking Recipe missing"))?
        .clone();
    let variants = recipe.document()["variants"]
        .as_array()
        .cloned()
        .ok_or_else(|| invalid("checking variants missing"))?;
    let [variant] = variants.as_slice() else {
        return Err(invalid("exact canonical checking variant required"));
    };
    let variant = variant["variant_key"]
        .as_str()
        .ok_or_else(|| invalid("checking variant identity missing"))?
        .to_owned();
    let program = prepare_retained_tool_program(
        compile_retained_recipe(snapshot, root_id(), &variant, WorkflowClass::Deterministic)
            .map_err(invalid)?,
    )
    .map_err(invalid)?;
    Ok(program)
}

pub(super) async fn qualify(
    base: SessionInput,
    checked: &CheckedCheckerExtension,
    pure: &CheckedPureCheckerClosure,
) -> Result<CheckedWorkflow, RebornBuildError> {
    let drafts = canonical()?;
    let program = Arc::new(prepare_program(&base, &drafts).await?);
    require_checkers(&program, checked, pure)?;
    if crate::shipped_validation::transferring() {
        let deployment = crate::shipped_validation::Components::install(
            base.pool,
            drafts.into_values().collect(),
        )
        .await?;
        return Ok(CheckedWorkflow {
            storage: base.storage,
            deployment: Some(deployment),
            program,
            contexts: vec![],
            original_contexts: vec![],
            prerequisites: vec![],
        });
    }
    let mut client = io::bounded_for(
        base.storage.as_ref(),
        "catalogue_workflow_prerequisites_acquire",
        root_id(),
        io::acquire(&base.pool),
    )
    .await?;
    let tx = io::bounded_for(
        base.storage.as_ref(),
        "catalogue_workflow_prerequisites_begin",
        root_id(),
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
    let mut prerequisites = checked
        .proof_references(&tx, pure)
        .await?
        .into_iter()
        .map(serde_json::from_value)
        .collect::<Result<Vec<RecordRef>, _>>()
        .map_err(invalid)?;
    prerequisites.push(presence_proof(&tx, pure).await?);
    io::bounded_for(
        base.storage.as_ref(),
        "catalogue_workflow_prerequisites_commit",
        root_id(),
        async { tx.commit().await.map_err(invalid) },
    )
    .await?;
    client.recycle_after_commit();
    drop(client);
    let recipe = drafts
        .get(&root_id())
        .ok_or_else(|| invalid("canonical checking Recipe missing"))?
        .clone();
    let variant = program.inputs().instruction().variant().variant_key.clone();
    let steps = steps(&program)?;
    let contract = recipe.document()["input_layouts"][&variant]["task_inputs"].clone();
    let mut contexts = Vec::new();
    for (subject, rules) in fixture_inputs()? {
        let expected = expected_results(&program, &rules)?;
        let suite = Suite {
            runtime_input: Some(FixtureRuntimeInput {
                contract: contract.clone(),
                json: json!({"subject_json":subject.to_string()}).to_string(),
            }),
            variant: variant.clone(),
            steps: steps.clone(),
            expected_receipt: None,
            python_stop: false,
            expected_python_line: None,
        };
        let profile = Profile {
            scope: Scope::CatalogueWorkflow,
            subject: root_id(),
            drafts: drafts.clone(),
            expected: BTreeMap::from([(variant.clone(), expected)]),
            prerequisites: prerequisites.clone(),
            native_inputs: vec![],
        };
        let spec = Spec {
            candidate: recipe.clone(),
            recipe: recipe.clone(),
            suites: vec![suite],
            dependencies: drafts
                .values()
                .filter(|draft| draft.uuid() != root_id())
                .cloned()
                .collect(),
            profile: Some(Arc::new(profile)),
        };
        // Separate cases retain the actual single canonical variant unchanged.
        // They are not synthetic extra variants or dependencies on each other.
        contexts.extend(qualify_specs(base.clone(), vec![spec]).await?);
    }
    let mut original_contexts = Vec::new();
    for original in originals::prepare(&base, &program).await? {
        let expected = expected_results(&program, &original.expected)?;
        let profile = Profile {
            scope: Scope::CatalogueOriginalWorkflow,
            subject: root_id(),
            drafts: drafts.clone(),
            expected: BTreeMap::from([(variant.clone(), expected)]),
            prerequisites: prerequisites.clone(),
            native_inputs: vec![original.native_input],
        };
        let suite = Suite {
            runtime_input: Some(FixtureRuntimeInput {
                contract: contract.clone(),
                json: json!({"subject_json":original.subject.to_string()}).to_string(),
            }),
            variant: variant.clone(),
            steps: steps.clone(),
            expected_receipt: None,
            python_stop: false,
            expected_python_line: None,
        };
        original_contexts.extend(
            qualify_specs(
                base.clone(),
                vec![Spec {
                    candidate: recipe.clone(),
                    recipe: recipe.clone(),
                    suites: vec![suite],
                    dependencies: drafts
                        .values()
                        .filter(|draft| draft.uuid() != root_id())
                        .cloned()
                        .collect(),
                    profile: Some(Arc::new(profile)),
                }],
            )
            .await?,
        );
    }
    Ok(CheckedWorkflow {
        storage: base.storage,
        deployment: None,
        program,
        contexts,
        original_contexts,
        prerequisites,
    })
}
