//! Qualification of the fixed Pure checking-data workflow. Literal case inputs
//! authenticate no original Source/plan/Case and create no candidate-Q1 profile.
use super::*;
use brassclaw_engine::memory::retained_validator::RetainedValidatorCoverage;
use brassclaw_skills::revision_store::SnapshotReadLimits;
use fixtures::FixtureRuntimeInput;
#[path = "bootstrap_pure_original_workflow.rs"]
pub(super) mod originals;
#[path = "bootstrap_pure_profile.rs"]
pub(super) mod profile;

fn root_id() -> Uuid {
    brassclaw_skills::validator_components::pure_behavior_workflow_id()
}
pub(super) fn require_program(program: &RetainedToolProgram) -> Result<(), RebornBuildError> {
    let instruction = program.inputs().instruction();
    let expected = behavior_cases::drafts()?;
    if instruction.recipe().uuid != root_id()
        || !program.bindings().is_empty()
        || instruction.snapshot().revisions().len() != expected.len()
        || instruction.variant().variant_key != "original-pure-behavior"
    {
        return Err(invalid(
            "exact fixed zero-Tool Pure checking graph required",
        ));
    }
    for (id, draft) in expected {
        if instruction
            .snapshot()
            .revisions()
            .get(&id)
            .is_none_or(|actual| actual.draft().exact_bytes() != draft.exact_bytes())
        {
            return Err(invalid(
                "Pure checking graph differs from canonical definitions",
            ));
        }
    }
    let coverage = RetainedValidatorCoverage::from_inputs(program.inputs()).map_err(invalid)?;
    if coverage.rules()
        != &BTreeMap::from([
            ("python_pure_behavior_plan".into(), "0:1".into()),
            ("python_pure_behavior_comparison".into(), "0:2".into()),
        ])
        || coverage.aggregate_step() != "0:4"
        || coverage.receipt_step() != "0:5"
        || instruction.ordered().step_order() != ["0:1", "0:2", "0:3", "0:4", "0:5"]
    {
        return Err(invalid("complete fixed Pure checking edges required"));
    }
    Ok(())
}
fn require_checkers(
    program: &RetainedToolProgram,
    checked: &CheckedCheckerExtension,
    pure: &CheckedPureCheckerClosure,
) -> Result<(), RebornBuildError> {
    if !matches!(checked.kind, CheckerExtensionKind::PureBehavior) {
        return Err(invalid(
            "independent Pure behavior checker subjects required",
        ));
    }
    let mut qualified = BTreeMap::new();
    if let Some(deployment) = &checked.deployment {
        deployment.require_program(program)?;
        for r in deployment.selected_references(program)? {
            qualified.insert(r.uuid, Reference::from(r));
        }
    } else {
        for context in &checked.contexts {
            qualified.insert(context.claim.root.uuid, context.claim.root.clone());
        }
    }
    let aggregate = brassclaw_skills::validator_components::python_pure_structure_aggregate_id();
    let inherited = [reader_id(), aggregate];
    if let Some(deployment) = &pure.deployment {
        for r in deployment.selected_references(program)? {
            if inherited.contains(&r.uuid) {
                qualified.insert(r.uuid, Reference::from(r));
            }
        }
    } else {
        for id in inherited {
            let context = pure
                .contexts
                .iter()
                .find(|context| {
                    context.profile.as_ref().is_some_and(|p| {
                        p.subject == id
                            && if id == reader_id() {
                                matches!(p.scope, Scope::Support)
                            } else {
                                matches!(p.scope, Scope::Function)
                            }
                    })
                })
                .ok_or_else(|| {
                    invalid("independent Reader/Source aggregate qualification missing")
                })?;
            let reference = context
                .profile
                .as_ref()
                .ok_or_else(|| invalid("inherited checker scope missing"))?
                .subject(&context.claim)?;
            qualified.insert(id, reference);
        }
    }
    for revision in program
        .inputs()
        .instruction()
        .snapshot()
        .revisions()
        .values()
        .filter(|r| r.reference().class_code == 22)
    {
        if qualified.get(&revision.reference().uuid) != Some(&Reference::from(revision.reference()))
        {
            return Err(invalid(
                "Pure workflow selected an unqualified or changed checking revision",
            ));
        }
    }
    Ok(())
}
fn expected_results(
    case: &behavior_cases::WorkflowCase,
) -> Result<BTreeMap<String, Value>, RebornBuildError> {
    let (plan, comparison) = &case.expected;
    let checks = json!([comparison, plan]);
    let mut errors = Vec::new();
    for rule in [comparison, plan] {
        if rule["ok"] == false {
            errors.push(json!({"rule_id":rule["rule_id"],"errors":rule["errors"]}));
        }
    }
    let aggregation = json!({"pass":errors.is_empty(),"errors":errors});
    let receipt =
        catalogue_cases::literal_json(&json!({"format":"validator-structural-receipt/1",
        "results":{"0:1":plan,"0:2":comparison,"0:3":checks,"0:4":aggregation}}))?;
    Ok(BTreeMap::from([
        ("0:1".into(), plan.clone()),
        ("0:2".into(), comparison.clone()),
        ("0:3".into(), checks),
        ("0:4".into(), aggregation),
        ("0:5".into(), json!(receipt)),
    ]))
}

pub(super) struct CheckedWorkflow {
    storage: Arc<dyn brassclaw_resources::PgResourceStoreSettingsSource>,
    deployment: Option<crate::shipped_validation::Components>,
    program: Arc<RetainedToolProgram>,
    contexts: Vec<Arc<Context>>,
    prerequisites: Vec<RecordRef>,
}
impl CheckedWorkflow {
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
    pub(super) async fn proof_references(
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
                "pure_behavior_workflow_transfer",
                deployment.id(),
                deployment.verify(tx),
            )
            .await?;
            return Ok(vec![serde_json::from_value(proof).map_err(invalid)?]);
        }
        let prerequisites = functions
            .iter()
            .cloned()
            .map(serde_json::from_value)
            .collect::<Result<Vec<RecordRef>, _>>()
            .map_err(invalid)?;
        let cases = behavior_cases::workflow_cases()?;
        if prerequisites != self.prerequisites || self.contexts.len() != cases.len() {
            return Err(invalid(
                "complete literal Pure workflow qualification required",
            ));
        }
        let mut proofs = Vec::new();
        for (context, case) in self.contexts.iter().zip(cases) {
            let profile = context
                .profile
                .as_ref()
                .ok_or_else(|| invalid("Pure workflow profile missing"))?;
            if !matches!(profile.scope, Scope::PureBehaviorWorkflow)
                || profile.subject != root_id()
                || context.claim.root.uuid != root_id()
                || context.claim.suites.len() != 1
                || context.claim.recipe
                    != Reference::from(self.program.inputs().instruction().recipe())
                || profile.prerequisites != self.prerequisites
            {
                return Err(invalid("literal Pure workflow original scope differs"));
            }
            let suite = &context.claim.suites[0];
            if suite.task_input()? != case.input
                || suite.python_stop
                || suite.expected_python_line.is_some()
                || profile.expected
                    != BTreeMap::from([(suite.variant.clone(), expected_results(&case)?)])
            {
                return Err(invalid("literal Pure workflow fixture/oracle differs"));
            }
            require_program(context.program(&suite.variant)?)?;
            require_checkers(context.program(&suite.variant)?, checked, pure)?;
            proofs.push(
                io::bounded_for(
                    self.storage.as_ref(),
                    "pure_behavior_workflow_original",
                    root_id(),
                    context.verify_final(tx),
                )
                .await?,
            );
        }
        Ok(proofs)
    }
    #[cfg(test)]
    pub(super) fn contexts(&self) -> &[Arc<Context>] {
        &self.contexts
    }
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
                "pure_behavior_workflow_definition",
                draft.uuid(),
                async { store.retain_packaged_draft(draft).await.map_err(invalid) },
            )
            .await?,
        );
    }
    let graph_limits = if crate::shipped_validation::transferring() {
        SnapshotReadLimits::legacy_graph()
    } else {
        SnapshotReadLimits::captured(base.preparation.original()).map_err(invalid)?
    };
    let snapshot = Arc::new(
        io::bounded_for(
            base.storage.as_ref(),
            "pure_behavior_workflow_snapshot",
            root_id(),
            async {
                store
                    .read_exact(&[root_id()], &references, graph_limits)
                    .await
                    .map_err(invalid)
            },
        )
        .await?,
    );
    let program = prepare_retained_tool_program(
        compile_retained_recipe(
            snapshot,
            root_id(),
            "original-pure-behavior",
            WorkflowClass::Deterministic,
        )
        .map_err(invalid)?,
    )
    .map_err(invalid)?;
    require_program(&program)?;
    Ok(program)
}
pub(super) async fn qualify(
    base: SessionInput,
    checked: &CheckedCheckerExtension,
    pure: &CheckedPureCheckerClosure,
) -> Result<CheckedWorkflow, RebornBuildError> {
    let drafts = behavior_cases::drafts()?;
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
            prerequisites: vec![],
        });
    }
    let mut client = io::bounded_for(
        base.storage.as_ref(),
        "pure_behavior_workflow_prerequisites_acquire",
        root_id(),
        io::acquire(&base.pool),
    )
    .await?;
    let tx = io::bounded_for(
        base.storage.as_ref(),
        "pure_behavior_workflow_prerequisites_begin",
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
    let prerequisites = checked
        .proof_references(&tx, pure)
        .await?
        .into_iter()
        .map(serde_json::from_value)
        .collect::<Result<Vec<RecordRef>, _>>()
        .map_err(invalid)?;
    io::bounded_for(
        base.storage.as_ref(),
        "pure_behavior_workflow_prerequisites_commit",
        root_id(),
        async { tx.commit().await.map_err(invalid) },
    )
    .await?;
    client.recycle_after_commit();
    drop(client);
    let recipe = drafts
        .get(&root_id())
        .ok_or_else(|| invalid("canonical Pure workflow missing"))?
        .clone();
    let variant = program.inputs().instruction().variant().variant_key.clone();
    let steps = fixtures::selected_workflow_steps(&program)?;
    let contract = recipe.document()["input_layouts"][&variant]["task_inputs"].clone();
    let mut contexts = Vec::new();
    for case in behavior_cases::workflow_cases()? {
        let expected = expected_results(&case)?;
        let suite = Suite {
            runtime_input: Some(FixtureRuntimeInput {
                contract: contract.clone(),
                json: case.input.to_string(),
            }),
            variant: variant.clone(),
            steps: steps.clone(),
            expected_receipt: None,
            python_stop: false,
            expected_python_line: None,
        };
        let profile = Profile {
            scope: Scope::PureBehaviorWorkflow,
            subject: root_id(),
            drafts: drafts.clone(),
            expected: BTreeMap::from([(variant.clone(), expected)]),
            prerequisites: prerequisites.clone(),
            native_inputs: vec![],
            pure_original: None,
        };
        // Actual cases select the same unchanged canonical variant separately;
        // they do not depend on one another or invent fixture variants in W.
        contexts.extend(
            qualify_specs(
                base.clone(),
                vec![Spec {
                    candidate: recipe.clone(),
                    recipe: recipe.clone(),
                    suites: vec![suite],
                    dependencies: drafts
                        .values()
                        .filter(|d| d.uuid() != root_id())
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
        prerequisites,
    })
}
