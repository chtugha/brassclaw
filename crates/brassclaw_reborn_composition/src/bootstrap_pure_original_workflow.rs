//! Original-backed development qualification of the same fixed checking Recipe.
//! Source/plan/Case/Factory originals are prerequisites, not candidate-Q1 grants.
use super::*;
use crate::pure_behavior_review::OriginalInputs;

pub(super) const KEYS: [&str; 3] = ["matching", "wrong-expectation", "missing-valid-category"];

/// One controlled fixture definition, also reused by the existing native facade
/// fixture. Its ordinary Source/Case execution remains in those existing owners.
pub(crate) fn fixture_candidate(id: Uuid) -> Result<ComponentRevisionDraft, RebornBuildError> {
    ComponentRevisionDraft::from_json(&json!({"format":"component-revision/1","uuid":id,"class_code":22,"dependencies":[],"association":null,
        "document":{"name":"Planned original boundary","description":"Return whether value is at most five",
        "content":"def inclusive(inputs):\n    return inputs['value'] <= 5\n",
        "input_contract":{"value":{"type":"integer","required":false,"default":5,"checks":[]}},
        "result_contract":{"type":"boolean"},"includes":[],"dependency_registry":null,
        "preload":{"format":"python-preload/2","exports":{"inclusive":{"symbol":"inclusive","parameters":["inputs"],"mapping":true}},
        "private_functions":{},"constants":[],"imports":[],"dependencies":[],"default_export":"inclusive"}}}).to_string()).map_err(invalid)
}
fn oracle(
    key: &str,
    original: &OriginalInputs,
) -> Result<behavior_cases::WorkflowCase, RebornBuildError> {
    if !KEYS.contains(&key) {
        return Err(invalid("unknown original Pure checking fixture"));
    }
    let subject = original.source().subject();
    let candidate = fixture_candidate(subject.candidate().uuid)?;
    if subject.value()["candidate"]["revision_bytes"] != candidate.exact_bytes() {
        return Err(invalid("original Pure fixture candidate differs"));
    }
    let plan = strict_json(original.plan().bytes(), original.limits()).map_err(invalid)?;
    let exports = &plan["request"]["exports"];
    let entries = exports["inclusive"]
        .as_array()
        .ok_or_else(|| invalid("original fixture export missing"))?;
    let valid_categories = if key == "missing-valid-category" {
        json!(["boundary"])
    } else {
        json!(["valid", "boundary"])
    };
    let expected = json!({"kind":"return","value":key!="wrong-expectation"});
    if exports.as_object().is_none_or(|v| v.len() != 1)
        || entries.len() != 2
        || entries[0]["inputs"] != json!({})
        || entries[0]["categories"] != valid_categories
        || entries[0]["expected"] != expected
        || entries[1]["inputs"] != json!({"value":null})
        || entries[1]["categories"] != json!(["invalid"])
        || entries[1]["expected"] != json!({"kind":"input_rejection"})
    {
        return Err(invalid("controlled original Pure fixture plan differs"));
    }
    let references = strict_json(original.references(), original.limits()).map_err(invalid)?;
    let cases = references["cases"]
        .as_array()
        .ok_or_else(|| invalid("original fixture case references missing"))?;
    if cases.len() != 1 {
        return Err(invalid("one original accepted fixture case required"));
    }
    let case = cases[0]["id"]
        .as_str()
        .ok_or_else(|| invalid("original fixture case identity missing"))?;
    let plan_rule = if key == "missing-valid-category" {
        cases::rule(
            "python_pure_behavior_plan",
            &["export inclusive: a genuinely accepted valid invocation is required"],
        )
    } else {
        cases::rule("python_pure_behavior_plan", &[])
    };
    let comparison_rule = match key {
        "wrong-expectation" => cases::rule(
            "python_pure_behavior_comparison",
            &[&format!(
                "case {case}: actual outcome differs from the review expectation"
            )],
        ),
        "missing-valid-category" => cases::rule(
            "python_pure_behavior_comparison",
            &["review plan is incomplete; candidate comparison was not performed"],
        ),
        _ => cases::rule("python_pure_behavior_comparison", &[]),
    };
    Ok(behavior_cases::WorkflowCase {
        input: original.inputs().clone(),
        expected: (plan_rule, comparison_rule),
    })
}

pub(in super::super) struct CheckedOriginalWorkflow {
    storage: Arc<dyn brassclaw_resources::PgResourceStoreSettingsSource>,
    program: Arc<RetainedToolProgram>,
    deployment: Option<crate::shipped_validation::Components>,
    contexts: Vec<Arc<Context>>,
    originals: Vec<(String, Arc<OriginalInputs>)>,
    prerequisites: Vec<RecordRef>,
}
impl CheckedOriginalWorkflow {
    pub(in super::super) async fn verify(
        &self,
        tx: &Transaction<'_>,
        checked: &CheckedCheckerExtension,
        pure: &CheckedPureCheckerClosure,
        functions: &[Value],
    ) -> Result<(), RebornBuildError> {
        require_program(&self.program)?;
        require_checkers(&self.program, checked, pure)?;
        if let Some(deployment) = &self.deployment {
            if !self.contexts.is_empty()
                || !self.originals.is_empty()
                || !self.prerequisites.is_empty()
            {
                return Err(invalid(
                    "transferred Pure workflow cannot claim installed fixture executions",
                ));
            }
            deployment.require_program(&self.program)?;
            io::bounded_for(
                self.storage.as_ref(),
                "pure_original_workflow_transfer",
                deployment.id(),
                deployment.verify(tx),
            )
            .await?;
            return Ok(());
        }
        let prerequisites = functions
            .iter()
            .cloned()
            .map(serde_json::from_value)
            .collect::<Result<Vec<RecordRef>, _>>()
            .map_err(invalid)?;
        if prerequisites != self.prerequisites
            || self.contexts.len() != KEYS.len()
            || self.originals.len() != KEYS.len()
        {
            return Err(invalid("complete original Pure checking fixtures required"));
        }
        for ((context, (key, input)), expected_key) in
            self.contexts.iter().zip(&self.originals).zip(KEYS)
        {
            let profile = context
                .profile
                .as_ref()
                .ok_or_else(|| invalid("original Pure checking profile missing"))?;
            if key != expected_key
                || !profile.is_original_behavior_workflow()
                || profile.subject != root_id()
                || context.claim.root.uuid != root_id()
                || context.claim.recipe
                    != Reference::from(self.program.inputs().instruction().recipe())
                || context.claim.root != context.claim.recipe
                || context.claim.suites.len() != 1
                || profile.prerequisites != self.prerequisites
                || profile
                    .pure_original
                    .as_ref()
                    .is_none_or(|v| v.qualification_reference() != input.qualification_reference())
            {
                return Err(invalid("original Pure checking scope differs"));
            }
            let suite = &context.claim.suites[0];
            if suite.python_stop
                || suite.expected_python_line.is_some()
                || suite.task_input()? != *input.inputs()
                || profile.expected
                    != BTreeMap::from([(
                        suite.variant.clone(),
                        expected_results(&oracle(key, input)?)?,
                    )])
            {
                return Err(invalid("original Pure checking input/oracle differs"));
            }
            require_program(context.program(&suite.variant)?)?;
            require_checkers(context.program(&suite.variant)?, checked, pure)?;
            // verify_final re-reads all Source/plan/Case/Factory originals via the
            // opaque Profile input, then its actual native checking observations.
            io::bounded_for(
                self.storage.as_ref(),
                "pure_original_workflow_original",
                root_id(),
                context.verify_final(tx),
            )
            .await?;
        }
        Ok(())
    }
}

pub(in super::super) async fn qualify(
    mut base: SessionInput,
    checked: &CheckedCheckerExtension,
    pure: &CheckedPureCheckerClosure,
    originals: Vec<(String, Arc<OriginalInputs>)>,
) -> Result<CheckedOriginalWorkflow, RebornBuildError> {
    if !crate::shipped_validation::transferring() {
        if originals.len() != KEYS.len()
            || originals
                .iter()
                .map(|(key, _)| key.as_str())
                .collect::<Vec<_>>()
                != KEYS
        {
            return Err(invalid("exact original Pure fixture inventory required"));
        }
        let mut plans = BTreeSet::new();
        for (_, input) in &originals {
            if !plans.insert(input.plan().id()) {
                return Err(invalid("independent original Pure plans required"));
            }
        }
        // Original fixture policy governs graph preparation as well as native
        // checking execution; a later settings capture cannot replace it.
        base.preparation = originals[0].1.plan().preparation();
    }
    let drafts = behavior_cases::drafts()?;
    let program = Arc::new(prepare_program(&base, &drafts).await?);
    require_checkers(&program, checked, pure)?;
    if crate::shipped_validation::transferring() {
        if !originals.is_empty() {
            return Err(invalid(
                "installed transfer cannot execute original qualification fixtures",
            ));
        }
        let deployment = crate::shipped_validation::Components::install(
            base.pool,
            drafts.into_values().collect(),
        )
        .await?;
        return Ok(CheckedOriginalWorkflow {
            storage: base.storage,
            program,
            deployment: Some(deployment),
            contexts: vec![],
            originals,
            prerequisites: vec![],
        });
    }
    let mut client = io::bounded_for(
        base.storage.as_ref(),
        "pure_original_prerequisites_acquire",
        root_id(),
        io::acquire(&base.pool),
    )
    .await?;
    let tx = io::bounded_for(
        base.storage.as_ref(),
        "pure_original_prerequisites_begin",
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
    for (key, input) in &originals {
        io::bounded_for(
            base.storage.as_ref(),
            "pure_checking_original_inputs",
            input.plan().id(),
            input.verify(&tx),
        )
        .await?;
        oracle(key, input)?;
    }
    let prerequisites = checked
        .proof_references(&tx, pure)
        .await?
        .into_iter()
        .map(serde_json::from_value)
        .collect::<Result<Vec<RecordRef>, _>>()
        .map_err(invalid)?;
    io::bounded_for(
        base.storage.as_ref(),
        "pure_original_prerequisites_commit",
        root_id(),
        async { tx.commit().await.map_err(invalid) },
    )
    .await?;
    client.recycle_after_commit();
    drop(client);
    let recipe = drafts[&root_id()].clone();
    let variant = program.inputs().instruction().variant().variant_key.clone();
    let contract = recipe.document()["input_layouts"][&variant]["task_inputs"].clone();
    let steps = fixtures::selected_workflow_steps(&program)?;
    let mut contexts = Vec::new();
    for (key, input) in &originals {
        let expected = expected_results(&oracle(key, input)?)?;
        let profile = Profile {
            scope: Scope::PureOriginalWorkflow,
            subject: root_id(),
            drafts: drafts.clone(),
            expected: BTreeMap::from([(variant.clone(), expected)]),
            prerequisites: prerequisites.clone(),
            native_inputs: vec![],
            pure_original: Some(input.clone()),
        };
        let suite = Suite {
            runtime_input: Some(FixtureRuntimeInput {
                contract: contract.clone(),
                json: input.inputs().to_string(),
            }),
            variant: variant.clone(),
            steps: steps.clone(),
            expected_receipt: None,
            python_stop: false,
            expected_python_line: None,
        };
        let mut original_base = base.clone();
        original_base.preparation = input.plan().preparation();
        contexts.extend(
            qualify_specs(
                original_base,
                vec![Spec {
                    candidate: recipe.clone(),
                    recipe: recipe.clone(),
                    dependencies: drafts
                        .values()
                        .filter(|d| d.uuid() != root_id())
                        .cloned()
                        .collect(),
                    suites: vec![suite],
                    profile: Some(Arc::new(profile)),
                }],
            )
            .await?,
        );
    }
    Ok(CheckedOriginalWorkflow {
        storage: base.storage,
        program,
        deployment: None,
        contexts,
        originals,
        prerequisites,
    })
}
