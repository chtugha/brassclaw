//! Exact W/selected source-workflow qualification. Reuses the installation
//! observer's original native custody; no candidate export is invoked here.
use super::*;
use crate::bootstrap_validator_approval::{
    CheckedFunctionCheckerClosure, CheckedPureCheckerClosure,
};
use brassclaw_skills::revision_store::PgComponentRevisionStore;

#[path = "bootstrap_function_workflow.rs"]
mod function;
pub(crate) use function::qualify_function_workflows;

#[derive(Clone, Copy, PartialEq, Eq)]
enum WorkflowKind {
    Pure,
    Function(i16),
}
impl WorkflowKind {
    fn format(self, stage: &str) -> String {
        let owner = match self {
            Self::Pure => "pure-checker-workflow",
            Self::Function(_) => "function-source-workflow",
        };
        format!("{owner}-{stage}/1")
    }
    fn scope(self) -> &'static str {
        match self {
            Self::Pure => "installation-pure-source-workflow-only",
            Self::Function(_) => "installation-function-source-workflow-only",
        }
    }
    fn source_profile(self) -> &'static str {
        match self {
            Self::Pure => "pure_source_structure",
            Self::Function(_) => "function_source_structure",
        }
    }
    fn recipe(self) -> Uuid {
        match self {
            Self::Pure => packaged_component_id("validator:python-pure-structure:recipe"),
            Self::Function(class) => {
                brassclaw_skills::validator_components::function_source_recipe_id(class)
            }
        }
    }
    fn rule_count(self) -> usize {
        match self {
            Self::Pure => 4,
            Self::Function(_) => 5,
        }
    }
    fn claim_stage(self) -> &'static str {
        match self {
            Self::Pure => "pure-source-workflow-claim",
            Self::Function(_) => "function-source-workflow-claim",
        }
    }
    fn report_stage(self) -> &'static str {
        match self {
            Self::Pure => "pure-source-workflow-report",
            Self::Function(_) => "function-source-workflow-report",
        }
    }
}

struct CheckedCase {
    kind: WorkflowKind,
    context: Arc<Context>,
    claim: Value,
    expected_rules: Vec<Value>,
    completion: String,
    report: String,
}
pub(crate) struct CheckedSourceWorkflow {
    kind: WorkflowKind,
    deployment: Option<ShippedWorkflow>,
    cases: Vec<CheckedCase>,
    report: String,
}
struct ShippedWorkflow {
    storage: Arc<dyn brassclaw_resources::PgResourceStoreSettingsSource>,
    program: Arc<RetainedToolProgram>,
    parser: Arc<QualifiedSourceInventoryUsage>,
    transfer: crate::shipped_validation::Transfer,
}
impl CheckedCase {
    fn encode(&self, id: Uuid, success: bool, value: &Value) -> String {
        let components = self
            .context
            .program
            .inputs()
            .instruction()
            .snapshot()
            .revisions()
            .values()
            .map(|r| revision_reference_value(r.reference()))
            .collect::<Vec<_>>();
        evidence::system_record(
            id,
            "behavior",
            success,
            &evidence::checksum(&self.claim.to_string()),
            &components,
            value.clone(),
        )
    }
    fn claim_id(&self) -> Uuid {
        self.context.id(self.kind.claim_stage())
    }
    fn report_id(&self) -> Uuid {
        self.context.id(self.kind.report_stage())
    }
    async fn report_value(&self, tx: &Transaction<'_>) -> Result<Value, RebornBuildError> {
        let context = &self.context;
        let (completion, _) = context
            .read_completed(tx)
            .await?
            .ok_or_else(|| invalid("pure source workflow original completion missing"))?;
        if completion != self.completion {
            return Err(invalid("pure workflow completion changed"));
        }
        let (pre_bytes, pre) = context
            .read::<Preterminal>(tx, context.id("preterminal"))
            .await?
            .ok_or_else(|| invalid("pure workflow original observations missing"))?;
        let receipt = strict_json(&pre.receipt, REVISION_LIMITS).map_err(invalid)?;
        let results = receipt["results"]
            .as_object()
            .ok_or_else(|| invalid("pure workflow results missing"))?;
        let result_ids = std::iter::once("0:1".to_owned())
            .chain((3..=5 + self.kind.rule_count()).map(|index| format!("0:{index}")))
            .collect::<std::collections::BTreeSet<_>>();
        if results
            .keys()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>()
            != result_ids
        {
            return Err(invalid("pure workflow exact result coverage differs"));
        }
        let mut sources = serde_json::Map::new();
        let subject = context.subject.value();
        for entry in std::iter::once(&subject["candidate"])
            .chain(
                subject
                    .get("function_partner")
                    .map(|partner| &partner["component"]),
            )
            .chain(
                subject["dependencies"]
                    .as_array()
                    .ok_or_else(|| invalid("pure workflow subject dependencies missing"))?,
            )
        {
            if entry["reference"]["class_code"] != 22 {
                continue;
            }
            sources.insert(
                entry["reference"]["uuid"]
                    .as_str()
                    .ok_or_else(|| invalid("pure workflow source identity missing"))?
                    .to_owned(),
                entry["revision"]["document"]["content"].clone(),
            );
        }
        if results["0:1"] != Value::Object(sources) || !results["0:3"].is_string() {
            return Err(invalid("pure workflow original source/inventory differs"));
        }
        for (rule, step) in self
            .expected_rules
            .iter()
            .zip((4..4 + self.kind.rule_count()).map(|index| format!("0:{index}")))
        {
            if results[&step] != *rule {
                return Err(invalid(format!(
                    "pure workflow {} differs from fixed oracle",
                    step
                )));
            }
        }
        let mut collected = self.expected_rules.clone();
        collected.sort_by(|a, b| a["rule_id"].as_str().cmp(&b["rule_id"].as_str()));
        let errors = collected
            .iter()
            .filter(|r| r["ok"] == false)
            .map(|r| json!({"rule_id":r["rule_id"],"errors":r["errors"]}))
            .collect::<Vec<_>>();
        let aggregation = json!({"pass":errors.is_empty(),"errors":errors});
        if results.get(&format!("0:{}", 4 + self.kind.rule_count())) != Some(&json!(collected))
            || results.get(&format!("0:{}", 5 + self.kind.rule_count())) != Some(&aggregation)
        {
            return Err(invalid(
                "pure workflow collect/aggregate differs from fixed oracle",
            ));
        }
        // read_completed authenticates every original typed input/return digest,
        // actual native Tool journal, quiescence and closed Turn before this oracle.
        Ok(
            json!({"format":self.kind.format("fixture-observation"),"scope":self.kind.scope(),
            "claim":reference(self.claim_id(),&self.encode(self.claim_id(),false,&self.claim)),
            "source":context.subject.reference(),"recipe":revision_reference_value(context.program.inputs().instruction().recipe()),
            "variant":"selected","selection":context.selection.reference(),"executions":[reference(context.id("completed"),&completion)],
            "coverage":self.claim["coverage"],"native_inventory_observations":[reference(context.id("preterminal"),&pre_bytes)],
            "outcome":"observed_expected","diagnostics":[]}),
        )
    }
    async fn verify(
        &self,
        tx: &Transaction<'_>,
        prerequisites: &[Value],
    ) -> Result<(), RebornBuildError> {
        let claim = evidence::read_evidence(tx, self.claim_id())
            .await?
            .ok_or_else(|| invalid("pure workflow claim missing"))?;
        if claim != self.encode(self.claim_id(), false, &self.claim)
            || self.claim["prerequisites"] != json!(prerequisites)
        {
            return Err(invalid("pure workflow original claim/prerequisites differ"));
        }
        let expected = self.report_value(tx).await?;
        let bytes = evidence::read_evidence(tx, self.report_id())
            .await?
            .ok_or_else(|| invalid("pure workflow report missing"))?;
        if bytes != self.report || bytes != self.encode(self.report_id(), false, &expected) {
            return Err(invalid("pure workflow original report differs"));
        }
        Ok(())
    }
}
impl CheckedSourceWorkflow {
    fn require_checkers(
        &self,
        program: &RetainedToolProgram,
        pure: &CheckedPureCheckerClosure,
        function: Option<&CheckedFunctionCheckerClosure>,
    ) -> Result<(), RebornBuildError> {
        match self.kind {
            WorkflowKind::Pure => pure.require_program(program),
            WorkflowKind::Function(_) => function
                .ok_or_else(|| invalid("qualified joint checker extension required"))?
                .require_program(program, pure),
        }
    }
    async fn checker_proofs(
        &self,
        tx: &Transaction<'_>,
        pure: &CheckedPureCheckerClosure,
        function: Option<&CheckedFunctionCheckerClosure>,
    ) -> Result<Vec<Value>, RebornBuildError> {
        match self.kind {
            WorkflowKind::Pure => pure.proof_references(tx).await,
            WorkflowKind::Function(_) => {
                function
                    .ok_or_else(|| invalid("qualified joint checker extension required"))?
                    .proof_references(tx, pure)
                    .await
            }
        }
    }
    pub(crate) fn program(&self) -> Result<Arc<RetainedToolProgram>, RebornBuildError> {
        if let Some(deployment) = &self.deployment {
            return Ok(deployment.program.clone());
        }
        Ok(self
            .cases
            .first()
            .ok_or_else(|| invalid("qualified W missing"))?
            .context
            .program
            .clone())
    }
    pub(crate) fn parser(&self) -> Result<Arc<QualifiedSourceInventoryUsage>, RebornBuildError> {
        if let Some(deployment) = &self.deployment {
            return Ok(deployment.parser.clone());
        }
        Ok(self
            .cases
            .first()
            .ok_or_else(|| invalid("qualified parser missing"))?
            .context
            .parser
            .clone())
    }
    /// Passive pins derived only after re-reading the complete original F01
    /// proof and every independently qualified prerequisite in this snapshot.
    pub(crate) async fn source_qualification(
        &self,
        tx: &Transaction<'_>,
        checkers: &CheckedPureCheckerClosure,
    ) -> Result<
        brassclaw_skills::review_submission_store::selection::SourceQualification,
        RebornBuildError,
    > {
        self.qualification(tx, checkers, None).await
    }
    pub(crate) async fn function_source_qualification(
        &self,
        tx: &Transaction<'_>,
        checkers: &CheckedPureCheckerClosure,
        function: &CheckedFunctionCheckerClosure,
    ) -> Result<
        brassclaw_skills::review_submission_store::selection::SourceQualification,
        RebornBuildError,
    > {
        self.qualification(tx, checkers, Some(function)).await
    }
    async fn qualification(
        &self,
        tx: &Transaction<'_>,
        checkers: &CheckedPureCheckerClosure,
        function: Option<&CheckedFunctionCheckerClosure>,
    ) -> Result<
        brassclaw_skills::review_submission_store::selection::SourceQualification,
        RebornBuildError,
    > {
        let prerequisites = self
            .verify_with_prerequisites(tx, checkers, function)
            .await?;
        if let Some(deployment) = &self.deployment {
            let program = &deployment.program;
            let graph = program.inputs().instruction().snapshot();
            let recipe = &graph.revisions()[&program.inputs().instruction().recipe().uuid];
            let mut prerequisite_proofs = prerequisites
                .into_iter()
                .map(|value| serde_json::from_value(value).map_err(invalid))
                .collect::<Result<Vec<_>, _>>()?;
            let parser = deployment.parser.proof.record_reference();
            prerequisite_proofs.push(
                brassclaw_skills::review_submission_store::selection::SourceProofReference {
                    id: parser.id,
                    checksum: parser.checksum,
                },
            );
            let pins = brassclaw_skills::review_submission_store::selection::SourceQualification {
                profile: self.kind.source_profile().into(),
                workflow_proof: serde_json::from_value(deployment.transfer.reference())
                    .map_err(invalid)?,
                prerequisite_proofs,
                required_checks_checksum: evidence::checksum(
                    &recipe.draft().document()["validator_coverage"].to_string(),
                ),
                worker_checksum: hex::encode(deployment.parser.worker.checksum()),
                package_checksum: evidence::checksum(
                    program
                        .inputs()
                        .instruction()
                        .retained_selection()
                        .map_err(invalid)?
                        .exact_bytes(),
                ),
            };
            pins.validate().map_err(invalid)?;
            return Ok(pins);
        }
        let first = self
            .cases
            .first()
            .ok_or_else(|| invalid("qualified W missing"))?;
        #[cfg(all(test, feature = "skills-db"))]
        crate::pg_review_submission_io::projection_phase("parser_proof", None);
        first.context.parser.proof.verify_in_transaction(tx).await?;
        let program = self.program()?;
        let recipe = &program.inputs().instruction().snapshot().revisions()
            [&program.inputs().instruction().recipe().uuid];
        let mut prerequisite_proofs = prerequisites
            .into_iter()
            .map(|value| serde_json::from_value(value).map_err(invalid))
            .collect::<Result<Vec<_>, _>>()?;
        let parser = first.context.parser.proof.record_reference();
        prerequisite_proofs.push(
            brassclaw_skills::review_submission_store::selection::SourceProofReference {
                id: parser.id,
                checksum: parser.checksum,
            },
        );
        let qualification =
            brassclaw_skills::review_submission_store::selection::SourceQualification {
                profile: self.kind.source_profile().into(),
                workflow_proof:
                    brassclaw_skills::review_submission_store::selection::SourceProofReference {
                        id: self.report_id()?,
                        checksum: evidence::checksum(&self.report),
                    },
                prerequisite_proofs,
                required_checks_checksum: evidence::checksum(
                    &recipe.draft().document()["validator_coverage"].to_string(),
                ),
                worker_checksum: hex::encode(first.context.worker.checksum()),
                package_checksum: evidence::checksum(&first.claim["base"]["package"].to_string()),
            };
        qualification.validate().map_err(invalid)?;
        Ok(qualification)
    }
    fn claim_value(&self) -> Result<Value, RebornBuildError> {
        let first = self
            .cases
            .first()
            .ok_or_else(|| invalid("complete workflow fixture plan required"))?;
        Ok(
            json!({"format":self.kind.format("claim"),"scope":self.kind.scope(),
            "base":{"fixture_claims":self.cases.iter().map(|c|reference(c.claim_id(),&c.encode(c.claim_id(),false,&c.claim))).collect::<Vec<_>>()},
            "recipe":first.claim["recipe"],"variant":"selected","selection":first.context.selection.reference(),
            "subject_closure":first.claim["subject_closure"],"coverage":self.cases.iter().map(|c|c.claim["coverage"].clone()).collect::<Vec<_>>(),
            "profile":first.claim["profile"],"prerequisites":first.claim["prerequisites"]}),
        )
    }
    fn claim_id(&self) -> Result<Uuid, RebornBuildError> {
        Ok(Uuid::new_v5(
            &self.kind.recipe(),
            self.claim_value()?.to_string().as_bytes(),
        ))
    }
    fn report_id(&self) -> Result<Uuid, RebornBuildError> {
        Ok(Uuid::new_v5(
            &self.claim_id()?,
            b"qualified-workflow-report",
        ))
    }
    fn record(&self, id: Uuid, success: bool, value: Value) -> Result<String, RebornBuildError> {
        let first = self
            .cases
            .first()
            .ok_or_else(|| invalid("workflow plan missing"))?;
        let components = first
            .context
            .program
            .inputs()
            .instruction()
            .snapshot()
            .revisions()
            .values()
            .map(|r| revision_reference_value(r.reference()))
            .collect::<Vec<_>>();
        Ok(evidence::system_record(
            id,
            "behavior",
            success,
            &evidence::checksum(&self.claim_value()?.to_string()),
            &components,
            value,
        ))
    }
    fn report_value(&self) -> Result<Value, RebornBuildError> {
        let claim = self.claim_value()?;
        let first = self
            .cases
            .first()
            .ok_or_else(|| invalid("workflow plan missing"))?;
        let native_observations = self
            .cases
            .iter()
            .map(|case| {
                let value = strict_json(&case.report, REVISION_LIMITS).map_err(invalid)?;
                value["report"]["native_inventory_observations"]
                    .as_array()
                    .and_then(|a| a.first())
                    .cloned()
                    .ok_or_else(|| {
                        invalid("original workflow native inventory observation missing")
                    })
            })
            .collect::<Result<Vec<_>, RebornBuildError>>()?;
        Ok(
            json!({"format":self.kind.format("report"),"scope":self.kind.scope(),
            "claim":reference(self.claim_id()?,&self.record(self.claim_id()?,false,claim.clone())?),
            "source":first.context.selection.reference(),"executions":self.cases.iter().map(|c|reference(c.context.id("completed"),&c.completion)).collect::<Vec<_>>(),
            "outcome":"qualified","diagnostics":[],"recipe":claim["recipe"],"variant":"selected","selection":claim["selection"],
            "coverage":claim["coverage"],"native_inventory_observations":native_observations}),
        )
    }
    pub(crate) async fn verify_in_transaction(
        &self,
        tx: &Transaction<'_>,
        checkers: &CheckedPureCheckerClosure,
    ) -> Result<(), RebornBuildError> {
        self.verify_with_prerequisites(tx, checkers, None)
            .await
            .map(|_| ())
    }
    /// Reuse only facts authenticated by this exact invocation/snapshot. These
    /// references are not a cache or an authority usable by another transaction.
    async fn verify_with_prerequisites(
        &self,
        tx: &Transaction<'_>,
        checkers: &CheckedPureCheckerClosure,
        function: Option<&CheckedFunctionCheckerClosure>,
    ) -> Result<Vec<Value>, RebornBuildError> {
        if let Some(deployment) = &self.deployment {
            io::bounded_for(
                deployment.storage.as_ref(),
                "pure_workflow_shipped_original",
                deployment.transfer.id(),
                async {
                    deployment.transfer.require(tx).await?;
                    deployment.parser.proof.verify_in_transaction(tx).await?;
                    crate::shipped_validation::verify_instruction(
                        tx,
                        deployment.program.inputs().instruction(),
                    )
                    .await
                },
            )
            .await?;
            self.require_checkers(&deployment.program, checkers, function)?;
            return self.checker_proofs(tx, checkers, function).await;
        }
        #[cfg(all(test, feature = "skills-db"))]
        crate::pg_review_submission_io::projection_phase("checker_prerequisites", None);
        let prerequisites = self.checker_proofs(tx, checkers, function).await?;
        #[cfg(all(test, feature = "skills-db"))]
        crate::pg_review_submission_io::projection_phase("workflow_plan", None);
        for case in &self.cases {
            if case.kind != self.kind {
                return Err(invalid("workflow fixture kind differs"));
            }
            self.require_checkers(&case.context.program, checkers, function)?;
        }
        let gallery = match self.kind {
            WorkflowKind::Pure => crate::bootstrap_validator_approval::pure_source_cases()?
                .into_iter()
                .map(|case| (case.root.uuid(), case.rules))
                .collect::<Vec<_>>(),
            WorkflowKind::Function(class) => {
                crate::bootstrap_validator_approval::function_source_cases()?
                    .into_iter()
                    .filter(|case| case.primary_class == class)
                    .map(|case| (case.candidate, case.rules))
                    .collect()
            }
        };
        if gallery.len() != self.cases.len() {
            return Err(invalid("complete pure workflow gallery required"));
        }
        for (case, fixture) in self.cases.iter().zip(gallery) {
            #[cfg(all(test, feature = "skills-db"))]
            crate::pg_review_submission_io::projection_phase(
                "workflow_case",
                self.cases
                    .iter()
                    .position(|selected| std::ptr::eq(selected, case)),
            );
            if case.context.subject.candidate().uuid != fixture.0
                || case.expected_rules != fixture.1
            {
                return Err(invalid("pure workflow fixture subject/oracle differs"));
            }
            io::bounded_for(
                case.context.storage.as_ref(),
                "pure_workflow_original_case",
                case.context.subject.candidate().uuid,
                case.verify(tx, &prerequisites),
            )
            .await?;
        }
        #[cfg(all(test, feature = "skills-db"))]
        crate::pg_review_submission_io::projection_phase("workflow_report", None);
        let first = self
            .cases
            .first()
            .ok_or_else(|| invalid("qualified W missing"))?;
        let claim_id = self.claim_id()?;
        io::bounded_for(
            first.context.storage.as_ref(),
            "pure_workflow_original_report",
            claim_id,
            async {
                let claim = evidence::read_evidence(tx, claim_id)
                    .await?
                    .ok_or_else(|| invalid("whole workflow original claim missing"))?;
                let report = evidence::read_evidence(tx, self.report_id()?)
                    .await?
                    .ok_or_else(|| invalid("whole workflow original report missing"))?;
                if claim != self.record(claim_id, false, self.claim_value()?)?
                    || report != self.report
                    || report != self.record(self.report_id()?, true, self.report_value()?)?
                {
                    return Err(invalid("whole workflow original qualification differs"));
                }
                Ok(())
            },
        )
        .await?;
        Ok(prerequisites)
    }
}
pub(crate) async fn qualify_pure_workflow(
    observations: &InstallationSourceObservations,
    checkers: &CheckedPureCheckerClosure,
    executor: Arc<crate::global_monty_startup::ControlledExecutorConfiguration>,
    preparation: brassclaw_monty_host::utility::UtilityLimits,
) -> Result<CheckedSourceWorkflow, RebornBuildError> {
    if let InstallationSourceObservations::Shipped {
        pool,
        storage,
        program,
        parser,
    } = observations
    {
        checkers.require_program(program)?;
        let transfer = crate::shipped_validation::Transfer::new(json!({
            "source_workflow":program.inputs().instruction().retained_selection().map_err(invalid)?.exact_bytes(),
            "worker_checksum":hex::encode(parser.worker.checksum()),
        }));
        transfer.install(pool).await?;
        return Ok(CheckedSourceWorkflow {
            kind: WorkflowKind::Pure,
            cases: Vec::new(),
            report: String::new(),
            deployment: Some(ShippedWorkflow {
                storage: storage.clone(),
                program: program.clone(),
                parser: parser.clone(),
                transfer,
            }),
        });
    }
    observations.require_positive_for_qualification()?;
    let InstallationSourceObservations::ObservedPositive(profiles) = observations else {
        return Err(invalid("pure workflow actual parser prerequisite missing"));
    };
    let base = profiles
        .iter()
        .find(|p| p.context.selection.profile() == store::InstallationProfile::Pure)
        .ok_or_else(|| invalid("pure workflow original W selection missing"))?
        .context
        .clone();
    checkers.require_program(&base.program)?;
    // Complete the owner's two-phase custody before acquiring W's RR client.
    base.parser.proof.verify(&base.pool).await?;
    // Keep one coherent RR snapshot, but bound its independent complete
    // original checks individually. Their combined gallery is not one store
    // exchange and must not inherit a single resource-store I/O deadline.
    let identity = base.program.inputs().instruction().recipe().uuid;
    let mut client = io::bounded_for(
        base.storage.as_ref(),
        "pure_workflow_snapshot_acquire",
        identity,
        io::acquire(&base.pool),
    )
    .await?;
    let tx = io::bounded_for(
        base.storage.as_ref(),
        "pure_workflow_snapshot_begin",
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
    observations.verify_in_transaction(&tx).await?;
    let prerequisites = checkers.proof_references(&tx).await?;
    io::bounded_for(
        base.storage.as_ref(),
        "pure_workflow_parser_original",
        identity,
        base.parser.proof.verify_in_transaction(&tx),
    )
    .await?;
    io::bounded_for(
        base.storage.as_ref(),
        "pure_workflow_snapshot_commit",
        identity,
        async { tx.commit().await.map_err(invalid) },
    )
    .await?;
    client.recycle_after_commit();
    drop(client);
    let revisions = PgComponentRevisionStore::new(base.pool.clone());
    let mut cases = Vec::new();
    for fixture in crate::bootstrap_validator_approval::pure_source_cases()? {
        let mut refs = Vec::new();
        for draft in std::iter::once(&fixture.root).chain(&fixture.dependencies) {
            refs.push(
                io::bounded_for(
                    base.storage.as_ref(),
                    "pure_workflow_fixture_retain",
                    draft.uuid(),
                    async {
                        revisions
                            .retain_packaged_draft(draft)
                            .await
                            .map_err(invalid)
                    },
                )
                .await?,
            );
        }
        let graph = io::bounded_for(
            base.storage.as_ref(),
            "pure_workflow_fixture_snapshot",
            fixture.root.uuid(),
            async {
                revisions
                    .read_exact(
                        &[fixture.root.uuid()],
                        &refs,
                        brassclaw_skills::revision_store::SnapshotReadLimits::legacy_graph(),
                    )
                    .await
                    .map_err(invalid)
            },
        )
        .await?;
        let candidate = graph.revisions()[&fixture.root.uuid()].reference();
        let mut package = base.subject.package_context().clone();
        package.factory_checksum=evidence::checksum(&json!({"owner":evidence::checksum(include_str!("bootstrap_pure_workflow.rs")),
            "gallery":evidence::checksum(include_str!("bootstrap_pure_source_cases.rs")),"original":package.factory_checksum,"checker_prerequisites":prerequisites}).to_string());
        let subject_draft =
            store::pure_fixture_subject_record(&graph, candidate, package, REVISION_LIMITS)
                .map_err(invalid)?;
        retain_draft(&base.pool, base.storage.as_ref(), &subject_draft).await?;
        let (subject, selection) = io::bounded_for(
            base.storage.as_ref(),
            "pure_workflow_subject_read",
            subject_draft.reference().id,
            async {
                let mut client = io::acquire(&base.pool).await?;
                let tx = client
                    .build_transaction()
                    .isolation_level(IsolationLevel::RepeatableRead)
                    .read_only(true)
                    .start()
                    .await
                    .map_err(invalid)?;
                let subject = store::read_subject_in_transaction(
                    &tx,
                    subject_draft.reference().id,
                    REVISION_LIMITS,
                )
                .await
                .map_err(invalid)?
                .ok_or_else(|| invalid("pure fixture original subject missing"))?;
                let selection = store::selection_record(
                    &subject,
                    base.selection.validator_bytes(),
                    store::InstallationProfile::Pure,
                    REVISION_LIMITS,
                )
                .map_err(invalid)?;
                tx.commit().await.map_err(invalid)?;
                client.recycle_after_commit();
                Ok((Arc::new(subject), selection))
            },
        )
        .await?;
        retain_draft(&base.pool, base.storage.as_ref(), &selection).await?;
        let selection = io::bounded_for(
            base.storage.as_ref(),
            "pure_workflow_selection_read",
            selection.reference().id,
            async {
                let mut client = io::acquire(&base.pool).await?;
                let tx = client
                    .build_transaction()
                    .isolation_level(IsolationLevel::RepeatableRead)
                    .read_only(true)
                    .start()
                    .await
                    .map_err(invalid)?;
                let saved = store::read_selection_in_transaction(
                    &tx,
                    selection.reference().id,
                    REVISION_LIMITS,
                )
                .await
                .map_err(invalid)?
                .ok_or_else(|| invalid("pure fixture original selection missing"))?;
                tx.commit().await.map_err(invalid)?;
                client.recycle_after_commit();
                Ok(Arc::new(saved))
            },
        )
        .await?;
        let operation = Uuid::new_v5(&selection.reference().id, b"pure-checker-workflow-original");
        let context = Arc::new(Context {
            native_io: Arc::new(crate::review_work_confirmation::ConfirmationIo::default()),
            pool: base.pool.clone(),
            storage: base.storage.clone(),
            kernel: base.kernel.clone(),
            worker: base.worker.clone(),
            parser: base.parser.clone(),
            subject,
            selection,
            program: base.program.clone(),
            root: base.root.clone(),
            operation,
        });
        let claim = json!({"format":"pure-checker-workflow-fixture/1","scope":"installation-pure-source-workflow-only",
            "base":{"package":context.subject.package_context(),"worker_checksum":hex::encode(context.worker.checksum()),"global_root":revision_reference_value(context.root.reference()),
                "fixture_subject":context.subject.reference(),"original_operation_id":operation},
            "recipe":revision_reference_value(context.program.inputs().instruction().recipe()),"variant":"selected","selection":context.selection.reference(),
            "subject_closure":context.program.inputs().instruction().snapshot().revisions().values().map(|r|revision_reference_value(r.reference())).collect::<Vec<_>>(),
            "coverage":{"case_id":fixture.name,"rules":fixture.rules,"native_result_steps":["0:1","0:3","0:4","0:5","0:6","0:7","0:8","0:9","0:10"]},
            "profile":brassclaw_engine::executor::retained_profile::profile(),"prerequisites":prerequisites});
        let checked = CheckedCase {
            kind: WorkflowKind::Pure,
            context,
            claim,
            expected_rules: fixture.rules,
            completion: String::new(),
            report: String::new(),
        };
        let claim_bytes = checked.encode(checked.claim_id(), false, &checked.claim);
        io::retain_record(
            &base.pool,
            base.storage.as_ref(),
            checked.claim_id(),
            &claim_bytes,
        )
        .await?;
        cases.push(checked);
    }
    let package = CheckedSourceWorkflow {
        kind: WorkflowKind::Pure,
        deployment: None,
        cases,
        report: String::new(),
    };
    execute_workflow_package(package, executor, preparation).await
}

async fn execute_workflow_package(
    mut package: CheckedSourceWorkflow,
    executor: Arc<crate::global_monty_startup::ControlledExecutorConfiguration>,
    preparation: brassclaw_monty_host::utility::UtilityLimits,
) -> Result<CheckedSourceWorkflow, RebornBuildError> {
    let base = package
        .cases
        .first()
        .ok_or_else(|| invalid("complete workflow plan required"))?
        .context
        .clone();
    let claim_id = package.claim_id()?;
    io::retain_record(
        &base.pool,
        base.storage.as_ref(),
        claim_id,
        &package.record(claim_id, false, package.claim_value()?)?,
    )
    .await?;
    // Every subject/selection/oracle and the complete W fixture plan are durable
    // before the first W invocation. Lost replies read these same originals.
    for checked in &mut package.cases {
        checked.completion = match checked.context.read_original().await? {
            Some((bytes, _)) => bytes,
            None => {
                checked
                    .context
                    .execute(executor.clone(), preparation)
                    .await?
                    .0
            }
        };
        let report = io::bounded_for(
            base.storage.as_ref(),
            "pure_workflow_case_report",
            checked.context.subject.candidate().uuid,
            async {
                let mut client = io::acquire(&base.pool).await?;
                let tx = client
                    .build_transaction()
                    .isolation_level(IsolationLevel::RepeatableRead)
                    .read_only(true)
                    .start()
                    .await
                    .map_err(invalid)?;
                let report = checked.report_value(&tx).await?;
                tx.commit().await.map_err(invalid)?;
                client.recycle_after_commit();
                Ok(report)
            },
        )
        .await?;
        checked.report = checked.encode(checked.report_id(), false, &report);
        io::retain_record(
            &base.pool,
            base.storage.as_ref(),
            checked.report_id(),
            &checked.report,
        )
        .await?;
    }
    package.report = package.record(package.report_id()?, true, package.report_value()?)?;
    io::retain_record(
        &base.pool,
        base.storage.as_ref(),
        package.report_id()?,
        &package.report,
    )
    .await?;
    Ok(package)
}

#[cfg(test)]
pub(crate) async fn assert_original_pure_workflow_readback(
    catalogue: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
    pool: Arc<PgPool>,
    checkers: &CheckedPureCheckerClosure,
) {
    let RetainedProgram::Tools(reply) = catalogue.reply.program() else {
        panic!("actual reply context")
    };
    let prepared = crate::source_inspection_components::prepare(catalogue.kernel.as_ref(), reply)
        .await
        .unwrap();
    let mut package = crate::source_inspection_components::retain(
        pool.clone(),
        &catalogue.qualification_scope.tenant_id,
        prepared,
    )
    .await
    .unwrap();
    package
        .definitions
        .extend(
            crate::builtin_bootstrap::retain_validator_structure_drafts(&pool, package.usage)
                .await
                .unwrap(),
        )
        .unwrap();
    let preparation = catalogue.capture_task_preparation().await.unwrap();
    let original = observe_installation(
        pool.clone(),
        catalogue.kernel.clone(),
        InventoryExecutor {
            worker: catalogue.worker_image.clone(),
            configuration: catalogue.startup_executor.clone(),
            root: catalogue.root_definition.clone(),
        },
        package.definitions,
        reply,
        preparation.limits(),
        catalogue.resource_store_settings.clone(),
    )
    .await
    .unwrap();
    let mut proof = qualify_pure_workflow(
        &original,
        checkers,
        catalogue.startup_executor.clone(),
        preparation.limits(),
    )
    .await
    .unwrap();
    let mut client = pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    proof.verify_in_transaction(&tx, checkers).await.unwrap();
    assert_eq!(proof.cases.len(), 29);
    // A caller cannot qualify W by retaining only a positive subset, relabeling
    // a scope, or replacing a full rule result with the same pass boolean.
    let first = proof.cases[0].expected_rules[0].clone();
    proof.cases[0].expected_rules[0]["errors"] = json!(["substituted diagnostic"]);
    assert!(proof.verify_in_transaction(&tx, checkers).await.is_err());
    proof.cases[0].expected_rules[0] = first;
    let scope = proof.cases[0].claim["scope"].clone();
    proof.cases[0].claim["scope"] = json!("general-pure-approval");
    assert!(proof.verify_in_transaction(&tx, checkers).await.is_err());
    proof.cases[0].claim["scope"] = scope;
    proof.cases.pop();
    assert!(proof.verify_in_transaction(&tx, checkers).await.is_err());
    tx.commit().await.unwrap();
}
