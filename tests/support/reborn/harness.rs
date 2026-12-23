//! Reborn binary-E2E harness.
//!
//! This harness drives the product caller path used by the #3702 validation
//! ports:
//!
//! inbound bytes -> ProductAdapter -> DefaultProductWorkflow ->
//! DefaultInboundTurnService -> DefaultTurnCoordinator -> TurnRunnerWorker ->
//! Reborn planned agent loop -> model/capability/transcript evidence.
//!
//! Documented test-support substitutions:
//! - the model gateway is scripted trace replay;
//! - the capability port is a local recording echo/approval port;
//! - external internet, delivery, and OAuth are not exercised by this harness.
//!
//! These are historical planned-loop substrate/parity fixtures. Production
//! global Monty acceptance uses the real worker/native PostgreSQL caller tests
//! in brassclaw_reborn_composition and tests/monty_control.

#![allow(dead_code)] // Shared by staged Reborn binary-E2E validation ports.
#![allow(unreachable_pub)] // Integration test support — items pub for use across test modules.

use std::{
    collections::{HashSet, VecDeque},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use async_trait::async_trait;
use brassclaw_authorization::{GrantAuthorizer, TrustAwareCapabilityDispatchAuthorizer};
use brassclaw_extensions::ExtensionRegistry;
use brassclaw_filesystem::{
    BackendCapabilities, BackendId, BackendKind, CompositeRootFilesystem, ContentKind,
    InMemoryBackend, IndexPolicy, LocalFilesystem, MountDescriptor, PostgresRootFilesystem,
    RootFilesystem, ScopedFilesystem, StorageClass,
};
use brassclaw_host_api::{
    AgentId, CapabilityDescriptor, CapabilityGrant, CapabilityGrantId, CapabilityId, CapabilitySet,
    CredentialStageError, Decision, EffectKind, ExecutionContext, ExtensionId, GrantConstraints,
    HostPath, MountAlias, MountGrant, MountPermissions, MountView, NetworkPolicy, NetworkScheme,
    NetworkTargetPattern, Obligation, Obligations, PackageId, Principal, ProjectId,
    ResourceEstimate, ResourceScope, RuntimeCredentialAccountProviderId, RuntimeHttpEgress,
    RuntimeHttpEgressError, RuntimeHttpEgressRequest, RuntimeHttpEgressResponse, RuntimeKind,
    SecretHandle, TenantId, ThreadId, TrustClass, UserId, VirtualPath,
};
use brassclaw_host_runtime::{
    APPLY_PATCH_CAPABILITY_ID, BUILTIN_FIRST_PARTY_PROVIDER, COMPONENT_DB_CAPABILITY_ID,
    CapabilitySurfacePolicy, CapabilitySurfaceVersion as HostRuntimeCapabilitySurfaceVersion,
    ECHO_CAPABILITY_ID, GLOB_CAPABILITY_ID, GREP_CAPABILITY_ID, HTTP_CAPABILITY_ID,
    HTTP_SAVE_CAPABILITY_ID, HostRuntime, HostRuntimeServices, JSON_CAPABILITY_ID,
    LIST_DIR_CAPABILITY_ID, MEMORY_READ_CAPABILITY_ID, MEMORY_SEARCH_CAPABILITY_ID,
    MEMORY_TREE_CAPABILITY_ID, MEMORY_WRITE_CAPABILITY_ID, READ_FILE_CAPABILITY_ID,
    RuntimeCredentialAccessSecret, RuntimeCredentialAccountRequest,
    RuntimeCredentialAccountResolver, SHELL_CAPABILITY_ID, SPAWN_SUBAGENT_CAPABILITY_ID,
    SurfaceKind, TIME_CAPABILITY_ID, TRIGGER_CREATE_CAPABILITY_ID, TRIGGER_GET_CAPABILITY_ID,
    TRIGGER_LIST_CAPABILITY_ID, TRIGGER_REMOVE_CAPABILITY_ID, TRIGGER_RUN_HISTORY_CAPABILITY_ID,
    TRIGGER_SET_STATE_CAPABILITY_ID, TRIGGER_UPDATE_CAPABILITY_ID, WRITE_FILE_CAPABILITY_ID,
    builtin_first_party_handlers, builtin_first_party_package,
};
use brassclaw_loop_support::{
    CapabilityAllowSet, CapabilityResolveError, CapabilityResultWrite,
    CapabilitySurfaceProfileResolver, DEFAULT_SPAWN_SUBAGENT_CAPABILITY_ID,
    HostIdentityContextBuildError, HostIdentityContextCandidate, HostIdentityContextSource,
    HostManagedModelRequest, HostRuntimeLoopCapabilityPortFactory, JsonSpawnSubagentInputCodec,
    LoopCapabilityPortFactory, LoopCapabilityResultWriter,
};
use brassclaw_network::{
    NetworkHttpEgress, NetworkHttpError, NetworkHttpRequest, NetworkHttpResponse, NetworkUsage,
    PolicyNetworkHttpEgress, ReqwestNetworkTransport,
};
use brassclaw_product_adapters::{
    ProductInboundAck, ProductInboundEnvelope, ProductInboundPayload, ProductTriggerReason,
    ProductWorkflow,
};
use brassclaw_product_workflow::{
    ConversationBindingService, DefaultInboundTurnService, DefaultProductWorkflow,
    IdempotencyLedger, InboundTurnService, ProductConversationRouteKind, ResolveBindingRequest,
    ResolvedBinding,
};
use brassclaw_reborn::subagent::{
    flavors::StaticSubagentDefinitionResolver, gate_resolution::BoundedSubagentGateResolutionStore,
    goal_store::InMemoryBoundedSubagentGoalStore,
};
use brassclaw_reborn::{
    app_loop_family::build_loop_family_registry,
    loop_exit_applier::{
        BlockedEvidenceRequest, CompletionEvidenceRequest, FailureEvidenceRequest,
        FinalCheckpointEvidenceRequest, LoopExitEvidencePort, ThreadCheckpointLoopExitEvidencePort,
    },
    planned_driver_factory::{
        SUBAGENT_PLANNED_DRIVER_ID, default_planned_driver, subagent_planned_driver,
    },
    runtime::{
        DefaultPlannedRuntimeConfig, DefaultPlannedRuntimeParts, RebornRuntimeLoopComposition,
        build_default_planned_runtime,
    },
    turn_runner::{TurnRunnerWakeSender, TurnRunnerWorker, TurnRunnerWorkerConfig},
};
use brassclaw_reborn_composition::{
    ProductLiveCapabilityIo, ProductLiveVisibleCapabilityRequestConfig, RebornBuildInput,
    build_reborn_services, visible_capability_request_for_run,
};
use brassclaw_resources::InMemoryResourceGovernor;
use brassclaw_secrets::{
    InMemorySecretStore, SecretLease, SecretLeaseId, SecretMaterial, SecretMetadata, SecretStore,
    SecretStoreError,
};
use brassclaw_threads::{
    PgSessionThreadService, SessionThreadService, ThreadHistoryRequest, ThreadMessageRecord,
    ThreadScope,
};
use brassclaw_trust::{AdminConfig, AdminEntry, HostTrustAssignment, HostTrustPolicy};
use brassclaw_trust::{EffectiveTrustClass, TrustDecision};
use brassclaw_turns::{
    AgentLoopDriverResumeRequest, CancelRunRequest, GateRef, GetLoopCheckpointRequest,
    GetRunStateRequest, IdempotencyKey, InMemoryCheckpointStateStore, LoopBlockedKind,
    LoopCheckpointKind, LoopCheckpointStore, LoopExit, LoopGateRef, LoopResultRef,
    PgTurnStateStore, ReplyTargetBindingRef, ResumeTurnRequest, SanitizedCancelReason,
    SourceBindingRef, TurnActor, TurnCoordinator, TurnError, TurnRunId, TurnRunRecord,
    TurnRunState, TurnScope, TurnSpawnTreeStateStore, TurnStateStore, TurnStatus,
    run_profile::{
        AgentLoopDriver, AgentLoopDriverError, AgentLoopDriverRunRequest, AgentLoopHostError,
        AgentLoopHostErrorKind, CapabilityBatchInvocation, CapabilityBatchOutcome,
        CapabilityCallCandidate, CapabilityDescriptorView, CapabilityInputRef,
        CapabilityInvocation, CapabilityOutcome, CapabilityResultMessage, CapabilitySurfaceVersion,
        ConcurrencyHint, LoopCapabilityPort, LoopHostMilestone, LoopHostMilestoneKind,
        LoopHostMilestoneSink, LoopRunContext, MontyTaskAttempt, MontyTaskHandoff,
        MontyTurnDriverPort, ParentLoopOutput, PromptMode, ProviderToolCall,
        ProviderToolCallReplay, ProviderToolDefinition, VisibleCapabilityRequest,
        VisibleCapabilitySurface,
    },
};
use serde_json::json;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

use super::{
    config::WaitConfig,
    github as github_support,
    model_replay::RebornTraceReplayModelGateway,
    product_workflow::{RebornProductWorkflowHarness, resource_scope},
    session_thread::RebornThreadHarness,
    test_adapter::{RebornTestIngress, RebornTestProductAdapter},
};

pub type HarnessWaitConfig = WaitConfig;

/// Keep dispatcher stage diagnostics scoped to one synthetic fixture test.
/// The adapter target logs stages and classified failures, never raw inputs.
pub fn trace_fixture_runtime_dispatch() -> tracing::subscriber::DefaultGuard {
    let filter = tracing_subscriber::EnvFilter::new(
        "warn,brassclaw_host_runtime::services::runtime_adapters=debug",
    );
    tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_test_writer()
            .finish(),
    )
}

/// [`MontyTurnDriverPort`] for the test harness.
///
/// The pre-C.6-slice-5 driver_registry turn-dispatch path was retired (C.6 slice
/// 5); the turn runner now exclusively calls `MontyTurnDriverPort::drive_turn`.
///
/// Routes each turn to the correct `PlannedDriver` variant based on the
/// `resolved_run_profile.loop_driver.id`:
///
/// - `reborn:planned-default` → main conversation driver
/// - `reborn:planned-subagent` → child (subagent) driver
///
/// Within each variant, run vs resume is determined by inspecting the persisted
/// `TurnRunState.checkpoint_id`:
///
/// - `None` → fresh turn → `AgentLoopDriver::run`
/// - `Some(id)` → resumed after approval/dependent-run block →
///   `AgentLoopDriver::resume` with the real checkpoint id so the driver can
///   reload the `BeforeBlock` state it stored during the initial run.
///
/// The harness binds only the chat transcript admission participant. It has no
/// private-original reconciliation owner or private Work executor. Both private
/// entry points fail explicitly, even if private records appear in the shared
/// test database; neither may acknowledge or settle those records.
struct LegacyPlannedDriverFixture {
    default_driver: Arc<dyn AgentLoopDriver>,
    subagent_driver: Arc<dyn AgentLoopDriver>,
    turn_state: Arc<dyn TurnStateStore>,
    driving: Mutex<HashSet<MontyTaskAttempt>>,
}

struct LegacyDriveGuard<'a> {
    driving: &'a Mutex<HashSet<MontyTaskAttempt>>,
    attempt: MontyTaskAttempt,
}

impl Drop for LegacyDriveGuard<'_> {
    fn drop(&mut self) {
        self.driving
            .lock()
            .expect("fixture attempts")
            .remove(&self.attempt);
    }
}

impl LegacyPlannedDriverFixture {
    fn new(
        turn_state: Arc<dyn TurnStateStore>,
    ) -> Result<Arc<Self>, Box<dyn std::error::Error + Send + Sync>> {
        // This historical filesystem fixture bypasses the production DB boot.
        // Load the identical first-party seed, rather than leaving the required
        // process-local prompt uninitialised or inventing a fixture prompt.
        brassclaw_reborn::loop_driver_host::init_compaction_summarizer(
            include_str!(
                "../../../crates/brassclaw_loop_support/prompts/compaction_summarizer_fresh.md"
            )
            .to_owned(),
        );
        brassclaw_loop_support::init_failure_explanation_prompt(
            include_str!("../../../crates/brassclaw_loop_support/prompts/failure_explanation.md")
                .to_owned(),
        );
        brassclaw_reborn::subagent::directions::init_directions(
            include_str!("../../../crates/brassclaw_reborn/src/subagent/directions/general.md")
                .to_owned(),
            include_str!("../../../crates/brassclaw_reborn/src/subagent/directions/researcher.md")
                .to_owned(),
            include_str!("../../../crates/brassclaw_reborn/src/subagent/directions/explorer.md")
                .to_owned(),
            include_str!("../../../crates/brassclaw_reborn/src/subagent/directions/coder.md")
                .to_owned(),
        );
        let family_registry = build_loop_family_registry()?;
        let default_build = default_planned_driver(Arc::clone(&family_registry))?;
        let subagent_build = subagent_planned_driver(family_registry)?;
        Ok(Arc::new(Self {
            default_driver: default_build.driver,
            subagent_driver: subagent_build.driver,
            turn_state,
            driving: Mutex::new(HashSet::new()),
        }))
    }

    fn driver_for(
        &self,
        request: &AgentLoopDriverRunRequest,
    ) -> Result<&Arc<dyn AgentLoopDriver>, AgentLoopDriverError> {
        let id = request.resolved_run_profile.loop_driver.id.as_str();
        if id == SUBAGENT_PLANNED_DRIVER_ID {
            Ok(&self.subagent_driver)
        } else {
            // Covers reborn:planned-default and any unrecognised ID — the
            // driver's own validate_run_request will reject mismatches.
            Ok(&self.default_driver)
        }
    }
}

#[async_trait]
impl MontyTurnDriverPort for LegacyPlannedDriverFixture {
    async fn reconcile_private_originals(&self) -> Result<(), AgentLoopDriverError> {
        Err(AgentLoopDriverError::Unavailable {
            reason: "legacy chat fixture has no private original owner".into(),
        })
    }

    async fn drive_private(
        &self,
        _claimed: Arc<brassclaw_turns::private_work::ClaimedPrivateWork>,
    ) -> Result<(), AgentLoopDriverError> {
        Err(AgentLoopDriverError::Unavailable {
            reason: "legacy chat fixture cannot execute private Work".into(),
        })
    }

    async fn drive_turn(
        &self,
        handoff: MontyTaskHandoff,
    ) -> Result<LoopExit, AgentLoopDriverError> {
        let (request, attempt, host) = handoff.into_parts();
        if !self
            .driving
            .lock()
            .expect("fixture attempts")
            .insert(attempt)
        {
            return Err(AgentLoopDriverError::InvalidRequest {
                reason: "fixture attempt is already driving".into(),
            });
        }
        let _guard = LegacyDriveGuard {
            driving: &self.driving,
            attempt,
        };
        let driver = self.driver_for(&request)?;
        // Determine run vs resume by inspecting the persisted run state.
        // A resumed run carries a checkpoint_id set when it was blocked;
        // a fresh run has checkpoint_id = None.
        let run_context = host.run_context();
        let run_state = self
            .turn_state
            .get_run_state(GetRunStateRequest {
                scope: run_context.scope.clone(),
                run_id: request.run_id,
            })
            .await
            .map_err(|e| AgentLoopDriverError::Unavailable {
                reason: format!("harness: could not fetch run state: {e}"),
            })?;

        if let Some(checkpoint_id) = run_state.checkpoint_id {
            driver
                .resume(
                    AgentLoopDriverResumeRequest {
                        turn_id: request.turn_id,
                        run_id: request.run_id,
                        checkpoint_id,
                        resolved_run_profile: request.resolved_run_profile,
                    },
                    host.as_ref(),
                )
                .await
        } else {
            driver.run(request, host.as_ref()).await
        }
    }

    async fn stop_attempt(&self, attempt: MontyTaskAttempt) -> Result<(), AgentLoopDriverError> {
        // This fixture owns execution in drive_turn's future and creates no
        // separate service. The runner drops that future before this call;
        // the guard proves the addressed execution ended before acknowledging.
        if self
            .driving
            .lock()
            .expect("fixture attempts")
            .contains(&attempt)
        {
            return Err(AgentLoopDriverError::Unavailable {
                reason: "fixture attempt is still driving".into(),
            });
        }
        Ok(())
    }
}

const TEST_CAPABILITY_ID: &str = "test.echo";
const TEST_CAPABILITY_SURFACE_VERSION: &str = "trace_replay_v1";
const SUBAGENT_ALLOWED_TEST_TOOL_NAME: &str = "test_read_file";

type HarnessResult<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
type HarnessCapabilityParts = (
    Arc<dyn LoopCapabilityPortFactory>,
    Arc<dyn CapabilitySurfaceProfileResolver>,
    Arc<dyn brassclaw_loop_support::LoopCapabilityInputResolver>,
    Arc<dyn LoopCapabilityResultWriter>,
    HarnessCapabilityRecorder,
);

pub struct RebornBinaryE2EHarness {
    ingress: RebornTestIngress,
    workflow: DefaultProductWorkflow,
    external_conversation_id: String,
    binding: ResolvedBinding,
    thread_scope: ThreadScope,
    turn_scope: TurnScope,
    turn_store: Arc<PgTurnStateStore>,
    coordinator: Arc<dyn TurnCoordinator>,
    _product_harness: RebornProductWorkflowHarness<PostgresRootFilesystem>,
    thread_harness: RebornThreadHarness,
    model_gateway: RebornTraceReplayModelGateway,
    capability_recorder: HarnessCapabilityRecorder,
    milestone_sink: Arc<brassclaw_turns::run_profile::InMemoryLoopHostMilestoneSink>,
    worker: Arc<TurnRunnerWorker>,
    cancel: CancellationToken,
    worker_tasks: Vec<JoinHandle<()>>,
    _storage: RebornHarnessSharedStorage,
    _wake_sender: TurnRunnerWakeSender,
}

pub struct SubmittedTurn {
    pub ack: ProductInboundAck,
    pub run_id: TurnRunId,
    pub thread_id: ThreadId,
    pub thread_scope: ThreadScope,
    pub scope: TurnScope,
    pub actor: TurnActor,
}

/// Durable record storage for these legacy pipeline parity fixtures. Local
/// byte files remain available to file Tools, but cannot emulate version CAS.
#[derive(Clone)]
pub struct RebornHarnessSharedStorage {
    product_backend: Arc<PostgresRootFilesystem>,
    product_root: Arc<tempfile::TempDir>,
    database: Arc<super::native_pg::NativePostgres>,
}

impl RebornHarnessSharedStorage {
    pub async fn new() -> HarnessResult<Self> {
        let database = Arc::new(super::native_pg::NativePostgres::start().await);
        let backend = Arc::new(PostgresRootFilesystem::new(database.pool.as_ref().clone()));
        backend.run_migrations().await?;
        Ok(Self {
            product_backend: backend,
            product_root: Arc::new(tempfile::tempdir()?),
            database,
        })
    }
}

#[derive(Debug, Clone)]
pub struct RecordedCapabilityResult {
    pub capability_id: CapabilityId,
    pub output: serde_json::Value,
}

enum HarnessCapabilityMode {
    Recording(RecordingTestCapabilityPort),
    HostRuntime(Arc<HostRuntimeCapabilityHarness>),
}

#[derive(Clone)]
enum HarnessCapabilityRecorder {
    Recording(Arc<RecordingTestCapabilityPort>),
    HostRuntime(Arc<HostRuntimeCapabilityHarness>),
}

impl HarnessCapabilityRecorder {
    fn invocations(&self) -> Vec<CapabilityInvocation> {
        match self {
            Self::Recording(port) => port.invocations(),
            Self::HostRuntime(harness) => harness.invocations(),
        }
    }

    fn workspace_file_path(&self, relative: &str) -> Option<PathBuf> {
        match self {
            Self::Recording(_) => None,
            Self::HostRuntime(harness) => Some(harness.workspace_file_path(relative)),
        }
    }

    fn capability_results(&self) -> Vec<RecordedCapabilityResult> {
        match self {
            Self::Recording(_) => Vec::new(),
            Self::HostRuntime(harness) => harness.capability_results(),
        }
    }

    fn runtime_http_requests(&self) -> Vec<RuntimeHttpEgressRequest> {
        match self {
            Self::Recording(_) => Vec::new(),
            Self::HostRuntime(harness) => harness.runtime_http_requests(),
        }
    }

    fn network_http_requests(&self) -> Vec<NetworkHttpRequest> {
        match self {
            Self::Recording(_) => Vec::new(),
            Self::HostRuntime(harness) => harness.network_http_requests(),
        }
    }
}

impl RebornBinaryE2EHarness {
    pub async fn reply_only(
        conversation_id: &str,
        reply: impl Into<String>,
    ) -> HarnessResult<Self> {
        Self::with_model_gateway(
            conversation_id,
            RebornTraceReplayModelGateway::with_responses([
                brassclaw_loop_support::HostManagedModelResponse::assistant_reply(reply),
            ]),
            RecordingTestCapabilityPort::echo(),
        )
        .await
    }

    pub async fn with_model_gateway(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        capability_port: RecordingTestCapabilityPort,
    ) -> HarnessResult<Self> {
        Self::with_model_gateway_options(conversation_id, model_gateway, capability_port, false)
            .await
    }

    pub async fn with_model_gateway_unscoped_worker(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        capability_port: RecordingTestCapabilityPort,
    ) -> HarnessResult<Self> {
        Self::with_model_gateway_options_and_worker_scope(
            conversation_id,
            model_gateway,
            capability_port,
            false,
            false,
        )
        .await
    }

    pub async fn with_harness_blocked_evidence_unscoped_worker(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        capability_port: RecordingTestCapabilityPort,
        shared_storage: RebornHarnessSharedStorage,
    ) -> HarnessResult<Self> {
        // Native database capacity, process startup and migrations are prepared
        // by the caller before charging the bounded harness/turn wait.
        Self::with_model_gateway_capability_mode_identity_source_trigger_worker_scope_storage_and_adapter(
            conversation_id,
            model_gateway,
            HarnessCapabilityMode::Recording(capability_port),
            true,
            false,
            ProductTriggerReason::DirectChat,
            Arc::new(EmptyIdentityContextSource),
            product_scope(),
            Some(shared_storage),
            "reborn-test",
            "install-1",
            "alice",
        )
        .await
    }

    pub async fn with_model_gateway_scope_shared_storage_unscoped_worker(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        capability_port: RecordingTestCapabilityPort,
        scope: ResourceScope,
        shared_storage: RebornHarnessSharedStorage,
    ) -> HarnessResult<Self> {
        Self::with_model_gateway_scope_identity_source_trigger_installation_shared_storage_unscoped_worker(
            conversation_id,
            model_gateway,
            capability_port,
            scope,
            Arc::new(EmptyIdentityContextSource),
            ProductTriggerReason::DirectChat,
            "reborn-test",
            "install-1",
            "alice",
            shared_storage,
        )
        .await
    }

    pub async fn with_model_gateway_scope_installation_shared_storage_unscoped_worker(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        capability_port: RecordingTestCapabilityPort,
        scope: ResourceScope,
        adapter_id: &str,
        installation_id: &str,
        shared_storage: RebornHarnessSharedStorage,
    ) -> HarnessResult<Self> {
        Self::with_model_gateway_scope_initial_actor_installation_shared_storage_unscoped_worker(
            conversation_id,
            "alice",
            model_gateway,
            capability_port,
            scope,
            adapter_id,
            installation_id,
            shared_storage,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn with_model_gateway_scope_initial_actor_installation_shared_storage_unscoped_worker(
        conversation_id: &str,
        initial_actor_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        capability_port: RecordingTestCapabilityPort,
        scope: ResourceScope,
        adapter_id: &str,
        installation_id: &str,
        shared_storage: RebornHarnessSharedStorage,
    ) -> HarnessResult<Self> {
        Self::with_model_gateway_scope_identity_source_trigger_installation_shared_storage_unscoped_worker(
            conversation_id,
            model_gateway,
            capability_port,
            scope,
            Arc::new(EmptyIdentityContextSource),
            ProductTriggerReason::DirectChat,
            adapter_id,
            installation_id,
            initial_actor_id,
            shared_storage,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn with_model_gateway_scope_identity_source_trigger_installation_shared_storage_unscoped_worker(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        capability_port: RecordingTestCapabilityPort,
        scope: ResourceScope,
        identity_context_source: Arc<dyn HostIdentityContextSource>,
        initial_trigger: ProductTriggerReason,
        adapter_id: &str,
        installation_id: &str,
        initial_actor_id: &str,
        shared_storage: RebornHarnessSharedStorage,
    ) -> HarnessResult<Self> {
        Self::with_model_gateway_capability_mode_identity_source_trigger_worker_scope_storage_and_adapter(
            conversation_id,
            model_gateway,
            HarnessCapabilityMode::Recording(capability_port),
            false,
            false,
            initial_trigger,
            identity_context_source,
            scope,
            Some(shared_storage),
            adapter_id,
            installation_id,
            initial_actor_id,
        )
        .await
    }

    pub async fn with_model_gateway_identity_source_unscoped_worker(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        capability_port: RecordingTestCapabilityPort,
        identity_context_source: Arc<dyn HostIdentityContextSource>,
    ) -> HarnessResult<Self> {
        Self::with_model_gateway_options_identity_source_trigger_and_worker_scope(
            conversation_id,
            model_gateway,
            capability_port,
            false,
            false,
            ProductTriggerReason::DirectChat,
            identity_context_source,
        )
        .await
    }

    pub async fn with_model_gateway_identity_source_unscoped_shared_worker(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        capability_port: RecordingTestCapabilityPort,
        identity_context_source: Arc<dyn HostIdentityContextSource>,
    ) -> HarnessResult<Self> {
        Self::with_model_gateway_options_identity_source_trigger_and_worker_scope(
            conversation_id,
            model_gateway,
            capability_port,
            false,
            false,
            ProductTriggerReason::BotMention,
            identity_context_source,
        )
        .await
    }

    pub async fn with_host_runtime_file_capabilities(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
    ) -> HarnessResult<Self> {
        let host_runtime = Arc::new(HostRuntimeCapabilityHarness::file_tools().await?);
        Self::with_model_gateway_capability_mode(
            conversation_id,
            model_gateway,
            HarnessCapabilityMode::HostRuntime(host_runtime),
            false,
        )
        .await
    }

    pub async fn with_host_runtime_write_only(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
    ) -> HarnessResult<Self> {
        let host_runtime = Arc::new(HostRuntimeCapabilityHarness::write_only().await?);
        Self::with_model_gateway_capability_mode(
            conversation_id,
            model_gateway,
            HarnessCapabilityMode::HostRuntime(host_runtime),
            false,
        )
        .await
    }

    pub async fn with_host_runtime_coding_read_capabilities(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
    ) -> HarnessResult<Self> {
        let host_runtime = Arc::new(HostRuntimeCapabilityHarness::coding_read_tools().await?);
        Self::with_model_gateway_capability_mode(
            conversation_id,
            model_gateway,
            HarnessCapabilityMode::HostRuntime(host_runtime),
            false,
        )
        .await
    }

    pub async fn with_host_runtime_core_builtin_capabilities(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
    ) -> HarnessResult<Self> {
        let host_runtime = Arc::new(HostRuntimeCapabilityHarness::core_builtin_tools().await?);
        Self::with_model_gateway_capability_mode(
            conversation_id,
            model_gateway,
            HarnessCapabilityMode::HostRuntime(host_runtime),
            false,
        )
        .await
    }

    pub async fn with_host_runtime_process_capabilities(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
    ) -> HarnessResult<Self> {
        let host_runtime = Arc::new(HostRuntimeCapabilityHarness::process_tools().await?);
        Self::with_model_gateway_capability_mode(
            conversation_id,
            model_gateway,
            HarnessCapabilityMode::HostRuntime(host_runtime),
            false,
        )
        .await
    }

    pub async fn with_host_runtime_trigger_management_capabilities(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
    ) -> HarnessResult<Self> {
        let host_runtime =
            Arc::new(HostRuntimeCapabilityHarness::trigger_management_tools().await?);
        Self::with_model_gateway_capability_mode(
            conversation_id,
            model_gateway,
            HarnessCapabilityMode::HostRuntime(host_runtime),
            false,
        )
        .await
    }

    pub async fn with_host_runtime_component_db_capabilities(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
    ) -> HarnessResult<Self> {
        let host_runtime = Arc::new(HostRuntimeCapabilityHarness::component_db_tools().await?);
        Self::with_model_gateway_capability_mode(
            conversation_id,
            model_gateway,
            HarnessCapabilityMode::HostRuntime(host_runtime),
            false,
        )
        .await
    }

    pub async fn with_host_runtime_core_builtin_capabilities_network_policy(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        network_policy: NetworkPolicy,
    ) -> HarnessResult<Self> {
        let host_runtime = Arc::new(
            HostRuntimeCapabilityHarness::core_builtin_tools_with_network_policy(network_policy)
                .await?,
        );
        Self::with_model_gateway_capability_mode(
            conversation_id,
            model_gateway,
            HarnessCapabilityMode::HostRuntime(host_runtime),
            false,
        )
        .await
    }

    pub async fn with_host_runtime_core_builtin_capabilities_live_http_egress(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        network_policy: NetworkPolicy,
    ) -> HarnessResult<Self> {
        let host_runtime = Arc::new(
            HostRuntimeCapabilityHarness::core_builtin_tools_with_live_http_egress(network_policy)
                .await?,
        );
        Self::with_model_gateway_capability_mode(
            conversation_id,
            model_gateway,
            HarnessCapabilityMode::HostRuntime(host_runtime),
            false,
        )
        .await
    }

    pub async fn with_host_runtime_github_issue_capabilities(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
    ) -> HarnessResult<Self> {
        let host_runtime = Arc::new(HostRuntimeCapabilityHarness::github_issue_tools().await?);
        Self::with_model_gateway_capability_mode(
            conversation_id,
            model_gateway,
            HarnessCapabilityMode::HostRuntime(host_runtime),
            false,
        )
        .await
    }

    pub async fn with_harness_blocked_evidence(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        capability_port: RecordingTestCapabilityPort,
    ) -> HarnessResult<Self> {
        Self::with_model_gateway_options(conversation_id, model_gateway, capability_port, true)
            .await
    }

    async fn with_model_gateway_options(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        capability_port: RecordingTestCapabilityPort,
        accept_harness_blocked_evidence: bool,
    ) -> HarnessResult<Self> {
        Self::with_model_gateway_options_and_worker_scope(
            conversation_id,
            model_gateway,
            capability_port,
            accept_harness_blocked_evidence,
            true,
        )
        .await
    }

    async fn with_model_gateway_options_and_worker_scope(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        capability_port: RecordingTestCapabilityPort,
        accept_harness_blocked_evidence: bool,
        restrict_worker_to_initial_scope: bool,
    ) -> HarnessResult<Self> {
        Self::with_model_gateway_options_identity_source_and_worker_scope(
            conversation_id,
            model_gateway,
            capability_port,
            accept_harness_blocked_evidence,
            restrict_worker_to_initial_scope,
            Arc::new(EmptyIdentityContextSource),
        )
        .await
    }

    async fn with_model_gateway_options_identity_source_and_worker_scope(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        capability_port: RecordingTestCapabilityPort,
        accept_harness_blocked_evidence: bool,
        restrict_worker_to_initial_scope: bool,
        identity_context_source: Arc<dyn HostIdentityContextSource>,
    ) -> HarnessResult<Self> {
        Self::with_model_gateway_options_identity_source_trigger_and_worker_scope(
            conversation_id,
            model_gateway,
            capability_port,
            accept_harness_blocked_evidence,
            restrict_worker_to_initial_scope,
            ProductTriggerReason::DirectChat,
            identity_context_source,
        )
        .await
    }

    async fn with_model_gateway_options_identity_source_trigger_and_worker_scope(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        capability_port: RecordingTestCapabilityPort,
        accept_harness_blocked_evidence: bool,
        restrict_worker_to_initial_scope: bool,
        initial_trigger: ProductTriggerReason,
        identity_context_source: Arc<dyn HostIdentityContextSource>,
    ) -> HarnessResult<Self> {
        Self::with_model_gateway_capability_mode_identity_source_trigger_and_worker_scope(
            conversation_id,
            model_gateway,
            HarnessCapabilityMode::Recording(capability_port),
            accept_harness_blocked_evidence,
            restrict_worker_to_initial_scope,
            initial_trigger,
            identity_context_source,
        )
        .await
    }

    async fn with_model_gateway_capability_mode(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        capability_mode: HarnessCapabilityMode,
        accept_harness_blocked_evidence: bool,
    ) -> HarnessResult<Self> {
        Self::with_model_gateway_capability_mode_and_worker_scope(
            conversation_id,
            model_gateway,
            capability_mode,
            accept_harness_blocked_evidence,
            true,
        )
        .await
    }

    async fn with_model_gateway_capability_mode_and_worker_scope(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        capability_mode: HarnessCapabilityMode,
        accept_harness_blocked_evidence: bool,
        restrict_worker_to_initial_scope: bool,
    ) -> HarnessResult<Self> {
        Self::with_model_gateway_capability_mode_identity_source_and_worker_scope(
            conversation_id,
            model_gateway,
            capability_mode,
            accept_harness_blocked_evidence,
            restrict_worker_to_initial_scope,
            Arc::new(EmptyIdentityContextSource),
        )
        .await
    }

    async fn with_model_gateway_capability_mode_identity_source_and_worker_scope(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        capability_mode: HarnessCapabilityMode,
        accept_harness_blocked_evidence: bool,
        restrict_worker_to_initial_scope: bool,
        identity_context_source: Arc<dyn HostIdentityContextSource>,
    ) -> HarnessResult<Self> {
        Self::with_model_gateway_capability_mode_identity_source_trigger_and_worker_scope(
            conversation_id,
            model_gateway,
            capability_mode,
            accept_harness_blocked_evidence,
            restrict_worker_to_initial_scope,
            ProductTriggerReason::DirectChat,
            identity_context_source,
        )
        .await
    }

    async fn with_model_gateway_capability_mode_identity_source_trigger_and_worker_scope(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        capability_mode: HarnessCapabilityMode,
        accept_harness_blocked_evidence: bool,
        restrict_worker_to_initial_scope: bool,
        initial_trigger: ProductTriggerReason,
        identity_context_source: Arc<dyn HostIdentityContextSource>,
    ) -> HarnessResult<Self> {
        Self::with_model_gateway_capability_mode_identity_source_trigger_worker_scope_storage_and_adapter(
            conversation_id,
            model_gateway,
            capability_mode,
            accept_harness_blocked_evidence,
            restrict_worker_to_initial_scope,
            initial_trigger,
            identity_context_source,
            product_scope(),
            None,
            "reborn-test",
            "install-1",
            "alice",
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn with_model_gateway_capability_mode_identity_source_trigger_worker_scope_storage_and_adapter(
        conversation_id: &str,
        model_gateway: RebornTraceReplayModelGateway,
        capability_mode: HarnessCapabilityMode,
        accept_harness_blocked_evidence: bool,
        restrict_worker_to_initial_scope: bool,
        initial_trigger: ProductTriggerReason,
        identity_context_source: Arc<dyn HostIdentityContextSource>,
        product_scope: ResourceScope,
        shared_storage: Option<RebornHarnessSharedStorage>,
        adapter_id: &str,
        installation_id: &str,
        initial_actor_id: &str,
    ) -> HarnessResult<Self> {
        let adapter = RebornTestProductAdapter::new(adapter_id, installation_id)?;
        let ingress = RebornTestIngress::new(adapter);
        let storage = match shared_storage {
            Some(storage) => storage,
            None => RebornHarnessSharedStorage::new().await?,
        };
        let product_harness = RebornProductWorkflowHarness::filesystem_shared_backend(
            product_scope,
            Arc::clone(&storage.product_backend),
            Arc::clone(&storage.product_root),
        )?;
        let binding = product_harness
            .binding_service()?
            .resolve_binding(binding_request_with_trigger_and_actor(
                &ingress,
                conversation_id,
                initial_actor_id,
                initial_trigger,
            )?)
            .await?;
        let thread_scope = thread_scope_from_binding_with_route_kind(
            &binding,
            route_kind_for_trigger(initial_trigger),
        )?;
        let turn_scope = TurnScope::new_with_owner(
            binding.tenant_id.clone(),
            binding.agent_id.clone(),
            binding.project_id.clone(),
            binding.thread_id.clone(),
            binding.subject_user_id.clone(),
        );
        let thread_harness =
            RebornThreadHarness::postgres(thread_scope.clone(), Arc::clone(&storage.database.pool));
        // Reuse production's transaction participant: a worker must never see
        // a runnable run before its exact transcript input is Submitted.
        let turn_store = Arc::new(
            brassclaw_reborn_composition::test_support::postgres_turn_state_with_transcript(
                Arc::clone(&storage.database.pool),
                binding.tenant_id.as_str(),
            ),
        );
        let checkpoint_state_store = Arc::new(InMemoryCheckpointStateStore::default());
        let loop_checkpoint_store: Arc<dyn LoopCheckpointStore> = turn_store.clone();
        let milestone_sink =
            Arc::new(brassclaw_turns::run_profile::InMemoryLoopHostMilestoneSink::default());
        let (
            capability_factory,
            capability_surface_resolver,
            capability_input_resolver,
            capability_result_writer,
            capability_recorder,
        ) = capability_mode.into_parts(milestone_sink.clone())?;
        let turn_state_for_evidence: Arc<dyn TurnStateStore> = turn_store.clone();
        let evidence = Arc::new(HarnessLoopExitEvidencePort {
            inner: ThreadCheckpointLoopExitEvidencePort::new_with_thread_scope(
                thread_harness.service.clone(),
                turn_state_for_evidence,
                Arc::clone(&loop_checkpoint_store),
                thread_scope.clone(),
            ),
            loop_checkpoint_store: Arc::clone(&loop_checkpoint_store),
            accept_harness_blocked_evidence,
        });
        let composition = build_default_planned_runtime(DefaultPlannedRuntimeParts {
            turn_state: Arc::clone(&turn_store),
            thread_service: thread_harness.service.clone()
                as Arc<dyn brassclaw_threads::SessionThreadService>,
            thread_scope: thread_scope.clone(),
            model_gateway: Arc::new(model_gateway.clone()),
            checkpoint_state_store,
            loop_checkpoint_store,
            milestone_sink: milestone_sink.clone(),
            capability_factory,
            capability_surface_resolver,
            capability_result_writer,
            subagent_goal_store: Arc::new(InMemoryBoundedSubagentGoalStore::new()),
            subagent_gate_store: Arc::new(BoundedSubagentGateResolutionStore::new()),
            subagent_definition_resolver: Arc::new(StaticSubagentDefinitionResolver),
            subagent_spawn_input_codec: Arc::new(JsonSpawnSubagentInputCodec::new(
                capability_input_resolver,
            )),
            subagent_spawn_limits: brassclaw_loop_support::SubagentSpawnLimits::default(),
            loop_exit_evidence: evidence,
            config: DefaultPlannedRuntimeConfig {
                worker: TurnRunnerWorkerConfig {
                    heartbeat_interval: Duration::from_millis(20),
                    poll_interval: Duration::from_millis(10),
                    scope_filter: restrict_worker_to_initial_scope.then(|| turn_scope.clone()),
                    max_driver_wall_time: None,
                },
                ..DefaultPlannedRuntimeConfig::default()
            },
            model_route_resolver: None,
            cancellation_factory: None,
            system_bundle_source: None,
            input_queue: None,
            identity_context_source,
            model_policy_guard: None,
            token_budget_mode: None,
            model_budget_accountant: None,
            safety_context: None,
            hook_dispatcher_builder_factory: None,
            hook_security_audit_sink: None,
            turn_event_sink: None,
            recipe_lookup: None,
            retrieval_lookup: None,
            orchestrator_lookup: None,
            message_text_resolver: None,
            interceptor_store: None,
            // The brassclaw_reborn dep always enables root-llm-provider, so these
            // fields are unconditionally present in the struct.  The harness always
            // provides them rather than relying on a cfg gate that would only match
            // when the root-crate feature is also explicitly enabled.
            sempai_gateway: None,
            interceptor_mode: None,
            proposal_sink: None,
            monty_driver: Some(LegacyPlannedDriverFixture::new(
                turn_store.clone() as Arc<dyn TurnStateStore>
            )?),
        })?;
        let binding_service: Arc<dyn ConversationBindingService> =
            Arc::new(product_harness.binding_service()?);
        let inbound: Arc<dyn InboundTurnService> = Arc::new(DefaultInboundTurnService::new(
            Arc::clone(&binding_service),
            thread_harness.service_instance(),
            composition.coordinator.clone(),
        ));
        let ledger: Arc<dyn IdempotencyLedger> = Arc::new(product_harness.idempotency_ledger());
        let workflow = DefaultProductWorkflow::new(inbound, ledger, binding_service);

        Ok(Self::from_composition(
            ingress,
            workflow,
            conversation_id.to_string(),
            binding,
            thread_scope,
            turn_scope,
            turn_store,
            product_harness,
            thread_harness,
            model_gateway,
            capability_recorder,
            milestone_sink,
            composition,
            storage,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn from_composition(
        ingress: RebornTestIngress,
        workflow: DefaultProductWorkflow,
        external_conversation_id: String,
        binding: ResolvedBinding,
        thread_scope: ThreadScope,
        turn_scope: TurnScope,
        turn_store: Arc<PgTurnStateStore>,
        product_harness: RebornProductWorkflowHarness<PostgresRootFilesystem>,
        thread_harness: RebornThreadHarness,
        model_gateway: RebornTraceReplayModelGateway,
        capability_recorder: HarnessCapabilityRecorder,
        milestone_sink: Arc<brassclaw_turns::run_profile::InMemoryLoopHostMilestoneSink>,
        composition: RebornRuntimeLoopComposition<
            PgTurnStateStore,
            dyn SessionThreadService,
            RebornTraceReplayModelGateway,
        >,
        storage: RebornHarnessSharedStorage,
    ) -> Self {
        let coordinator = Arc::clone(&composition.coordinator);
        Self {
            ingress,
            workflow,
            external_conversation_id,
            binding,
            thread_scope,
            turn_scope,
            turn_store,
            coordinator,
            _product_harness: product_harness,
            thread_harness,
            model_gateway,
            capability_recorder,
            milestone_sink,
            worker: composition.worker,
            cancel: CancellationToken::new(),
            worker_tasks: Vec::new(),
            _storage: storage,
            _wake_sender: composition.wake_sender,
        }
    }

    pub fn start(&mut self) {
        self.start_workers(1);
    }

    pub fn start_workers(&mut self, count: usize) {
        if !self.worker_tasks.is_empty() {
            return;
        }
        for _ in 0..count.max(1) {
            let worker = Arc::clone(&self.worker);
            let cancel = self.cancel.clone();
            self.worker_tasks.push(tokio::spawn(async move {
                worker.run(cancel).await;
            }));
        }
    }

    pub async fn shutdown(&mut self) {
        self.cancel.cancel();
        for task in self.worker_tasks.drain(..) {
            let _ = task.await;
        }
    }

    pub async fn submit_text(&self, event_id: &str, text: &str) -> HarnessResult<SubmittedTurn> {
        self.submit_text_for(&self.external_conversation_id, "alice", event_id, text)
            .await
    }

    pub async fn submit_text_for(
        &self,
        conversation_id: &str,
        actor_id: &str,
        event_id: &str,
        text: &str,
    ) -> HarnessResult<SubmittedTurn> {
        self.submit_text_for_with_trigger(
            conversation_id,
            actor_id,
            event_id,
            text,
            ProductTriggerReason::DirectChat,
        )
        .await
    }

    pub async fn submit_text_for_with_trigger(
        &self,
        conversation_id: &str,
        actor_id: &str,
        event_id: &str,
        text: &str,
        trigger: ProductTriggerReason,
    ) -> HarnessResult<SubmittedTurn> {
        let envelope = self.ingress.verified_text_envelope_with_trigger(
            event_id,
            actor_id,
            conversation_id,
            text,
            trigger,
        )?;
        let binding_request = binding_request_from_envelope(&envelope);
        let route_kind = binding_request.route_kind;
        let binding = self
            ._product_harness
            .binding_service()?
            .resolve_binding(binding_request)
            .await?;
        let thread_scope = thread_scope_from_binding_with_route_kind(&binding, route_kind)?;
        let turn_scope = TurnScope::new_with_owner(
            binding.tenant_id.clone(),
            binding.agent_id.clone(),
            binding.project_id.clone(),
            binding.thread_id.clone(),
            binding.subject_user_id.clone(),
        );
        let actor = TurnActor::new(binding.actor_user_id.clone());
        let ack = self.workflow.accept_inbound(envelope).await?;
        let run_id = match &ack {
            ProductInboundAck::Accepted {
                submitted_run_id, ..
            } => *submitted_run_id,
            other => {
                return Err(format!("expected accepted inbound ack, got {other:?}").into());
            }
        };
        Ok(SubmittedTurn {
            ack,
            run_id,
            thread_id: binding.thread_id,
            thread_scope,
            scope: turn_scope,
            actor,
        })
    }

    pub async fn resume_blocked_turn(&self, run_id: TurnRunId) -> HarnessResult<()> {
        let blocked = self
            .run_state(run_id)
            .await?
            .gate_ref
            .ok_or("blocked run missing gate ref")?;
        self.resume_with_gate(run_id, blocked).await
    }

    pub async fn resume_blocked_turn_in_scope(
        &self,
        scope: TurnScope,
        actor: TurnActor,
        run_id: TurnRunId,
    ) -> HarnessResult<()> {
        let blocked = self
            .run_state_in_scope(scope.clone(), run_id)
            .await?
            .gate_ref
            .ok_or("blocked run missing gate ref")?;
        self.resume_with_gate_as(scope, actor, run_id, blocked, format!("resume-{run_id}"))
            .await
    }

    pub async fn resume_with_gate(
        &self,
        run_id: TurnRunId,
        gate_ref: GateRef,
    ) -> HarnessResult<()> {
        self.resume_with_gate_as(
            self.turn_scope.clone(),
            TurnActor::new(self.binding.actor_user_id.clone()),
            run_id,
            gate_ref,
            format!("resume-{run_id}"),
        )
        .await
    }

    pub async fn resume_with_gate_as(
        &self,
        scope: TurnScope,
        actor: TurnActor,
        run_id: TurnRunId,
        gate_ref: GateRef,
        idempotency_key: impl Into<String>,
    ) -> HarnessResult<()> {
        let response = self
            .coordinator
            .resume_turn(ResumeTurnRequest {
                scope,
                actor,
                run_id,
                gate_resolution_ref: gate_ref,
                precondition: brassclaw_turns::ResumeTurnPrecondition::AnyBlockedGate,
                source_binding_ref: SourceBindingRef::new("src:resume")?,
                reply_target_binding_ref: ReplyTargetBindingRef::new("reply:resume")?,
                idempotency_key: IdempotencyKey::new(idempotency_key.into())?,
            })
            .await?;
        if response.status != TurnStatus::Queued {
            return Err(format!("expected resumed run to queue, got {:?}", response.status).into());
        }
        Ok(())
    }

    pub async fn cancel_blocked_turn(&self, run_id: TurnRunId) -> HarnessResult<()> {
        self.cancel_run_as(
            self.turn_scope.clone(),
            TurnActor::new(self.binding.actor_user_id.clone()),
            run_id,
            format!("cancel-{run_id}"),
        )
        .await
    }

    pub async fn cancel_run_as(
        &self,
        scope: TurnScope,
        actor: TurnActor,
        run_id: TurnRunId,
        idempotency_key: impl Into<String>,
    ) -> HarnessResult<()> {
        let response = self
            .coordinator
            .cancel_run(CancelRunRequest {
                scope,
                actor,
                run_id,
                reason: SanitizedCancelReason::UserRequested,
                idempotency_key: IdempotencyKey::new(idempotency_key.into())?,
            })
            .await?;
        if !matches!(
            response.status,
            TurnStatus::Cancelled | TurnStatus::CancelRequested
        ) {
            return Err(format!(
                "expected run to be cancelled or cancel-requested, got {:?}",
                response.status
            )
            .into());
        }
        Ok(())
    }

    pub async fn wait_for_status(
        &self,
        run_id: TurnRunId,
        expected: TurnStatus,
    ) -> HarnessResult<TurnRunState> {
        self.wait_for_status_with_config(run_id, expected, WaitConfig::default())
            .await
    }

    pub async fn wait_for_status_with_config(
        &self,
        run_id: TurnRunId,
        expected: TurnStatus,
        wait: WaitConfig,
    ) -> HarnessResult<TurnRunState> {
        self.wait_for_status_in_scope_with_config(self.turn_scope.clone(), run_id, expected, wait)
            .await
    }

    pub async fn wait_for_submitted_status(
        &self,
        submitted: &SubmittedTurn,
        expected: TurnStatus,
    ) -> HarnessResult<TurnRunState> {
        self.wait_for_status_in_scope(submitted.scope.clone(), submitted.run_id, expected)
            .await
    }

    pub async fn wait_for_status_in_scope(
        &self,
        scope: TurnScope,
        run_id: TurnRunId,
        expected: TurnStatus,
    ) -> HarnessResult<TurnRunState> {
        self.wait_for_status_in_scope_with_config(scope, run_id, expected, WaitConfig::default())
            .await
    }

    pub async fn wait_for_status_in_scope_with_config(
        &self,
        scope: TurnScope,
        run_id: TurnRunId,
        expected: TurnStatus,
        wait: WaitConfig,
    ) -> HarnessResult<TurnRunState> {
        let deadline = tokio::time::Instant::now() + wait.timeout;
        loop {
            let state = self.run_state_in_scope(scope.clone(), run_id).await?;
            if state.status == expected {
                return Ok(state);
            }
            if tokio::time::Instant::now() >= deadline {
                return Err(format!(
                    "timed out waiting for {expected:?}; last status={:?} failure={:?}",
                    state.status, state.failure
                )
                .into());
            }
            tokio::time::sleep(wait.poll_interval).await;
        }
    }

    pub async fn run_state(&self, run_id: TurnRunId) -> HarnessResult<TurnRunState> {
        self.run_state_in_scope(self.turn_scope.clone(), run_id)
            .await
    }

    pub async fn run_state_in_scope(
        &self,
        scope: TurnScope,
        run_id: TurnRunId,
    ) -> HarnessResult<TurnRunState> {
        Ok(self
            .turn_store
            .get_run_state(GetRunStateRequest { scope, run_id })
            .await?)
    }

    pub async fn assert_final_reply(&self, text: &str) -> HarnessResult<()> {
        Ok(self
            .thread_harness
            .assert_final_reply(self.binding.thread_id.clone(), text)
            .await?)
    }

    pub async fn history(&self) -> HarnessResult<Vec<ThreadMessageRecord>> {
        self.history_for_thread(self.binding.thread_id.clone())
            .await
    }

    pub async fn history_for_submitted_thread(
        &self,
        submitted: &SubmittedTurn,
    ) -> HarnessResult<Vec<ThreadMessageRecord>> {
        self.history_for_thread_in_scope(
            submitted.thread_scope.clone(),
            submitted.thread_id.clone(),
        )
        .await
    }

    pub async fn history_for_thread(
        &self,
        thread_id: ThreadId,
    ) -> HarnessResult<Vec<ThreadMessageRecord>> {
        self.history_for_thread_in_scope(self.thread_scope.clone(), thread_id)
            .await
    }

    pub async fn history_for_thread_in_scope(
        &self,
        scope: ThreadScope,
        thread_id: ThreadId,
    ) -> HarnessResult<Vec<ThreadMessageRecord>> {
        Ok(self
            .thread_harness
            .service
            .list_thread_history(ThreadHistoryRequest { scope, thread_id })
            .await?
            .messages)
    }

    pub async fn children_of(
        &self,
        scope: &TurnScope,
        run_id: TurnRunId,
    ) -> HarnessResult<Vec<TurnRunRecord>> {
        Ok(self.turn_store.children_of(scope, run_id).await?)
    }

    pub fn model_requests(&self) -> Vec<HostManagedModelRequest> {
        self.model_gateway.requests()
    }

    pub fn remaining_model_responses(&self) -> usize {
        self.model_gateway.remaining_responses()
    }

    pub fn assert_model_exhausted(&self) {
        self.model_gateway.assert_exhausted();
    }

    pub fn capability_invocations(&self) -> Vec<CapabilityInvocation> {
        self.capability_recorder.invocations()
    }

    pub fn capability_results(&self) -> Vec<RecordedCapabilityResult> {
        self.capability_recorder.capability_results()
    }

    pub fn runtime_http_requests(&self) -> Vec<RuntimeHttpEgressRequest> {
        self.capability_recorder.runtime_http_requests()
    }

    pub fn network_http_requests(&self) -> Vec<NetworkHttpRequest> {
        self.capability_recorder.network_http_requests()
    }

    pub fn host_workspace_file_path(&self, relative: &str) -> HarnessResult<PathBuf> {
        self.capability_recorder
            .workspace_file_path(relative)
            .ok_or_else(|| "harness is not using host-runtime capabilities".into())
    }

    pub fn milestones(&self) -> Vec<LoopHostMilestone> {
        self.milestone_sink.milestones()
    }
}

impl Drop for RebornBinaryE2EHarness {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

struct HarnessLoopExitEvidencePort {
    inner: ThreadCheckpointLoopExitEvidencePort<PgSessionThreadService>,
    loop_checkpoint_store: Arc<dyn LoopCheckpointStore>,
    accept_harness_blocked_evidence: bool,
}

#[async_trait]
impl LoopExitEvidencePort for HarnessLoopExitEvidencePort {
    async fn verify_completion_refs(
        &self,
        request: CompletionEvidenceRequest<'_>,
    ) -> Result<bool, TurnError> {
        self.inner.verify_completion_refs(request).await
    }

    async fn verify_final_checkpoint(
        &self,
        request: FinalCheckpointEvidenceRequest<'_>,
    ) -> Result<bool, TurnError> {
        self.inner.verify_final_checkpoint(request).await
    }

    async fn verify_blocked_evidence(
        &self,
        request: BlockedEvidenceRequest<'_>,
    ) -> Result<bool, TurnError> {
        if self.inner.verify_blocked_evidence(request.clone()).await? {
            return Ok(true);
        }
        if !self.accept_harness_blocked_evidence {
            return Ok(false);
        }
        if !matches!(
            request.blocked.kind,
            LoopBlockedKind::Approval | LoopBlockedKind::AwaitDependentRun
        ) || GateRef::new(request.blocked.gate_ref.as_str()).is_err()
        {
            return Ok(false);
        }
        let checkpoint = self
            .loop_checkpoint_store
            .get_loop_checkpoint(GetLoopCheckpointRequest {
                scope: request.scope.clone(),
                turn_id: request.turn_id,
                run_id: request.run_id,
                checkpoint_id: request.blocked.checkpoint_id,
            })
            .await?;
        Ok(checkpoint
            .map(|record| {
                record.kind == LoopCheckpointKind::BeforeBlock
                    && record.state_ref == request.blocked.state_ref
            })
            .unwrap_or(false))
    }

    async fn verify_failure_evidence(
        &self,
        request: FailureEvidenceRequest<'_>,
    ) -> Result<bool, TurnError> {
        self.inner.verify_failure_evidence(request).await
    }

    async fn is_cancellation_observed(
        &self,
        scope: &TurnScope,
        turn_id: brassclaw_turns::TurnId,
        run_id: TurnRunId,
    ) -> Result<bool, TurnError> {
        self.inner
            .is_cancellation_observed(scope, turn_id, run_id)
            .await
    }

    async fn latest_checkpoint_kind(
        &self,
        scope: &TurnScope,
        turn_id: brassclaw_turns::TurnId,
        run_id: TurnRunId,
    ) -> Result<Option<brassclaw_turns::LoopCheckpointKind>, TurnError> {
        self.inner
            .latest_checkpoint_kind(scope, turn_id, run_id)
            .await
    }
}

impl HarnessCapabilityMode {
    fn into_parts(
        self,
        milestone_sink: Arc<brassclaw_turns::run_profile::InMemoryLoopHostMilestoneSink>,
    ) -> HarnessResult<HarnessCapabilityParts> {
        match self {
            Self::Recording(port) => {
                let port = Arc::new(port);
                let capability_io = Arc::new(ProductLiveCapabilityIo::default());
                Ok((
                    Arc::new(HarnessCapabilityPortFactory {
                        port: Arc::clone(&port),
                    }),
                    Arc::new(StaticCapabilitySurfaceProfileResolver {
                        allow_set: CapabilityAllowSet::allowlist(port.capability_allowlist()),
                    }),
                    capability_io.clone(),
                    capability_io,
                    HarnessCapabilityRecorder::Recording(port),
                ))
            }
            Self::HostRuntime(harness) => Ok((
                harness.capability_factory(milestone_sink),
                Arc::new(StaticCapabilitySurfaceProfileResolver {
                    allow_set: CapabilityAllowSet::allowlist(harness.capability_ids.clone()),
                }),
                harness.io.clone(),
                harness.capability_result_writer(),
                HarnessCapabilityRecorder::HostRuntime(harness),
            )),
        }
    }
}

struct HostRuntimeCapabilityHarness {
    runtime: Arc<dyn HostRuntime>,
    io: Arc<ProductLiveCapabilityIo>,
    root: Arc<tempfile::TempDir>,
    workspace_root: PathBuf,
    mounts: MountView,
    capability_mount_overrides: Vec<(CapabilityId, MountView)>,
    capability_ids: Vec<CapabilityId>,
    runtime_kind: RuntimeKind,
    effect_kinds: Vec<EffectKind>,
    network_policy: NetworkPolicy,
    secrets: Vec<SecretHandle>,
    provider_id: ExtensionId,
    user_id: UserId,
    invocations: Arc<Mutex<Vec<CapabilityInvocation>>>,
    results: Arc<Mutex<Vec<RecordedCapabilityResult>>>,
    http_egress: Option<Arc<RecordingRuntimeHttpEgress>>,
    network_egress: Option<Arc<RecordingNetworkHttpEgress>>,
}

impl HostRuntimeCapabilityHarness {
    async fn file_tools() -> HarnessResult<Self> {
        Self::new(
            "reborn-e2e-builtin-tools",
            vec![
                CapabilityId::new(WRITE_FILE_CAPABILITY_ID)?,
                CapabilityId::new(READ_FILE_CAPABILITY_ID)?,
                CapabilityId::new(brassclaw_host_runtime::FILE_EXISTS_CAPABILITY_ID)?,
            ],
            vec![EffectKind::ReadFilesystem, EffectKind::WriteFilesystem],
            Vec::new(),
            ExtensionId::new(BUILTIN_FIRST_PARTY_PROVIDER)?,
            UserId::new("reborn-e2e-builtin-user")?,
        )
        .await
    }

    async fn write_only() -> HarnessResult<Self> {
        Self::new(
            "reborn-e2e-write-only",
            vec![CapabilityId::new(WRITE_FILE_CAPABILITY_ID)?],
            vec![EffectKind::WriteFilesystem],
            Vec::new(),
            ExtensionId::new(BUILTIN_FIRST_PARTY_PROVIDER)?,
            UserId::new("reborn-e2e-write-only-user")?,
        )
        .await
    }

    async fn coding_read_tools() -> HarnessResult<Self> {
        Self::new(
            "reborn-e2e-coding-read-tools",
            vec![
                CapabilityId::new(LIST_DIR_CAPABILITY_ID)?,
                CapabilityId::new(GLOB_CAPABILITY_ID)?,
                CapabilityId::new(GREP_CAPABILITY_ID)?,
            ],
            vec![EffectKind::ReadFilesystem],
            Vec::new(),
            ExtensionId::new(BUILTIN_FIRST_PARTY_PROVIDER)?,
            UserId::new("reborn-e2e-coding-read-user")?,
        )
        .await
    }

    async fn process_tools() -> HarnessResult<Self> {
        Self::new_with_mounts(
            "reborn-e2e-process-tools",
            vec![
                CapabilityId::new(ECHO_CAPABILITY_ID)?,
                CapabilityId::new(SHELL_CAPABILITY_ID)?,
                CapabilityId::new(SPAWN_SUBAGENT_CAPABILITY_ID)?,
            ],
            vec![
                EffectKind::DispatchCapability,
                EffectKind::ReadFilesystem,
                EffectKind::WriteFilesystem,
                EffectKind::Network,
                EffectKind::SpawnProcess,
                EffectKind::ExecuteCode,
            ],
            Vec::new(),
            ExtensionId::new(BUILTIN_FIRST_PARTY_PROVIDER)?,
            UserId::new("reborn-e2e-process-user")?,
            MountView::default(),
        )
        .await
    }

    async fn trigger_management_tools() -> HarnessResult<Self> {
        Self::new_with_mounts(
            "reborn-e2e-trigger-management-tools",
            vec![
                CapabilityId::new(TRIGGER_CREATE_CAPABILITY_ID)?,
                CapabilityId::new(TRIGGER_LIST_CAPABILITY_ID)?,
                CapabilityId::new(TRIGGER_REMOVE_CAPABILITY_ID)?,
                CapabilityId::new(TRIGGER_GET_CAPABILITY_ID)?,
                CapabilityId::new(TRIGGER_UPDATE_CAPABILITY_ID)?,
                CapabilityId::new(TRIGGER_SET_STATE_CAPABILITY_ID)?,
                CapabilityId::new(TRIGGER_RUN_HISTORY_CAPABILITY_ID)?,
            ],
            vec![EffectKind::DispatchCapability, EffectKind::ExternalWrite],
            Vec::new(),
            ExtensionId::new(BUILTIN_FIRST_PARTY_PROVIDER)?,
            UserId::new("reborn-e2e-trigger-management-user")?,
            MountView::default(),
        )
        .await
    }

    /// `builtin.component_db` harness — no backend wired; `compute_hash` and
    /// `extract_section` are pure ops that work without one.
    async fn component_db_tools() -> HarnessResult<Self> {
        Self::new_with_mounts(
            "reborn-e2e-component-db-tools",
            vec![CapabilityId::new(COMPONENT_DB_CAPABILITY_ID)?],
            vec![EffectKind::DispatchCapability, EffectKind::ExternalWrite],
            Vec::new(),
            ExtensionId::new(BUILTIN_FIRST_PARTY_PROVIDER)?,
            UserId::new("reborn-e2e-component-db-user")?,
            MountView::default(),
        )
        .await
    }

    async fn new(
        service_label: &'static str,
        capability_ids: Vec<CapabilityId>,
        effect_kinds: Vec<EffectKind>,
        secrets: Vec<SecretHandle>,
        provider_id: ExtensionId,
        user_id: UserId,
    ) -> HarnessResult<Self> {
        Self::new_with_mounts(
            service_label,
            capability_ids,
            effect_kinds,
            secrets,
            provider_id,
            user_id,
            workspace_mounts(MountPermissions::read_write_list_delete())?,
        )
        .await
    }

    async fn new_with_mounts(
        service_label: &'static str,
        capability_ids: Vec<CapabilityId>,
        effect_kinds: Vec<EffectKind>,
        secrets: Vec<SecretHandle>,
        provider_id: ExtensionId,
        user_id: UserId,
        mounts: MountView,
    ) -> HarnessResult<Self> {
        let root = Arc::new(tempfile::tempdir()?);
        let storage_root = root.path().join("local-dev");
        let workspace_root = storage_root.join("workspace");
        std::fs::create_dir_all(&workspace_root)?;
        let services = build_reborn_services(
            RebornBuildInput::local_dev(service_label, storage_root)
                .with_runtime_policy(local_testing_runtime_policy()?),
        )
        .await?;
        let runtime = services
            .host_runtime
            .ok_or("local-dev Reborn services missing host runtime")?;
        Ok(Self {
            runtime,
            io: Arc::new(ProductLiveCapabilityIo::default()),
            root,
            workspace_root,
            mounts,
            capability_mount_overrides: Vec::new(),
            capability_ids,
            runtime_kind: RuntimeKind::FirstParty,
            effect_kinds,
            network_policy: NetworkPolicy::default(),
            secrets,
            provider_id,
            user_id,
            invocations: Arc::new(Mutex::new(Vec::new())),
            results: Arc::new(Mutex::new(Vec::new())),
            http_egress: None,
            network_egress: None,
        })
    }

    async fn core_builtin_tools() -> HarnessResult<Self> {
        Self::core_builtin_tools_with_network_policy(http_test_policy()).await
    }

    async fn core_builtin_tools_with_network_policy(
        network_policy: NetworkPolicy,
    ) -> HarnessResult<Self> {
        let (root, storage_root, workspace_root) = host_runtime_storage_roots()?;
        let (runtime, runtime_http_egress) = local_dev_host_runtime_with_http_egress(
            storage_root.clone(),
            br#"{"accepted":true}"#.to_vec(),
        )?;
        let mut harness = Self::core_builtin_tools_from_runtime(
            root,
            workspace_root,
            runtime,
            network_policy,
            UserId::new("reborn-e2e-core-builtins-user")?,
        )?;
        harness.http_egress = Some(runtime_http_egress);
        Ok(harness)
    }

    async fn core_builtin_tools_with_live_http_egress(
        network_policy: NetworkPolicy,
    ) -> HarnessResult<Self> {
        let (root, storage_root, workspace_root) = host_runtime_storage_roots()?;
        let runtime = local_dev_host_runtime_with_live_http_egress(storage_root.clone())?;
        Self::core_builtin_tools_from_runtime(
            root,
            workspace_root,
            runtime,
            network_policy,
            UserId::new("reborn-e2e-core-builtins-live-http-user")?,
        )
    }

    fn core_builtin_tools_from_runtime(
        root: Arc<tempfile::TempDir>,
        workspace_root: PathBuf,
        runtime: Arc<dyn HostRuntime>,
        network_policy: NetworkPolicy,
        user_id: UserId,
    ) -> HarnessResult<Self> {
        let mounts = workspace_mounts(MountPermissions::read_write_list_delete())?;
        let memory_mounts = memory_mounts(MountPermissions::read_write_list_delete())?;
        let memory_capability_ids = [
            CapabilityId::new(MEMORY_SEARCH_CAPABILITY_ID)?,
            CapabilityId::new(MEMORY_WRITE_CAPABILITY_ID)?,
            CapabilityId::new(MEMORY_READ_CAPABILITY_ID)?,
            CapabilityId::new(MEMORY_TREE_CAPABILITY_ID)?,
        ];
        Ok(Self {
            runtime,
            io: Arc::new(ProductLiveCapabilityIo::default()),
            root,
            workspace_root,
            mounts,
            capability_mount_overrides: memory_capability_ids
                .iter()
                .cloned()
                .map(|capability_id| (capability_id, memory_mounts.clone()))
                .collect(),
            capability_ids: vec![
                CapabilityId::new(TIME_CAPABILITY_ID)?,
                CapabilityId::new(JSON_CAPABILITY_ID)?,
                CapabilityId::new(HTTP_CAPABILITY_ID)?,
                CapabilityId::new(HTTP_SAVE_CAPABILITY_ID)?,
                CapabilityId::new(MEMORY_SEARCH_CAPABILITY_ID)?,
                CapabilityId::new(MEMORY_WRITE_CAPABILITY_ID)?,
                CapabilityId::new(MEMORY_READ_CAPABILITY_ID)?,
                CapabilityId::new(MEMORY_TREE_CAPABILITY_ID)?,
                CapabilityId::new(READ_FILE_CAPABILITY_ID)?,
                CapabilityId::new(APPLY_PATCH_CAPABILITY_ID)?,
            ],
            runtime_kind: RuntimeKind::FirstParty,
            effect_kinds: vec![
                EffectKind::DispatchCapability,
                EffectKind::ReadFilesystem,
                EffectKind::WriteFilesystem,
                EffectKind::Network,
            ],
            network_policy,
            secrets: Vec::new(),
            provider_id: ExtensionId::new(BUILTIN_FIRST_PARTY_PROVIDER)?,
            user_id,
            invocations: Arc::new(Mutex::new(Vec::new())),
            results: Arc::new(Mutex::new(Vec::new())),
            http_egress: None,
            network_egress: None,
        })
    }

    async fn github_issue_tools() -> HarnessResult<Self> {
        let root = Arc::new(tempfile::tempdir()?);
        let storage_root = root.path().join("local-dev");
        let workspace_root = storage_root.join("workspace");
        std::fs::create_dir_all(&workspace_root)?;
        let github_fixture_response =
            br#"{"object":{"sha":"abc123def4567890abc123def4567890abc123de"},"ok":true}"#.to_vec();
        let network_egress = Arc::new(RecordingNetworkHttpEgress::with_body(
            github_fixture_response,
        ));
        let (runtime, runtime_http_egress) = local_dev_host_runtime_with_registry_and_egress(
            storage_root.clone(),
            github_support::extension_registry()?,
            network_egress.clone(),
        )?;
        let mounts = workspace_mounts(MountPermissions::read_write_list_delete())?;
        Ok(Self {
            runtime,
            io: Arc::new(ProductLiveCapabilityIo::default()),
            root,
            workspace_root,
            mounts,
            capability_mount_overrides: Vec::new(),
            capability_ids: github_support::capability_ids()?,
            runtime_kind: RuntimeKind::FirstParty,
            effect_kinds: github_support::effect_kinds(),
            network_policy: github_support::api_policy(),
            secrets: github_support::secret_handles()?,
            provider_id: github_support::provider_id()?,
            user_id: UserId::new("reborn-e2e-github-user")?,
            invocations: Arc::new(Mutex::new(Vec::new())),
            results: Arc::new(Mutex::new(Vec::new())),
            http_egress: Some(runtime_http_egress),
            network_egress: Some(network_egress),
        })
    }

    fn capability_factory(
        self: &Arc<Self>,
        milestone_sink: Arc<brassclaw_turns::run_profile::InMemoryLoopHostMilestoneSink>,
    ) -> Arc<dyn LoopCapabilityPortFactory> {
        Arc::new(HostRuntimeHarnessCapabilityPortFactory {
            harness: Arc::clone(self),
            milestone_sink,
        })
    }

    fn capability_result_writer(self: &Arc<Self>) -> Arc<dyn LoopCapabilityResultWriter> {
        Arc::new(RecordingCapabilityResultWriter {
            inner: self.io.clone(),
            results: Arc::clone(&self.results),
        })
    }

    fn invocations(&self) -> Vec<CapabilityInvocation> {
        self.invocations.lock().unwrap().clone()
    }

    fn capability_results(&self) -> Vec<RecordedCapabilityResult> {
        self.results.lock().unwrap().clone()
    }

    fn runtime_http_requests(&self) -> Vec<RuntimeHttpEgressRequest> {
        self.http_egress
            .as_ref()
            .map(|egress| egress.requests())
            .unwrap_or_default()
    }

    fn network_http_requests(&self) -> Vec<NetworkHttpRequest> {
        self.network_egress
            .as_ref()
            .map(|egress| egress.requests())
            .unwrap_or_default()
    }

    fn workspace_file_path(&self, relative: &str) -> PathBuf {
        self.workspace_root.join(relative.trim_start_matches('/'))
    }
}

struct HostRuntimeHarnessCapabilityPortFactory {
    harness: Arc<HostRuntimeCapabilityHarness>,
    milestone_sink: Arc<brassclaw_turns::run_profile::InMemoryLoopHostMilestoneSink>,
}

#[async_trait]
impl LoopCapabilityPortFactory for HostRuntimeHarnessCapabilityPortFactory {
    async fn create_capability_port(
        &self,
        run_context: &LoopRunContext,
    ) -> Result<Arc<dyn LoopCapabilityPort>, AgentLoopHostError> {
        let authority = ProductLiveVisibleCapabilityRequestConfig::new(
            self.harness.user_id.clone(),
            self.harness.runtime_kind,
            TrustClass::FirstParty,
            SurfaceKind::new("agent_loop").map_err(host_runtime_harness_error)?,
            CapabilitySurfacePolicy::allow_all(),
        )
        .with_mounts(self.harness.mounts.clone())
        .with_grants(capability_grants(
            Principal::User(self.harness.user_id.clone()),
            &self.harness.capability_ids,
            self.harness.effect_kinds.clone(),
            self.harness.mounts.clone(),
            &self.harness.capability_mount_overrides,
            self.harness.network_policy.clone(),
            self.harness.secrets.clone(),
        ))
        .with_provider_trust_for_effects(
            self.harness.provider_id.clone(),
            EffectiveTrustClass::user_trusted(),
            self.harness.effect_kinds.clone(),
        )
        .map_err(host_runtime_harness_error)?;
        let execution_mounts = self.harness.mounts.clone();
        let visible_request = visible_capability_request_for_run(run_context, authority)
            .map_err(host_runtime_harness_error)?;
        let milestone_sink: Arc<dyn LoopHostMilestoneSink> = self.milestone_sink.clone();
        let result_writer = Arc::new(RecordingCapabilityResultWriter {
            inner: self.harness.io.clone(),
            results: Arc::clone(&self.harness.results),
        });
        let mut factory = HostRuntimeLoopCapabilityPortFactory::new(
            Arc::clone(&self.harness.runtime),
            visible_request,
            self.harness.io.clone(),
            result_writer,
            milestone_sink,
        )
        .with_execution_mounts(execution_mounts);
        for (capability_id, mounts) in &self.harness.capability_mount_overrides {
            factory =
                factory.with_capability_execution_mount(capability_id.clone(), mounts.clone());
        }
        let port = factory.for_run_context(run_context.clone());
        Ok(Arc::new(RecordingDelegatingCapabilityPort {
            inner: port,
            invocations: Arc::clone(&self.harness.invocations),
        }))
    }
}

struct RecordingDelegatingCapabilityPort {
    inner: Arc<dyn LoopCapabilityPort>,
    invocations: Arc<Mutex<Vec<CapabilityInvocation>>>,
}

#[async_trait]
impl LoopCapabilityPort for RecordingDelegatingCapabilityPort {
    fn tool_definitions(&self) -> Result<Vec<ProviderToolDefinition>, AgentLoopHostError> {
        self.inner.tool_definitions()
    }

    fn validate_provider_tool_call(
        &self,
        tool_call: &ProviderToolCall,
    ) -> Result<(), AgentLoopHostError> {
        self.inner.validate_provider_tool_call(tool_call)
    }

    async fn register_provider_tool_call(
        &self,
        tool_call: ProviderToolCall,
    ) -> Result<CapabilityCallCandidate, AgentLoopHostError> {
        self.inner.register_provider_tool_call(tool_call).await
    }

    async fn visible_capabilities(
        &self,
        request: VisibleCapabilityRequest,
    ) -> Result<VisibleCapabilitySurface, AgentLoopHostError> {
        self.inner.visible_capabilities(request).await
    }

    async fn invoke_capability(
        &self,
        request: CapabilityInvocation,
    ) -> Result<CapabilityOutcome, AgentLoopHostError> {
        self.invocations.lock().unwrap().push(request.clone());
        let outcome = self.inner.invoke_capability(request).await;
        match &outcome {
            Ok(outcome) => report_fixture_capability_failure(outcome),
            Err(error) => eprintln!(
                "fixture capability port failed: {:?}: {}",
                error.kind, error.safe_summary
            ),
        }
        outcome
    }

    async fn invoke_capability_batch(
        &self,
        request: CapabilityBatchInvocation,
    ) -> Result<CapabilityBatchOutcome, AgentLoopHostError> {
        self.invocations
            .lock()
            .unwrap()
            .extend(request.invocations.iter().cloned());
        let outcome = self.inner.invoke_capability_batch(request).await;
        match &outcome {
            Ok(batch) => {
                for outcome in &batch.outcomes {
                    report_fixture_capability_failure(outcome);
                }
            }
            Err(error) => eprintln!(
                "fixture capability batch failed: {:?}: {}",
                error.kind, error.safe_summary
            ),
        }
        outcome
    }
}

// Keep real failures visible in libtest's failure capture without printing
// arguments, successful result payloads, credentials or raw backend errors.
fn report_fixture_capability_failure(outcome: &CapabilityOutcome) {
    match outcome {
        CapabilityOutcome::Denied(denied) => {
            eprintln!("fixture capability denied: {}", denied.safe_summary);
        }
        CapabilityOutcome::Failed(failed) => eprintln!(
            "fixture capability failed: {:?}: {}",
            failed.error_kind, failed.safe_summary
        ),
        _ => {}
    }
}

// Retained native registration captures an explicit resolved policy rather
// than relying on host_runtime_for_local_testing's dispatcher-only default.
fn local_testing_runtime_policy()
-> HarnessResult<brassclaw_host_api::runtime_policy::EffectiveRuntimePolicy> {
    use brassclaw_host_api::runtime_policy::{DeploymentMode, RuntimeProfile};
    Ok(brassclaw_runtime_policy::resolve(
        brassclaw_runtime_policy::ResolveRequest::new(
            DeploymentMode::LocalSingleUser,
            RuntimeProfile::LocalDev,
        ),
    )?)
}

fn local_dev_host_runtime_with_http_egress(
    storage_root: PathBuf,
    body: Vec<u8>,
) -> HarnessResult<(Arc<dyn HostRuntime>, Arc<RecordingRuntimeHttpEgress>)> {
    let mut registry = ExtensionRegistry::new();
    registry.insert(builtin_first_party_package()?)?;
    local_dev_host_runtime_with_registry_and_runtime_http_egress(
        storage_root,
        registry,
        RecordingNetworkHttpEgress::with_body(body),
    )
}

fn host_runtime_storage_roots() -> HarnessResult<(Arc<tempfile::TempDir>, PathBuf, PathBuf)> {
    let root = Arc::new(tempfile::tempdir()?);
    let storage_root = root.path().join("local-dev");
    let workspace_root = storage_root.join("workspace");
    std::fs::create_dir_all(&workspace_root)?;
    Ok((root, storage_root, workspace_root))
}

fn local_dev_host_runtime_with_registry_and_runtime_http_egress(
    storage_root: PathBuf,
    registry: ExtensionRegistry,
    egress: RecordingNetworkHttpEgress,
) -> HarnessResult<(Arc<dyn HostRuntime>, Arc<RecordingRuntimeHttpEgress>)> {
    let filesystem = local_dev_root_filesystem(storage_root, LocalDevRootMounts::core_builtins())?;
    let body_store = Arc::new(ScopedFilesystem::with_fixed_view(
        Arc::clone(&filesystem),
        MountView::default(),
    ));
    let fixture_secrets = Arc::new(SeededFixtureSecretStore::new(
        SecretHandle::new("github_manual_access")?,
        SecretMaterial::from("ghp_fake_fixture_token"),
    ));
    let services = HostRuntimeServices::new(
        Arc::new(registry),
        filesystem,
        Arc::new(InMemoryResourceGovernor::new()),
        Arc::new(GrantAuthorizer::new()),
        brassclaw_processes::ProcessServices::in_memory(),
        HostRuntimeCapabilitySurfaceVersion::new("reborn-app-v1")?,
    )
    .with_secret_store(fixture_secrets.clone())
    .with_runtime_credential_account_resolver(Arc::new(FixedRuntimeCredentialAccountResolver {
        result: Ok(SecretHandle::new("github_manual_access")?),
        store: fixture_secrets,
    }))
    .with_first_party_capabilities(Arc::new(builtin_first_party_handlers(Arc::new(
        brassclaw_triggers::InMemoryTriggerRepository::default(),
    ))?))
    .try_with_host_http_egress_with_body_store(egress, body_store)
    .map_err(|report| std::io::Error::other(format!("host HTTP egress failed: {report:?}")))?
    .with_trust_policy(Arc::new(first_party_trust_policy()?))
    .with_runtime_policy(local_testing_runtime_policy()?);

    let egress = record_host_http_egress(services.runtime_http_egress())?;
    let services = services.with_first_party_http_egress(Arc::clone(&egress));
    Ok((Arc::new(services.host_runtime_for_local_testing()), egress))
}

fn local_dev_host_runtime_with_registry_and_egress(
    storage_root: PathBuf,
    registry: ExtensionRegistry,
    network_egress: Arc<RecordingNetworkHttpEgress>,
) -> HarnessResult<(Arc<dyn HostRuntime>, Arc<RecordingRuntimeHttpEgress>)> {
    let fixture_secrets = Arc::new(SeededFixtureSecretStore::new(
        SecretHandle::new("github_manual_access")?,
        SecretMaterial::from("ghp_fake_fixture_token"),
    ));
    let services = HostRuntimeServices::new(
        Arc::new(registry),
        local_dev_root_filesystem(storage_root, LocalDevRootMounts::github_assets())?,
        Arc::new(InMemoryResourceGovernor::new()),
        Arc::new(GithubHarnessAuthorizer::new()?),
        brassclaw_processes::ProcessServices::in_memory(),
        HostRuntimeCapabilitySurfaceVersion::new("reborn-app-v1")?,
    )
    .with_secret_store(fixture_secrets.clone())
    .with_runtime_credential_account_resolver(Arc::new(FixedRuntimeCredentialAccountResolver {
        result: Ok(SecretHandle::new("github_manual_access")?),
        store: fixture_secrets,
    }))
    .with_first_party_capabilities(Arc::new(builtin_first_party_handlers(Arc::new(
        brassclaw_triggers::InMemoryTriggerRepository::default(),
    ))?))
    .with_trust_policy(Arc::new(github_first_party_trust_policy()?))
    .with_runtime_policy(local_testing_runtime_policy()?)
    .try_with_host_http_egress((*network_egress).clone())
    .map_err(|report| std::io::Error::other(format!("host HTTP egress failed: {report:?}")))?;

    let egress = record_host_http_egress(services.runtime_http_egress())?;
    let services = services.with_first_party_http_egress(Arc::clone(&egress));
    Ok((Arc::new(services.host_runtime_for_local_testing()), egress))
}

/// Observe the translated request while preserving the real staged-policy,
/// sanitization and response-file pipeline. Only external network I/O is scripted.
fn record_host_http_egress(
    inner: Option<Arc<dyn RuntimeHttpEgress>>,
) -> HarnessResult<Arc<RecordingRuntimeHttpEgress>> {
    Ok(Arc::new(RecordingRuntimeHttpEgress {
        inner: inner.ok_or("host HTTP egress unavailable")?,
        requests: Arc::new(Mutex::new(Vec::new())),
    }))
}

fn local_dev_host_runtime_with_live_http_egress(
    storage_root: PathBuf,
) -> HarnessResult<Arc<dyn HostRuntime>> {
    let mut registry = ExtensionRegistry::new();
    registry.insert(builtin_first_party_package()?)?;

    let services = HostRuntimeServices::new(
        Arc::new(registry),
        local_dev_root_filesystem(storage_root, LocalDevRootMounts::core_builtins())?,
        Arc::new(InMemoryResourceGovernor::new()),
        Arc::new(GrantAuthorizer::new()),
        brassclaw_processes::ProcessServices::in_memory(),
        HostRuntimeCapabilitySurfaceVersion::new("reborn-app-v1")?,
    )
    .with_secret_store(Arc::new(InMemorySecretStore::new()))
    .with_first_party_capabilities(Arc::new(builtin_first_party_handlers(Arc::new(
        brassclaw_triggers::InMemoryTriggerRepository::default(),
    ))?))
    .try_with_host_http_egress(PolicyNetworkHttpEgress::new(ReqwestNetworkTransport::new(
        Duration::from_secs(2),
    )))
    .map_err(|report| {
        std::io::Error::other(format!(
            "live HTTP egress production wiring failed: {report:?}"
        ))
    })?
    .with_trust_policy(Arc::new(first_party_trust_policy()?))
    .with_runtime_policy(local_testing_runtime_policy()?);

    Ok(Arc::new(services.host_runtime_for_local_testing()))
}

fn local_dev_root_filesystem(
    storage_root: PathBuf,
    mounts: LocalDevRootMounts,
) -> HarnessResult<Arc<CompositeRootFilesystem>> {
    let mut local = LocalFilesystem::new();
    local.mount_local(
        VirtualPath::new("/projects")?,
        HostPath::from_path_buf(storage_root),
    )?;
    if mounts.github_assets {
        local.mount_local(
            VirtualPath::new("/system/extensions/github")?,
            HostPath::from_path_buf(github_support::asset_root()),
        )?;
    }

    let local = Arc::new(local);
    let mut root = CompositeRootFilesystem::new();
    root.mount(
        local_dev_mount_descriptor(
            "/projects",
            "local-dev-projects",
            BackendKind::LocalFilesystem,
            StorageClass::FileContent,
            ContentKind::ProjectFile,
            IndexPolicy::NotIndexed,
            local.capabilities(),
        )?,
        Arc::clone(&local),
    )?;
    if mounts.github_assets {
        root.mount(
            local_dev_mount_descriptor(
                "/system/extensions/github",
                "local-dev-github-assets",
                BackendKind::LocalFilesystem,
                StorageClass::FileContent,
                ContentKind::ExtensionPackage,
                IndexPolicy::NotIndexed,
                local.capabilities(),
            )?,
            Arc::clone(&local),
        )?;
    }
    if mounts.memory {
        let memory = Arc::new(InMemoryBackend::new());
        root.mount(
            local_dev_mount_descriptor(
                "/memory",
                "local-dev-memory",
                BackendKind::MemoryDocuments,
                StorageClass::StructuredRecords,
                ContentKind::MemoryDocument,
                IndexPolicy::FullTextAndVector,
                memory.capabilities(),
            )?,
            memory,
        )?;
    }
    Ok(Arc::new(root))
}

#[derive(Clone, Copy)]
struct LocalDevRootMounts {
    github_assets: bool,
    memory: bool,
}

impl LocalDevRootMounts {
    fn core_builtins() -> Self {
        Self {
            github_assets: false,
            memory: true,
        }
    }

    fn github_assets() -> Self {
        Self {
            github_assets: true,
            memory: false,
        }
    }
}

fn local_dev_mount_descriptor(
    virtual_root: &str,
    backend_id: &str,
    backend_kind: BackendKind,
    storage_class: StorageClass,
    content_kind: ContentKind,
    index_policy: IndexPolicy,
    capabilities: BackendCapabilities,
) -> HarnessResult<MountDescriptor> {
    Ok(MountDescriptor {
        virtual_root: VirtualPath::new(virtual_root)?,
        backend_id: BackendId::new(backend_id)?,
        backend_kind,
        storage_class,
        content_kind,
        index_policy,
        capabilities,
    })
}

fn first_party_trust_policy() -> HarnessResult<HostTrustPolicy> {
    Ok(HostTrustPolicy::new(vec![Box::new(
        AdminConfig::with_entries(vec![AdminEntry::for_local_manifest(
            PackageId::new(BUILTIN_FIRST_PARTY_PROVIDER)?,
            "/system/extensions/builtin/manifest.toml".to_string(),
            None,
            HostTrustAssignment::first_party(),
            vec![
                EffectKind::DispatchCapability,
                EffectKind::ReadFilesystem,
                EffectKind::WriteFilesystem,
                EffectKind::Network,
            ],
            None,
        )]),
    )])?)
}

fn github_first_party_trust_policy() -> HarnessResult<HostTrustPolicy> {
    Ok(HostTrustPolicy::new(vec![Box::new(
        AdminConfig::with_entries(vec![AdminEntry::for_local_manifest(
            PackageId::new("github")?,
            "/system/extensions/github/manifest.toml".to_string(),
            None,
            HostTrustAssignment::first_party(),
            vec![
                EffectKind::DispatchCapability,
                EffectKind::Network,
                EffectKind::UseSecret,
                EffectKind::ExternalWrite,
            ],
            None,
        )]),
    )])?)
}

fn http_test_policy() -> NetworkPolicy {
    NetworkPolicy {
        allowed_targets: vec![NetworkTargetPattern {
            scheme: Some(NetworkScheme::Https),
            host_pattern: "api.example.test".to_string(),
            port: None,
        }],
        deny_private_ip_ranges: true,
        max_egress_bytes: Some(10_000),
    }
}

struct FixedRuntimeCredentialAccountResolver {
    result: Result<SecretHandle, CredentialStageError>,
    store: Arc<dyn SecretStore>,
}
impl std::fmt::Debug for FixedRuntimeCredentialAccountResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("FixedRuntimeCredentialAccountResolver")
    }
}

#[async_trait]
impl RuntimeCredentialAccountResolver for FixedRuntimeCredentialAccountResolver {
    async fn resolve_access_secret(
        &self,
        request: RuntimeCredentialAccountRequest<'_>,
    ) -> Result<RuntimeCredentialAccessSecret, CredentialStageError> {
        assert_eq!(request.provider.as_str(), "github");
        assert_eq!(request.requester_extension.as_str(), "github");
        RuntimeCredentialAccessSecret::capture(
            self.store.as_ref(),
            request.scope.clone(),
            self.result.clone()?,
            None,
        )
        .await
    }
}

/// Provision each fixture owner once, then exercise the actual encrypted store.
/// This replaces the old synthetic write/lease replies; scope checks, generation
/// CAS and one-shot lease state now come from the same real backing owner.
struct SeededFixtureSecretStore {
    handle: SecretHandle,
    material: SecretMaterial,
    inner: brassclaw_secrets::InMemorySecretStore,
    initialized: tokio::sync::Mutex<std::collections::HashSet<String>>,
}

impl SeededFixtureSecretStore {
    fn new(handle: SecretHandle, material: SecretMaterial) -> Self {
        Self {
            handle,
            material,
            inner: brassclaw_secrets::InMemorySecretStore::new(),
            initialized: tokio::sync::Mutex::new(std::collections::HashSet::new()),
        }
    }

    async fn provision_fixture_owner(&self, scope: &ResourceScope) -> Result<(), SecretStoreError> {
        // Match the actual store's tenant/user/agent/project owner partition;
        // transient thread/invocation IDs do not recreate a deleted generation.
        let owner = serde_json::json!([
            scope.tenant_id,
            scope.user_id,
            scope.agent_id,
            scope.project_id,
        ])
        .to_string();
        let mut initialized = self.initialized.lock().await;
        if !initialized.contains(&owner) {
            self.inner
                .put(scope.clone(), self.handle.clone(), self.material.clone())
                .await?;
            initialized.insert(owner);
        }
        Ok(())
    }
}

#[async_trait]
impl SecretStore for SeededFixtureSecretStore {
    async fn close_identity(
        &self,
        scope: ResourceScope,
        handle: SecretHandle,
        expected: brassclaw_secrets::SecretIdentityClosure,
    ) -> Result<Option<brassclaw_secrets::SecretCustodyMetadata>, SecretStoreError> {
        self.provision_fixture_owner(&scope).await?;
        self.inner.close_identity(scope, handle, expected).await
    }

    async fn put(
        &self,
        scope: ResourceScope,
        handle: SecretHandle,
        material: SecretMaterial,
    ) -> Result<SecretMetadata, SecretStoreError> {
        self.put_with_expiry(scope, handle, material, None).await
    }

    async fn put_with_expiry(
        &self,
        scope: ResourceScope,
        handle: SecretHandle,
        material: SecretMaterial,
        expires_at: Option<brassclaw_host_api::Timestamp>,
    ) -> Result<SecretMetadata, SecretStoreError> {
        self.provision_fixture_owner(&scope).await?;
        self.inner
            .put_with_expiry(scope, handle, material, expires_at)
            .await
    }
    async fn record_reference(
        &self,
        scope: &ResourceScope,
        handle: &SecretHandle,
    ) -> Result<Option<String>, SecretStoreError> {
        self.provision_fixture_owner(scope).await?;
        self.inner.record_reference(scope, handle).await
    }
    async fn put_if_record_reference(
        &self,
        scope: ResourceScope,
        handle: SecretHandle,
        material: SecretMaterial,
        expected: Option<&str>,
    ) -> Result<Option<SecretMetadata>, SecretStoreError> {
        self.provision_fixture_owner(&scope).await?;
        self.inner
            .put_if_record_reference(scope, handle, material, expected)
            .await
    }
    async fn matches(
        &self,
        scope: &ResourceScope,
        handle: &SecretHandle,
        candidate: &SecretMaterial,
    ) -> Result<bool, SecretStoreError> {
        self.provision_fixture_owner(scope).await?;
        self.inner.matches(scope, handle, candidate).await
    }
    async fn put_original(
        &self,
        scope: ResourceScope,
        handle: SecretHandle,
        material: SecretMaterial,
        context: serde_json::Value,
    ) -> Result<Option<brassclaw_secrets::SecretCustodyMetadata>, brassclaw_secrets::SecretStoreError>
    {
        self.provision_fixture_owner(&scope).await?;
        self.inner
            .put_original(scope, handle, material, context)
            .await
    }

    async fn custody(
        &self,
        scope: &ResourceScope,
        handle: &SecretHandle,
    ) -> Result<Option<brassclaw_secrets::SecretCustodyMetadata>, brassclaw_secrets::SecretStoreError>
    {
        self.provision_fixture_owner(scope).await?;
        self.inner.custody(scope, handle).await
    }

    async fn put_retained_from_original(
        &self,
        scope: ResourceScope,
        handle: SecretHandle,
        source: brassclaw_secrets::SecretCustodySource,
    ) -> Result<Option<brassclaw_secrets::SecretCustodyMetadata>, brassclaw_secrets::SecretStoreError>
    {
        self.provision_fixture_owner(&scope).await?;
        self.inner
            .put_retained_from_original(scope, handle, source)
            .await
    }

    async fn metadata(
        &self,
        scope: &ResourceScope,
        handle: &SecretHandle,
    ) -> Result<Option<SecretMetadata>, SecretStoreError> {
        self.provision_fixture_owner(scope).await?;
        self.inner.metadata(scope, handle).await
    }
    async fn delete(
        &self,
        scope: &ResourceScope,
        handle: &SecretHandle,
    ) -> Result<bool, SecretStoreError> {
        self.provision_fixture_owner(scope).await?;
        self.inner.delete(scope, handle).await
    }
    async fn lease_once(
        &self,
        scope: &ResourceScope,
        handle: &SecretHandle,
    ) -> Result<SecretLease, SecretStoreError> {
        self.provision_fixture_owner(scope).await?;
        self.inner.lease_once(scope, handle).await
    }
    async fn lease_once_if_record_reference(
        &self,
        scope: &ResourceScope,
        handle: &SecretHandle,
        expected: &str,
    ) -> Result<Option<SecretLease>, SecretStoreError> {
        self.provision_fixture_owner(scope).await?;
        self.inner
            .lease_once_if_record_reference(scope, handle, expected)
            .await
    }
    async fn consume(
        &self,
        scope: &ResourceScope,
        lease_id: SecretLeaseId,
    ) -> Result<SecretMaterial, SecretStoreError> {
        self.inner.consume(scope, lease_id).await
    }
    async fn revoke(
        &self,
        scope: &ResourceScope,
        lease_id: SecretLeaseId,
    ) -> Result<SecretLease, SecretStoreError> {
        self.inner.revoke(scope, lease_id).await
    }
    async fn leases_for_scope(
        &self,
        scope: &ResourceScope,
    ) -> Result<Vec<SecretLease>, SecretStoreError> {
        self.inner.leases_for_scope(scope).await
    }
}

struct GithubHarnessAuthorizer {
    obligations: Obligations,
}

impl GithubHarnessAuthorizer {
    fn new() -> HarnessResult<Self> {
        Ok(Self {
            obligations: Obligations::new(vec![
                Obligation::ApplyNetworkPolicy {
                    policy: github_support::api_policy(),
                },
                Obligation::InjectCredentialAccountOnce {
                    requirement: None,
                    handle: SecretHandle::new("github_runtime_token")?,
                    provider: RuntimeCredentialAccountProviderId::new("github")?,
                    provider_scopes: Vec::new(),
                    requester_extension: ExtensionId::new("github")?,
                },
            ])?,
        })
    }
}

#[async_trait]
impl TrustAwareCapabilityDispatchAuthorizer for GithubHarnessAuthorizer {
    async fn authorize_dispatch_with_trust(
        &self,
        _context: &ExecutionContext,
        _descriptor: &CapabilityDescriptor,
        _estimate: &ResourceEstimate,
        _trust_decision: &TrustDecision,
    ) -> Decision {
        Decision::Allow {
            obligations: self.obligations.clone(),
        }
    }

    async fn authorize_spawn_with_trust(
        &self,
        _context: &ExecutionContext,
        _descriptor: &CapabilityDescriptor,
        _estimate: &ResourceEstimate,
        _trust_decision: &TrustDecision,
    ) -> Decision {
        Decision::Allow {
            obligations: self.obligations.clone(),
        }
    }
}

#[derive(Clone)]
struct RecordingRuntimeHttpEgress {
    inner: Arc<dyn RuntimeHttpEgress>,
    requests: Arc<Mutex<Vec<RuntimeHttpEgressRequest>>>,
}

impl RecordingRuntimeHttpEgress {
    fn requests(&self) -> Vec<RuntimeHttpEgressRequest> {
        self.requests.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl RuntimeHttpEgress for RecordingRuntimeHttpEgress {
    async fn execute(
        &self,
        request: RuntimeHttpEgressRequest,
    ) -> Result<RuntimeHttpEgressResponse, RuntimeHttpEgressError> {
        self.requests.lock().unwrap().push(request.clone());
        self.inner.execute(request).await
    }
}

#[async_trait]
impl brassclaw_host_runtime::ToolCallHttpEgress for RecordingRuntimeHttpEgress {
    async fn execute_for_model_visible_output(
        &self,
        request: RuntimeHttpEgressRequest,
    ) -> Result<RuntimeHttpEgressResponse, RuntimeHttpEgressError> {
        RuntimeHttpEgress::execute(self, request).await
    }
}

#[derive(Debug, Clone)]
struct RecordingNetworkHttpEgress {
    default_body: Vec<u8>,
    response_bodies: Arc<Mutex<VecDeque<Vec<u8>>>>,
    requests: Arc<Mutex<Vec<NetworkHttpRequest>>>,
}

impl RecordingNetworkHttpEgress {
    fn with_body(body: Vec<u8>) -> Self {
        Self {
            default_body: body,
            response_bodies: Arc::new(Mutex::new(VecDeque::new())),
            requests: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn requests(&self) -> Vec<NetworkHttpRequest> {
        self.requests.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl NetworkHttpEgress for RecordingNetworkHttpEgress {
    async fn execute(
        &self,
        request: NetworkHttpRequest,
    ) -> Result<NetworkHttpResponse, NetworkHttpError> {
        let request_bytes = request.body.len() as u64;
        self.requests.lock().unwrap().push(request);
        let body = self
            .response_bodies
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| self.default_body.clone());
        Ok(NetworkHttpResponse {
            status: 200,
            headers: vec![("content-type".to_string(), "application/json".to_string())],
            body: body.clone(),
            usage: NetworkUsage {
                request_bytes,
                response_bytes: body.len() as u64,
                resolved_ip: None,
            },
        })
    }
}

struct RecordingCapabilityResultWriter {
    inner: Arc<ProductLiveCapabilityIo>,
    results: Arc<Mutex<Vec<RecordedCapabilityResult>>>,
}

#[async_trait]
impl LoopCapabilityResultWriter for RecordingCapabilityResultWriter {
    async fn write_capability_result(
        &self,
        write: CapabilityResultWrite<'_>,
    ) -> Result<LoopResultRef, AgentLoopHostError> {
        let capability_id = write.capability_id.clone();
        let output = write.output.clone();
        let result_ref = self.inner.write_capability_result(write).await?;
        self.results.lock().unwrap().push(RecordedCapabilityResult {
            capability_id,
            output,
        });
        Ok(result_ref)
    }

    async fn update_capability_result(
        &self,
        run_context: &LoopRunContext,
        result_ref: &LoopResultRef,
        output: serde_json::Value,
    ) -> Result<(), AgentLoopHostError> {
        self.inner
            .update_capability_result(run_context, result_ref, output.clone())
            .await?;
        self.results.lock().unwrap().push(RecordedCapabilityResult {
            capability_id: CapabilityId::new(
                brassclaw_loop_support::DEFAULT_SPAWN_SUBAGENT_CAPABILITY_ID,
            )
            .map_err(|error| {
                AgentLoopHostError::new(AgentLoopHostErrorKind::Internal, error.to_string())
            })?,
            output,
        });
        Ok(())
    }
}

fn workspace_mounts(permissions: MountPermissions) -> HarnessResult<MountView> {
    Ok(MountView::new(vec![MountGrant::new(
        MountAlias::new("/workspace")?,
        VirtualPath::new("/projects/workspace")?,
        permissions,
    )])?)
}

fn memory_mounts(permissions: MountPermissions) -> HarnessResult<MountView> {
    Ok(MountView::new(vec![MountGrant::new(
        MountAlias::new("/memory")?,
        VirtualPath::new("/memory")?,
        permissions,
    )])?)
}

fn capability_grants(
    grantee: Principal,
    capabilities: &[CapabilityId],
    allowed_effects: Vec<EffectKind>,
    mounts: MountView,
    mount_overrides: &[(CapabilityId, MountView)],
    network: NetworkPolicy,
    secrets: Vec<SecretHandle>,
) -> CapabilitySet {
    CapabilitySet {
        grants: capabilities
            .iter()
            .map(|capability| {
                let mounts = mount_overrides
                    .iter()
                    .find(|(override_capability, _mounts)| override_capability == capability)
                    .map(|(_capability, mounts)| mounts.clone())
                    .unwrap_or_else(|| mounts.clone());
                CapabilityGrant {
                    id: CapabilityGrantId::new(),
                    capability: capability.clone(),
                    grantee: grantee.clone(),
                    issued_by: Principal::HostRuntime,
                    constraints: GrantConstraints {
                        allowed_effects: allowed_effects.clone(),
                        mounts,
                        network: network.clone(),
                        secrets: secrets.clone(),
                        resource_ceiling: None,
                        expires_at: None,
                        max_invocations: None,
                    },
                }
            })
            .collect(),
    }
}

fn host_runtime_harness_error(error: impl std::fmt::Display) -> AgentLoopHostError {
    AgentLoopHostError::new(AgentLoopHostErrorKind::InvalidInvocation, error.to_string())
}

#[derive(Clone)]
pub struct RecordingTestCapabilityPort {
    mode: CapabilityMode,
    expose_spawn_subagent: bool,
    use_subagent_allowed_tool: bool,
    invocations: Arc<Mutex<Vec<CapabilityInvocation>>>,
    next_result: Arc<AtomicUsize>,
    approval_calls: Arc<AtomicUsize>,
}

#[derive(Debug, Clone, Copy)]
enum CapabilityMode {
    Echo,
    ApprovalThenEcho,
    SpawnAuthThenApprovalThenEcho,
}

impl RecordingTestCapabilityPort {
    pub fn echo() -> Self {
        Self::new(CapabilityMode::Echo, false, false)
    }

    pub fn echo_with_spawn_subagent() -> Self {
        Self::new(CapabilityMode::Echo, true, false)
    }

    pub fn approval_then_echo() -> Self {
        Self::new(CapabilityMode::ApprovalThenEcho, false, false)
    }

    pub fn approval_then_echo_with_spawn_subagent() -> Self {
        Self::new(CapabilityMode::ApprovalThenEcho, true, false)
    }

    pub fn approval_then_allowed_tool_with_spawn_subagent() -> Self {
        Self::new(CapabilityMode::ApprovalThenEcho, true, true)
    }

    pub fn spawn_auth_then_approval_then_echo_with_spawn_subagent() -> Self {
        Self::new(CapabilityMode::SpawnAuthThenApprovalThenEcho, true, false)
    }

    pub fn spawn_auth_then_approval_then_allowed_tool_with_spawn_subagent() -> Self {
        Self::new(CapabilityMode::SpawnAuthThenApprovalThenEcho, true, true)
    }

    fn new(
        mode: CapabilityMode,
        expose_spawn_subagent: bool,
        use_subagent_allowed_tool: bool,
    ) -> Self {
        Self {
            mode,
            expose_spawn_subagent,
            use_subagent_allowed_tool,
            invocations: Arc::new(Mutex::new(Vec::new())),
            next_result: Arc::new(AtomicUsize::new(1)),
            approval_calls: Arc::new(AtomicUsize::new(0)),
        }
    }

    fn primary_capability_id(&self) -> CapabilityId {
        let id = if self.use_subagent_allowed_tool {
            READ_FILE_CAPABILITY_ID
        } else {
            TEST_CAPABILITY_ID
        };
        CapabilityId::new(id).expect("valid capability id")
    }

    fn primary_tool_name(&self) -> &'static str {
        if self.use_subagent_allowed_tool {
            SUBAGENT_ALLOWED_TEST_TOOL_NAME
        } else {
            "test_echo"
        }
    }

    fn invocations(&self) -> Vec<CapabilityInvocation> {
        self.invocations.lock().unwrap().clone()
    }

    pub fn invocation_count(&self) -> usize {
        self.invocations.lock().unwrap().len()
    }

    fn capability_allowlist(&self) -> Vec<CapabilityId> {
        let mut allowlist = vec![self.primary_capability_id()];
        if self.expose_spawn_subagent {
            allowlist.push(
                CapabilityId::new(DEFAULT_SPAWN_SUBAGENT_CAPABILITY_ID)
                    .expect("valid capability id"),
            );
        }
        allowlist
    }

    fn completed_result(&self) -> CapabilityOutcome {
        let ordinal = self.next_result.fetch_add(1, Ordering::SeqCst);
        CapabilityOutcome::Completed(CapabilityResultMessage {
            result_ref: brassclaw_turns::LoopResultRef::new(format!("result:test-echo-{ordinal}"))
                .expect("valid result ref"),
            safe_summary: "echo: hi".to_string(),
            progress: brassclaw_turns::run_profile::CapabilityProgress::MadeProgress,
            terminate_hint: false,
        })
    }
}

#[async_trait]
impl LoopCapabilityPort for RecordingTestCapabilityPort {
    fn tool_definitions(&self) -> Result<Vec<ProviderToolDefinition>, AgentLoopHostError> {
        let definitions = vec![ProviderToolDefinition {
            capability_id: self.primary_capability_id(),
            name: self.primary_tool_name().to_string(),
            description: "Echo a test payload".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "message": {"type": "string"}
                }
            }),
        }];
        Ok(definitions)
    }

    async fn register_provider_tool_call(
        &self,
        call: ProviderToolCall,
    ) -> Result<CapabilityCallCandidate, AgentLoopHostError> {
        let capability_id = self.primary_capability_id();
        Ok(CapabilityCallCandidate {
            surface_version: CapabilitySurfaceVersion::new(TEST_CAPABILITY_SURFACE_VERSION)
                .expect("valid surface version"),
            capability_id: capability_id.clone(),
            effective_capability_ids: vec![capability_id],
            input_ref: CapabilityInputRef::new(format!("input:{}", call.id))
                .expect("valid input ref"),
            provider_replay: Some(ProviderToolCallReplay {
                provider_id: call.provider_id,
                provider_model_id: call.provider_model_id,
                provider_turn_id: call.turn_id.unwrap_or_else(|| "trace-turn".to_string()),
                provider_call_id: call.id,
                provider_tool_name: call.name,
                arguments: call.arguments,
                response_reasoning: call.response_reasoning,
                reasoning: call.reasoning,
                signature: call.signature,
            }),
        })
    }

    async fn visible_capabilities(
        &self,
        _request: VisibleCapabilityRequest,
    ) -> Result<VisibleCapabilitySurface, AgentLoopHostError> {
        let descriptors = vec![CapabilityDescriptorView {
            capability_id: self.primary_capability_id(),
            provider: Some(ExtensionId::new("test").expect("valid provider")),
            runtime: RuntimeKind::FirstParty,
            safe_name: self.primary_tool_name().to_string(),
            safe_description: "Echo a test payload".to_string(),
            concurrency_hint: ConcurrencyHint::SafeForParallel,
            parameters_schema: json!({"type": "object"}),
        }];
        Ok(VisibleCapabilitySurface {
            version: CapabilitySurfaceVersion::new(TEST_CAPABILITY_SURFACE_VERSION)
                .expect("valid surface version"),
            descriptors,
        })
    }

    async fn invoke_capability(
        &self,
        request: CapabilityInvocation,
    ) -> Result<CapabilityOutcome, AgentLoopHostError> {
        self.invocations.lock().unwrap().push(request);
        if matches!(self.mode, CapabilityMode::ApprovalThenEcho)
            && self.approval_calls.fetch_add(1, Ordering::SeqCst) == 0
        {
            return Ok(CapabilityOutcome::ApprovalRequired {
                gate_ref: LoopGateRef::new("gate:test-approval").expect("valid gate ref"),
                safe_summary: "test approval required".to_string(),
            });
        }
        if matches!(self.mode, CapabilityMode::SpawnAuthThenApprovalThenEcho) {
            match self.approval_calls.fetch_add(1, Ordering::SeqCst) {
                0 => return Ok(self.completed_result()),
                1 => {
                    return Ok(CapabilityOutcome::ApprovalRequired {
                        gate_ref: LoopGateRef::new("gate:test-approval").expect("valid gate ref"),
                        safe_summary: "test approval required".to_string(),
                    });
                }
                _ => {}
            }
        }
        Ok(self.completed_result())
    }

    async fn invoke_capability_batch(
        &self,
        request: CapabilityBatchInvocation,
    ) -> Result<CapabilityBatchOutcome, AgentLoopHostError> {
        let stop_on_first_suspension = request.stop_on_first_suspension;
        let mut outcomes = Vec::new();
        let mut stopped_on_suspension = false;
        for invocation in request.invocations {
            let outcome = self.invoke_capability(invocation).await?;
            let is_suspension = outcome.is_suspension();
            outcomes.push(outcome);
            if is_suspension && stop_on_first_suspension {
                stopped_on_suspension = true;
                break;
            }
        }
        Ok(CapabilityBatchOutcome {
            outcomes,
            stopped_on_suspension,
        })
    }
}

struct HarnessCapabilityPortFactory {
    port: Arc<RecordingTestCapabilityPort>,
}

#[async_trait]
impl LoopCapabilityPortFactory for HarnessCapabilityPortFactory {
    async fn create_capability_port(
        &self,
        _run_context: &LoopRunContext,
    ) -> Result<Arc<dyn LoopCapabilityPort>, AgentLoopHostError> {
        Ok(self.port.clone())
    }
}

struct StaticCapabilitySurfaceProfileResolver {
    allow_set: CapabilityAllowSet,
}

#[async_trait]
impl CapabilitySurfaceProfileResolver for StaticCapabilitySurfaceProfileResolver {
    async fn resolve(
        &self,
        _run_context: &LoopRunContext,
    ) -> Result<CapabilityAllowSet, CapabilityResolveError> {
        Ok(self.allow_set.clone())
    }
}

struct EmptyIdentityContextSource;

#[async_trait]
impl HostIdentityContextSource for EmptyIdentityContextSource {
    async fn load_identity_candidates(
        &self,
        _run_context: &LoopRunContext,
        _mode: PromptMode,
    ) -> Result<Vec<HostIdentityContextCandidate>, HostIdentityContextBuildError> {
        Ok(Vec::new())
    }
}

fn product_scope() -> ResourceScope {
    test_product_scope("tenant-e2e", "host-user", "agent-e2e", Some("project-e2e"))
}

pub fn test_product_scope(
    tenant_id: &str,
    host_user_id: &str,
    agent_id: &str,
    project_id: Option<&str>,
) -> ResourceScope {
    resource_scope(
        TenantId::new(tenant_id).expect("valid tenant"),
        UserId::new(host_user_id).expect("valid user"),
        AgentId::new(agent_id).expect("valid agent"),
        project_id.map(|id| ProjectId::new(id).expect("valid project")),
    )
}

fn binding_request(
    ingress: &RebornTestIngress,
    conversation_id: &str,
) -> HarnessResult<ResolveBindingRequest> {
    binding_request_with_trigger(ingress, conversation_id, ProductTriggerReason::DirectChat)
}

fn binding_request_with_trigger(
    ingress: &RebornTestIngress,
    conversation_id: &str,
    trigger: ProductTriggerReason,
) -> HarnessResult<ResolveBindingRequest> {
    binding_request_with_trigger_and_actor(ingress, conversation_id, "alice", trigger)
}

fn binding_request_with_trigger_and_actor(
    ingress: &RebornTestIngress,
    conversation_id: &str,
    actor_id: &str,
    trigger: ProductTriggerReason,
) -> HarnessResult<ResolveBindingRequest> {
    let envelope = ingress.verified_text_envelope_with_trigger(
        "binding-probe",
        actor_id,
        conversation_id,
        "hi",
        trigger,
    )?;
    Ok(binding_request_from_envelope(&envelope))
}

fn binding_request_from_envelope(envelope: &ProductInboundEnvelope) -> ResolveBindingRequest {
    ResolveBindingRequest {
        adapter_id: envelope.adapter_id().clone(),
        installation_id: envelope.installation_id().clone(),
        external_actor_ref: envelope.external_actor_ref().clone(),
        external_conversation_ref: envelope.external_conversation_ref().clone(),
        external_event_id: envelope.external_event_id().clone(),
        route_kind: route_kind_for_envelope(envelope),
        auth_claim: envelope.auth_claim().clone(),
    }
}

fn thread_scope_from_binding(binding: &ResolvedBinding) -> HarnessResult<ThreadScope> {
    thread_scope_from_binding_with_route_kind(binding, ProductConversationRouteKind::Direct)
}

fn thread_scope_from_binding_with_route_kind(
    binding: &ResolvedBinding,
    _route_kind: ProductConversationRouteKind,
) -> HarnessResult<ThreadScope> {
    Ok(ThreadScope {
        tenant_id: binding.tenant_id.clone(),
        agent_id: binding
            .agent_id
            .clone()
            .ok_or("resolved binding missing agent id")?,
        project_id: binding.project_id.clone(),
        owner_user_id: binding.subject_user_id.clone(),
    })
}

fn route_kind_for_envelope(envelope: &ProductInboundEnvelope) -> ProductConversationRouteKind {
    match envelope.payload() {
        ProductInboundPayload::UserMessage(message) => route_kind_for_trigger(message.trigger),
        ProductInboundPayload::Command(command) => route_kind_for_trigger(command.trigger),
        _ => ProductConversationRouteKind::Direct,
    }
}

fn route_kind_for_trigger(trigger: ProductTriggerReason) -> ProductConversationRouteKind {
    match trigger {
        ProductTriggerReason::DirectChat => ProductConversationRouteKind::Direct,
        ProductTriggerReason::BotMention
        | ProductTriggerReason::ReplyToBot
        | ProductTriggerReason::BotCommand
        | ProductTriggerReason::LinkedThreadAction => ProductConversationRouteKind::Shared,
    }
}

pub fn trace_tool_call_response() -> brassclaw_loop_support::HostManagedModelResponse {
    brassclaw_loop_support::HostManagedModelResponse {
        safe_text_deltas: Vec::new(),
        safe_reasoning_deltas: Vec::new(),
        usage: None,
        output: ParentLoopOutput::CapabilityCalls(vec![CapabilityCallCandidate {
            surface_version: CapabilitySurfaceVersion::new(TEST_CAPABILITY_SURFACE_VERSION)
                .expect("valid surface version"),
            capability_id: CapabilityId::new(TEST_CAPABILITY_ID).expect("valid capability id"),
            effective_capability_ids: vec![
                CapabilityId::new(TEST_CAPABILITY_ID).expect("valid capability id"),
            ],
            input_ref: CapabilityInputRef::new("input:trace-call-1").expect("valid input ref"),
            provider_replay: Some(ProviderToolCallReplay {
                provider_id: "trace_replay".to_string(),
                provider_model_id: "trace_replay".to_string(),
                provider_turn_id: "trace-turn".to_string(),
                provider_call_id: "call-1".to_string(),
                provider_tool_name: "test_echo".to_string(),
                arguments: json!({"message": "hi"}),
                response_reasoning: None,
                reasoning: None,
                signature: None,
            }),
        }]),
    }
}

pub fn assert_milestone_order(
    milestones: &[LoopHostMilestone],
    before: impl Fn(&LoopHostMilestoneKind) -> bool,
    after: impl Fn(&LoopHostMilestoneKind) -> bool,
) {
    let before_index = milestones
        .iter()
        .position(|milestone| before(&milestone.kind))
        .expect("before milestone should be present");
    let after_index = milestones
        .iter()
        .position(|milestone| after(&milestone.kind))
        .expect("after milestone should be present");
    assert!(
        before_index < after_index,
        "expected milestone order, got {:?}",
        milestones
            .iter()
            .map(|milestone| milestone.kind.kind_name())
            .collect::<Vec<_>>()
    );
}
