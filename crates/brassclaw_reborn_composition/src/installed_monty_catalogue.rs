//! Coherent catalogue of packaged workflows and explicitly activated authored
//! workflows. Row labels never establish approval. Each ordinary task captures
//! its immutable generation before matching or execution.
use std::{collections::BTreeMap, sync::Arc, time::SystemTime};

use async_trait::async_trait;
use brassclaw_engine::{
    executor::{
        retained_recipe::{RetainedProgram, RetainedToolInvocation, RetainedToolPort},
        retained_source::InspectedRetainedProgram,
    },
    memory::{
        intent_system::{
            IntentResolution, IntentScope, RetainedIntentEligibility,
            resolve_catalogue_intent_in_transaction, seed_retained_recipe_intents_in_transaction,
        },
        retained_instruction::{WorkflowClass, compile_retained_recipe},
        retained_tools::{RetainedToolBinding, RetainedToolProgram, prepare_retained_tool_program},
    },
};
use brassclaw_host_api::{
    CapabilityId, CapabilitySet, ExecutionContext, ExtensionId, MountView, ResourceEstimate,
    RuntimeKind, TrustClass,
};
use brassclaw_host_runtime::{
    NativeExecutableImage, PackagedExecutableImage, RetainedFirstPartyCapability,
    RuntimeCapabilityRequest,
};
use brassclaw_loop_support::SystemBundleSource;
use brassclaw_monty_host::{
    process::PortAnswer,
    service::{PortFailure, TaskInput},
};
use brassclaw_pg::PgPool;
use brassclaw_reborn::{
    monty_model_capability::RecipeModelResponseStore, monty_task_host::MontyTaskHost,
};
use brassclaw_skills::{
    component_revision::ComponentRevisionDraft,
    global_bootstrap_components::{
        GlobalBootstrapUsage, UsageComponentIds, usage_drafts, verify_packaged_usage,
    },
    revision_store::PgComponentRevisionStore,
};
use brassclaw_trust::{AuthorityCeiling, EffectiveTrustClass, TrustDecision, TrustProvenance};
use brassclaw_turns::run_profile::AgentLoopDriverError;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio_postgres::IsolationLevel;
use uuid::Uuid;

use crate::{
    RebornBuildError,
    bootstrap_evidence::io,
    global_recipe_ports::{MontyIntentSelection, MontyTaskCatalogue, SelectedMontyRecipe},
    global_task_factory::MontyCatalogueProvider,
    monty_kernel::{MontyKernelSnapshot, PgSelectedToolPolicy},
    pg_monty_admission::{CatalogueReference, PgMontyAdmission},
};

#[path = "monty_child_tasks.rs"]
mod child_tasks;
#[path = "native_tool_answers.rs"]
mod native_answers;
#[path = "private_pure_case_work.rs"]
mod private_pure_case_work;

#[path = "catalogue_phase_work.rs"]
mod catalogue_phase_work;
#[path = "private_task_catalogue.rs"]
mod private_tasks;
#[path = "task_catalogue_binding.rs"]
mod task_binding;
#[path = "task_preparation_capture.rs"]
mod task_preparation_capture;
pub(crate) use task_preparation_capture::{PreparationCapture, PreparationOrigin};

fn invalid(reason: impl Into<String>) -> RebornBuildError {
    RebornBuildError::InvalidConfig {
        reason: reason.into(),
    }
}
fn failure() -> PortFailure {
    PortFailure::new("recipe_composition_failed").expect("static reason")
}
fn failed() -> AgentLoopDriverError {
    AgentLoopDriverError::Failed {
        reason_kind: "monty_catalogue_capture_failed".into(),
    }
}
pub(crate) fn id(name: &str) -> Uuid {
    brassclaw_skills::global_bootstrap_components::packaged_component_id(name)
}

pub(crate) fn reference_value(
    reference: brassclaw_skills::association_contract::ComponentRevisionRef,
) -> Value {
    json!({"uuid":reference.uuid,"class_code":reference.class_code,
        "version":reference.version,"checksum":hex::encode(reference.checksum)})
}

pub(crate) enum BootstrapUsageApproval<'a> {
    Reply(&'a crate::bootstrap_reply_approval::BootstrapReplyApproval),
    Generation(&'a crate::bootstrap_generation_approval::BootstrapGenerationApproval),
    Compiler(&'a crate::bootstrap_compiler_approval::BootstrapCompilerApproval),
    Encoding(&'a crate::bootstrap_encoding_approval::BootstrapEncodingApproval),
}
impl BootstrapUsageApproval<'_> {
    pub(crate) fn approval_id(&self) -> Uuid {
        match self {
            Self::Reply(a) => a.approval_id(),
            Self::Generation(a) => a.approval_id(),
            Self::Compiler(a) => a.approval_id(),
            Self::Encoding(a) => a.approval_id(),
        }
    }
    pub(crate) fn usage_approval(
        &self,
        binding: &brassclaw_engine::memory::retained_tools::RetainedToolBinding,
    ) -> Option<&brassclaw_skills::association_contract::AssociationApprovalDeclaration> {
        match self {
            Self::Reply(a) => a.usage_approval(binding),
            Self::Generation(a) => a.usage_approval(binding),
            Self::Compiler(a) => a.usage_approval(binding),
            Self::Encoding(a) => a.usage_approval(binding),
        }
    }
    pub(crate) async fn verify_in_transaction(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
    ) -> Result<(), RebornBuildError> {
        match self {
            Self::Reply(a) => a.verify_in_transaction(tx).await,
            Self::Generation(a) => a.verify_in_transaction(tx).await,
            Self::Compiler(a) => a.verify_in_transaction(tx).await,
            Self::Encoding(a) => a.verify_in_transaction(tx).await,
        }
    }
}

/// The already acknowledged startup inputs, shared by catalogue qualification
/// and the global runtime; this is a value bundle, not another settings owner.
pub(crate) struct InstalledCatalogueStartup<'a> {
    pub(crate) root: Arc<brassclaw_skills::orchestrator_contract::GlobalRootDefinition>,
    pub(crate) settings: &'a brassclaw_product_workflow::MontyVmSettings,
    pub(crate) executor: Arc<crate::global_monty_startup::ControlledExecutorConfiguration>,
    pub(crate) resource_store: Arc<dyn brassclaw_resources::PgResourceStoreSettingsSource>,
}

pub(crate) struct InstalledMontyCatalogue {
    pub(crate) confirmation_io: Arc<crate::review_work_confirmation::ConfirmationIo>,
    pub(crate) source_review: Arc<crate::validator_inventory_review::QualifiedSourceReview>,
    pub(crate) checker_prerequisites:
        Arc<crate::bootstrap_validator_approval::CheckedPureCheckerClosure>,
    pub(crate) behavior_checkers:
        crate::bootstrap_validator_approval::CheckedPureBehaviorCheckerClosure,
    pub(crate) catalogue_checkers:
        crate::bootstrap_validator_approval::CheckedCatalogueCheckerClosure,
    pub(crate) case_harness: Option<Arc<crate::pure_case_qualification::QualifiedCaseHarness>>,
    pub(crate) case_unready: Option<Arc<crate::pure_case_qualification::CaseUnavailable>>,
    initial_preparation: PreparationCapture,
    pub(crate) private_work_wake:
        std::sync::OnceLock<brassclaw_reborn::turn_runner::TurnRunnerWakeSender>,
    private_work_context:
        std::sync::OnceLock<brassclaw_turns::private_work::PrivateExecutionContext>,
    // Real retained startup ports used to rebuild contained native test fixtures.
    #[cfg(test)]
    pub(crate) startup_executor: Arc<crate::global_monty_startup::ControlledExecutorConfiguration>,
    pub(crate) resource_store_settings: Arc<dyn brassclaw_resources::PgResourceStoreSettingsSource>,
    preparation_settings:
        std::sync::RwLock<Option<Arc<dyn brassclaw_product_workflow::MontyVmSettingsStore>>>,
    pub(crate) pool: Arc<PgPool>,
    pub(crate) kernel: Arc<dyn MontyKernelSnapshot>,
    pub(crate) reply: Arc<InspectedRetainedProgram>,
    pub(crate) history: Arc<InspectedRetainedProgram>,
    pub(crate) memory_mounts: MountView,
    pub(crate) generation: Uuid,
    pub(crate) reference_sources: crate::prefix_reference_seeds::Package,
    pub(crate) root_reference: brassclaw_skills::association_contract::ComponentRevisionRef,
    #[cfg(test)]
    pub(crate) root_definition: Arc<brassclaw_skills::orchestrator_contract::GlobalRootDefinition>,
    pub(crate) mcp_discovery: Arc<crate::mcp_recipe_catalogue::McpRecipeDiscovery>,
    pub(crate) qualification_scope: IntentScope,
    pub(crate) worker: std::path::PathBuf,
    pub(crate) worker_image: Arc<PackagedExecutableImage>,
    pub(crate) active:
        tokio::sync::RwLock<Arc<crate::authored_monty_catalogue::CatalogueGeneration>>,
    pub(crate) activation: tokio::sync::Mutex<()>,
    pub(crate) source_preparation_gates:
        std::sync::Mutex<BTreeMap<Uuid, std::sync::Weak<tokio::sync::Mutex<()>>>>,
    #[cfg(test)]
    pub(crate) capture_gate:
        tokio::sync::Mutex<Option<(Arc<tokio::sync::Notify>, Arc<tokio::sync::Notify>)>>,
    #[cfg(test)]
    pub(crate) source_preparation_pause:
        tokio::sync::Mutex<Option<Arc<crate::validator_inventory_review::SourcePreparationPause>>>,
    captured_prefixes: std::sync::Mutex<BTreeMap<String, std::sync::Weak<TaskCatalogue>>>,
    tool_credential_sources:
        std::sync::OnceLock<Arc<crate::task_tool_credentials::ToolCredentialSourceOwner>>,
    tool_auth: std::sync::OnceLock<Arc<crate::native_tool_auth::NativeToolAuthOwner>>,
    pub(crate) validator_service: std::sync::OnceLock<ValidatorServiceBridge>,
    child_tasks: child_tasks::ChildTasks,
    pub(crate) discovery_publication: tokio::sync::Mutex<()>,
    pub(crate) discovery_effective: tokio::sync::RwLock<Option<Uuid>>,
    // Retain the bootstrap subject independently of its approved active selection.
    _public_reply_candidate: Arc<InspectedRetainedProgram>,
    pub(super) _generation_candidates: [Arc<InspectedRetainedProgram>; 2],
    pub(super) _source_compiler_candidates: crate::prefix_compiler_candidates::CompilerCandidates,
    pub(super) _design_selection_candidates: [Arc<InspectedRetainedProgram>; 3],
    pub(super) _measurement_candidate: Arc<InspectedRetainedProgram>,
    pub(super) _measurement_program: Option<Arc<InspectedRetainedProgram>>,
    pub(super) _pair_case_candidate: Arc<InspectedRetainedProgram>,
    pub(super) _pair_case_program: Option<Arc<InspectedRetainedProgram>>,
    pub(crate) setup_qualification: crate::bootstrap_setup_approval::Qualification,
    pub(super) pair_case_qualification:
        Option<crate::bootstrap_pair_approval::BootstrapPairQualification>,
    pub(super) _free_workflow_qualification:
        Option<crate::bootstrap_free_workflow_approval::QualifiedPrefixFreeWorkflow>,
    pub(super) measurement_qualification:
        Option<crate::bootstrap_measurement_approval::BootstrapMeasurementQualification>,
    pub(super) _compiler_program: Option<Arc<InspectedRetainedProgram>>,
    pub(crate) compiler_approval:
        Option<crate::bootstrap_compiler_approval::BootstrapCompilerApproval>,
    pub(crate) generation_approvals:
        Vec<crate::bootstrap_generation_approval::BootstrapGenerationApproval>,
    pub(crate) encoding_approvals:
        Vec<crate::bootstrap_encoding_approval::BootstrapEncodingApproval>,
    pub(crate) reply_approval: Option<crate::bootstrap_reply_approval::BootstrapReplyApproval>,
    // Retain the actual executable, independently of a mutable source pathname.
    pub(crate) _image: Arc<NativeExecutableImage>,
}

impl InstalledMontyCatalogue {
    pub(crate) fn bind_native_tool_auth(
        &self,
        owner: Arc<crate::native_tool_auth::NativeToolAuthOwner>,
    ) -> Result<(), AgentLoopDriverError> {
        self.tool_auth.set(owner).map_err(|_| failed())
    }

    pub(crate) fn bind_tool_credential_sources(
        &self,
        owner: Arc<crate::task_tool_credentials::ToolCredentialSourceOwner>,
    ) -> Result<(), AgentLoopDriverError> {
        self.tool_credential_sources
            .set(owner)
            .map_err(|_| failed())
    }

    fn validator_attachment(
        &self,
        driver: Arc<crate::validator_task_driver::ValidatorTaskDriver>,
    ) -> ValidatorServiceBridge {
        ValidatorServiceBridge {
            driver,
            #[cfg(test)]
            pool: self.pool.clone(),
            #[cfg(test)]
            resource_store_settings: self.resource_store_settings.clone(),
            #[cfg(test)]
            confirmation_io: self.confirmation_io.clone(),
        }
    }

    /// Original discovery uses one weak driver attachment, bound once after
    /// global startup. This does not open the historical unqualified Q1 executor.
    pub(crate) fn bind_validator_service(
        &self,
        driver: Arc<crate::validator_task_driver::ValidatorTaskDriver>,
    ) -> Result<(), AgentLoopDriverError> {
        self.validator_service
            .set(self.validator_attachment(driver))
            .map_err(|_| failed())
    }

    /// Controlled tests retain production's actual pool/settings/custody and
    /// weak global-driver attachment, without changing the unit runtime's
    /// deliberately unbound automatic discovery edge or granting qualification.
    #[cfg(test)]
    pub(crate) fn validator_bridge_for_test(
        &self,
        driver: &Arc<crate::global_monty_driver::GlobalMontyDriver>,
    ) -> ValidatorServiceBridge {
        self.validator_attachment(Arc::new(
            crate::validator_task_driver::ValidatorTaskDriver::new(driver),
        ))
    }

    /// Return the live validator service bridge if already wired, for
    /// passing into `ValidationQueueStore::with_validator_service`.
    /// Returns `None` when `bind_validator_service` has not yet been called
    /// (e.g. in tests or before the global Monty driver is started).
    pub(crate) fn validator_bridge(&self) -> Option<std::sync::Arc<ValidatorServiceBridge>> {
        self.validator_service
            .get()
            .map(|bridge| Arc::new(bridge.clone()))
    }

    /// Closed behavioral review only; this cannot publish a draft catalogue or
    /// supply an ordinary task with an unapproved selection. The original
    /// native registration, current policy and actual parent owner still apply.
    #[cfg(test)]
    pub(crate) fn child_usage_tools_for_test(
        self: &Arc<Self>,
        host: Arc<MontyTaskHost>,
        admission: Arc<PgMontyAdmission>,
        program: Arc<RetainedToolProgram>,
    ) -> Result<Arc<dyn RetainedToolPort>, RebornBuildError> {
        if program.bindings().is_empty()
            || program.bindings().values().any(|binding| {
                binding.capability_id() != brassclaw_host_runtime::SPAWN_SUBAGENT_CAPABILITY_ID
            })
        {
            return Err(invalid(
                "closed child review requires native child bindings",
            ));
        }
        let capability = CapabilityId::new(brassclaw_host_runtime::SPAWN_SUBAGENT_CAPABILITY_ID)
            .map_err(|_| invalid("native child identity is invalid"))?;
        let original = self
            .kernel
            .builtin(&capability, None)
            .map_err(|_| invalid("native child registration is unavailable"))?;
        let mut runtimes = BTreeMap::new();
        for (step, binding) in program.bindings() {
            let document = program.inputs().instruction().snapshot().revisions()
                [&binding.tool().uuid]
                .draft()
                .document();
            let expected = serde_json::from_value(document["implementation"]["identity"].clone())
                .map_err(|_| invalid("closed child artifact identity is invalid"))?;
            let policy = Arc::new(PgSelectedToolPolicy {
                host: host.clone(),
                pool: self.pool.clone(),
                tool: binding.tool().uuid,
                capability: capability.clone(),
                effects: original.descriptor().effects.clone(),
                mounts: MountView::default(),
            });
            let runtime = self
                .kernel
                .child_with_policy(
                    expected,
                    self.child_task_port(host.clone(), admission.clone()),
                    policy,
                )
                .map_err(|_| {
                    invalid("closed child binding could not retain its native artifact")
                })?;
            runtimes.insert(step.clone(), Arc::new(runtime));
        }
        Ok(Arc::new(SelectedTools {
            host,
            admission,
            program,
            runtimes,
            kernel: self.kernel.clone(),
            pure_case: None,
            credential_policies: BTreeMap::new(),
            credentials: crate::task_tool_credentials::CapturedToolCredentials::Uncaptured,
            auth: None,
            mounts: MountView::default(),
            answers: native_answers::NativeToolAnswers::default(),
            model_responses: None,
        }))
    }

    #[cfg(test)]
    pub(crate) fn native_answer_retained_for_test(
        invocation: Uuid,
    ) -> Result<bool, brassclaw_engine::executor::retained_recipe::NativeResultReconciliationError>
    {
        native_answers::retains_payload_for_test(invocation)
    }

    pub(crate) fn bootstrap_usage(
        &self,
        binding: &brassclaw_engine::memory::retained_tools::RetainedToolBinding,
    ) -> Option<BootstrapUsageApproval<'_>> {
        if let Some(approval) = self
            .reply_approval
            .as_ref()
            .filter(|a| a.usage_approval(binding).is_some())
        {
            return Some(BootstrapUsageApproval::Reply(approval));
        }
        self.generation_approvals
            .iter()
            .find(|a| a.usage_approval(binding).is_some())
            .map(BootstrapUsageApproval::Generation)
            .or_else(|| {
                self.compiler_approval
                    .as_ref()
                    .filter(|a| a.usage_approval(binding).is_some())
                    .map(BootstrapUsageApproval::Compiler)
            })
            .or_else(|| {
                self.encoding_approvals
                    .iter()
                    .find(|a| a.usage_approval(binding).is_some())
                    .map(BootstrapUsageApproval::Encoding)
            })
    }

    pub(crate) fn bind_private_work_context(
        &self,
        context: brassclaw_turns::private_work::PrivateExecutionContext,
    ) -> Result<(), RebornBuildError> {
        if context.tenant_id.as_str() != self.qualification_scope.tenant_id
            || context.agent_id.as_ref().map(|agent| agent.as_str())
                != Some(self.qualification_scope.agent_id.as_str())
            || context
                .project_id
                .as_ref()
                .map(|project| project.as_str())
                .unwrap_or("default")
                != self.qualification_scope.project_id
        {
            return Err(invalid("private Work original runtime context differs"));
        }
        self.private_work_context
            .set(context)
            .map_err(|_| invalid("private Work original runtime context is already bound"))
    }

    pub(crate) fn bind_preparation_settings(
        &self,
        source: Arc<dyn brassclaw_product_workflow::MontyVmSettingsStore>,
    ) -> Result<(), RebornBuildError> {
        let mut slot = self
            .preparation_settings
            .write()
            .map_err(|_| invalid("preparation settings unavailable"))?;
        if slot.is_some() {
            return Err(invalid("preparation settings already bound"));
        }
        *slot = Some(source);
        Ok(())
    }

    pub(crate) async fn preparation_limits(
        &self,
    ) -> Result<brassclaw_monty_host::utility::UtilityLimits, RebornBuildError> {
        Ok(self.capture_task_preparation().await?.limits())
    }

    pub(crate) async fn preparation_policy(
        &self,
    ) -> Result<brassclaw_host_api::MontyExecutionLimits, RebornBuildError> {
        Ok(self.capture_task_preparation().await?.policy())
    }

    /// The source is the existing acknowledged effective view bound by runtime,
    /// never the desired PostgreSQL settings store. Read one coherent record.
    /// Call once when preparing new work; retained work restores its own bytes.
    pub(crate) async fn capture_task_preparation(
        &self,
    ) -> Result<PreparationCapture, RebornBuildError> {
        let source = self
            .preparation_settings
            .read()
            .map_err(|_| invalid("preparation settings unavailable"))?
            .clone();
        let Some(source) = source else {
            return Ok(self.initial_preparation.clone());
        };
        let settings = source
            .get("default", "default")
            .await
            .map_err(|_| invalid("effective preparation settings unavailable"))?;
        // Preserve the same bootstrap-to-live invariant as the native primitive
        // settings owner. A revision is never inferred from numeric limits.
        if settings.revision < self.initial_preparation.revision()
            || (settings.revision == self.initial_preparation.revision()
                && settings.execution_limits != self.initial_preparation.policy())
        {
            return Err(invalid("effective preparation settings regress startup"));
        }
        PreparationCapture::capture(&settings, PreparationOrigin::AcknowledgedLive).map_err(invalid)
    }
    /// Fresh capture/source projection must still name the active generation.
    /// Caller holds activation serialization and a read-only repeatable snapshot.
    pub(crate) async fn verify_source_selection(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        view: &crate::authored_monty_catalogue::CatalogueGeneration,
    ) -> Result<(), AgentLoopDriverError> {
        self.verify_retained_selection(tx, view).await?;
        let active_generation: Uuid = tx
            .query_one(
                "SELECT catalogue_id FROM brassclaw_monty_active_catalogue WHERE singleton",
                &[],
            )
            .await
            .map_err(|_| failed())?
            .get(0);
        if active_generation != view.generation {
            return Err(failed());
        }
        Ok(())
    }

    /// Verify exact stored bytes, revisions and existing approvals for a view
    /// already selected by the catalogue owner. Replacement/withdrawal does not
    /// invalidate that retained selection. This neither selects a new task nor
    /// proves child provenance, restores execution, or grants Tool permission.
    /// The caller supplies the same coherent read-only transaction as capture.
    pub(crate) async fn verify_retained_selection(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        view: &crate::authored_monty_catalogue::CatalogueGeneration,
    ) -> Result<(), AgentLoopDriverError> {
        let row = tx.query_one("SELECT catalogue_bytes,checksum FROM brassclaw_monty_boot_catalogues WHERE catalogue_id=$1", &[&view.generation])
            .await.map_err(|_| failed())?;
        if row.get::<_, String>(0) != view.bytes
            || row.get::<_, String>(1) != hex::encode(Sha256::digest(view.bytes.as_bytes()))
        {
            return Err(failed());
        }
        if let Some(approval) = &self.reply_approval {
            approval
                .verify_in_transaction(tx)
                .await
                .map_err(|_| failed())?;
        }
        for approval in &self.generation_approvals {
            approval
                .verify_in_transaction(tx)
                .await
                .map_err(|_| failed())?;
        }
        if let Some(qualification) = &self.measurement_qualification {
            qualification
                .verify_in_transaction(tx)
                .await
                .map_err(|_| failed())?;
        }
        if let Some(qualification) = &self.pair_case_qualification {
            qualification
                .verify_in_transaction(tx)
                .await
                .map_err(|_| failed())?;
        }
        if let Some(qualification) = &self._free_workflow_qualification {
            qualification
                .verify_in_transaction(tx)
                .await
                .map_err(|_| failed())?;
        }

        for selected in std::iter::once(&self.reply)
            .chain(std::iter::once(&self.history))
            .chain(view.programs.iter())
        {
            let instruction = selected.program().inputs().instruction();
            let refs: Vec<_> = instruction
                .snapshot()
                .revisions()
                .values()
                .map(|revision| revision.reference())
                .collect();
            PgComponentRevisionStore::read_exact_in_transaction(
                tx,
                &[instruction.recipe().uuid],
                &refs,
                if std::sync::Arc::ptr_eq(selected, &self.reply)
                    || std::sync::Arc::ptr_eq(selected, &self.history)
                {
                    brassclaw_skills::revision_store::SnapshotReadLimits::legacy_graph()
                } else {
                    view.graph_limits
                },
            )
            .await
            .map_err(|_| failed())?;
        }
        for selected in &view.programs {
            self.verify_selected_approvals(tx, selected)
                .await
                .map_err(|_| failed())?;
        }
        Ok(())
    }

    pub(crate) fn mcp_discovery(&self) -> Arc<crate::mcp_recipe_catalogue::McpRecipeDiscovery> {
        self.mcp_discovery.clone()
    }

    // The complete installation future is large. Construct it outside the
    // caller's poll frame and keep it on the heap: nested startup poll frames
    // otherwise exhaust a normal native thread stack before ingress opens.
    #[inline(never)]
    pub(crate) fn boot<'a>(
        pool: Arc<PgPool>,
        kernel: Arc<dyn MontyKernelSnapshot>,
        worker_image: Arc<PackagedExecutableImage>,
        scope: &'a IntentScope,
        memory_mounts: MountView,
        startup: InstalledCatalogueStartup<'a>,
    ) -> std::pin::Pin<
        Box<impl std::future::Future<Output = Result<Arc<Self>, RebornBuildError>> + 'a>,
    > {
        Box::pin(crate::shipped_validation::installation(
            Self::install_packaged(pool, kernel, worker_image, scope, memory_mounts, startup),
        ))
    }

    async fn install_packaged(
        pool: Arc<PgPool>,
        kernel: Arc<dyn MontyKernelSnapshot>,
        worker_image: Arc<PackagedExecutableImage>,
        scope: &IntentScope,
        memory_mounts: MountView,
        startup: InstalledCatalogueStartup<'_>,
    ) -> Result<Arc<Self>, RebornBuildError> {
        let InstalledCatalogueStartup {
            root: root_definition,
            settings: startup_settings,
            executor: startup_executor,
            resource_store: resource_store_settings,
        } = startup;
        let root = root_definition.reference();
        let initial_preparation =
            PreparationCapture::capture(startup_settings, PreparationOrigin::AcknowledgedStartup)
                .map_err(invalid)?;
        let preparation = initial_preparation.limits();
        let worker_path = worker_image.path();
        let worker = worker_path.as_path();
        let image = NativeExecutableImage::capture_with_verification(
            preparation.max_native_artifact_bytes,
            brassclaw_host_runtime::NativeVerificationLimits::new(
                preparation.bounds.max_stdout_bytes,
                preparation.process.response_timeout,
            )
            .map_err(|error| invalid(error.to_string()))?,
        )
        .await
        .map_err(|error| invalid(error.to_string()))?;
        // An original worker also needs its actual native application image.
        // Archive this captured descriptor in the already installation-bound
        // image store before publishing any definitions that select it.
        worker_image
            .retain_native_companion(&image, preparation.max_native_artifact_bytes)
            .await
            .map_err(|_| invalid("Monty original application retention unavailable"))?;
        let memory = kernel
            .builtin(&CapabilityId::new("builtin.memory_write")?, None)
            .map_err(|error| invalid(error.to_string()))?;
        let native = memory
            .native_identity()
            .ok_or_else(|| invalid("memory implementation lacks native registration"))?;
        memory
            .verify_native_artifact()
            .await
            .map_err(|error| invalid(error.to_string()))?;
        crate::prefix_profile_seeds::retain(pool.as_ref()).await?;
        let reference_sources = crate::prefix_reference_seeds::retain(pool.clone(), scope).await?;
        let generation_tool =
            crate::builtin_bootstrap::seed_prefix_generation_tool(pool.clone(), &scope.tenant_id)
                .await
                .map_err(|error| invalid(error.to_string()))?;
        let generation_candidates = crate::prefix_generation_candidates::retain(
            pool.clone(),
            kernel.as_ref(),
            generation_tool,
            worker,
            preparation,
        )
        .await?;
        let json_tool =
            crate::builtin_bootstrap::seed_json_primitive_tool(pool.clone(), &scope.tenant_id)
                .await
                .map_err(|error| invalid(error.to_string()))?;
        kernel
            .builtin(
                &CapabilityId::new(brassclaw_host_runtime::MODEL_ENCODING_CAPABILITY_ID)
                    .map_err(|error| invalid(error.to_string()))?,
                None,
            )
            .map_err(|error| invalid(error.to_string()))?
            .verify_native_artifact()
            .await
            .map_err(|error| invalid(error.to_string()))?;
        let model_encoding_tool =
            crate::builtin_bootstrap::seed_model_encoding_tool(pool.clone(), &scope.tenant_id)
                .await
                .map_err(|error| invalid(error.to_string()))?;
        let encoding_candidates = crate::prefix_encoding_candidates::retain(
            pool.clone(),
            kernel.as_ref(),
            model_encoding_tool,
            worker,
            preparation,
        )
        .await?;
        let encoding_approvals = Box::pin(crate::bootstrap_encoding_approval::qualify(
            pool.clone(),
            kernel.clone(),
            &encoding_candidates,
            worker,
            startup_executor.clone(),
        ))
        .await?;
        let source_compiler_candidates = crate::prefix_compiler_candidates::retain(
            pool.clone(),
            kernel.as_ref(),
            json_tool,
            generation_tool,
            worker,
            preparation,
        )
        .await?;
        let design_selection_candidates = crate::prefix_design_candidates::retain(
            pool.clone(),
            &source_compiler_candidates.source,
            &encoding_candidates[0],
            [json_tool, generation_tool, model_encoding_tool],
            worker,
            preparation,
        )
        .await?;
        let generation_approvals = Box::pin(crate::bootstrap_generation_approval::qualify(
            pool.clone(),
            kernel.clone(),
            &generation_candidates,
            worker,
            startup_executor.clone(),
        ))
        .await?;
        let compiler_approval = Box::pin(crate::bootstrap_compiler_approval::qualify(
            pool.clone(),
            kernel.clone(),
            &source_compiler_candidates.source,
            &generation_approvals,
            worker,
            startup_executor.clone(),
        ))
        .await?;
        let compiler_program = match &compiler_approval {
            Some(approval) => Some(approval.prepare_private_program().await?),
            None => None,
        };
        let measurement_candidate = crate::prefix_measurement_candidates::retain(
            pool.clone(),
            kernel.as_ref(),
            json_tool,
            model_encoding_tool,
            worker,
            preparation,
        )
        .await?;
        let measurement_qualification = Box::pin(crate::bootstrap_measurement_approval::qualify(
            pool.clone(),
            kernel.clone(),
            &measurement_candidate,
            compiler_approval.as_ref(),
            &encoding_approvals,
            worker,
            startup_executor.clone(),
        ))
        .await?;
        let measurement_program = measurement_qualification
            .as_ref()
            .map(|qualification| qualification.program());
        let setup_qualification = Box::pin(crate::bootstrap_setup_approval::qualify(
            pool.clone(),
            kernel.clone(),
            worker,
            preparation,
            startup_executor.clone(),
        ))
        .await?;
        let pair_case_candidate = crate::prefix_pair_candidates::retain(
            pool.clone(),
            kernel.as_ref(),
            json_tool,
            model_encoding_tool,
            worker,
            preparation,
        )
        .await?;
        let pair_case_qualification = Box::pin(crate::bootstrap_pair_approval::qualify(
            pool.clone(),
            kernel.clone(),
            &pair_case_candidate,
            compiler_approval.as_ref(),
            &encoding_approvals,
            worker,
            startup_executor.clone(),
        ))
        .await?;
        let pair_case_program = pair_case_qualification
            .as_ref()
            .map(|qualification| qualification.program());
        let _free_workflow_qualification =
            Box::pin(crate::bootstrap_free_workflow_approval::qualify(
                pool.clone(),
                kernel.clone(),
                scope,
                worker,
                preparation,
                crate::live_monty_settings::task_settings(startup_settings),
            ))
            .await?;
        let store = PgComponentRevisionStore::new(pool.clone());
        let client = pool
            .get()
            .await
            .map_err(|_| invalid("cannot resolve installed Tool identities"))?;
        let mut tools = BTreeMap::new();
        for (name, capability) in [
            ("host.post_reply", "host.post_reply"),
            ("memory_write", "builtin.memory_write"),
        ] {
            let rows = client.query("SELECT id FROM reborn_tools WHERE tenant_id=$1 AND source='system' AND capability_id=$2 ORDER BY id",
                &[&scope.tenant_id, &capability]).await.map_err(|_| invalid("cannot resolve installed Tool identities"))?;
            if rows.len() != 1 {
                return Err(invalid(format!(
                    "installed {name} Tool identity is missing or ambiguous"
                )));
            }
            tools.insert(capability, rows[0].get::<_, Uuid>(0));
        }
        drop(client);
        let mut prepared = Vec::new();
        for history in [false, true] {
            let capability = if history {
                "builtin.memory_write"
            } else {
                "host.post_reply"
            };
            let name = if history { "history" } else { "reply" };
            let ids = UsageComponentIds {
                recipe: id(&format!("{name}:recipe")),
                python_code: id(&format!("{name}:code")),
                tool_skill: id(&format!("{name}:binding")),
                tool: tools[capability],
                skill: id(&format!("{name}:skill")),
                formatter: history.then(|| id("history:formatter")),
            };
            let usage = if history {
                GlobalBootstrapUsage::SaveHistory
            } else {
                GlobalBootstrapUsage::PostReply
            };
            let drafts = usage_drafts(ids, usage).map_err(|error| invalid(error.to_string()))?;
            let mut inputs = drafts
                .iter()
                .find(|draft| draft.uuid() == ids.python_code)
                .ok_or_else(|| invalid("packaged usage code is missing"))?
                .document()["input_contract"]
                .clone();
            if history {
                inputs["target"] = json!({"type":"string","required":true,"checks":[]});
            }
            let implementation = if history {
                json!({"format":"native-first-party/1", "identity":native})
            } else {
                json!({"format":"packaged-task-reply/1", "artifact_checksum":hex::encode(image.checksum()),
                    "adapter":"TaskReplyCapability/1"})
            };
            let tool = ComponentRevisionDraft::from_json(&json!({"format":"component-revision/1", "uuid":ids.tool,
                "class_code":0,"document":{"capability_id":capability,
                    "callable":if history {"host.memory_write"} else {"host.post_reply"},
                    "input_contract":inputs,"implementation":implementation},"dependencies":[],"association":null}).to_string())
                .map_err(|error| invalid(error.to_string()))?;
            let mut refs = Vec::new();
            for draft in std::iter::once(tool).chain(drafts) {
                refs.push(
                    store
                        .retain_packaged_draft(&draft)
                        .await
                        .map_err(|error| invalid(error.to_string()))?,
                );
            }
            let snapshot = Arc::new(
                store
                    .read_exact(
                        &[ids.recipe],
                        &refs,
                        brassclaw_skills::revision_store::SnapshotReadLimits::legacy_graph(),
                    )
                    .await
                    .map_err(|error| invalid(error.to_string()))?,
            );
            verify_packaged_usage(ids, usage, &snapshot)
                .map_err(|error| invalid(error.to_string()))?;
            let program = Arc::new(
                prepare_retained_tool_program(
                    compile_retained_recipe(
                        snapshot,
                        ids.recipe,
                        "selected",
                        WorkflowClass::Deterministic,
                    )
                    .map_err(|error| invalid(error.to_string()))?,
                )
                .map_err(|error| invalid(error.to_string()))?,
            );
            let inspected = Arc::new(
                InspectedRetainedProgram::inspect_with_limits(
                    RetainedProgram::Tools(program),
                    worker,
                    preparation,
                )
                .await
                .map_err(|error| invalid(error.to_string()))?,
            );
            prepared.push(inspected);
        }
        let history = prepared
            .pop()
            .ok_or_else(|| invalid("installed history Recipe is missing"))?;
        let reply = prepared
            .pop()
            .ok_or_else(|| invalid("installed reply Recipe is missing"))?;
        let public_reply_candidate =
            crate::public_recipe_population::retain_public_reply_candidate(
                pool.clone(),
                &reply,
                worker,
            )
            .await?;
        // Policy initialization precedes contained qualification, without enabling
        // an existing blocked Tool. Activation is published only after evidence.
        let client = pool
            .get()
            .await
            .map_err(|_| invalid("Tool settings unavailable"))?;
        for tool in tools.values() {
            client.execute("INSERT INTO brassclaw_instance_tool_settings(tool_id) VALUES($1) ON CONFLICT(tool_id) DO NOTHING", &[tool])
                .await.map_err(|_| invalid("instance Tool setting initialization failed"))?;
        }
        drop(client);
        let public_reply_approval = Box::pin(crate::bootstrap_reply_approval::qualify(
            pool.clone(),
            kernel.clone(),
            public_reply_candidate.clone(),
            worker,
        ))
        .await?;
        if let Some(approval) = &public_reply_approval {
            tracing::info!(approval_id=%approval.approval_id(), selection_checksum=%hex::encode(approval.selection_checksum()),
                "public reply bootstrap qualification retained");
        }
        let reply = match &public_reply_approval {
            Some(approval) => approval.activated_program(pool.clone()).await?,
            None => {
                let client = pool
                    .get()
                    .await
                    .map_err(|_| invalid("activation history unavailable"))?;
                let active: bool = client.query_one(
                    "SELECT EXISTS(SELECT 1 FROM brassclaw_monty_boot_catalogues WHERE catalogue_bytes::jsonb #>> '{reply_selection,recipe,uuid}'=$1 AND catalogue_bytes::jsonb #> '{reply_selection,association_approvals}' IS NOT NULL)",
                    &[&id("reply:recipe").to_string()],
                ).await.map_err(|_| invalid("activation history invalid"))?.get(0);
                if active {
                    return Err(invalid(
                        "an activated public reply cannot downgrade while its successor awaits qualification",
                    ));
                }
                reply // Never-activated candidate remains pending under a first-time block.
            }
        };
        let RetainedProgram::Tools(reply_components) = reply.program() else {
            return Err(invalid(
                "installed source inspection requires reply components",
            ));
        };
        // Verify the exact retained executable through its existing native owner
        // before starting the separately acknowledged ResourceStore deadline.
        let inspection =
            crate::source_inspection_components::prepare(kernel.as_ref(), reply_components).await?;
        let mut inventory_components = crate::bootstrap_evidence::io::bounded_for(
            resource_store_settings.as_ref(),
            "boot_inspection_definition_retention",
            reply_components.inputs().instruction().recipe().uuid,
            crate::source_inspection_components::retain(pool.clone(), &scope.tenant_id, inspection),
        )
        .await?;
        let checking_definitions = crate::bootstrap_evidence::io::bounded_for(
            resource_store_settings.as_ref(),
            "boot_validator_structure_retention",
            inventory_components.usage.recipe,
            async {
                crate::builtin_bootstrap::retain_validator_structure_drafts(
                    &pool,
                    inventory_components.usage,
                )
                .await
                .map_err(|error| {
                    invalid(format!(
                        "retain private validator structure drafts: {error}"
                    ))
                })
            },
        )
        .await?;
        inventory_components
            .definitions
            .extend(checking_definitions)?;
        let inventory_observations =
            Box::pin(crate::validator_inventory_review::observe_installation(
                pool.clone(),
                kernel.clone(),
                crate::validator_inventory_review::InventoryExecutor {
                    worker: worker_image.clone(),
                    configuration: startup_executor.clone(),
                    root: root_definition.clone(),
                },
                inventory_components.definitions,
                reply_components,
                preparation,
                resource_store_settings.clone(),
            ))
            .await?;
        inventory_observations.require_positive_for_qualification()?;
        let structural_helpers = crate::bootstrap_validator_approval::qualify(
            pool.clone(),
            worker_image.clone(),
            root_definition.clone(),
            startup_executor.clone(),
            initial_preparation.clone(),
            resource_store_settings.clone(),
            hex::encode(image.checksum()),
        )
        .await?;
        let pure_checkers = Arc::new(
            crate::bootstrap_validator_approval::qualify_pure(
                crate::bootstrap_validator_approval::SessionInput {
                    pool: pool.clone(),
                    worker: worker_image.clone(),
                    root: root_definition.clone(),
                    executor: startup_executor.clone(),
                    preparation: initial_preparation.clone(),
                    storage: resource_store_settings.clone(),
                    application_checksum: hex::encode(image.checksum()),
                },
                &structural_helpers,
            )
            .await?,
        );
        let behavior_checkers =
            crate::bootstrap_validator_approval::qualify_pure_behavior_checkers(
                crate::bootstrap_validator_approval::SessionInput {
                    pool: pool.clone(),
                    worker: worker_image.clone(),
                    root: root_definition.clone(),
                    executor: startup_executor.clone(),
                    preparation: initial_preparation.clone(),
                    storage: resource_store_settings.clone(),
                    application_checksum: hex::encode(image.checksum()),
                },
                &pure_checkers,
            )
            .await?;
        let catalogue_checkers = crate::bootstrap_validator_approval::qualify_catalogue_checkers(
            crate::bootstrap_validator_approval::SessionInput {
                pool: pool.clone(),
                worker: worker_image.clone(),
                root: root_definition.clone(),
                executor: startup_executor.clone(),
                preparation: initial_preparation.clone(),
                storage: resource_store_settings.clone(),
                application_checksum: hex::encode(image.checksum()),
            },
            &pure_checkers,
        )
        .await?;
        let pure_workflow = crate::validator_inventory_review::qualify_pure_workflow(
            &inventory_observations,
            &pure_checkers,
            startup_executor.clone(),
            initial_preparation.limits(),
        )
        .await?;
        let function_checkers = crate::bootstrap_validator_approval::qualify_function_checkers(
            crate::bootstrap_validator_approval::SessionInput {
                pool: pool.clone(),
                worker: worker_image.clone(),
                root: root_definition.clone(),
                executor: startup_executor.clone(),
                preparation: initial_preparation.clone(),
                storage: resource_store_settings.clone(),
                application_checksum: hex::encode(image.checksum()),
            },
            &pure_checkers,
        )
        .await?;
        let function_workflows = crate::validator_inventory_review::qualify_function_workflows(
            &inventory_observations,
            &pure_checkers,
            &function_checkers,
            startup_executor.clone(),
            initial_preparation.limits(),
        )
        .await?;
        let generation_revision = crate::bootstrap_validator_approval::qualify_shipped_function(
            crate::bootstrap_validator_approval::SessionInput {
                pool: pool.clone(),
                worker: worker_image.clone(),
                root: root_definition.clone(),
                executor: startup_executor.clone(),
                preparation: initial_preparation.clone(),
                storage: resource_store_settings.clone(),
                application_checksum: hex::encode(image.checksum()),
            },
            &generation_candidates[1],
            crate::bootstrap_validator_approval::ShippedFunction::GenerationRevision,
        )
        .await?;
        let history_formatter = crate::bootstrap_validator_approval::qualify_shipped_function(
            crate::bootstrap_validator_approval::SessionInput {
                pool: pool.clone(),
                worker: worker_image.clone(),
                root: root_definition.clone(),
                executor: startup_executor.clone(),
                preparation: initial_preparation.clone(),
                storage: resource_store_settings.clone(),
                application_checksum: hex::encode(image.checksum()),
            },
            &history,
            crate::bootstrap_validator_approval::ShippedFunction::History,
        )
        .await?;
        let (case_harness, case_unready) = Box::pin(crate::pure_case_qualification::qualify(
            crate::bootstrap_validator_approval::SessionInput {
                pool: pool.clone(),
                worker: worker_image.clone(),
                root: root_definition.clone(),
                executor: startup_executor.clone(),
                preparation: initial_preparation.clone(),
                storage: resource_store_settings.clone(),
                application_checksum: hex::encode(image.checksum()),
            },
            kernel.clone(),
            &scope.tenant_id,
        ))
        .await?;
        let mut documents = BTreeMap::new();
        let mut references = BTreeMap::new();
        for selected in [&reply, &history] {
            for revision in selected
                .program()
                .inputs()
                .instruction()
                .snapshot()
                .revisions()
                .values()
            {
                references.insert(
                    revision.reference().uuid,
                    reference_value(revision.reference()),
                );
                if documents
                    .insert(
                        revision.reference().uuid,
                        revision.draft().exact_bytes().to_owned(),
                    )
                    .is_some_and(|old| old != revision.draft().exact_bytes())
                {
                    return Err(invalid(
                        "installed catalogue has conflicting component selections",
                    ));
                }
            }
        }
        // The knowledge prefix is derived from this exact component library,
        // without hardcoded prose, model calls or artificial token truncation.
        let prefix = documents.values().cloned().collect::<Vec<_>>().join("\n\n");
        let generation_bytes =
            json!({"format":"installation-monty-catalogue/1", "validation_mode":"system_seed",
            "components":documents,"references":references,"root":reference_value(root),
            "prefix_checksum":hex::encode(Sha256::digest(prefix.as_bytes())),
            "artifact_checksum":hex::encode(image.checksum()),
            "reply_selection":serde_json::from_str::<Value>(reply.program().inputs().instruction().retained_selection().map_err(|e| invalid(e.to_string()))?.exact_bytes()).map_err(|e| invalid(e.to_string()))?})
            .to_string();
        let generation = id(&hex::encode(Sha256::digest(generation_bytes.as_bytes())));
        let checksum = hex::encode(Sha256::digest(generation_bytes.as_bytes()));
        let mut client = io::bounded_for(
            resource_store_settings.as_ref(),
            "boot_catalogue_acquire",
            generation,
            io::acquire(&pool),
        )
        .await?;
        let tx = io::bounded_for(
            resource_store_settings.as_ref(),
            "boot_catalogue_begin",
            generation,
            async {
                client
                    .build_transaction()
                    .isolation_level(IsolationLevel::RepeatableRead)
                    .start()
                    .await
                    .map_err(|_| invalid("installation catalogue transaction failed"))
            },
        )
        .await?;
        let actual = io::bounded_for(
            resource_store_settings.as_ref(),
            "boot_catalogue_retain",
            generation,
            async {
                tx.execute("INSERT INTO brassclaw_monty_boot_catalogues(catalogue_id,catalogue_bytes,checksum) VALUES($1,$2,$3) ON CONFLICT(catalogue_id) DO NOTHING",
                    &[&generation, &generation_bytes, &checksum]).await.map_err(|_| invalid("installation catalogue retention failed"))?;
                tx.query_one("SELECT catalogue_bytes,checksum FROM brassclaw_monty_boot_catalogues WHERE catalogue_id=$1", &[&generation])
                    .await.map_err(|_| invalid("installation catalogue read failed"))
            },
        )
        .await?;
        if actual.get::<_, String>(0) != generation_bytes || actual.get::<_, String>(1) != checksum
        {
            return Err(invalid("installation catalogue integrity failed"));
        }
        if let Some(approval) = &public_reply_approval {
            io::bounded_for(
                resource_store_settings.as_ref(),
                "boot_reply_original",
                generation,
                approval.verify_in_transaction(&tx),
            )
            .await?;
        }
        // Each reader bounds its complete originals, including transferred
        // definitions. Do not wrap their whole galleries in one store timeout.
        // Every check still reads this same final publication snapshot.
        inventory_observations.verify_in_transaction(&tx).await?;
        structural_helpers.verify_in_transaction(&tx).await?;
        pure_checkers.verify_in_transaction(&tx).await?;
        behavior_checkers
            .verify_in_transaction(&tx, &pure_checkers)
            .await?;
        catalogue_checkers
            .verify_in_transaction(&tx, &pure_checkers)
            .await?;
        pure_workflow
            .verify_in_transaction(&tx, &pure_checkers)
            .await?;
        for workflow in function_workflows.values() {
            workflow
                .function_source_qualification(&tx, &pure_checkers, &function_checkers)
                .await?;
        }
        generation_revision
            .verify(&tx, &generation_candidates[1])
            .await?;
        history_formatter.verify(&tx, &history).await?;
        if let Some(harness) = &case_harness {
            crate::bootstrap_evidence::io::bounded_for(
                resource_store_settings.as_ref(),
                "boot_original_pure_case_harness",
                generation,
                harness.require(&tx),
            )
            .await?;
        }
        tracing::info!(
            status = inventory_observations.status(),
            "contained installation source observations; no checker qualification or activation"
        );
        for selected in [&reply, &history] {
            let instruction = selected.program().inputs().instruction();
            let refs: Vec<_> = instruction
                .snapshot()
                .revisions()
                .values()
                .map(|r| r.reference())
                .collect();
            io::bounded_for(
                resource_store_settings.as_ref(),
                "boot_recipe_original",
                instruction.recipe().uuid,
                async {
                    PgComponentRevisionStore::read_exact_in_transaction(
                        &tx,
                        &[instruction.recipe().uuid],
                        &refs,
                        brassclaw_skills::revision_store::SnapshotReadLimits::legacy_graph(),
                    )
                    .await
                    .map_err(|e| invalid(e.to_string()))
                },
            )
            .await?;
        }
        io::bounded_for(
            resource_store_settings.as_ref(),
            "boot_reply_intents",
            reply.program().inputs().instruction().recipe().uuid,
            async {
                seed_retained_recipe_intents_in_transaction(
                    &tx,
                    scope,
                    reply.program().inputs().instruction(),
                )
                .await
                .map_err(|e| invalid(e.to_string()))
            },
        )
        .await?;
        if public_reply_approval.is_some() {
            io::bounded_for(
                resource_store_settings.as_ref(),
                "boot_reply_routing",
                reply.program().inputs().instruction().recipe().uuid,
                async {
                    crate::mcp_command_qualification::verify_routing_metadata(
                        &tx,
                        scope,
                        &[reply.program().inputs().instruction()],
                    )
                    .await
                    .map_err(|e| invalid(e.to_string()))
                },
            )
            .await?;
        }
        io::bounded_for(
            resource_store_settings.as_ref(),
            "boot_catalogue_commit",
            generation,
            async {
                tx.commit()
                    .await
                    .map_err(|_| invalid("installation catalogue commit failed"))
            },
        )
        .await?;
        client.recycle_after_commit();
        drop(client);
        // Discovery uses exactly this qualified normal-chat catalogue, never
        // raw Skill/Recipe tables or a parallel latest-version selection.
        let mcp_discovery = Arc::new(crate::mcp_recipe_catalogue::McpRecipeDiscovery::new());
        let qualified = crate::mcp_command_qualification::qualify_installed_commands(
            &pool,
            scope,
            generation,
            &[&reply, &history],
            &[&reply],
            public_reply_approval.as_ref(),
        )
        .await;
        match qualified {
            Ok(qualified) => mcp_discovery
                .publish_qualified_installed(None, generation, &[&reply, &history], &qualified)
                .map_err(|error| invalid(error.to_string()))?,
            Err(crate::mcp_recipe_catalogue::McpDiscoveryError::Unqualified) => {
                mcp_discovery
                    .publish_unadvertised_installed(None, generation, &[&reply, &history])
                    .map_err(|e| invalid(e.to_string()))?;
                tracing::info!("MCP discovery awaits complete normal-command evidence");
            }
            Err(error) => return Err(invalid(error.to_string())),
        }
        let active = Arc::new(crate::authored_monty_catalogue::CatalogueGeneration {
            generation,
            bytes: generation_bytes.clone(),
            prefix: prefix.clone(),
            programs: Vec::new(),
            recipes: Vec::new(),
            disabled_recipes: Default::default(),
            graph_limits: brassclaw_skills::revision_store::SnapshotReadLimits::legacy_graph(),
        });
        let catalogue = Arc::new(Self {
            case_harness,
            case_unready,
            confirmation_io: Arc::new(crate::review_work_confirmation::ConfirmationIo::default()),
            checker_prerequisites: pure_checkers.clone(),
            behavior_checkers,
            catalogue_checkers,
            source_review: Arc::new(
                crate::validator_inventory_review::QualifiedSourceReview::new(
                    pure_workflow,
                    pure_checkers,
                    function_workflows,
                    function_checkers,
                ),
            ),
            initial_preparation,
            private_work_context: std::sync::OnceLock::new(),
            private_work_wake: std::sync::OnceLock::new(),
            #[cfg(test)]
            startup_executor,
            resource_store_settings,
            preparation_settings: std::sync::RwLock::new(None),
            captured_prefixes: std::sync::Mutex::new(BTreeMap::new()),
            tool_credential_sources: std::sync::OnceLock::new(),
            tool_auth: std::sync::OnceLock::new(),
            validator_service: std::sync::OnceLock::new(),
            child_tasks: child_tasks::ChildTasks::default(),
            #[cfg(test)]
            capture_gate: tokio::sync::Mutex::new(None),
            #[cfg(test)]
            source_preparation_pause: tokio::sync::Mutex::new(None),
            source_preparation_gates: std::sync::Mutex::new(BTreeMap::new()),
            worker: worker.to_owned(),
            worker_image,
            active: tokio::sync::RwLock::new(active),
            activation: tokio::sync::Mutex::new(()),
            discovery_publication: tokio::sync::Mutex::new(()),
            discovery_effective: tokio::sync::RwLock::new(Some(generation)),
            mcp_discovery,
            qualification_scope: scope.clone(),
            _public_reply_candidate: public_reply_candidate,
            _generation_candidates: generation_candidates,
            _source_compiler_candidates: source_compiler_candidates,
            _design_selection_candidates: design_selection_candidates,
            _measurement_candidate: measurement_candidate,
            _measurement_program: measurement_program,
            measurement_qualification,
            _pair_case_candidate: pair_case_candidate,
            _pair_case_program: pair_case_program,
            pair_case_qualification,
            _free_workflow_qualification,
            setup_qualification,
            generation_approvals,
            compiler_approval,
            encoding_approvals,
            _compiler_program: compiler_program,
            reply_approval: public_reply_approval,
            pool,
            kernel,
            reply,
            history,
            memory_mounts,
            generation,
            root_reference: root,
            #[cfg(test)]
            root_definition,
            reference_sources,
            _image: image,
        });
        catalogue
            .restore_authored()
            .await
            .map_err(|e| invalid(e.to_string()))?;
        Ok(catalogue)
    }
}

#[async_trait]
impl SystemBundleSource for InstalledMontyCatalogue {
    async fn get_system_bundle_for_run(
        &self,
        user: &str,
        project: &str,
        run: &str,
    ) -> Result<String, brassclaw_turns::run_profile::AgentLoopHostError> {
        use brassclaw_turns::run_profile::{AgentLoopHostError, AgentLoopHostErrorKind};
        let unavailable = || {
            AgentLoopHostError::new(
                AgentLoopHostErrorKind::Unavailable,
                "retained task prefix is unavailable",
            )
        };
        let task = self
            .captured_prefixes
            .lock()
            .map_err(|_| unavailable())?
            .get(run)
            .and_then(std::sync::Weak::upgrade)
            .ok_or_else(unavailable)?;
        if task.prefix_user != user || task.prefix_project != project {
            return Err(AgentLoopHostError::new(
                AgentLoopHostErrorKind::InvalidInvocation,
                "retained task prefix scope differs",
            ));
        }
        match &task.target_prefix {
            Some(prefix) => Ok(prefix
                .resolve()
                .await?
                .prefix_content()
                .ok_or_else(unavailable)?
                .to_string()),
            None => Ok(task.view.prefix.clone()),
        }
    }
    async fn get_context_bundle_for_run(
        &self,
        user: &str,
        project: &str,
        run: &str,
    ) -> Result<Option<String>, brassclaw_turns::run_profile::AgentLoopHostError> {
        use brassclaw_turns::run_profile::{AgentLoopHostError, AgentLoopHostErrorKind};
        let task = self
            .captured_prefixes
            .lock()
            .map_err(|_| {
                AgentLoopHostError::new(
                    AgentLoopHostErrorKind::Unavailable,
                    "retained task prefix is unavailable",
                )
            })?
            .get(run)
            .and_then(std::sync::Weak::upgrade)
            .ok_or_else(|| {
                AgentLoopHostError::new(
                    AgentLoopHostErrorKind::Unavailable,
                    "retained task prefix is unavailable",
                )
            })?;
        if task.prefix_user != user || task.prefix_project != project {
            return Err(AgentLoopHostError::new(
                AgentLoopHostErrorKind::InvalidInvocation,
                "retained task prefix scope differs",
            ));
        }
        // The qualified target reference is inserted once at the final model
        // boundary. Never also emit the legacy library bundle as a snippet.
        Ok(task
            .target_prefix
            .is_none()
            .then(|| task.view.prefix.clone()))
    }
    async fn get_system_bundle(&self, _user_id: &str, _project_id: &str) -> String {
        self.active.read().await.prefix.clone()
    }
}

struct TaskCatalogue {
    credentials: crate::task_tool_credentials::CapturedToolCredentials,
    reference: CatalogueReference,
    prefix_user: String,
    prefix_project: String,
    reply: SelectedMontyRecipe,
    history: SelectedMontyRecipe,
    incoming: Vec<SelectedMontyRecipe>,
    resolution: Option<IntentResolution>,
    query: String,
    view: Arc<crate::authored_monty_catalogue::CatalogueGeneration>,
    target_prefix: Option<brassclaw_reborn::monty_model_capability::RecipeModelPrefix>,
    _package: Arc<InstalledMontyCatalogue>,
}

#[async_trait]
impl MontyCatalogueProvider for Arc<InstalledMontyCatalogue> {
    fn private_resource_store_settings(
        &self,
    ) -> Result<Arc<dyn brassclaw_resources::PgResourceStoreSettingsSource>, AgentLoopDriverError>
    {
        Ok(self.resource_store_settings.clone())
    }

    fn observe_task_ports(
        &self,
        host: &Arc<MontyTaskHost>,
        admission: &Arc<PgMontyAdmission>,
        ports: std::sync::Weak<dyn brassclaw_monty_host::service::TaskPorts>,
    ) -> Result<(), AgentLoopDriverError> {
        self.child_tasks.observe(host, admission, ports)
    }

    fn release_task(
        &self,
        attempt: brassclaw_turns::run_profile::MontyTaskAttempt,
    ) -> Result<(), AgentLoopDriverError> {
        self.child_tasks.release(attempt)
    }

    async fn reconcile_received_child_results(
        &self,
        attempt: brassclaw_turns::run_profile::MontyTaskAttempt,
    ) -> Result<(), AgentLoopDriverError> {
        self.acknowledge_received_child_results(attempt).await
    }

    async fn capture_child(
        &self,
        host: Arc<MontyTaskHost>,
        admission: Arc<PgMontyAdmission>,
        input: &TaskInput,
    ) -> Result<Option<crate::global_task_factory::CapturedChildRecipe>, AgentLoopDriverError> {
        self.capture_child_task(host, admission, input).await
    }

    #[cfg(test)]
    async fn prepare_private_validator(
        &self,
        submission_id: Uuid,
    ) -> Result<brassclaw_turns::private_work::PrivateWorkState, RebornBuildError> {
        InstalledMontyCatalogue::prepare_private_validator(self, submission_id).await
    }

    async fn capture_private(
        &self,
        host: Arc<MontyTaskHost>,
        admission: Arc<PgMontyAdmission>,
    ) -> Result<crate::global_task_factory::CapturedPrivateRecipe, AgentLoopDriverError> {
        self.capture_private_original(host, admission).await
    }

    async fn capture_internal(
        &self,
        host: Arc<MontyTaskHost>,
        admission: Arc<PgMontyAdmission>,
        input: &TaskInput,
    ) -> Result<
        Option<Arc<dyn crate::global_recipe_ports::InternalRecipeSource>>,
        AgentLoopDriverError,
    > {
        let context = host.run_context().ok_or_else(failed)?;
        if !context.trusted_internal_turn {
            return Ok(None);
        }

        let Some(definition) = crate::prefix_job_definitions::Store::new(self.pool.clone())
            .get(context.run_id.as_uuid())
            .await
            .map_err(|_| failed())?
        else {
            return Ok(None);
        };
        let reference = format!("prefix-job:{}", definition.id);
        if definition.operation == "bootstrap_setup" {
            if input.user_input != reference
                || definition.origin.chat_scope().map_err(|_| failed())? != &context.scope
                || definition.created_by
                    != context.actor.as_ref().ok_or_else(failed)?.user_id.as_str()
                || definition.mode != "target"
            {
                return Err(failed());
            }
            // Exact closed model-free owner only. PrefixFreeWorkflow remains
            // rejected by its existing separate native qualification boundary.
            return crate::prefix_bootstrap_setup::select(
                self, host, admission, definition, reference,
            )
            .await
            .map(Some)
            .map_err(|_| failed());
        }
        if definition.operation == "measure" {
            if input.user_input != reference
                || definition.origin.chat_scope().map_err(|_| failed())? != &context.scope
                || definition.created_by
                    != context.actor.as_ref().ok_or_else(failed)?.user_id.as_str()
                || definition.mode != "target"
            {
                return Err(failed());
            }
            return crate::prefix_measurement_capture::select(
                self, host, admission, definition, reference,
            )
            .await
            .map(Some)
            .map_err(|_| failed());
        }
        if definition.operation == "check_cases" {
            if input.user_input != reference
                || definition.origin.chat_scope().map_err(|_| failed())? != &context.scope
                || definition.created_by
                    != context.actor.as_ref().ok_or_else(failed)?.user_id.as_str()
                || definition.mode != "target"
            {
                return Err(failed());
            }
            return crate::prefix_pair_case_capture::select(
                self, host, admission, definition, reference,
            )
            .await
            .map(Some)
            .map_err(|_| failed());
        }
        let (profile, target_revision) = definition.target.profile().ok_or_else(failed)?;
        let revision = target_revision.to_string();
        if input.user_input != reference
            || definition.origin.chat_scope().map_err(|_| failed())? != &context.scope
            || definition.created_by != context.actor.as_ref().ok_or_else(failed)?.user_id.as_str()
            || definition.operation != "generate"
            || definition.mode != "source_only"
            || !matches!(profile, "base-prompt" | "prefix-maker" | "sempai")
            || definition.input["profile"] != profile
            || definition.input["revision"] != revision.as_str()
        {
            return Err(failed());
        }
        crate::prefix_job_execution::validate_snapshot(
            profile,
            definition.input["snapshot_bytes"]
                .as_str()
                .ok_or_else(failed)?,
            definition.original_input_limits,
        )
        .map_err(|_| failed())?;
        let inspected = self._compiler_program.as_ref().ok_or_else(failed)?.clone();
        if inspected
            .program()
            .inputs()
            .instruction()
            .retained_selection()
            .map_err(|_| failed())?
            .exact_bytes()
            != definition.program_bytes
        {
            return Err(failed());
        }
        let approval = self.compiler_approval.as_ref().ok_or_else(failed)?;
        let mut client = self.pool.get().await.map_err(|_| failed())?;
        let tx = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(|_| failed())?;
        approval
            .verify_in_transaction(&tx)
            .await
            .map_err(|_| failed())?;
        approval
            .require_selected_program(&inspected)
            .map_err(|_| failed())?;
        tx.commit().await.map_err(|_| failed())?;
        let RetainedProgram::Tools(program) = inspected.program() else {
            return Err(failed());
        };
        let program = program.clone();
        let binding_pool = self.pool.clone();
        let binding_kernel = self.kernel.clone();
        let bind_tools = Box::new(move || {
            bootstrap_compiler_tools(
                binding_pool.clone(),
                binding_kernel.clone(),
                host.clone(),
                admission.clone(),
                program.clone(),
                false,
            )
        });
        Ok(Some(Arc::new(crate::prefix_job_execution::Invocation {
            receipt_contract: crate::prefix_job_execution::ReceiptContract::Generation,
            definition,
            reference,
            inspected,
            tools: Default::default(),
            bind_tools,
            pool: self.pool.clone(),
        })))
    }
    async fn prepare(
        &self,
        host: Arc<MontyTaskHost>,
        admission: Arc<PgMontyAdmission>,
        input: &TaskInput,
    ) -> Result<Arc<dyn crate::global_task_factory::CapturedMontyCatalogue>, AgentLoopDriverError>
    {
        let _serial = self.activation.lock().await;
        self.reconcile_committed_runtime_locked()
            .await
            .map_err(|_| failed())?;
        let view = self.active.read().await.clone();
        let context = host.run_context().ok_or_else(failed)?;
        let scope = IntentScope {
            tenant_id: context.scope.tenant_id.to_string(),
            user_id: context
                .actor
                .as_ref()
                .ok_or_else(failed)?
                .user_id
                .to_string(),
            agent_id: context
                .scope
                .agent_id
                .as_ref()
                .ok_or_else(failed)?
                .to_string(),
            project_id: context
                .scope
                .project_id
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_else(|| "default".into()),
        };
        let mut client = self.pool.get().await.map_err(|_| failed())?;
        let tx = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(|_| failed())?;
        self.verify_source_selection(&tx, &view)
            .await
            .map_err(|_| failed())?;
        // MCP still enters through ordinary chat. Its durable transport receipt
        // fences the gap between command admission and this task's matching;
        // stale commands must not become a different Recipe or a Tier-2 prompt.
        if let Some(call) = tx
            .query_opt(
                "SELECT tool_name,command,command_checksum,phase FROM brassclaw_mcp_chat_calls WHERE call_id=$1",
                &[&context.run_id.as_uuid()],
            )
            .await
            .map_err(|_| failed())?
        {
            let discovery = self.mcp_discovery.snapshot().map_err(|_| failed())?;
            if discovery.generation() != view.generation
                || call.get::<_, String>(1) != input.user_input
                || call.get::<_, i16>(3) != 1
                || hex::encode(
                    discovery
                        .validate_command(&call.get::<_, String>(0), &input.user_input)
                        .map_err(|_| failed())?,
                ) != call.get::<_, String>(2)
            {
                return Err(failed());
            }
        }
        let instructions: Vec<_> = std::iter::once(&self.reply)
            .chain(view.programs.iter())
            .filter(|p| view.routing_enabled(p))
            .map(|p| p.program().inputs().instruction())
            .collect();
        if scope == self.qualification_scope {
            crate::mcp_command_qualification::verify_routing_metadata(&tx, &scope, &instructions)
                .await
                .map_err(|_| failed())?;
        }
        let eligible =
            RetainedIntentEligibility::from_instructions(&instructions).map_err(|_| failed())?;
        let resolution =
            resolve_catalogue_intent_in_transaction(&tx, &scope, &input.user_input, &eligible)
                .await
                .map_err(|_| failed())?;
        tx.commit().await.map_err(|_| failed())?;
        drop(client);
        drop(_serial);
        #[cfg(test)]
        if let Some((captured, release)) = self.capture_gate.lock().await.take() {
            captured.notify_one();
            release.notified().await;
        }
        Ok(self.prepare_captured_view(
            &host,
            &admission,
            view,
            Some(resolution),
            input.user_input.clone(),
        ))
    }
}

fn copy_selection(selected: &SelectedMontyRecipe) -> SelectedMontyRecipe {
    SelectedMontyRecipe {
        normal_match: None,
        inspected: selected.inspected.clone(),
        inputs: selected.inputs.clone(),
        tools: selected.tools.clone(),
    }
}

/// The contained installation validator reuses the exact production dispatcher,
/// kernel reply registration, current global policy and durable effect journal.
pub(crate) fn bootstrap_reply_tools(
    pool: Arc<PgPool>,
    kernel: Arc<dyn MontyKernelSnapshot>,
    host: Arc<MontyTaskHost>,
    admission: Arc<PgMontyAdmission>,
    program: Arc<RetainedToolProgram>,
    denied: bool,
) -> Result<Arc<dyn RetainedToolPort>, RebornBuildError> {
    let binding = program
        .bindings()
        .get("0:2")
        .ok_or_else(|| invalid("bootstrap reply binding missing"))?;
    if binding.capability_id() != "host.post_reply" || program.bindings().len() != 1 {
        return Err(invalid("bootstrap only accepts the packaged reply usage"));
    }
    let descriptor = crate::monty_kernel::reply_package()?
        .capabilities
        .into_iter()
        .next()
        .ok_or_else(|| invalid("bootstrap reply descriptor missing"))?;
    let policy = Arc::new(PgSelectedToolPolicy {
        host: host.clone(),
        pool,
        tool: binding.tool().uuid,
        capability: descriptor.id.clone(),
        effects: descriptor.effects,
        mounts: MountView::default(),
    });
    let policy = Arc::new(crate::public_recipe_population::RestrictedBootstrapPolicy {
        live: policy,
        denied,
    });
    let runtime = kernel.reply(host.clone(), policy)?;
    Ok(Arc::new(SelectedTools {
        host,
        admission,
        program,
        runtimes: BTreeMap::from([("0:2".to_owned(), Arc::new(runtime))]),
        kernel,
        pure_case: None,
        credential_policies: BTreeMap::new(),
        credentials: crate::task_tool_credentials::CapturedToolCredentials::Uncaptured,
        auth: None,
        mounts: MountView::default(),
        answers: native_answers::NativeToolAnswers::default(),
        model_responses: None,
    }))
}

// Closed generation qualification shares the actual dispatcher, journal and
// live policy. The caller must first verify the exact packaged subject.
pub(crate) fn bootstrap_generation_tools(
    pool: Arc<PgPool>,
    kernel: Arc<dyn MontyKernelSnapshot>,
    host: Arc<MontyTaskHost>,
    admission: Arc<PgMontyAdmission>,
    program: Arc<RetainedToolProgram>,
    denied: bool,
) -> Result<Arc<dyn RetainedToolPort>, RebornBuildError> {
    let (_step, binding) = program
        .bindings()
        .iter()
        .next()
        .filter(|_| program.bindings().len() == 1)
        .ok_or_else(|| invalid("generation qualification requires one usage"))?;
    if binding.capability_id() != brassclaw_host_runtime::PREFIX_GENERATION_CAPABILITY_ID {
        return Err(invalid("generation qualification binding differs"));
    }
    bootstrap_builtin_tools(pool, kernel, host, admission, program, denied)
}

// Same native dispatcher/journal as ordinary selected usages. The installation
// qualification owner separately proves exact packaged source and behavior.
pub(super) fn bootstrap_encoding_tools(
    pool: Arc<PgPool>,
    kernel: Arc<dyn MontyKernelSnapshot>,
    host: Arc<MontyTaskHost>,
    admission: Arc<PgMontyAdmission>,
    program: Arc<RetainedToolProgram>,
    denied: bool,
) -> Result<Arc<dyn RetainedToolPort>, RebornBuildError> {
    if program.bindings().len() != 1
        || program.bindings().get("0:2").is_none_or(|b| {
            b.capability_id() != brassclaw_host_runtime::MODEL_ENCODING_CAPABILITY_ID
        })
    {
        return Err(invalid("encoding qualification binding differs"));
    }
    bootstrap_builtin_tools(pool, kernel, host, admission, program, denied)
}

#[cfg(test)]
#[path = "inspection_candidate_tools.rs"]
mod inspection_candidate_tools;
#[cfg(test)]
pub(crate) use inspection_candidate_tools::{
    design_selection_candidate_tools, pair_case_candidate_tools, response_parser_candidate_tools,
    source_inventory_candidate_tools,
};

pub(super) fn bootstrap_measurement_tools(
    pool: Arc<PgPool>,
    kernel: Arc<dyn MontyKernelSnapshot>,
    host: Arc<MontyTaskHost>,
    admission: Arc<PgMontyAdmission>,
    program: Arc<RetainedToolProgram>,
    denied: bool,
) -> Result<Arc<dyn RetainedToolPort>, RebornBuildError> {
    if program.bindings().len() != 2
        || program
            .bindings()
            .get("0:5")
            .is_none_or(|b| b.capability_id() != brassclaw_host_runtime::JSON_CAPABILITY_ID)
        || program.bindings().get("0:7").is_none_or(|b| {
            b.capability_id() != brassclaw_host_runtime::MODEL_ENCODING_CAPABILITY_ID
        })
    {
        return Err(invalid("measurement candidate binding differs"));
    }
    bootstrap_builtin_tools(pool, kernel, host, admission, program, denied)
}

// Exact pair bindings for installation qualification and qualified private jobs.
// Reusing the native dispatcher grants no workflow approval or Tool permission.
pub(super) fn bootstrap_pair_tools(
    pool: Arc<PgPool>,
    kernel: Arc<dyn MontyKernelSnapshot>,
    host: Arc<MontyTaskHost>,
    admission: Arc<PgMontyAdmission>,
    program: Arc<RetainedToolProgram>,
    denied: bool,
) -> Result<Arc<dyn RetainedToolPort>, RebornBuildError> {
    if program.bindings().len() != 2
        || program.bindings().get("0:3").is_none_or(|binding| {
            binding.capability_id() != brassclaw_host_runtime::JSON_CAPABILITY_ID
        })
        || program.bindings().get("0:5").is_none_or(|binding| {
            binding.capability_id() != brassclaw_host_runtime::MODEL_ENCODING_CAPABILITY_ID
        })
    {
        return Err(invalid("pair qualification bindings differ"));
    }
    bootstrap_builtin_tools(pool, kernel, host, admission, program, denied)
}

// Transport/policy construction only. The closed producer above checks its exact
// subject; development tests below cannot manufacture bootstrap approval.
#[cfg(all(test, feature = "root-llm-provider"))]
pub(crate) fn model_recipe_candidate_tools(
    pool: Arc<PgPool>,
    kernel: Arc<dyn MontyKernelSnapshot>,
    host: Arc<MontyTaskHost>,
    admission: Arc<PgMontyAdmission>,
    program: Arc<RetainedToolProgram>,
    model: (
        brassclaw_reborn::monty_model_capability::RecipeModelPrefix,
        Arc<dyn RecipeModelResponseStore>,
    ),
    application_checksum: [u8; 32],
) -> Result<Arc<dyn RetainedToolPort>, RebornBuildError> {
    let canonical_reply = program.bindings().len() == 4
        && program
            .bindings()
            .values()
            .filter(|b| b.capability_id() == "builtin.json")
            .count()
            == 2
        && program
            .bindings()
            .values()
            .filter(|b| b.capability_id() == "host.post_reply")
            .count()
            == 1
        && program
            .bindings()
            .values()
            .filter(|b| b.capability_id() == "host.kohai_complete")
            .count()
            == 1;
    // A closed infrastructure case may execute the existing model usage
    // directly without a reply workflow. No ordinary catalogue approval or
    // public model-only entry is supplied by this test-only constructor.
    let model_only = host.is_result_only_completion()
        && !program.bindings().is_empty()
        && program
            .bindings()
            .values()
            .all(|binding| binding.capability_id() == "host.kohai_complete");
    if program.inputs().instruction().class()
        != brassclaw_engine::memory::retained_instruction::WorkflowClass::RequiresModel
        || !(canonical_reply || model_only)
    {
        return Err(invalid("model candidate bindings differ"));
    }
    let (prefix, responses) = model;
    let mut runtimes = BTreeMap::new();
    for (step, binding) in program.bindings() {
        let capability = CapabilityId::new(binding.capability_id())
            .map_err(|error| invalid(error.to_string()))?;
        let special = matches!(
            capability.as_str(),
            "host.post_reply" | "host.kohai_complete"
        );
        let descriptor = match capability.as_str() {
            "host.post_reply" => crate::monty_kernel::reply_package()?
                .capabilities
                .into_iter()
                .next(),
            "host.kohai_complete" => crate::monty_kernel::model_package()?
                .capabilities
                .into_iter()
                .next(),
            _ => Some(
                kernel
                    .builtin(&capability, None)
                    .map_err(|error| invalid(error.to_string()))?
                    .descriptor()
                    .clone(),
            ),
        }
        .ok_or_else(|| invalid("model candidate descriptor missing"))?;
        let document = program.inputs().instruction().snapshot().revisions()[&binding.tool().uuid]
            .draft()
            .document();
        if special
            && document["implementation"]["artifact_checksum"] != hex::encode(application_checksum)
        {
            return Err(invalid("model candidate application identity differs"));
        }
        let policy = Arc::new(PgSelectedToolPolicy {
            host: host.clone(),
            pool: pool.clone(),
            tool: binding.tool().uuid,
            capability: capability.clone(),
            effects: descriptor.effects,
            mounts: MountView::default(),
        });
        let runtime = match capability.as_str() {
            "host.post_reply" => kernel.reply(host.clone(), policy)?,
            "host.kohai_complete" => {
                kernel.model(host.clone(), prefix.clone(), responses.clone(), policy)?
            }
            _ => kernel
                .builtin_with_policy(
                    &capability,
                    serde_json::from_value(document["implementation"]["identity"].clone())
                        .map_err(|error| invalid(error.to_string()))?,
                    policy,
                )
                .map_err(|error| invalid(error.to_string()))?,
        };
        runtimes.insert(step.clone(), Arc::new(runtime));
    }
    Ok(Arc::new(SelectedTools {
        host,
        admission,
        program,
        runtimes,
        mounts: MountView::default(),
        answers: native_answers::NativeToolAnswers::default(),
        model_responses: Some(responses),
        kernel,
        pure_case: None,
        credential_policies: BTreeMap::new(),
        credentials: crate::task_tool_credentials::CapturedToolCredentials::Uncaptured,
        auth: None,
    }))
}

fn bootstrap_builtin_tools(
    pool: Arc<PgPool>,
    kernel: Arc<dyn MontyKernelSnapshot>,
    host: Arc<MontyTaskHost>,
    admission: Arc<PgMontyAdmission>,
    program: Arc<RetainedToolProgram>,
    denied: bool,
) -> Result<Arc<dyn RetainedToolPort>, RebornBuildError> {
    let mut runtimes = BTreeMap::new();
    for (step, binding) in program.bindings() {
        let runtime = bootstrap_builtin_runtime(&pool, &kernel, &host, &program, binding, denied)?;
        runtimes.insert(step.clone(), Arc::new(runtime));
    }
    Ok(Arc::new(SelectedTools {
        host,
        admission,
        program,
        runtimes,
        kernel,
        pure_case: None,
        credential_policies: BTreeMap::new(),
        credentials: crate::task_tool_credentials::CapturedToolCredentials::Uncaptured,
        auth: None,
        mounts: MountView::default(),
        answers: native_answers::NativeToolAnswers::default(),
        model_responses: None,
    }))
}

/// One private original operation through the ordinary native dispatcher. The
/// sealed producer supplies only its case operation; registration, native ABI,
/// current Tool policy and journalling remain the existing owners' work.
pub(crate) fn original_pure_case_tools(
    pool: Arc<PgPool>,
    kernel: Arc<dyn MontyKernelSnapshot>,
    host: Arc<MontyTaskHost>,
    admission: Arc<PgMontyAdmission>,
    program: Arc<RetainedToolProgram>,
    operation: Arc<dyn crate::pure_case_execution::OriginalCaseOperation>,
    denied: bool,
) -> Result<Arc<dyn RetainedToolPort>, RebornBuildError> {
    use crate::bootstrap_reply_validation::invalid;

    let ids = brassclaw_skills::pure_case_components::usage_ids();
    let binding = program
        .bindings()
        .get("0:2")
        .filter(|binding| {
            program.bindings().len() == 1
                && binding.tool().uuid == ids.tool
                && binding.tool_skill().uuid == ids.tool_skill
                && binding.python().uuid == ids.python_code
                && binding.skill().uuid == ids.skill
                && binding.capability_id() == brassclaw_host_runtime::PURE_CASE_CAPABILITY_ID
        })
        .ok_or_else(|| invalid("original Pure case usage differs"))?;
    let capability =
        CapabilityId::new(brassclaw_host_runtime::PURE_CASE_CAPABILITY_ID).map_err(invalid)?;
    let descriptor = kernel
        .builtin(&capability, None)
        .map_err(invalid)?
        .descriptor()
        .clone();
    if descriptor.effects != vec![brassclaw_host_api::EffectKind::ExecuteCode] {
        return Err(invalid("original Pure case native effect contract differs"));
    }
    let policy = Arc::new(crate::public_recipe_population::RestrictedBootstrapPolicy {
        live: Arc::new(PgSelectedToolPolicy {
            host: host.clone(),
            pool,
            tool: ids.tool,
            capability: capability.clone(),
            effects: descriptor.effects,
            mounts: MountView::default(),
        }),
        denied,
    });
    let document = program.inputs().instruction().snapshot().revisions()[&binding.tool().uuid]
        .draft()
        .document();
    let expected =
        serde_json::from_value(document["implementation"]["identity"].clone()).map_err(invalid)?;
    let runtime = kernel
        .builtin_with_policy(&capability, expected, policy.clone())
        .map_err(invalid)?;
    Ok(Arc::new(SelectedTools {
        host,
        admission,
        program,
        runtimes: BTreeMap::from([("0:2".into(), Arc::new(runtime))]),
        kernel,
        pure_case: Some(crate::pure_case_execution::NativeCaseBinding { operation, policy }),
        credential_policies: BTreeMap::new(),
        credentials: crate::task_tool_credentials::CapturedToolCredentials::Uncaptured,
        auth: None,
        mounts: MountView::default(),
        answers: native_answers::NativeToolAnswers::default(),
        model_responses: None,
    }))
}

/// Existing contained primitive boundary, before qualifying a dependent usage.
/// Registration, retained identity and current policy remain native-owned.
pub(crate) fn bootstrap_builtin_runtime(
    pool: &Arc<PgPool>,
    kernel: &Arc<dyn MontyKernelSnapshot>,
    host: &Arc<MontyTaskHost>,
    program: &RetainedToolProgram,
    binding: &RetainedToolBinding,
    denied: bool,
) -> Result<RetainedFirstPartyCapability, RebornBuildError> {
    let capability =
        CapabilityId::new(binding.capability_id()).map_err(|error| invalid(error.to_string()))?;
    let descriptor = kernel
        .builtin(&capability, None)
        .map_err(|error| invalid(error.to_string()))?
        .descriptor()
        .clone();
    let policy = Arc::new(PgSelectedToolPolicy {
        host: host.clone(),
        pool: pool.clone(),
        tool: binding.tool().uuid,
        capability: capability.clone(),
        effects: descriptor.effects,
        mounts: MountView::default(),
    });
    let policy = Arc::new(crate::public_recipe_population::RestrictedBootstrapPolicy {
        live: policy,
        denied,
    });
    let document = program.inputs().instruction().snapshot().revisions()[&binding.tool().uuid]
        .draft()
        .document();
    let expected = serde_json::from_value(document["implementation"]["identity"].clone())
        .map_err(|error| invalid(error.to_string()))?;
    kernel
        .builtin_with_policy(&capability, expected, policy)
        .map_err(|error| invalid(error.to_string()))
}

/// A private qualified parser handle, rather than a caller-selected Tool list,
/// determines the only permitted binding. This exposes no ordinary activation.
pub(crate) fn qualified_inventory_tools(
    pool: Arc<PgPool>,
    kernel: Arc<dyn MontyKernelSnapshot>,
    host: Arc<MontyTaskHost>,
    admission: Arc<PgMontyAdmission>,
    program: Arc<RetainedToolProgram>,
    qualification: &crate::validator_inventory_review::QualifiedSourceInventoryUsage,
) -> Result<Arc<dyn RetainedToolPort>, RebornBuildError> {
    qualification.require_program(&program)?;
    bootstrap_builtin_tools(pool, kernel, host, admission, program, false)
}

pub(crate) fn inventory_qualification_tools(
    pool: Arc<PgPool>,
    kernel: Arc<dyn MontyKernelSnapshot>,
    host: Arc<MontyTaskHost>,
    admission: Arc<PgMontyAdmission>,
    program: Arc<RetainedToolProgram>,
) -> Result<Arc<dyn RetainedToolPort>, RebornBuildError> {
    crate::validator_inventory_review::require_inventory_binding(&program)?;
    bootstrap_builtin_tools(pool, kernel, host, admission, program, false)
}

/// Bind the existing native Tool-port owner to a proven zero-Tool workflow.
/// This is not a general pure approval or a new dispatch implementation.
pub(crate) fn bootstrap_setup_tools(
    pool: Arc<PgPool>,
    kernel: Arc<dyn MontyKernelSnapshot>,
    host: Arc<MontyTaskHost>,
    admission: Arc<PgMontyAdmission>,
    program: Arc<RetainedToolProgram>,
) -> Result<Arc<dyn RetainedToolPort>, RebornBuildError> {
    if !program.bindings().is_empty() {
        return Err(invalid("setup workflow must remain model/Tool free"));
    }
    bootstrap_builtin_tools(pool, kernel, host, admission, program, false)
}

pub(crate) fn bootstrap_compiler_tools(
    pool: Arc<PgPool>,
    kernel: Arc<dyn MontyKernelSnapshot>,
    host: Arc<MontyTaskHost>,
    admission: Arc<PgMontyAdmission>,
    program: Arc<RetainedToolProgram>,
    denied: bool,
) -> Result<Arc<dyn RetainedToolPort>, RebornBuildError> {
    if program.bindings().len() != 5
        || program
            .bindings()
            .values()
            .filter(|binding| binding.capability_id() == "builtin.json")
            .count()
            != 4
        || program
            .bindings()
            .values()
            .filter(|binding| {
                binding.capability_id() == brassclaw_host_runtime::PREFIX_GENERATION_CAPABILITY_ID
            })
            .count()
            != 1
    {
        return Err(invalid("compiler bootstrap fixture bindings differ"));
    }
    bootstrap_builtin_tools(pool, kernel, host, admission, program, denied)
}

/// Resolve only within an already committed match and its original view.
/// Ambiguous or missing artifacts are corruption, never Default/No-Match.
pub(super) fn program_for_committed_match<'a>(
    programs: impl Iterator<Item = &'a InspectedRetainedProgram>,
    resolution: &IntentResolution,
) -> Result<Option<&'a InspectedRetainedProgram>, PortFailure> {
    let IntentResolution::Match {
        component_id,
        step_link,
        input_text,
        ..
    } = resolution
    else {
        return Ok(None);
    };
    let mut matching = programs.filter(|p| {
        let i = p.program().inputs().instruction();
        i.recipe().uuid == *component_id
            && i.variant().step_link == *step_link
            && i.variant().intent_examples.contains(input_text)
    });
    let selected = matching.next().ok_or_else(failure)?;
    if matching.next().is_some() {
        return Err(failure());
    }
    Ok(Some(selected))
}

#[async_trait]
impl MontyTaskCatalogue for TaskCatalogue {
    fn catalogue_reference(&self) -> Option<CatalogueReference> {
        Some(self.reference)
    }
    async fn refresh_command_qualification(&self) {
        if let Err(error) = self._package.refresh_active_discovery().await {
            tracing::warn!(%error, "MCP qualification refresh failed");
        }
    }
    async fn resolve_intent(&self, query: &str) -> Result<MontyIntentSelection, PortFailure> {
        // Matching was committed with capture, before any activation can change
        // physical routing. Child execution never looks up latest or rematches.
        if query != self.query {
            return Err(failure());
        }
        let resolution = self.resolution.as_ref().ok_or_else(failure)?;
        match resolution {
            IntentResolution::NoMatch => Ok(MontyIntentSelection::NoMatch),
            IntentResolution::Disambiguation { .. } => Ok(MontyIntentSelection::Disambiguation),
            IntentResolution::Match { input_text, .. } => {
                let inspected = program_for_committed_match(
                    std::iter::once(&self.reply)
                        .chain(self.incoming.iter())
                        .map(|p| p.inspected.as_ref()),
                    resolution,
                )?
                .ok_or_else(failure)?;
                let original = std::iter::once(&self.reply)
                    .chain(self.incoming.iter())
                    .find(|p| std::ptr::eq(p.inspected.as_ref(), inspected))
                    .ok_or_else(failure)?;
                let mut selected = copy_selection(original);
                selected.inputs = Some(
                    selected
                        .inspected
                        .program()
                        .inputs()
                        .bind_variant_example(input_text, query, &json!({}))
                        .map_err(|_| failure())?
                        .into(),
                );
                selected.normal_match = Some(Box::new(
                    crate::normal_match_evidence::NormalMatchEvidence::from_committed_match(
                        self.view.generation,
                        query,
                        resolution,
                        selected.inspected.program().inputs().instruction(),
                        selected.inputs.as_ref().ok_or_else(failure)?,
                    )
                    .ok_or_else(failure)?,
                ));
                Ok(MontyIntentSelection::Match(selected))
            }
        }
    }
    async fn resolve_named_recipe(&self, name: &str) -> Result<SelectedMontyRecipe, PortFailure> {
        // These exact artifacts and qualification owner were retained at task
        // start; no latest lookup or matching happens during a child/wait.
        match name {
            "host-post-reply" => Ok(copy_selection(&self.reply)),
            "host-save-history" => Ok(copy_selection(&self.history)),
            _ => Err(failure()),
        }
    }
}

struct SelectedTools {
    host: Arc<MontyTaskHost>,
    admission: Arc<PgMontyAdmission>,
    program: Arc<RetainedToolProgram>,
    runtimes: BTreeMap<String, Arc<RetainedFirstPartyCapability>>,
    kernel: Arc<dyn crate::monty_kernel::MontyKernelSnapshot>,
    pure_case: Option<crate::pure_case_execution::NativeCaseBinding>,
    credential_policies: BTreeMap<String, Arc<PgSelectedToolPolicy>>,
    credentials: crate::task_tool_credentials::CapturedToolCredentials,
    auth: Option<Arc<crate::native_tool_auth::NativeToolAuthOwner>>,
    mounts: MountView,
    // A lost answer commit retains the actual result; it cannot justify replay.
    answers: native_answers::NativeToolAnswers,
    model_responses: Option<Arc<dyn RecipeModelResponseStore>>,
}

impl SelectedTools {
    fn runtime_for_invocation(
        &self,
        step: &str,
        original: &Arc<RetainedFirstPartyCapability>,
        scope: &brassclaw_host_api::ResourceScope,
        invocation: &RetainedToolInvocation<'_>,
    ) -> Result<Arc<RetainedFirstPartyCapability>, AgentLoopDriverError> {
        if original.descriptor().id.as_str() == brassclaw_host_runtime::PURE_CASE_CAPABILITY_ID {
            let case = self.pure_case.as_ref().ok_or_else(failed)?;
            let operation = case
                .operation
                .bind(invocation, scope)
                .map_err(|_| failed())?;
            let runtime = self
                .kernel
                .pure_case_with_policy(
                    original.native_identity().ok_or_else(failed)?,
                    scope,
                    operation,
                    case.policy.clone(),
                )
                .map_err(|_| failed())?;
            if runtime.native_identity() != original.native_identity()
                || runtime.descriptor() != original.descriptor()
            {
                return Err(failed());
            }
            return Ok(Arc::new(runtime));
        }
        if original.descriptor().runtime_credentials.is_empty() {
            return Ok(original.clone());
        }
        let policy = self
            .credential_policies
            .get(step)
            .ok_or_else(failed)?
            .clone();
        let services = self.credentials.bind_invocation(&self.host, scope)?;
        let bound = self
            .kernel
            .builtin_with_credential_sources(
                &original.descriptor().id,
                original.native_identity().ok_or_else(failed)?,
                policy,
                services,
            )
            .map_err(|_| failed())?;
        if bound.native_identity() != original.native_identity()
            || bound.descriptor() != original.descriptor()
        {
            return Err(failed());
        }
        Ok(Arc::new(bound))
    }
}
#[async_trait]
impl RetainedToolPort for SelectedTools {
    fn has_uncommitted_native_results(&self) -> bool {
        self.answers.has_pending()
            || self
                .pure_case
                .as_ref()
                .is_some_and(|case| case.operation.has_uncommitted_evidence())
            || self
                .model_responses
                .as_ref()
                .is_some_and(|owner| owner.has_uncommitted_results())
    }

    async fn reconcile_received_native_results(
        &self,
    ) -> Result<(), brassclaw_engine::executor::retained_recipe::NativeResultReconciliationError>
    {
        let case = if let Some(case) = &self.pure_case {
            case.operation.reconcile_evidence().await
        } else {
            Ok(())
        };
        // Both owners retain independent originals. A still-fenced case must
        // not prevent acknowledgement of an already received native answer;
        // neither reconciliation operation dispatches or resumes execution.
        let answers = self
            .answers
            .reconcile(self.model_responses.as_deref(), &self.host)
            .await;
        case.and(answers)
    }

    async fn dispatch(
        &self,
        invocation: RetainedToolInvocation<'_>,
        binding: &RetainedToolBinding,
        arguments: Value,
    ) -> PortAnswer {
        let error = || PortAnswer::TerminalError {
            reason_kind: "retained_tool_failed".into(),
        };
        if self.answers.has_pending() {
            return error();
        }
        let Some(selected) = self.program.bindings().get(invocation.step_id()) else {
            return error();
        };
        let Some(runtime) = self.runtimes.get(invocation.step_id()) else {
            return error();
        };
        if selected.tool() != binding.tool()
            || selected.python() != binding.python()
            || runtime.descriptor().id.as_str() != binding.capability_id()
        {
            return error();
        }
        let context = self.host.work_context();
        let Some(actor) = context.actor.as_ref() else {
            return error();
        };
        let mut execution = match ExecutionContext::local_default(
            actor.user_id.clone(),
            ExtensionId::new("monty-recipe").expect("static identity"),
            RuntimeKind::FirstParty,
            TrustClass::FirstParty,
            CapabilitySet::default(),
            self.mounts.clone(),
        ) {
            Ok(value) => value,
            Err(_) => return error(),
        };
        execution.tenant_id = context.tenant_id.clone();
        execution.agent_id = context.agent_id.clone();
        execution.project_id = context.project_id.clone();
        execution.thread_id = self.host.run_context().map(|chat| chat.thread_id.clone());
        execution.resource_scope.tenant_id = execution.tenant_id.clone();
        execution.resource_scope.agent_id = execution.agent_id.clone();
        execution.resource_scope.project_id = execution.project_id.clone();
        execution.resource_scope.thread_id = execution.thread_id.clone();
        let record = match self
            .admission
            .begin_tool_invocation(
                execution.invocation_id,
                &self.program,
                invocation.step_id(),
                &arguments,
                invocation.data_limits(),
            )
            .await
        {
            Ok(record) => record,
            Err(_) => return error(),
        };
        // Retain the original private journal handle before native execution,
        // not merely a serialized summary after its result has arrived.
        let received =
            match self
                .answers
                .retain(invocation.step_id(), binding.capability_id(), record)
            {
                Ok(received) => received,
                Err(_) => return error(),
            };
        // Bind the captured family to this already journalled ORIGINAL native
        // invocation. A failed binding is retained as its answer; it cannot
        // abandon custody or cause a replacement dispatch/selection.
        // Metadata-only preflight precedes resource/secret preparation. The
        // original port future and invocation stay live across this wait; the
        // actual kernel invocation below is still made at most once.
        let authentication = match self
            .credentials
            .missing_for_invocation(&self.host, &execution.resource_scope, runtime.descriptor())
            .await
        {
            Err(_) => Err(error()),
            Ok(missing) if missing.is_empty() => Ok(()),
            Ok(missing) => {
                let result = match &self.auth {
                    Some(auth) => {
                        auth.authenticate(
                            &self.host,
                            &execution.resource_scope,
                            &self.credentials,
                            &missing,
                        )
                        .await
                    }
                    None => Err(failed()),
                };
                result.map_err(|_| PortAnswer::TerminalError {
                    reason_kind: "retained_tool_auth_required".into(),
                })
            }
        };
        let native = match authentication {
            Err(answer) => Err(answer),
            Ok(()) => self
                .runtime_for_invocation(
                    invocation.step_id(),
                    runtime,
                    &execution.resource_scope,
                    &invocation,
                )
                .map_err(|_| error())
                .and_then(|runtime| {
                    let observed =
                        brassclaw_host_api::checked_timestamp_from_system_time(SystemTime::now())
                            .ok_or_else(error)?;
                    Ok((runtime, observed))
                }),
        };
        let answer = match native {
            Err(answer) => answer,
            Ok((runtime, evaluated_at)) => {
                // A human wait does not preserve old trust freshness. The real
                // kernel still checks current policy and all dispatch limits.
                let trust = TrustDecision {
                    effective_trust: EffectiveTrustClass::user_trusted(),
                    authority_ceiling: AuthorityCeiling {
                        allowed_effects: runtime.descriptor().effects.clone(),
                        max_resource_ceiling: None,
                    },
                    provenance: TrustProvenance::AdminConfig,
                    evaluated_at,
                };
                match self
                    .host
                    .invoke_retained_tool(
                        &runtime,
                        RuntimeCapabilityRequest::new(
                            execution,
                            runtime.descriptor().id.clone(),
                            ResourceEstimate::default(),
                            arguments,
                            trust,
                        ),
                    )
                    .await
                {
                    Ok(outcome) => native_answers::answer(outcome),
                    Err(host_error) => {
                        if binding.capability_id()
                            == brassclaw_host_runtime::PURE_CASE_CAPABILITY_ID
                            && let Some(case) = &self.pure_case
                        {
                            case.operation.dispatch_host_failure(host_error).await;
                        }
                        // A fenced call may already have a real kernel outcome.
                        // Transfer that exact original to this invocation's journal,
                        // never replace it with the generic cancellation response.
                        // The cancelled Recipe still receives no successful answer.
                        match received.acknowledge_withheld(&self.host).await {
                            Ok(true) => return error(),
                            Ok(false) => {}
                            Err(_) => {
                                return PortAnswer::TerminalError {
                                    reason_kind: "tool_answer_persistence_failed".into(),
                                };
                            }
                        }
                        error()
                    }
                }
            }
        };
        let answer = match received.receive(answer) {
            Ok(answer) => answer,
            Err(_) => return error(),
        };
        if binding.capability_id() == brassclaw_host_runtime::PURE_CASE_CAPABILITY_ID
            && !matches!(&answer, PortAnswer::Return { .. })
            && let Some(case) = &self.pure_case
        {
            case.operation
                .dispatch_failure("kernel_result", serde_json::json!({"answer":&answer}))
                .await;
        }
        match received.acknowledge().await {
            Ok(()) => answer,
            Err(_) => {
                if binding.capability_id() == brassclaw_host_runtime::PURE_CASE_CAPABILITY_ID
                    && let Some(case) = &self.pure_case
                {
                    case.operation.dispatch_failure("answer_ack",serde_json::json!({"kind":"original_native_answer_acknowledgement_failed",
                        "answer":&answer})).await;
                }
                PortAnswer::TerminalError {
                    reason_kind: "tool_answer_persistence_failed".into(),
                }
            }
        }
    }
}

/// Injected after `GlobalMontyDriver` is constructed; carries a non-owning driver
/// attachment for original discovery. Controlled legacy Q1 tests additionally
/// retain the actual pool/policy/custody; production does not expose that executor.
/// The runtime owns the driver lifetime; an expired attachment is unavailable.
/// Set exactly once via `bind_validator_service`; never replaced.
#[derive(Clone)]
pub(crate) struct ValidatorServiceBridge {
    pub(crate) driver: std::sync::Arc<crate::validator_task_driver::ValidatorTaskDriver>,
    #[cfg(test)]
    pub(crate) pool: std::sync::Arc<brassclaw_pg::PgPool>,
    // The historical retained Q1 executor is test-only. It still consumes the
    // real catalogue's acknowledged policy/custody, never a compatibility default.
    #[cfg(test)]
    pub(crate) resource_store_settings: Arc<dyn brassclaw_resources::PgResourceStoreSettingsSource>,
    #[cfg(test)]
    pub(crate) confirmation_io: Arc<crate::review_work_confirmation::ConfirmationIo>,
}
