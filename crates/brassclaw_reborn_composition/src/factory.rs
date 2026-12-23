// arch-exempt: large_file, needs Reborn composition helper extraction, plan #4469
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::product_auth_durable::{FilesystemAuthProductServices, UnavailableAuthProviderClient};
#[cfg(feature = "postgres")]
use brassclaw_authorization::FilesystemCapabilityLeaseStore;
use brassclaw_authorization::GrantAuthorizer;
use brassclaw_authorization::InMemoryCapabilityLeaseStore;
#[cfg(feature = "postgres")]
use brassclaw_authorization::PgCapabilityLeaseStore;
use brassclaw_conversations::{
    AdapterInstallationId, AdapterKind, ConversationActorPairingService, ExternalActorRef,
};
use brassclaw_conversations::{InboundTurnError, RebornFilesystemConversationServices};
use brassclaw_events::{
    DurableAuditLog, DurableEventLog, InMemoryDurableAuditLog, InMemoryDurableEventLog,
};
use brassclaw_extensions::{
    ExtensionInstallationStore, ExtensionLifecycleService, ExtensionRegistry,
};
use brassclaw_filesystem::InMemoryBackend;
use brassclaw_filesystem::{
    BackendCapabilities, BackendId, BackendKind, CompositeRootFilesystem, ContentKind, IndexPolicy,
    MountDescriptor, RootFilesystem, StorageClass,
};
use brassclaw_filesystem::{LocalFilesystem, ScopedFilesystem};
use brassclaw_host_api::runtime_policy::{FilesystemBackendKind, ProcessBackendKind, SecretMode};
use brassclaw_host_api::{
    EffectKind, ExtensionId, HostPath, MountPermissions, MountView, PackageId, RuntimeHttpEgress,
    UserId, VirtualPath,
};
use brassclaw_host_runtime::{
    CapabilitySurfaceVersion, FirstPartyCapabilityRegistry, HostRuntimeHttpEgressPort,
    HostRuntimeServices, LocalHostProcessPort, ProductAuthProviderRuntimePorts, TriggerCreateHook,
    builtin_first_party_handlers_with_trigger_create_hook, builtin_first_party_package,
};
use brassclaw_processes::ProcessServices;
use brassclaw_product_workflow::ProductAuthTurnGateResumeDispatcher;
use brassclaw_resources::InMemoryResourceGovernor;
#[cfg(feature = "postgres")]
use brassclaw_resources::{FilesystemResourceGovernorStore, PersistentResourceGovernor};
use brassclaw_run_state::{InMemoryApprovalRequestStore, InMemoryRunStateStore};
#[cfg(feature = "postgres")]
use brassclaw_secrets::FilesystemCredentialBroker;
use brassclaw_secrets::FilesystemSecretStore;
use brassclaw_secrets::SecretStore;
use brassclaw_threads::InMemorySessionThreadService;
use brassclaw_threads::SessionThreadService;
use brassclaw_triggers::{
    TRIGGER_TRUSTED_ADAPTER_INSTALLATION_ID, TRIGGER_TRUSTED_ADAPTER_KIND,
    TRIGGER_TRUSTED_EXTERNAL_ACTOR_NAMESPACE, TriggerError, TriggerRecord, TriggerRepository,
};
use brassclaw_trust::{AdminConfig, AdminEntry, HostTrustAssignment, HostTrustPolicy};
use brassclaw_turns::{CheckpointStateStore, DefaultTurnCoordinator, LoopCheckpointStore};
use brassclaw_turns::{
    InMemoryCheckpointStateStore, InMemoryLoopCheckpointStore, InMemoryTurnStateStore,
};

use crate::RebornProductAuthServicePorts;
use crate::default_system_prompt::seed_default_system_prompt;
use crate::input::{RebornRuntimeProcessBinding, RebornStorageInput};
use crate::local_dev_capability_policy::local_dev_capability_policy;
use crate::local_dev_mounts::{
    ambient_workspace_mount_view, memory_mount_view, skill_management_mount_view,
};
#[cfg(feature = "postgres")]
use crate::pg_auth_product_services::PgAuthProductServices;
use crate::product_auth_providers::{OAuthProviderComposition, compose_provider_client};
use crate::product_auth_runtime_credentials::ProductAuthRuntimeCredentialResolver;
use crate::{
    RebornAuthContinuationDispatcher, RebornBuildError, RebornBuildInput, RebornFacadeReadiness,
    RebornProductAuthServices, RebornReadiness, RebornReadinessState, RebornWorkerReadiness,
};
use crate::{
    available_extensions::{
        AvailableExtensionCatalog, gmail_manifest_digest, google_calendar_manifest_digest,
        notion_mcp_manifest_digest, web_access_manifest_digest,
    },
    extension_installation_store::FilesystemExtensionInstallationStore,
    extension_lifecycle::{
        ActiveExtensionPublisher, RebornLocalExtensionManagementPort,
        restore_extension_lifecycle_state,
    },
    extension_lifecycle_capabilities::{
        extend_builtin_first_party_package, insert_handlers as insert_extension_lifecycle_handlers,
    },
    gsuite::{
        ProductAuthRuntimeGsuiteCredentialStager, register_bundled_gsuite_first_party_handlers,
    },
    web_access::register_bundled_web_access_first_party_handlers,
};

pub(crate) type LocalDevRootFilesystem = CompositeRootFilesystem;

/// Output of [`build_local_dev_root_filesystem`]: the composed local-dev
/// root filesystem. The hybrid production path keeps local project files
/// while mounting durable memory on its existing Postgres pool.
struct LocalDevRootFilesystemBundle {
    filesystem: Arc<LocalDevRootFilesystem>,
}

const LOCAL_DEV_DEFAULT_SYSTEM_PROMPT_PATH: &str = "system/prompts/default-system.md";
const LOCAL_DEV_SECRETS_MASTER_KEY_PATH: &str = ".reborn-local-dev-secrets-master-key";

pub(crate) type LocalDevTurnStateStore = InMemoryTurnStateStore;

type LocalDevResourceGovernor = InMemoryResourceGovernor;

type LocalDevRunStateStore = InMemoryRunStateStore;

pub(crate) type LocalDevApprovalRequestStore = InMemoryApprovalRequestStore;

pub(crate) type LocalDevCapabilityLeaseStore = InMemoryCapabilityLeaseStore;

type LocalDevProcessServices = ProcessServices<
    brassclaw_processes::InMemoryProcessStore,
    brassclaw_processes::InMemoryProcessResultStore,
>;

fn apply_runtime_process_binding<F, G, S, R>(
    services: HostRuntimeServices<F, G, S, R>,
    binding: RebornRuntimeProcessBinding,
) -> HostRuntimeServices<F, G, S, R>
where
    F: brassclaw_filesystem::RootFilesystem + 'static,
    G: brassclaw_resources::ResourceGovernor + 'static,
    S: brassclaw_processes::ProcessStore + 'static,
    R: brassclaw_processes::ProcessResultStore + 'static,
{
    match binding {
        RebornRuntimeProcessBinding::None => services,
        RebornRuntimeProcessBinding::TenantSandbox { process_port } => {
            services.with_tenant_sandbox_process_port(process_port)
        }
    }
}

fn local_dev_process_port_for_policy(
    runtime_policy: &Option<brassclaw_host_api::runtime_policy::EffectiveRuntimePolicy>,
    workspace_root: &Path,
    host_home_root: Option<&LocalDevHostHomeRoot>,
) -> Option<LocalHostProcessPort> {
    let runtime_policy = runtime_policy.as_ref()?;
    if runtime_policy.process_backend != ProcessBackendKind::LocalHost {
        return None;
    }
    let mut process_port = if runtime_policy.secret_mode == SecretMode::InheritedEnv {
        LocalHostProcessPort::new_inherited_env()
    } else {
        LocalHostProcessPort::new()
    }
    .with_workdir_alias("/workspace", workspace_root);
    if let Some(host_home_root) = host_home_root {
        process_port =
            process_port.with_workdir_alias("/host", host_home_root.canonical_root.clone());
        for alias in host_home_root.aliases() {
            let alias_str = match alias.to_str() {
                Some(s) => s,
                None => {
                    tracing::debug!(alias = ?alias, "skipping non-UTF-8 host home alias");
                    continue;
                }
            };
            process_port = process_port.with_workdir_alias(alias_str, alias.to_path_buf());
        }
    }
    Some(process_port)
}

fn require_product_auth_runtime_ports<F, G, S, R>(
    services: &HostRuntimeServices<F, G, S, R>,
) -> Result<ProductAuthProviderRuntimePorts, RebornBuildError>
where
    F: brassclaw_filesystem::RootFilesystem + 'static,
    G: brassclaw_resources::ResourceGovernor + 'static,
    S: brassclaw_processes::ProcessStore + 'static,
    R: brassclaw_processes::ProcessResultStore + 'static,
{
    services
        .product_auth_provider_runtime_ports()
        .ok_or_else(|| RebornBuildError::InvalidConfig {
            reason: "product auth runtime ports unavailable; host runtime must be configured with HTTP egress and a secret store".to_string(),
        })
}

#[cfg(feature = "postgres")]
pub(crate) fn apply_production_runtime_process_binding<F, G, S, R>(
    services: HostRuntimeServices<F, G, S, R>,
    binding: RebornRuntimeProcessBinding,
) -> HostRuntimeServices<F, G, S, R>
where
    F: brassclaw_filesystem::RootFilesystem + 'static,
    G: brassclaw_resources::ResourceGovernor + 'static,
    S: brassclaw_processes::ProcessStore + 'static,
    R: brassclaw_processes::ProcessResultStore + 'static,
{
    match binding {
        RebornRuntimeProcessBinding::None => services,
        RebornRuntimeProcessBinding::TenantSandbox { process_port } => {
            services.with_production_tenant_sandbox_process_port(process_port)
        }
    }
}

pub struct RebornServices {
    #[cfg(all(feature = "postgres", feature = "root-llm-provider"))]
    pub(crate) memory_embedding_source: Option<Arc<brassclaw_memory::EmbeddingProviderSourceSlot>>,
    #[cfg(all(feature = "postgres", feature = "skills-db"))]
    pub(crate) source_inspection: Option<Arc<crate::source_inspection::ContainedSourceInspection>>,
    #[cfg(all(feature = "postgres", feature = "skills-db"))]
    pub(crate) primitive_settings:
        Option<Arc<crate::host_primitive_settings::AcknowledgedPrimitiveSettings>>,
    #[cfg(all(feature = "postgres", feature = "skills-db"))]
    pub(crate) http_client_cache_control: Option<brassclaw_network::HttpClientCacheControl>,
    #[cfg(all(feature = "postgres", feature = "skills-db"))]
    pub(crate) monty_kernel: Option<Arc<dyn crate::monty_kernel::MontyKernelSnapshot>>,
    #[cfg(all(feature = "postgres", feature = "skills-db"))]
    pub(crate) tool_credential_sources:
        Option<Arc<crate::task_tool_credentials::ToolCredentialSourceOwner>>,
    pub host_runtime: Option<Arc<dyn brassclaw_host_runtime::HostRuntime>>,
    pub turn_coordinator: Option<Arc<dyn brassclaw_turns::TurnCoordinator>>,
    pub product_auth: Option<Arc<RebornProductAuthServices>>,
    pub readiness: RebornReadiness,
    pub(crate) local_runtime: Option<Arc<RebornLocalRuntimeServices>>,
    /// Postgres connection pool threaded from the production build path so
    /// `build_reborn_runtime` can pass it to the hooks predicate-state backend
    /// (`PostgresPredicateStateBackend`) instead of the in-memory fallback.
    /// `None` in local-dev until embedded PG is wired (Phase 6).
    #[cfg(feature = "postgres")]
    pub(crate) pg_pool: Option<Arc<deadpool_postgres::Pool>>,
    #[cfg(feature = "postgres")]
    pub(crate) doc_sync: crate::doc_sync_watcher::DocSyncOwner,
    /// Shared scoped secret store. Exposed so runtime-level features (e.g.
    /// operator LLM-key storage) can reuse the same instance product-auth uses
    /// rather than standing up a second authority.
    #[cfg(feature = "root-llm-provider")]
    pub(crate) secret_store: Arc<dyn SecretStore>,
    #[cfg(all(feature = "postgres", feature = "root-llm-provider"))]
    pg_secret_store: Option<Arc<brassclaw_secrets::PgSecretStore>>,
    /// Postgres-backed safety config store (production path).
    #[cfg(feature = "postgres")]
    pub(crate) pg_safety_config_store: Option<Arc<brassclaw_product_workflow::PgSafetyConfigStore>>,
    /// Postgres-backed token settings store (production path).
    #[cfg(feature = "postgres")]
    pub(crate) pg_token_settings_store:
        Option<Arc<crate::pg_token_settings_store::PgTokenSettingsStore>>,
    /// Trigger repository for the automation facade (fire_now path).
    pub(crate) trigger_repository: Option<Arc<dyn brassclaw_triggers::TriggerRepository>>,
    /// Trusted submitter for manual trigger fire (fire_now path).
    pub(crate) trusted_submitter: Option<Arc<dyn brassclaw_triggers::TrustedTriggerFireSubmitter>>,
    /// Prompt materializer for manual trigger fire (fire_now path).
    pub(crate) trigger_materializer: Option<Arc<dyn brassclaw_triggers::TriggerPromptMaterializer>>,
}

impl RebornServices {
    #[cfg(feature = "root-llm-provider")]
    pub(crate) fn llm_key_store(&self) -> crate::LlmKeyStore {
        #[cfg(feature = "postgres")]
        if let Some(store) = &self.pg_secret_store {
            return crate::LlmKeyStore::new_postgres(store.clone());
        }
        crate::LlmKeyStore::new(self.secret_store())
    }
    /// The shared scoped secret store backing this composition.
    #[cfg(feature = "root-llm-provider")]
    pub(crate) fn secret_store(&self) -> Arc<dyn SecretStore> {
        Arc::clone(&self.secret_store)
    }

    /// The Postgres connection pool, if this composition uses a Postgres backend.
    #[cfg(feature = "postgres")]
    pub fn pg_pool(&self) -> Option<&Arc<deadpool_postgres::Pool>> {
        self.pg_pool.as_ref()
    }
}

pub(crate) struct RebornLocalRuntimeServices {
    pub(crate) approval_requests: Arc<LocalDevApprovalRequestStore>,
    pub(crate) capability_leases: Arc<LocalDevCapabilityLeaseStore>,
    pub(crate) turn_state: Arc<LocalDevTurnStateStore>,
    pub(crate) trigger_repository: Arc<dyn TriggerRepository>,
    pub(crate) trigger_conversation_services:
        tokio::sync::OnceCell<RebornFilesystemConversationServices>,
    pub(crate) checkpoint_state_store: Arc<dyn CheckpointStateStore>,
    pub(crate) loop_checkpoint_store: Arc<dyn LoopCheckpointStore>,
    pub(crate) thread_service: Arc<dyn SessionThreadService>,
    /// Resource governor handle used by the budget accountant. Kept here
    /// separately from the type-erased `dyn HostRuntime` so the runtime
    /// composer can construct a `GovernorBackedAccountant` without losing
    /// the concrete governor type. Wired through #3841 follow-up "A1: wire
    /// GovernorBackedAccountant into production composition".
    pub(crate) resource_governor: Arc<dyn brassclaw_resources::ResourceGovernor>,
    /// Sink that receives `BudgetEvent`s from the governor. Composition
    /// hands this to downstream consumers (audit log, SSE projection)
    /// without forcing the governor to know about them. Wired through
    /// #3841 follow-up "A2: project BudgetEvent into the gateway event
    /// stream".
    #[allow(dead_code)]
    pub(crate) budget_event_sink: Arc<dyn brassclaw_resources::BudgetEventSink>,
    /// Same sink as `budget_event_sink` but typed as the concrete
    /// `InMemoryBudgetEventSink` so the runtime can expose `drain()` /
    /// `snapshot()` to tests without leaking the concrete type into the
    /// production `BudgetEventSink` boundary.
    #[allow(dead_code)]
    pub(crate) in_memory_budget_event_sink: Arc<brassclaw_resources::InMemoryBudgetEventSink>,
    /// Broadcast sink production callers can subscribe against once a
    /// real projection caller lands (review feedback Thermo-Nuclear
    /// #3: the speculative `src/bridge/budget_events.rs` helper plus
    /// `AppEvent::Budget` variant were removed pending an owner that
    /// actually spawns a projection task with shutdown cancellation).
    /// Composition fans every BudgetEvent through this alongside the
    /// in-memory sink so tests can still inspect history.
    pub(crate) broadcast_budget_event_sink: Arc<brassclaw_resources::BroadcastBudgetEventSink>,
    /// Approval-gate store used to surface `BudgetApprovalRequired` to a
    /// user. Stays in-memory in local-dev; production composition will
    /// swap in the filesystem-backed `FilesystemBudgetGateStore`.
    #[allow(dead_code)]
    pub(crate) budget_gate_store: Arc<dyn brassclaw_resources::BudgetGateStore>,
    // LocalSingleUser-only for now. Production and multi-tenant lifecycle
    // wiring need scoped storage/registry ownership before this is reused
    // outside local-dev composition. Tracked in #4091.
    pub(crate) extension_management: Option<Arc<RebornLocalExtensionManagementPort>>,
    pub(crate) runtime_http_egress: Option<Arc<dyn RuntimeHttpEgress>>,
    pub(crate) host_runtime_http_egress: Option<HostRuntimeHttpEgressPort>,
    pub(crate) skill_mounts: MountView,
    pub(crate) memory_mounts: MountView,
    pub(crate) subagent_goal_filesystem: Arc<ScopedFilesystem<LocalDevRootFilesystem>>,
    /// Tenant-scoped root filesystem used for third-party extension hook
    /// discovery (`/system/extensions/<tenant>`). The runtime derives the
    /// discovery root from the authenticated tenant id; this is the same
    /// backend the rest of local-dev composition uses.
    pub(crate) extension_filesystem: Arc<LocalDevRootFilesystem>,
    pub(crate) workspace_mounts: MountView,
    pub(crate) local_dev_storage_root: PathBuf,
    pub(crate) default_system_prompt_path: PathBuf,
    pub(crate) event_log: Arc<dyn DurableEventLog>,
    pub(crate) audit_log: Arc<dyn DurableAuditLog>,
    /// Canonical registry shared by capability dispatch and hook activation.
    pub(crate) extension_registry: Arc<ExtensionRegistry>,
    /// Shared content-cache bridge slot updated per turn by the capability port
    /// decorator and read by the `fetch_cached_content` first-party handler.
    pub(crate) content_cache_slot: brassclaw_reborn::content_cache_port::CurrentCacheBridgeSlot,
    /// Shared plan-state slot updated after each completed run by the
    /// plan library post-turn bridge. The `PlanLibraryService` reads it.
    pub(crate) plan_state_slot: crate::plan_library::CurrentPlanStateSlot,
}

impl RebornLocalRuntimeServices {
    pub(crate) async fn durable_trigger_conversation_services(
        &self,
    ) -> Result<RebornFilesystemConversationServices, InboundTurnError> {
        let filesystem = Arc::clone(&self.subagent_goal_filesystem);
        self.trigger_conversation_services
            .get_or_try_init(|| async move {
                RebornFilesystemConversationServices::new(filesystem).await
            })
            .await
            .cloned()
    }
}

/// All PG-backed stores needed by [`build_reborn_runtime`] on the production
/// postgres path (no local-dev filesystem substrate).
///
/// Constructed by [`build_pg_runtime_stores`]; consumed by the postgres branch
/// in `build_reborn_runtime` instead of `RebornLocalRuntimeServices`.
#[cfg(feature = "postgres")]
pub(crate) struct PgRuntimeStores {
    #[cfg(feature = "skills-db")]
    pub(crate) resource_store_settings:
        Arc<crate::resource_store_settings::AcknowledgedResourceStoreSettings>,
    pub(crate) turn_state: Arc<brassclaw_turns::PgTurnStateStore>,
    pub(crate) checkpoint_state_store: Arc<dyn brassclaw_turns::CheckpointStateStore>,
    pub(crate) loop_checkpoint_store: Arc<dyn brassclaw_turns::LoopCheckpointStore>,
    pub(crate) approval_requests: Arc<brassclaw_approvals::pg_store::PgApprovalRequestStore>,
    pub(crate) capability_leases: Arc<brassclaw_authorization::PgCapabilityLeaseStore>,
    pub(crate) resource_governor: Arc<dyn brassclaw_resources::ResourceGovernor>,
    pub(crate) budget_gate_store: Arc<dyn brassclaw_resources::BudgetGateStore>,
    pub(crate) budget_event_sink: Arc<dyn brassclaw_resources::BudgetEventSink>,
    #[cfg(any(test, feature = "test-support"))]
    pub(crate) in_memory_budget_event_sink: Arc<brassclaw_resources::InMemoryBudgetEventSink>,
    pub(crate) broadcast_budget_event_sink: Arc<brassclaw_resources::BroadcastBudgetEventSink>,
    pub(crate) event_log: Arc<dyn brassclaw_events::DurableEventLog>,
    pub(crate) audit_log: Arc<dyn brassclaw_events::DurableAuditLog>,
    pub(crate) local_dev_storage_root: PathBuf,
    pub(crate) default_system_prompt_path: PathBuf,
    pub(crate) trigger_repository: Arc<brassclaw_triggers::PostgresTriggerRepository>,
}

/// Construct all PG-backed runtime stores for the production postgres path.
///
/// `reborn_home` is the resolved Reborn state root (same value passed to
/// `build_reborn_runtime`).  The prompt path is derived from it exactly as
/// the local-dev path does.
#[cfg(feature = "postgres")]
pub(crate) async fn build_pg_runtime_stores(
    pool: Arc<deadpool_postgres::Pool>,
    reborn_home: &std::path::Path,
    tenant_id: &str,
) -> Result<PgRuntimeStores, RebornBuildError> {
    let turn_state = brassclaw_turns::PgTurnStateStore::new(Arc::clone(&pool), tenant_id);
    #[cfg(feature = "skills-db")]
    let turn_state = turn_state.with_admission_commit_participant(Arc::new(
        crate::pg_transcript_admission::PgTranscriptAdmission::new(Arc::clone(&pool), tenant_id),
    ));
    let turn_state = Arc::new(turn_state);
    let checkpoint_state_store: Arc<dyn brassclaw_turns::CheckpointStateStore> = Arc::new(
        brassclaw_loop_support::PgCheckpointStateStore::new(Arc::clone(&pool), tenant_id),
    );
    // PgTurnStateStore implements LoopCheckpointStore — reuse the same instance.
    let loop_checkpoint_store: Arc<dyn brassclaw_turns::LoopCheckpointStore> =
        Arc::clone(&turn_state) as Arc<dyn brassclaw_turns::LoopCheckpointStore>;
    let approval_requests = Arc::new(brassclaw_approvals::pg_store::PgApprovalRequestStore::new(
        Arc::clone(&pool),
        tenant_id,
    ));
    let capability_leases = Arc::new(PgCapabilityLeaseStore::new(Arc::clone(&pool), tenant_id));
    let BudgetSinks {
        budget_event_sink,
        in_memory_budget_event_sink,
        broadcast_budget_event_sink,
        budget_gate_store: _,
    } = build_budget_sinks();
    #[cfg(not(any(test, feature = "test-support")))]
    drop(in_memory_budget_event_sink);
    #[cfg(feature = "skills-db")]
    let resource_store_settings =
        Arc::new(crate::resource_store_settings::AcknowledgedResourceStoreSettings::new());
    let pg_governor_store =
        brassclaw_resources::PgResourceGovernorStore::new(Arc::clone(&pool), tenant_id);
    #[cfg(feature = "skills-db")]
    let pg_governor_store = pg_governor_store.with_settings_source(resource_store_settings.clone());
    let resource_governor: Arc<dyn brassclaw_resources::ResourceGovernor> = Arc::new(
        brassclaw_resources::PersistentResourceGovernor::new(pg_governor_store)
            .with_event_sink(Arc::clone(&budget_event_sink)),
    );
    let pg_gate_store = brassclaw_resources::PgBudgetGateStore::new(Arc::clone(&pool), tenant_id);
    #[cfg(feature = "skills-db")]
    let pg_gate_store = pg_gate_store.with_settings_source(resource_store_settings.clone());
    let budget_gate_store: Arc<dyn brassclaw_resources::BudgetGateStore> = Arc::new(pg_gate_store);
    let event_log: Arc<dyn brassclaw_events::DurableEventLog> = Arc::new(
        brassclaw_reborn_event_store::PgDurableEventLog::new(Arc::clone(&pool), tenant_id),
    );
    let audit_log: Arc<dyn brassclaw_events::DurableAuditLog> = Arc::new(
        brassclaw_reborn_event_store::PgDurableAuditLog::new(Arc::clone(&pool), tenant_id),
    );
    // Derive storage root and default prompt path the same way as local-dev.
    let local_dev_storage_root = reborn_home.join("db");
    let default_system_prompt_path = local_dev_default_system_prompt_path(&local_dev_storage_root);
    // Ensure the default system prompt exists (idempotent — already seeded on
    // first run but may not be present in a fresh PG-only deployment).
    seed_default_system_prompt(&local_dev_storage_root, &default_system_prompt_path).map_err(
        |error| RebornBuildError::InvalidConfig {
            reason: format!("failed to seed default system prompt: {error}"),
        },
    )?;
    let trigger_repository = Arc::new(brassclaw_triggers::PostgresTriggerRepository::new(
        (*pool).clone(),
    ));
    Ok(PgRuntimeStores {
        #[cfg(feature = "skills-db")]
        resource_store_settings,
        turn_state,
        checkpoint_state_store,
        loop_checkpoint_store,
        approval_requests,
        capability_leases,
        resource_governor,
        budget_gate_store,
        budget_event_sink,
        #[cfg(any(test, feature = "test-support"))]
        in_memory_budget_event_sink,
        broadcast_budget_event_sink,
        event_log,
        audit_log,
        local_dev_storage_root,
        default_system_prompt_path,
        trigger_repository,
    })
}

struct RebornLocalDevStoreGraph {
    run_state: Arc<LocalDevRunStateStore>,
    approval_requests: Arc<LocalDevApprovalRequestStore>,
    capability_leases: Arc<LocalDevCapabilityLeaseStore>,
    turn_state: Arc<LocalDevTurnStateStore>,
    local_runtime: Arc<RebornLocalRuntimeServices>,
    resource_governor: Arc<LocalDevResourceGovernor>,
    process_services: LocalDevProcessServices,
    trigger_repository: Arc<dyn TriggerRepository>,
}

struct RebornLocalDevStoreGraphInput {
    filesystem: Arc<LocalDevRootFilesystem>,
    workspace_mounts: MountView,
    local_dev_storage_root: PathBuf,
    default_system_prompt_path: PathBuf,
    trigger_repository: Arc<dyn TriggerRepository>,
    extension_registry: Arc<ExtensionRegistry>,
}

impl std::fmt::Debug for RebornServices {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RebornServices")
            .field("host_runtime", &self.host_runtime.is_some())
            .field("turn_coordinator", &self.turn_coordinator.is_some())
            .field("product_auth", &self.product_auth.is_some())
            .field("readiness", &self.readiness)
            .field("local_runtime", &self.local_runtime.is_some())
            .finish()
    }
}

impl RebornServices {
    pub fn disabled() -> Self {
        Self {
            #[cfg(all(feature = "postgres", feature = "root-llm-provider"))]
            memory_embedding_source: None,
            #[cfg(all(feature = "postgres", feature = "skills-db"))]
            source_inspection: None,
            #[cfg(all(feature = "postgres", feature = "skills-db"))]
            primitive_settings: None,
            #[cfg(all(feature = "postgres", feature = "skills-db"))]
            http_client_cache_control: None,
            #[cfg(all(feature = "postgres", feature = "skills-db"))]
            monty_kernel: None,
            #[cfg(all(feature = "postgres", feature = "skills-db"))]
            tool_credential_sources: None,
            host_runtime: None,
            turn_coordinator: None,
            product_auth: None,
            readiness: RebornReadiness::disabled(),
            local_runtime: None,
            #[cfg(feature = "postgres")]
            pg_pool: None,
            #[cfg(feature = "postgres")]
            doc_sync: crate::doc_sync_watcher::DocSyncOwner::unconfigured(),
            #[cfg(feature = "root-llm-provider")]
            secret_store: Arc::new(brassclaw_secrets::InMemorySecretStore::new()),
            #[cfg(all(feature = "postgres", feature = "root-llm-provider"))]
            pg_secret_store: None,
            #[cfg(feature = "postgres")]
            pg_safety_config_store: None,
            #[cfg(feature = "postgres")]
            pg_token_settings_store: None,
            trigger_repository: None,
            trusted_submitter: None,
            trigger_materializer: None,
        }
    }
}

pub async fn build_reborn_services(
    input: RebornBuildInput,
) -> Result<RebornServices, RebornBuildError> {
    tracing::debug!(owner_id = %input.owner_id, "building Reborn composition facades");
    // Disabled input → return a no-op runtime (used in tests).
    if let RebornStorageInput::Disabled = &input.storage {
        return Ok(RebornServices::disabled());
    }
    // Postgres input: build the local-dev filesystem substrate on top of the
    // PG pool (the production `brassclaw serve` path).  The local-dev
    // filesystem provides workspace, skills, hooks and extension infrastructure;
    // `build_reborn_runtime` picks up the pool from `services.pg_pool` to use
    // PG-backed stores for all durable state.
    #[cfg(feature = "postgres")]
    if let RebornStorageInput::Postgres {
        pool,
        url,
        reborn_home,
        ..
    } = &input.storage
    {
        // When a production trust policy is present alongside a runtime policy,
        // enforce the process-binding contract up-front before touching the DB.
        // `validate_for_production_policy` returns an error when the policy
        // requires a TenantSandbox backend but no binding was supplied (or vice
        // versa). This is the fail-closed gate that the facade_factory tests
        // exercise via `require_runtime_http_egress` / `required_runtime_backends`.
        if input.production_trust_policy.is_some()
            && let Some(ref runtime_policy) = input.runtime_policy
        {
            input
                .runtime_process_binding
                .validate_for_production_policy(runtime_policy)
                .map_err(|e| RebornBuildError::InvalidConfig {
                    reason: e.to_string(),
                })?;
        }
        let local_root = reborn_home.join("db");
        let local_input = RebornBuildInput::local_dev(input.owner_id.clone(), local_root);
        let effective_tenant_id = input.tenant_id.as_deref().unwrap_or("reborn-cli");
        let local_input = transfer_build_input_extras(local_input, &input);
        let pg_pool_arc = Arc::new(pool.clone());
        // Run schema migrations before any PG-backed store (extension install,
        // secret, credential, trigger, etc.) attempts to query the DB.
        brassclaw_pg::migrations::run_migrations(&pg_pool_arc)
            .await
            .map_err(|e| RebornBuildError::InvalidConfig {
                reason: format!("postgres schema migrations failed: {e}"),
            })?;
        #[cfg(feature = "root-llm-provider")]
        crate::PgProviderRepo::new(pool.clone(), effective_tenant_id)
            .initialize()
            .await
            .map_err(|_| RebornBuildError::InvalidConfig {
                reason: "provider data initialization failed".into(),
            })?;
        let mut services = build_local_dev(local_input, Some(Arc::clone(&pg_pool_arc))).await?;
        services.pg_pool = Some(Arc::clone(&pg_pool_arc));
        services.doc_sync = crate::doc_sync_watcher::DocSyncOwner::configured(
            url.clone(),
            Arc::clone(&pg_pool_arc),
            local_dev_trigger_create_hook(services.local_runtime.as_ref().ok_or_else(|| {
                RebornBuildError::InvalidConfig {
                    reason: "doc-sync trigger composition unavailable".into(),
                }
            })?),
        );
        services.pg_token_settings_store = Some(Arc::new(
            crate::pg_token_settings_store::PgTokenSettingsStore::new(
                Arc::clone(&pg_pool_arc),
                effective_tenant_id,
            ),
        ));
        services.pg_safety_config_store = Some(Arc::new(
            brassclaw_product_workflow::PgSafetyConfigStore::new(
                Arc::clone(&pg_pool_arc),
                effective_tenant_id,
            ),
        ));
        // Upgrade readiness to `ProductionValidated` when a production trust
        // policy was supplied — the process-binding gate above already verified
        // the contract, so all production seams are correctly wired.
        if input.production_trust_policy.is_some() {
            services.readiness.state = RebornReadinessState::ProductionValidated;
        }
        return Ok(services);
    }
    // LocalDev input (pure filesystem, no PG pool — used in unit tests only).
    build_local_dev(input, None).await
}

/// Copy runtime-policy and other extra fields that cannot be set via
/// `RebornBuildInput::new` from `src` into `dst`.
///
/// Used by the Phase-5 hybrid path in [`build_reborn_services`] to preserve
/// the caller-supplied runtime policy, process binding, and OAuth configs
/// when converting a Postgres storage input to a local-dev storage input.
#[cfg(feature = "postgres")]
fn transfer_build_input_extras(
    mut dst: RebornBuildInput,
    src: &RebornBuildInput,
) -> RebornBuildInput {
    dst.runtime_policy = src.runtime_policy.clone();
    dst.runtime_process_binding = src.runtime_process_binding.clone();
    dst.product_auth_ports = src.product_auth_ports.clone();
    dst.oauth_provider_configs = src.oauth_provider_configs.clone();
    dst.oauth_dcr_provider_configs = src.oauth_dcr_provider_configs.clone();
    dst.required_runtime_backends = src.required_runtime_backends.clone();
    dst.require_runtime_http_egress = src.require_runtime_http_egress;
    dst.production_trust_policy = src.production_trust_policy.clone();
    dst.turn_run_wake_notifier = src.turn_run_wake_notifier.clone();
    dst.tenant_id = src.tenant_id.clone();
    #[cfg(test)]
    {
        dst.http_network_fixture = src.http_network_fixture.clone();
    }
    // Hybrid-path parity (Phase A.5 upgrade): thread configured workspace /
    // host-home overrides from a `Postgres` storage input into the inner
    // `LocalDev` filesystem substrate so the `/workspace` and `/host` workdir
    // aliases honor an explicit override on the production hybrid path, not
    // just on pure `LocalDev` storage. Only fires when the source is the
    // hybrid `Postgres` input (the sole caller builds `dst` as a fresh
    // `LocalDev` input with both overrides `None`).
    #[cfg(feature = "postgres")]
    if let (
        RebornStorageInput::LocalDev {
            workspace_root: dst_workspace,
            host_home_root: dst_host_home,
            ..
        },
        RebornStorageInput::Postgres {
            workspace_root: src_workspace,
            host_home_root: src_host_home,
            ..
        },
    ) = (&mut dst.storage, &src.storage)
    {
        if dst_workspace.is_none() {
            *dst_workspace = src_workspace.clone();
        }
        if dst_host_home.is_none() {
            *dst_host_home = src_host_home.clone();
        }
    }
    dst
}

fn auth_continuation_dispatcher(
    turn_coordinator: Arc<dyn brassclaw_turns::TurnCoordinator>,
) -> Arc<dyn RebornAuthContinuationDispatcher> {
    Arc::new(ProductAuthTurnGateResumeDispatcher::new(turn_coordinator))
}

fn compose_product_auth_services(
    ports: RebornProductAuthServicePorts,
    turn_coordinator: Arc<dyn brassclaw_turns::TurnCoordinator>,
    provider_composition: OAuthProviderComposition,
) -> Arc<RebornProductAuthServices> {
    let ports = match provider_composition.client {
        Some(provider_client) => ports.with_provider_client(provider_client),
        None => ports,
    };
    let mut services = ports.into_services(auth_continuation_dispatcher(turn_coordinator));
    if let Some(registry) = provider_composition.dcr_registry {
        services = services.with_dcr_oauth_registry(registry);
    }
    if let Some(registry) = provider_composition.gate_registry {
        services = services.with_oauth_gate_registry(registry);
    }
    Arc::new(services)
}

/// Build `RebornProductAuthServices` from a shared durable-service type `T`
/// that satisfies all product-auth port bounds.
///
/// Used by `build_local_dev` to compose either `FilesystemAuthProductServices`
/// or `PgAuthProductServices` depending on which backend is available.
fn compose_durable_product_auth_services<T>(
    durable: Arc<T>,
    turn_coordinator: Arc<dyn brassclaw_turns::TurnCoordinator>,
    provider_composition: &OAuthProviderComposition,
) -> Arc<RebornProductAuthServices>
where
    T: brassclaw_auth::AuthFlowManager
        + brassclaw_auth::AuthFlowRecordSource
        + brassclaw_auth::AuthInteractionService
        + brassclaw_auth::CredentialSetupService
        + brassclaw_auth::CredentialAccountService
        + brassclaw_auth::CredentialAccountRecordSource
        + brassclaw_auth::SecretCleanupService
        + crate::manual_token_flow::RebornManualTokenFlowService
        + 'static,
{
    let provider_client: Arc<dyn brassclaw_auth::AuthProviderClient> = provider_composition
        .client
        .clone()
        .unwrap_or_else(|| Arc::new(UnavailableAuthProviderClient));
    let ports = RebornProductAuthServicePorts::from_shared_with_provider(
        Arc::clone(&durable),
        provider_client,
    );
    let flow_record_source: Arc<dyn brassclaw_auth::AuthFlowRecordSource> = durable;
    let mut services = ports
        .into_services(auth_continuation_dispatcher(turn_coordinator))
        .with_flow_record_source(flow_record_source);
    if let Some(registry) = provider_composition.dcr_registry.clone() {
        services = services.with_dcr_oauth_registry(registry);
    }
    if let Some(registry) = provider_composition.gate_registry.clone() {
        services = services.with_oauth_gate_registry(registry);
    }
    Arc::new(services)
}

async fn build_local_dev(
    input: RebornBuildInput,
    pg_pool: Option<Arc<deadpool_postgres::Pool>>,
) -> Result<RebornServices, RebornBuildError> {
    #[cfg(test)]
    let http_network_fixture = input.http_network_fixture.clone();
    let RebornBuildInput {
        storage,
        runtime_policy,
        runtime_process_binding,
        product_auth_ports,
        oauth_provider_configs,
        oauth_dcr_provider_configs,
        owner_id,
        tenant_id,
        ..
    } = input;
    let RebornStorageInput::LocalDev {
        root,
        workspace_root,
        host_home_root,
    } = storage
    else {
        return Err(RebornBuildError::InvalidConfig {
            reason: "build_local_dev requires a LocalDev storage input".to_string(),
        });
    };
    std::fs::create_dir_all(&root).map_err(|_| RebornBuildError::InvalidConfig {
        reason: "local-dev storage root could not be initialized".to_string(),
    })?;
    std::fs::create_dir_all(root.join("system/extensions")).map_err(|_| {
        RebornBuildError::InvalidConfig {
            reason: "local-dev system extensions root could not be initialized".to_string(),
        }
    })?;
    let workspace_root = workspace_root.unwrap_or_else(|| root.join("workspace"));
    std::fs::create_dir_all(&workspace_root).map_err(|_| RebornBuildError::InvalidConfig {
        reason: "local-dev workspace root could not be initialized".to_string(),
    })?;
    let root = canonicalize_local_dev_path(&root, "storage root")?;
    let workspace_root = canonicalize_local_dev_path(&workspace_root, "workspace root")?;
    let include_host_home = runtime_policy.as_ref().is_some_and(|policy| {
        policy.filesystem_backend == FilesystemBackendKind::HostWorkspaceAndHome
    });
    let host_home_root = match (include_host_home, host_home_root) {
        (true, Some(path)) => Some(LocalDevHostHomeRoot {
            canonical_root: canonicalize_local_dev_host_home_root(&path)?,
            raw_alias: path,
        }),
        (true, None) => {
            return Err(RebornBuildError::InvalidConfig {
                reason: "local-dev-yolo host home access requires a confirmed host home root"
                    .to_string(),
            });
        }
        (false, Some(_)) => {
            return Err(RebornBuildError::InvalidConfig {
                reason:
                    "confirmed host home root was supplied but the resolved runtime policy does not allow host home access"
                        .to_string(),
            });
        }
        (false, None) => None,
    };
    validate_local_dev_workspace_skill_isolation(&root, &workspace_root)?;
    let default_system_prompt_path = local_dev_default_system_prompt_path(&root);
    seed_default_system_prompt(&root, &default_system_prompt_path).map_err(|error| {
        RebornBuildError::InvalidConfig {
            reason: error.to_string(),
        }
    })?;
    // System skills are now DB rows seeded via `builtin_bootstrap.rs` Passes 8–14
    // (Phase P.1). The `bundled_skills.rs` VFS installer has been removed.
    let filesystem_bundle = build_local_dev_root_filesystem(
        &root,
        &workspace_root,
        host_home_root.as_ref(),
        pg_pool.as_ref(),
    )
    .await?;
    let filesystem = filesystem_bundle.filesystem;
    let trigger_repository = local_dev_trigger_repository();
    let runtime_workspace_mounts =
        build_workspace_mounts(&workspace_root, host_home_root.as_ref())?;
    let http_body_filesystem = Arc::new(ScopedFilesystem::with_fixed_view(
        Arc::clone(&filesystem),
        runtime_workspace_mounts.clone(),
    ));
    // Fail fast on a malformed owner id before any store is constructed.
    UserId::new(owner_id).map_err(|error| RebornBuildError::InvalidConfig {
        reason: error.to_string(),
    })?;

    // Create extension_registry BEFORE store_graph so it can be passed in
    let extension_registry = Arc::new(local_dev_builtin_extension_registry()?);
    tracing::debug!(
        count = extension_registry.capabilities().count(),
        "local-dev: built extension_registry"
    );

    let mut store_graph = build_local_dev_store_graph(RebornLocalDevStoreGraphInput {
        filesystem: Arc::clone(&filesystem),
        workspace_mounts: runtime_workspace_mounts,
        local_dev_storage_root: root.clone(),
        default_system_prompt_path,
        trigger_repository,
        extension_registry: Arc::clone(&extension_registry),
    })
    .await?;

    let turn_coordinator: Arc<dyn brassclaw_turns::TurnCoordinator> = Arc::new(
        DefaultTurnCoordinator::new(Arc::clone(&store_graph.turn_state)),
    );
    let local_dev_product_auth_filesystem = local_dev_scoped_filesystem(Arc::clone(&filesystem));
    // When a PG pool is available (the hybrid serve path), use PgSecretStore so that
    // LLM API keys and other secrets survive process restart.  Without a pool,
    // fall back to the filesystem store.
    //
    // NOTE: The `pg_pool = None` branch is only reachable from unit tests — see
    // the `build_reborn_services` call at line ~592:
    //   `build_local_dev(input, None).await`  // "used in unit tests only"
    // Production serve paths always pass a pool. This filesystem fallback is
    // intentional for test isolation and is NOT a production postgres-less path.
    #[cfg(feature = "postgres")]
    let mut pg_secret_store = None;
    #[cfg(feature = "postgres")]
    let secret_store: Arc<dyn SecretStore> = if let Some(pool) = pg_pool.as_ref() {
        let master_key = resolve_local_dev_secret_master_key(&root)?;
        let effective_tenant_id = tenant_id.as_deref().unwrap_or("reborn-cli");
        let store = Arc::new(brassclaw_secrets::PgSecretStore::new(
            (**pool).clone(),
            master_key,
            effective_tenant_id,
        )?);
        pg_secret_store = Some(store.clone());
        store
    } else {
        let local_dev_secret_store =
            build_local_dev_secret_store(&root, Arc::clone(&local_dev_product_auth_filesystem))?;
        local_dev_secret_store as Arc<dyn SecretStore>
    };
    #[cfg(not(feature = "postgres"))]
    let secret_store: Arc<dyn SecretStore> = {
        let local_dev_secret_store =
            build_local_dev_secret_store(&root, Arc::clone(&local_dev_product_auth_filesystem))?;
        local_dev_secret_store as Arc<dyn SecretStore>
    };
    let local_dev_trust_policy = Arc::new(local_dev_first_party_trust_policy()?);
    let local_dev_trust_invalidation_bus = Arc::new(brassclaw_trust::InvalidationBus::new());
    let services = HostRuntimeServices::new(
        Arc::clone(&extension_registry),
        Arc::clone(&filesystem),
        Arc::clone(&store_graph.resource_governor),
        Arc::new(GrantAuthorizer::new()),
        store_graph.process_services.clone(),
        CapabilitySurfaceVersion::new("reborn-app-v1")?,
    )
    .with_trust_policy(Arc::clone(&local_dev_trust_policy))
    .with_secret_store_dyn(Arc::clone(&secret_store));
    #[cfg(test)]
    let services = match http_network_fixture {
        Some(wrap) => services.try_with_hardened_http_fixture_with_body_store(
            move |request| wrap(request),
            http_body_filesystem,
        )?,
        None => services.try_with_hardened_http_transport_with_body_store(
            brassclaw_network::ReqwestNetworkTransport::default(),
            http_body_filesystem,
        )?,
    };
    #[cfg(not(test))]
    let services = services.try_with_hardened_http_transport_with_body_store(
        brassclaw_network::ReqwestNetworkTransport::default(),
        http_body_filesystem,
    )?;
    let mut services = services
        .with_run_state(Arc::clone(&store_graph.run_state))
        .with_approval_requests(Arc::clone(&store_graph.approval_requests))
        .with_capability_leases(Arc::clone(&store_graph.capability_leases))
        .with_turn_state_and_transition_port(Arc::clone(&store_graph.turn_state));
    let local_dev_process_port = local_dev_process_port_for_policy(
        &runtime_policy,
        &workspace_root,
        host_home_root.as_ref(),
    );
    if let Some(runtime_policy) = runtime_policy {
        services = services.with_runtime_policy(runtime_policy);
    }
    if let Some(process_port) = local_dev_process_port {
        services = services.with_runtime_process_port(Arc::new(process_port));
    }
    services = apply_runtime_process_binding(services, runtime_process_binding);
    // Legacy outbound MCP client attachment is intentionally suspended.
    // HTTP egress does not enable external MCP servers or provider advertisement.
    #[cfg(all(feature = "postgres", feature = "skills-db"))]
    let primitive_settings = pg_pool
        .as_ref()
        .map(|_| Arc::new(crate::host_primitive_settings::AcknowledgedPrimitiveSettings::new()));
    let product_auth_runtime_ports = require_product_auth_runtime_ports(&services)?;
    let provider_composition = compose_provider_client(
        oauth_provider_configs,
        oauth_dcr_provider_configs,
        Arc::clone(&secret_store),
        product_auth_runtime_ports.clone(),
        {
            #[cfg(all(feature = "postgres", feature = "skills-db"))]
            {
                primitive_settings.as_ref().map(|source| {
                    source.clone() as Arc<dyn brassclaw_host_runtime::HostPrimitiveSettingsSource>
                })
            }
            #[cfg(not(all(feature = "postgres", feature = "skills-db")))]
            {
                None
            }
        },
    )?;
    let product_auth = match product_auth_ports {
        Some(ports) => {
            compose_product_auth_services(ports, turn_coordinator.clone(), provider_composition)
        }
        None => {
            // Every PostgreSQL product uses its native Auth owner. Default-
            // tenant legacy filesystem custody transfers atomically before any
            // consumers start; pure local-dev retains its explicit filesystem path.
            #[cfg(feature = "postgres")]
            let pg_auth_services = if let Some(pool) = pg_pool.as_ref() {
                // Run product-auth DDL (CREATE TABLE IF NOT EXISTS, idempotent).
                crate::pg_auth_product_services::run_auth_migrations(pool)
                    .await
                    .map_err(|_| RebornBuildError::InvalidConfig {
                        reason: "product-auth DDL migrations failed".to_string(),
                    })?;
                let pg_auth = Arc::new(PgAuthProductServices::new(
                    Arc::clone(pool),
                    pg_secret_store
                        .clone()
                        .ok_or_else(|| RebornBuildError::InvalidConfig {
                            reason:
                                "native product-auth requires its composed PostgreSQL secret owner"
                                    .to_string(),
                        })?,
                ));
                let custody_state = if tenant_id.as_deref().unwrap_or("reborn-cli") == "reborn-cli"
                {
                    pg_auth
                        .migrate_filesystem_auth("reborn-cli")
                        .await
                        .map_err(|_| RebornBuildError::InvalidConfig {
                            reason: "default-tenant Auth custody contains conflicting or unavailable original records; native cutover was not performed".to_string(),
                        })?
                } else {
                    crate::RebornAuthCustodyState::Native
                };
                if custody_state == crate::RebornAuthCustodyState::FilesystemRecoveryPending {
                    // Migration rolled back before exposing any native Auth. The
                    // original metadata owner remains the ONE active backend so
                    // its exact callback/manual/refresh reconciliation stays usable.
                    eprintln!(
                        "brassclaw: Auth custody recovery pending; original filesystem Auth remains active, native Codex is unavailable. Reconcile original work, then retry startup."
                    );
                    let original = Arc::new(FilesystemAuthProductServices::new(
                        Arc::clone(&local_dev_product_auth_filesystem),
                        Arc::clone(&secret_store),
                    ));
                    let auth = compose_durable_product_auth_services(
                        original,
                        turn_coordinator.clone(),
                        &provider_composition,
                    );
                    Some(Arc::new(
                        Arc::unwrap_or_clone(auth).with_custody_state(custody_state),
                    ))
                } else {
                    let native_auth_owner = Arc::clone(&pg_auth);
                    #[cfg(feature = "root-llm-provider")]
                    let native_codex_auth = Arc::clone(&pg_auth);
                    let auth_services = compose_durable_product_auth_services(
                        pg_auth,
                        turn_coordinator.clone(),
                        &provider_composition,
                    );
                    let auth_services = Arc::new(
                        Arc::unwrap_or_clone(auth_services)
                            .with_native_auth_owner(native_auth_owner)
                            .and_then(|auth| {
                                auth.with_native_oauth_client(
                                    provider_composition.native_client.clone(),
                                )
                            })
                            .map_err(|_| RebornBuildError::InvalidConfig {
                                reason: "native Auth owner differs from composed flow services"
                                    .into(),
                            })?,
                    );
                    #[cfg(feature = "root-llm-provider")]
                    let auth_services = Arc::new(
                        Arc::unwrap_or_clone(auth_services)
                            .with_native_codex_owners(
                                native_codex_auth,
                                product_auth_runtime_ports.clone(),
                            )
                            .map_err(|_| RebornBuildError::InvalidConfig {
                                reason: "native Codex owners conflict with composed product-auth services"
                                    .to_string(),
                            })?,
                    );
                    Some(Arc::new(
                        Arc::unwrap_or_clone(auth_services).with_custody_state(custody_state),
                    ))
                }
            } else {
                None
            };
            #[cfg(not(feature = "postgres"))]
            let pg_auth_services = None;
            if let Some(pg_auth) = pg_auth_services {
                pg_auth
            } else {
                let durable_services = Arc::new(FilesystemAuthProductServices::new(
                    local_dev_product_auth_filesystem,
                    Arc::clone(&secret_store),
                ));
                let auth = compose_durable_product_auth_services(
                    durable_services,
                    turn_coordinator.clone(),
                    &provider_composition,
                );
                Arc::new(
                    Arc::unwrap_or_clone(auth)
                        .with_custody_state(crate::RebornAuthCustodyState::Filesystem),
                )
            }
        }
    };
    #[cfg(all(feature = "postgres", feature = "skills-db"))]
    let product_auth = match primitive_settings.as_ref() {
        Some(source) => Arc::new(
            Arc::unwrap_or_clone(product_auth).with_primitive_settings_source(source.clone()),
        ),
        None => product_auth,
    };
    services = services.with_runtime_credential_account_resolver(Arc::new(
        ProductAuthRuntimeCredentialResolver::new(
            product_auth.runtime_credential_account_selection_service(),
            secret_store.clone(),
        ),
    ));
    let mut available_extensions = AvailableExtensionCatalog::from_filesystem_root(
        filesystem.as_ref(),
        &VirtualPath::new("/system/extensions")?,
    )
    .await
    .map_err(|error| RebornBuildError::InvalidConfig {
        reason: format!("available extension catalog could not be loaded: {error}"),
    })?;
    let first_party_extensions =
        AvailableExtensionCatalog::from_first_party_assets().map_err(|error| {
            RebornBuildError::InvalidConfig {
                reason: format!("first-party extension catalog could not be loaded: {error}"),
            }
        })?;
    #[cfg(feature = "postgres")]
    let canonical_manifests = first_party_extensions
        .search("")
        .map(crate::extension_lifecycle::prepare_manifest)
        .map(|result| result.map(|(record, _)| record))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| RebornBuildError::InvalidConfig {
            reason: format!("canonical extension manifests could not be prepared: {error}"),
        })?;
    available_extensions.extend(first_party_extensions);
    let extension_filesystem: Arc<dyn RootFilesystem> = filesystem.clone();
    // On the hybrid serve path (LocalDev + PG pool), use PgExtensionInstallationStore
    // so extension install records survive process restart.
    // On the pure local-dev path (no pool), fall back to the filesystem store.
    #[cfg(feature = "postgres")]
    let extension_installation_store: Arc<dyn ExtensionInstallationStore> = if let Some(pool) =
        pg_pool.as_ref()
    {
        let effective_tenant_id = tenant_id.as_deref().unwrap_or("reborn-cli");
        Arc::new(
            brassclaw_extensions::PgExtensionInstallationStore::new(
                Arc::clone(pool),
                effective_tenant_id,
            )
            .with_canonical_manifests(canonical_manifests),
        )
    } else {
        Arc::new(
            FilesystemExtensionInstallationStore::load(extension_filesystem.clone())
                .await
                .map_err(|error| RebornBuildError::InvalidConfig {
                    reason: format!("extension installation state could not be loaded: {error}"),
                })?,
        )
    };
    #[cfg(not(feature = "postgres"))]
    let extension_installation_store: Arc<dyn ExtensionInstallationStore> = Arc::new(
        FilesystemExtensionInstallationStore::load(extension_filesystem.clone())
            .await
            .map_err(|error| RebornBuildError::InvalidConfig {
                reason: format!("extension installation state could not be loaded: {error}"),
            })?,
    );
    let extension_lifecycle_service = Arc::new(tokio::sync::Mutex::new(
        ExtensionLifecycleService::new(services.shared_extension_registry().snapshot_owned()),
    ));
    let active_registry = services.shared_extension_registry();
    let active_extensions = ActiveExtensionPublisher::new(
        active_registry,
        local_dev_trust_policy,
        local_dev_trust_invalidation_bus,
    );
    restore_extension_lifecycle_state(
        &available_extensions,
        &extension_filesystem,
        &extension_installation_store,
        &extension_lifecycle_service,
        &active_extensions,
    )
    .await
    .map_err(|error| RebornBuildError::InvalidConfig {
        reason: format!("extension lifecycle state could not be restored: {error}"),
    })?;
    let extension_management = Arc::new(RebornLocalExtensionManagementPort::new(
        extension_filesystem,
        available_extensions,
        extension_installation_store,
        extension_lifecycle_service,
        active_extensions,
    ));
    let product_auth = Arc::new(
        Arc::unwrap_or_clone(product_auth)
            .with_extension_management(Arc::clone(&extension_management)),
    );
    if let Some(local_runtime) = Arc::get_mut(&mut store_graph.local_runtime) {
        local_runtime.extension_management = Some(Arc::clone(&extension_management));
        local_runtime.runtime_http_egress = Some(product_auth_runtime_ports.runtime_http_egress());
        // extension_registry is now set during store_graph creation, no need to set it here
        let host_runtime_http_egress = services.host_runtime_http_egress_port();
        local_runtime.host_runtime_http_egress = host_runtime_http_egress;
    } else {
        return Err(RebornBuildError::InvalidConfig {
            reason: "local-dev extension lifecycle facade could not be attached".to_string(),
        });
    }
    let trigger_create_hook = local_dev_trigger_create_hook(&store_graph.local_runtime);
    // Wire the component_db backend when a Postgres pool is available (the hybrid
    // serve path). Without a pool (pure local-dev / unit tests) component_db ops
    // that require DB access return an error, but compute_hash and extract_section
    // still work (pure Rust — no DB needed).
    let component_db_backend: Option<Arc<dyn brassclaw_host_runtime::ComponentDbBackend>> =
        if let (Some(pool), Some(effective_tenant)) = (
            pg_pool.as_ref(),
            tenant_id.as_deref().or(Some("reborn-cli")),
        ) {
            #[cfg(feature = "postgres")]
            {
                let basic_prompt_store = crate::pg_basic_prompt_store::PgBasicPromptStore::new(
                    Arc::clone(pool),
                    effective_tenant,
                    "default",
                );
                let backend = crate::pg_component_db_backend::build_pg_component_db_backend(
                    Arc::clone(pool),
                    effective_tenant,
                    basic_prompt_store,
                );
                Some(Arc::new(backend) as Arc<dyn brassclaw_host_runtime::ComponentDbBackend>)
            }
            #[cfg(not(feature = "postgres"))]
            {
                let _ = pool;
                let _ = effective_tenant;
                None
            }
        } else {
            None
        };
    #[cfg(feature = "postgres")]
    let prefix_bundle_backends = pg_pool.as_ref().map(|pool| {
        (
            Arc::new(
                crate::pg_prefix_bundle_backends::PgSweepValidatedComponentsBackend::new(
                    Arc::clone(pool),
                ),
            ) as Arc<dyn brassclaw_host_runtime::SweepValidatedComponentsBackend>,
            Arc::new(
                crate::pg_prefix_bundle_backends::PgStorePrefixBundleBackend::new(Arc::clone(pool)),
            ) as Arc<dyn brassclaw_host_runtime::StorePrefixBundleBackend>,
        )
    });
    #[cfg(not(feature = "postgres"))]
    let prefix_bundle_backends = None;
    #[cfg(all(feature = "postgres", feature = "skills-db"))]
    let prefix_generation_backend = pg_pool.as_ref().map(|pool| {
        Arc::new(crate::pg_prefix_generation_backend::PgPrefixGenerationBackend::new(pool.clone()))
            as Arc<dyn brassclaw_host_runtime::PrefixGenerationBackend>
    });
    #[cfg(not(all(feature = "postgres", feature = "skills-db")))]
    let prefix_generation_backend = None;
    #[cfg(all(feature = "postgres", feature = "skills-db"))]
    let prefix_source_backend = pg_pool.as_ref().map(|pool| {
        Arc::new(crate::pg_prefix_source_backend::PgPrefixSourceBackend::new(
            pool.clone(),
        )) as Arc<dyn brassclaw_host_runtime::PrefixSourceBackend>
    });
    #[cfg(not(all(feature = "postgres", feature = "skills-db")))]
    let prefix_source_backend = None;
    #[cfg(all(feature = "postgres", feature = "skills-db"))]
    let source_inspection = Arc::new(crate::source_inspection::ContainedSourceInspection::new());
    #[cfg(all(feature = "postgres", feature = "skills-db"))]
    let source_inspection_backend =
        Some(source_inspection.clone() as Arc<dyn brassclaw_host_runtime::SourceInspectionBackend>);
    #[cfg(not(all(feature = "postgres", feature = "skills-db")))]
    let source_inspection_backend = None;
    #[cfg(all(feature = "postgres", feature = "skills-db"))]
    let model_encoding_backend = pg_pool.as_ref().map(|pool| {
        Arc::new(crate::model_encoding::ContainedModelEncoding::new(
            pool.clone(),
            source_inspection.clone(),
        )) as Arc<dyn brassclaw_host_runtime::ModelEncodingBackend>
    });
    #[cfg(not(all(feature = "postgres", feature = "skills-db")))]
    let model_encoding_backend = None;
    #[cfg(all(feature = "postgres", feature = "root-llm-provider"))]
    let memory_embedding_source = pg_pool
        .as_ref()
        .map(|_| Arc::new(brassclaw_memory::EmbeddingProviderSourceSlot::default()));
    #[cfg(not(all(feature = "postgres", feature = "root-llm-provider")))]
    let memory_embedding_source: Option<Arc<brassclaw_memory::EmbeddingProviderSourceSlot>> = None;
    // Native image retention is a startup consumer of the same configurable
    // preparation policy used by the global owner. Read before capturing bytes;
    // a failed/corrupt settings read cannot fall back to a hardcoded ceiling.
    #[cfg(all(feature = "postgres", feature = "skills-db"))]
    let native_registration_limits = {
        use brassclaw_product_workflow::MontyVmSettingsStore;
        match pg_pool.as_ref() {
            Some(pool) => {
                crate::pg_monty_vm_settings::PgMontyVmSettingsStore::new(
                    pool.clone(),
                    "default",
                    "default",
                )
                .get("default", "default")
                .await
                .map_err(|_| RebornBuildError::InvalidConfig {
                    reason: "native registration settings are unavailable or invalid".into(),
                })?
                .execution_limits
            }
            // Local-only composition is a test consumer. A first installation
            // with no settings row uses the settings store's canonical defaults.
            None => brassclaw_host_api::MontyExecutionLimits::default(),
        }
    };
    #[cfg(not(all(feature = "postgres", feature = "skills-db")))]
    let native_registration_limits = brassclaw_host_api::MontyExecutionLimits::default();
    let mut first_party_registry = builtin_first_party_registry_with_trigger_create_hook(
        BuiltinFirstPartyRegistrationInputs {
            trigger_repository: Arc::clone(&store_graph.trigger_repository),
            trigger_create_hook,
            component_db_backend,
            prefix_bundle_backends,
            prefix_generation_backend,
            prefix_source_backend,
            source_inspection_backend,
            model_encoding_backend,
            primitive_settings: {
                #[cfg(all(feature = "postgres", feature = "skills-db"))]
                {
                    // PostgreSQL runtime composition keeps the fail-closed
                    // source until global startup acknowledges its settings.
                    // Standalone local-dev services have no VM/settings owner;
                    // their host-only consumers use canonical primitive defaults.
                    primitive_settings.as_ref().map(|source| {
                        source.clone()
                            as Arc<dyn brassclaw_host_runtime::HostPrimitiveSettingsSource>
                    })
                }
                #[cfg(not(all(feature = "postgres", feature = "skills-db")))]
                {
                    None
                }
            },
            memory_embedding_source: memory_embedding_source
                .as_ref()
                .map(|source| source.clone() as Arc<dyn brassclaw_memory::EmbeddingProviderSource>),
            native_registration_limits,
        },
    )
    .await?;
    register_bundled_gsuite_first_party_handlers(
        &mut first_party_registry,
        product_auth.credential_account_service(),
        product_auth.credential_account_record_source(),
        Arc::new(ProductAuthRuntimeGsuiteCredentialStager::new(
            product_auth_runtime_ports.clone(),
        )),
    )
    .map_err(|error| RebornBuildError::InvalidConfig {
        reason: format!("GSuite first-party handlers are invalid: {error}"),
    })?;
    if cfg!(feature = "skills-db") {
        let preparation = brassclaw_monty_host::utility::UtilityLimits::from_execution(
            native_registration_limits,
        )
        .map_err(|_| RebornBuildError::InvalidConfig {
            reason: "native Gmail registration preparation limits are invalid".into(),
        })?;
        let verification = brassclaw_host_runtime::NativeVerificationLimits::new(
            preparation.bounds.max_stdout_bytes,
            preparation.process.response_timeout,
        )
        .map_err(|error| RebornBuildError::InvalidConfig {
            reason: format!("native Gmail verification limits are invalid: {error}"),
        })?;
        brassclaw_host_runtime::register_native_gmail_first_party_handlers(
            &mut first_party_registry,
            preparation.max_native_artifact_bytes,
            verification,
        )
        .await
        .map_err(|error| RebornBuildError::InvalidConfig {
            reason: format!("native Gmail registration failed: {error}"),
        })?;
    }
    register_bundled_web_access_first_party_handlers(&mut first_party_registry).map_err(
        |error| RebornBuildError::InvalidConfig {
            reason: format!("web access first-party handlers are invalid: {error}"),
        },
    )?;
    insert_extension_lifecycle_handlers(&mut first_party_registry, extension_management).map_err(
        |error| RebornBuildError::InvalidConfig {
            reason: format!("local-dev extension lifecycle handlers are invalid: {error}"),
        },
    )?;
    crate::fetch_cached_content::register_fetch_cached_content_handler(
        &mut first_party_registry,
        store_graph.local_runtime.content_cache_slot.clone(),
    )
    .map_err(|error| RebornBuildError::InvalidConfig {
        reason: format!("fetch_cached_content handler is invalid: {error}"),
    })?;
    // submit_skill_candidate: internal-only handler, not exposed in any
    // capability schema.  Registered here so the plan library can invoke it
    // via the first-party registry when a skill reaches the Candidate tier.
    // (Currently a no-op stub — actual invocation happens directly in
    // `PlanLibraryService::submit_skill_candidate`.)
    services = services.with_first_party_capabilities(Arc::new(first_party_registry));

    let host_runtime: Arc<dyn brassclaw_host_runtime::HostRuntime> =
        Arc::new(services.host_runtime_for_local_testing());

    #[cfg(all(feature = "postgres", feature = "skills-db"))]
    let monty_kernel = crate::monty_kernel::capture(&services)?;

    Ok(RebornServices {
        #[cfg(all(feature = "postgres", feature = "root-llm-provider"))]
        memory_embedding_source,
        #[cfg(all(feature = "postgres", feature = "skills-db"))]
        source_inspection: Some(source_inspection),
        #[cfg(all(feature = "postgres", feature = "skills-db"))]
        primitive_settings,
        #[cfg(all(feature = "postgres", feature = "skills-db"))]
        http_client_cache_control: services.http_client_cache_control(),
        #[cfg(all(feature = "postgres", feature = "skills-db"))]
        monty_kernel: Some(monty_kernel),
        #[cfg(all(feature = "postgres", feature = "skills-db"))]
        tool_credential_sources: Some(Arc::new(
            crate::task_tool_credentials::ToolCredentialSourceOwner::new(
                product_auth.credential_account_record_source(),
                secret_store.clone(),
            ),
        )),
        host_runtime: Some(host_runtime),
        turn_coordinator: Some(turn_coordinator),
        // Local-dev always composes a safe in-memory product-auth boundary when
        // the caller does not inject one; readiness tracks the assembled facade.
        product_auth: Some(product_auth),
        readiness: readiness_for(RebornReadinessState::DevOnly, true, true, true),
        local_runtime: Some(Arc::clone(&store_graph.local_runtime)),
        // No PG pool in local-dev until embedded PG is wired (Phase 6).
        #[cfg(feature = "postgres")]
        pg_pool: None,
        #[cfg(feature = "postgres")]
        doc_sync: crate::doc_sync_watcher::DocSyncOwner::unconfigured(),
        #[cfg(feature = "root-llm-provider")]
        secret_store,
        #[cfg(all(feature = "postgres", feature = "root-llm-provider"))]
        pg_secret_store,
        #[cfg(feature = "postgres")]
        pg_safety_config_store: None,
        #[cfg(feature = "postgres")]
        pg_token_settings_store: None,
        trigger_repository: None,
        trusted_submitter: None,
        trigger_materializer: None,
    })
}

async fn build_local_dev_store_graph(
    input: RebornLocalDevStoreGraphInput,
) -> Result<RebornLocalDevStoreGraph, RebornBuildError> {
    let RebornLocalDevStoreGraphInput {
        filesystem,
        workspace_mounts,
        local_dev_storage_root,
        default_system_prompt_path,
        trigger_repository,
        extension_registry,
    } = input;
    let subagent_goal_filesystem = local_dev_scoped_filesystem(Arc::clone(&filesystem));
    let event_log = local_dev_event_log(Arc::clone(&filesystem))?;
    let audit_log = local_dev_audit_log(Arc::clone(&filesystem))?;
    let run_state = Arc::new(InMemoryRunStateStore::new());
    let approval_requests = Arc::new(InMemoryApprovalRequestStore::new());
    let capability_leases = Arc::new(InMemoryCapabilityLeaseStore::new());
    let turn_state = Arc::new(InMemoryTurnStateStore::default());
    let checkpoint_state_store: Arc<dyn CheckpointStateStore> =
        Arc::new(InMemoryCheckpointStateStore::default());
    let loop_checkpoint_store: Arc<dyn LoopCheckpointStore> =
        Arc::new(InMemoryLoopCheckpointStore::default());
    let thread_service: Arc<dyn SessionThreadService> =
        Arc::new(InMemorySessionThreadService::default());
    let BudgetSinks {
        budget_event_sink,
        in_memory_budget_event_sink,
        broadcast_budget_event_sink,
        budget_gate_store,
    } = build_budget_sinks();
    let resource_governor: Arc<LocalDevResourceGovernor> =
        Arc::new(InMemoryResourceGovernor::new().with_event_sink(Arc::clone(&budget_event_sink)));
    let skill_mounts =
        skill_management_mount_view().map_err(|error| RebornBuildError::InvalidConfig {
            reason: error.to_string(),
        })?;
    let memory_mounts =
        memory_mount_view(MountPermissions::read_write_list_delete()).map_err(|error| {
            RebornBuildError::InvalidConfig {
                reason: error.to_string(),
            }
        })?;
    let local_runtime = Arc::new(RebornLocalRuntimeServices {
        approval_requests: Arc::clone(&approval_requests),
        capability_leases: Arc::clone(&capability_leases),
        turn_state: Arc::clone(&turn_state),
        trigger_repository: Arc::clone(&trigger_repository),
        trigger_conversation_services: tokio::sync::OnceCell::new(),
        checkpoint_state_store,
        loop_checkpoint_store,
        thread_service,
        resource_governor: Arc::clone(&resource_governor)
            as Arc<dyn brassclaw_resources::ResourceGovernor>,
        budget_event_sink,
        in_memory_budget_event_sink,
        broadcast_budget_event_sink,
        budget_gate_store,
        extension_management: None,
        runtime_http_egress: None,
        host_runtime_http_egress: None,
        skill_mounts,
        memory_mounts,
        subagent_goal_filesystem,
        extension_filesystem: Arc::clone(&filesystem),
        workspace_mounts,
        local_dev_storage_root,
        default_system_prompt_path,
        event_log,
        audit_log,
        extension_registry,
        content_cache_slot: brassclaw_reborn::content_cache_port::CurrentCacheBridgeSlot::new(),
        plan_state_slot: crate::plan_library::CurrentPlanStateSlot::new(),
    });
    let process_services = ProcessServices::in_memory();

    Ok(RebornLocalDevStoreGraph {
        run_state,
        approval_requests,
        capability_leases,
        turn_state,
        local_runtime,
        resource_governor,
        process_services,
        trigger_repository,
    })
}

fn local_dev_trigger_repository() -> Arc<dyn TriggerRepository> {
    Arc::new(brassclaw_triggers::InMemoryTriggerRepository::default())
}

fn local_dev_trigger_create_hook(
    local_runtime: &Arc<RebornLocalRuntimeServices>,
) -> Arc<dyn TriggerCreateHook> {
    Arc::new(LocalRuntimeTriggerCreatorPairingHook {
        runtime: Arc::clone(local_runtime),
    })
}

struct LocalRuntimeTriggerCreatorPairingHook {
    runtime: Arc<RebornLocalRuntimeServices>,
}

#[async_trait::async_trait]
impl TriggerCreateHook for LocalRuntimeTriggerCreatorPairingHook {
    async fn after_trigger_persisted(&self, record: &TriggerRecord) -> Result<(), TriggerError> {
        let conversations = self
            .runtime
            .durable_trigger_conversation_services()
            .await
            .map_err(|error| {
                trigger_pairing_error(TriggerPairingFailureSource::ConversationInit, error)
            })?;
        pair_trigger_creator(&conversations, record).await
    }
}

pub(crate) async fn pair_trigger_creator(
    pairing: &dyn ConversationActorPairingService,
    record: &TriggerRecord,
) -> Result<(), TriggerError> {
    let adapter_kind = AdapterKind::new(TRIGGER_TRUSTED_ADAPTER_KIND).map_err(|error| {
        trigger_pairing_error(TriggerPairingFailureSource::TypedIdentity, error)
    })?;
    let adapter_installation_id =
        AdapterInstallationId::new(TRIGGER_TRUSTED_ADAPTER_INSTALLATION_ID).map_err(|error| {
            trigger_pairing_error(TriggerPairingFailureSource::TypedIdentity, error)
        })?;
    let external_actor_ref = ExternalActorRef::new(
        TRIGGER_TRUSTED_EXTERNAL_ACTOR_NAMESPACE,
        record.creator_user_id.as_str(),
    )
    .map_err(|error| trigger_pairing_error(TriggerPairingFailureSource::TypedIdentity, error))?;
    pairing
        .pair_external_actor(
            record.tenant_id.clone(),
            adapter_kind,
            adapter_installation_id,
            external_actor_ref,
            record.creator_user_id.clone(),
        )
        .await
        .map_err(|error| trigger_pairing_error(TriggerPairingFailureSource::ActorPairing, error))
}

enum TriggerPairingFailureSource {
    TypedIdentity,
    ConversationInit,
    ActorPairing,
}

impl TriggerPairingFailureSource {
    fn as_str(&self) -> &'static str {
        match self {
            Self::TypedIdentity => "typed_identity",
            Self::ConversationInit => "conversation_init",
            Self::ActorPairing => "actor_pairing",
        }
    }
}

fn trigger_pairing_error(
    source: TriggerPairingFailureSource,
    _error: impl std::fmt::Display,
) -> TriggerError {
    tracing::debug!(
        error_kind = "pairing_failure",
        error_source = source.as_str(),
        "trigger creator actor pairing failed"
    );
    TriggerError::Backend {
        reason: "trigger creator actor pairing failed".to_string(),
    }
}

struct BudgetSinks {
    budget_event_sink: Arc<dyn brassclaw_resources::BudgetEventSink>,
    in_memory_budget_event_sink: Arc<brassclaw_resources::InMemoryBudgetEventSink>,
    broadcast_budget_event_sink: Arc<brassclaw_resources::BroadcastBudgetEventSink>,
    budget_gate_store: Arc<dyn brassclaw_resources::BudgetGateStore>,
}

fn build_budget_sinks() -> BudgetSinks {
    let in_memory_budget_event_sink = Arc::new(brassclaw_resources::InMemoryBudgetEventSink::new());
    let broadcast_budget_event_sink =
        Arc::new(brassclaw_resources::BroadcastBudgetEventSink::default());
    #[cfg(any(test, feature = "test-support"))]
    let budget_event_sink: Arc<dyn brassclaw_resources::BudgetEventSink> =
        Arc::new(brassclaw_resources::CompositeBudgetEventSink::new(vec![
            Arc::clone(&in_memory_budget_event_sink)
                as Arc<dyn brassclaw_resources::BudgetEventSink>,
            Arc::clone(&broadcast_budget_event_sink)
                as Arc<dyn brassclaw_resources::BudgetEventSink>,
        ]));
    #[cfg(not(any(test, feature = "test-support")))]
    let budget_event_sink: Arc<dyn brassclaw_resources::BudgetEventSink> =
        Arc::clone(&broadcast_budget_event_sink) as Arc<dyn brassclaw_resources::BudgetEventSink>;
    let budget_gate_store: Arc<dyn brassclaw_resources::BudgetGateStore> =
        Arc::new(brassclaw_resources::InMemoryBudgetGateStore::new());
    BudgetSinks {
        budget_event_sink,
        in_memory_budget_event_sink,
        broadcast_budget_event_sink,
        budget_gate_store,
    }
}

async fn build_local_dev_root_filesystem(
    root: &Path,
    workspace_root: &Path,
    host_home_root: Option<&LocalDevHostHomeRoot>,
    pg_pool: Option<&Arc<deadpool_postgres::Pool>>,
) -> Result<LocalDevRootFilesystemBundle, RebornBuildError> {
    let local = Arc::new(local_dev_project_filesystem(
        root,
        workspace_root,
        host_home_root,
    )?);
    let mut composite = CompositeRootFilesystem::new();
    #[cfg(feature = "postgres")]
    if let Some(pool) = pg_pool {
        let records = Arc::new(brassclaw_filesystem::PostgresRootFilesystem::new(
            (**pool).clone(),
        ));
        // The universal-filesystem schema has its own migration owner. A failed
        // attachment aborts startup; never fall back to ephemeral production data.
        records.run_migrations().await?;
        mount_local_dev_memory_root(&mut composite, Arc::clone(&records))?;
        mount_local_dev_tenant_root(&mut composite, records, BackendKind::DatabaseFilesystem)?;
    } else {
        mount_ephemeral_local_dev_memory_root(&mut composite)?;
        mount_local_dev_tenant_root(
            &mut composite,
            Arc::new(InMemoryBackend::new()),
            BackendKind::Custom("in-memory".to_string()),
        )?;
    }
    #[cfg(not(feature = "postgres"))]
    {
        if pg_pool.is_some() {
            return Err(RebornBuildError::InvalidConfig {
                reason: "durable memory requires the Postgres filesystem feature".to_string(),
            });
        }
        mount_ephemeral_local_dev_memory_root(&mut composite)?;
        mount_local_dev_tenant_root(
            &mut composite,
            Arc::new(InMemoryBackend::new()),
            BackendKind::Custom("in-memory".to_string()),
        )?;
    }
    // Scoped aliases such as /conversations resolve under /tenants. Their
    // structured records share the durable production backend, while isolated
    // local-dev fixtures use ephemeral mounts. Domain stores retain ownership
    // of record schemas, encryption and identity validation.
    mount_local_dev_project_roots(&mut composite, local)?;
    Ok(LocalDevRootFilesystemBundle {
        filesystem: Arc::new(composite),
    })
}

fn mount_ephemeral_local_dev_memory_root(
    composite: &mut CompositeRootFilesystem,
) -> Result<(), RebornBuildError> {
    eprintln!(
        "brassclaw: local-dev: /memory is backed by InMemoryBackend; memory documents are ephemeral and will be lost on restart"
    );
    mount_local_dev_memory_root(composite, Arc::new(InMemoryBackend::new()))
}

fn local_dev_project_filesystem(
    root: &Path,
    workspace_root: &Path,
    host_home_root: Option<&LocalDevHostHomeRoot>,
) -> Result<LocalFilesystem, RebornBuildError> {
    let mut filesystem = LocalFilesystem::new();
    filesystem.mount_local(
        VirtualPath::new("/projects")?,
        HostPath::from_path_buf(root.to_path_buf()),
    )?;
    filesystem.mount_local(
        VirtualPath::new("/projects/workspace")?,
        HostPath::from_path_buf(workspace_root.to_path_buf()),
    )?;
    filesystem.mount_local(
        VirtualPath::new("/system/extensions")?,
        HostPath::from_path_buf(root.join("system/extensions")),
    )?;
    if let Some(host_home_root) = host_home_root {
        filesystem.mount_local(
            VirtualPath::new("/projects/host")?,
            HostPath::from_path_buf(host_home_root.canonical_root.clone()),
        )?;
    }
    Ok(filesystem)
}

fn mount_local_dev_memory_root<F>(
    root: &mut CompositeRootFilesystem,
    backend: Arc<F>,
) -> Result<(), RebornBuildError>
where
    F: RootFilesystem + 'static,
{
    root.mount(
        local_dev_mount_descriptor(
            "/memory",
            "local-dev-memory",
            BackendKind::MemoryDocuments,
            StorageClass::StructuredRecords,
            ContentKind::MemoryDocument,
            IndexPolicy::FullTextAndVector,
            backend.capabilities(),
        )?,
        backend,
    )?;
    Ok(())
}

fn mount_local_dev_tenant_root<F>(
    root: &mut CompositeRootFilesystem,
    backend: Arc<F>,
    kind: BackendKind,
) -> Result<(), RebornBuildError>
where
    F: RootFilesystem + 'static,
{
    root.mount(
        local_dev_mount_descriptor(
            "/tenants",
            "local-dev-tenants",
            kind,
            StorageClass::StructuredRecords,
            ContentKind::StructuredRecord,
            IndexPolicy::NotIndexed,
            backend.capabilities(),
        )?,
        backend,
    )?;
    Ok(())
}

fn mount_local_dev_project_roots(
    root: &mut CompositeRootFilesystem,
    local: Arc<LocalFilesystem>,
) -> Result<(), RebornBuildError> {
    root.mount(
        local_dev_mount_descriptor(
            "/projects",
            "local-dev-project-files",
            BackendKind::LocalFilesystem,
            StorageClass::FileContent,
            ContentKind::ProjectFile,
            IndexPolicy::NotIndexed,
            local.capabilities(),
        )?,
        Arc::clone(&local),
    )?;
    root.mount(
        local_dev_mount_descriptor(
            "/system/extensions",
            "local-dev-system-extensions",
            BackendKind::LocalFilesystem,
            StorageClass::FileContent,
            ContentKind::ExtensionPackage,
            IndexPolicy::NotIndexed,
            local.capabilities(),
        )?,
        local,
    )?;
    Ok(())
}

fn build_local_dev_secret_store<F>(
    root: &Path,
    scoped_filesystem: Arc<ScopedFilesystem<F>>,
) -> Result<Arc<FilesystemSecretStore<F>>, RebornBuildError>
where
    F: RootFilesystem + 'static,
{
    let master_key = resolve_local_dev_secret_master_key(root)?;
    let crypto = Arc::new(brassclaw_secrets::SecretsCrypto::new(master_key)?);
    Ok(Arc::new(FilesystemSecretStore::new(
        scoped_filesystem,
        crypto,
    )))
}

fn resolve_local_dev_secret_master_key(
    root: &Path,
) -> Result<brassclaw_secrets::SecretMaterial, RebornBuildError> {
    let key_path = root.join(LOCAL_DEV_SECRETS_MASTER_KEY_PATH);
    match std::fs::read_to_string(&key_path) {
        Ok(existing) => {
            return Ok(brassclaw_secrets::SecretMaterial::from(
                existing.trim().to_string(),
            ));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => {
            return Err(RebornBuildError::InvalidConfig {
                reason: format!("local-dev secrets master key could not be read: {error}"),
            });
        }
    }

    let key = std::env::var(brassclaw_secrets::keychain::SECRETS_MASTER_KEY_ENV)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(brassclaw_secrets::keychain::generate_master_key_hex);
    write_local_dev_secret_master_key(&key_path, &key)?;
    Ok(brassclaw_secrets::SecretMaterial::from(key))
}

fn write_local_dev_secret_master_key(path: &Path, key: &str) -> Result<(), RebornBuildError> {
    #[cfg(unix)]
    {
        use std::io::Write as _;
        use std::os::unix::fs::OpenOptionsExt as _;

        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
            .map_err(|error| RebornBuildError::InvalidConfig {
                reason: format!("local-dev secrets master key could not be created: {error}"),
            })?;
        file.write_all(key.as_bytes())
            .and_then(|_| file.write_all(b"\n"))
            .map_err(|error| RebornBuildError::InvalidConfig {
                reason: format!("local-dev secrets master key could not be written: {error}"),
            })
    }
    #[cfg(windows)]
    {
        use std::io::Write as _;

        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|error| RebornBuildError::InvalidConfig {
                reason: format!("local-dev secrets master key could not be created: {error}"),
            })?;
        let account = std::env::var("USERDOMAIN")
            .ok()
            .filter(|domain| !domain.trim().is_empty())
            .zip(
                std::env::var("USERNAME")
                    .ok()
                    .filter(|user| !user.trim().is_empty()),
            )
            .map(|(domain, user)| format!("{domain}\\{user}"))
            .or_else(|| std::env::var("USERNAME").ok())
            .ok_or_else(|| RebornBuildError::InvalidConfig {
                reason: "local-dev secrets master key could not be restricted: USERNAME is unset"
                    .to_string(),
            })?;
        let status = std::process::Command::new("icacls")
            .arg(path)
            .arg("/inheritance:r")
            .arg("/grant:r")
            .arg(format!("{account}:F"))
            .status()
            .map_err(|error| RebornBuildError::InvalidConfig {
                reason: format!(
                    "local-dev secrets master key permissions could not be set: {error}"
                ),
            })?;
        if !status.success() {
            if let Err(rm_err) = std::fs::remove_file(path) {
                tracing::debug!(error = %rm_err, "local-dev: cleanup of partial key file failed after icacls error");
            }
            return Err(RebornBuildError::InvalidConfig {
                reason: format!(
                    "local-dev secrets master key permissions could not be set: icacls exited with {status}"
                ),
            });
        }
        file.write_all(key.as_bytes())
            .and_then(|_| file.write_all(b"\n"))
            .map_err(|error| RebornBuildError::InvalidConfig {
                reason: format!("local-dev secrets master key could not be written: {error}"),
            })
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = path;
        let _ = key;
        Err(RebornBuildError::InvalidConfig {
            reason:
                "local-dev filesystem secret persistence requires Unix permissions or Windows ACLs"
                    .to_string(),
        })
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
) -> Result<MountDescriptor, RebornBuildError> {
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

fn local_dev_scoped_filesystem(
    filesystem: Arc<LocalDevRootFilesystem>,
) -> Arc<ScopedFilesystem<LocalDevRootFilesystem>> {
    crate::wrap_scoped(filesystem)
}

fn local_dev_event_log(
    _filesystem: Arc<LocalDevRootFilesystem>,
) -> Result<Arc<dyn DurableEventLog>, RebornBuildError> {
    Ok(Arc::new(InMemoryDurableEventLog::new()))
}

fn local_dev_audit_log(
    _filesystem: Arc<LocalDevRootFilesystem>,
) -> Result<Arc<dyn DurableAuditLog>, RebornBuildError> {
    Ok(Arc::new(InMemoryDurableAuditLog::new()))
}

fn canonicalize_local_dev_path(path: &Path, label: &str) -> Result<PathBuf, RebornBuildError> {
    std::fs::canonicalize(path).map_err(|_| RebornBuildError::InvalidConfig {
        reason: format!("local-dev {label} could not be resolved"),
    })
}

struct LocalDevHostHomeRoot {
    canonical_root: PathBuf,
    raw_alias: PathBuf,
}

impl LocalDevHostHomeRoot {
    fn aliases(&self) -> Vec<&Path> {
        vec![self.raw_alias.as_path(), self.canonical_root.as_path()]
    }
}

/// Build the two ScopedFilesystem views used by local-dev: a read-only workspace view
/// for skill context, and a read-write workspace view for runtime operations.
///
/// When `host_home_root` is present, the runtime view is the local-dev-yolo
/// ambient coding-tool view: it grants raw workspace and host-home aliases so
/// real local paths resolve through the same virtual roots as `/workspace` and
/// `/host`.
fn build_workspace_mounts(
    workspace_root: &Path,
    host_home_root: Option<&LocalDevHostHomeRoot>,
) -> Result<MountView, RebornBuildError> {
    let host_home_aliases = host_home_root
        .map(|root| root.aliases())
        .unwrap_or_default();
    let workspace_aliases = if host_home_root.is_some() {
        vec![workspace_root]
    } else {
        Vec::new()
    };
    ambient_workspace_mount_view(
        MountPermissions::read_write(),
        &workspace_aliases,
        &host_home_aliases,
    )
    .map_err(|error| RebornBuildError::InvalidConfig {
        reason: error.to_string(),
    })
}

fn canonicalize_local_dev_existing_dir(
    path: &Path,
    label: &str,
) -> Result<PathBuf, RebornBuildError> {
    let path = canonicalize_local_dev_path(path, label)?;
    let metadata = std::fs::metadata(&path).map_err(|_| RebornBuildError::InvalidConfig {
        reason: format!("local-dev {label} could not be inspected"),
    })?;
    if metadata.is_dir() {
        Ok(path)
    } else {
        Err(RebornBuildError::InvalidConfig {
            reason: format!("local-dev {label} must be an existing directory"),
        })
    }
}

fn canonicalize_local_dev_host_home_root(path: &Path) -> Result<PathBuf, RebornBuildError> {
    let path = canonicalize_local_dev_existing_dir(path, "host home root")?;
    if path.parent().is_none() {
        return Err(RebornBuildError::InvalidConfig {
            reason: "local-dev host home root must not be a filesystem root".to_string(),
        });
    }
    Ok(path)
}

fn validate_local_dev_workspace_skill_isolation(
    storage_root: &Path,
    workspace_root: &Path,
) -> Result<(), RebornBuildError> {
    for (label, skill_root) in [
        ("/skills", storage_root.join("skills")),
        (
            "/tenant-shared/skills",
            storage_root.join("tenant-shared/skills"),
        ),
        ("/system/skills", storage_root.join("system/skills")),
        ("/system/extensions", storage_root.join("system/extensions")),
    ] {
        if paths_overlap(workspace_root, &skill_root) {
            return Err(RebornBuildError::InvalidConfig {
                reason: format!(
                    "local-dev workspace root must not overlap default skill root {label}"
                ),
            });
        }
    }
    Ok(())
}

fn local_dev_default_system_prompt_path(storage_root: &Path) -> PathBuf {
    storage_root.join(LOCAL_DEV_DEFAULT_SYSTEM_PROMPT_PATH)
}

fn paths_overlap(left: &Path, right: &Path) -> bool {
    left == right || left.starts_with(right) || right.starts_with(left)
}

pub(crate) fn builtin_extension_registry() -> Result<ExtensionRegistry, RebornBuildError> {
    // Shared by local-dev and production composition so host-owned first-party
    // capabilities expose the same built-in package contract in both profiles.
    let mut registry = ExtensionRegistry::new();
    registry
        .insert(
            builtin_first_party_package().map_err(|error| RebornBuildError::InvalidConfig {
                reason: format!("built-in first-party package is invalid: {error}"),
            })?,
        )
        .map_err(|error| RebornBuildError::InvalidConfig {
            reason: format!("built-in first-party registry is invalid: {error}"),
        })?;
    Ok(registry)
}

struct BuiltinFirstPartyRegistrationInputs {
    trigger_repository: Arc<dyn TriggerRepository>,
    trigger_create_hook: Arc<dyn TriggerCreateHook>,
    component_db_backend: Option<Arc<dyn brassclaw_host_runtime::ComponentDbBackend>>,
    prefix_bundle_backends: Option<(
        Arc<dyn brassclaw_host_runtime::SweepValidatedComponentsBackend>,
        Arc<dyn brassclaw_host_runtime::StorePrefixBundleBackend>,
    )>,
    prefix_generation_backend: Option<Arc<dyn brassclaw_host_runtime::PrefixGenerationBackend>>,
    prefix_source_backend: Option<Arc<dyn brassclaw_host_runtime::PrefixSourceBackend>>,
    source_inspection_backend: Option<Arc<dyn brassclaw_host_runtime::SourceInspectionBackend>>,
    model_encoding_backend: Option<Arc<dyn brassclaw_host_runtime::ModelEncodingBackend>>,
    primitive_settings: Option<Arc<dyn brassclaw_host_runtime::HostPrimitiveSettingsSource>>,
    memory_embedding_source: Option<Arc<dyn brassclaw_memory::EmbeddingProviderSource>>,
    native_registration_limits: brassclaw_host_api::MontyExecutionLimits,
}

async fn builtin_first_party_registry_with_trigger_create_hook(
    inputs: BuiltinFirstPartyRegistrationInputs,
) -> Result<FirstPartyCapabilityRegistry, RebornBuildError> {
    let BuiltinFirstPartyRegistrationInputs {
        trigger_repository,
        trigger_create_hook,
        component_db_backend,
        prefix_bundle_backends,
        prefix_generation_backend,
        prefix_source_backend,
        source_inspection_backend,
        model_encoding_backend,
        primitive_settings,
        memory_embedding_source,
        native_registration_limits,
    } = inputs;
    if cfg!(feature = "skills-db") {
        let preparation = brassclaw_monty_host::utility::UtilityLimits::from_execution(
            native_registration_limits,
        )
        .map_err(|_| RebornBuildError::InvalidConfig {
            reason: "native registration preparation limits are invalid".into(),
        })?;
        let verification = brassclaw_host_runtime::NativeVerificationLimits::new(
            preparation.bounds.max_stdout_bytes,
            preparation.process.response_timeout,
        )
        .map_err(|error| RebornBuildError::InvalidConfig {
            reason: format!("native registration verification limits are invalid: {error}"),
        })?;
        let mut tools = brassclaw_host_runtime::BuiltinFirstPartyTools::default();
        if let Some(source) = primitive_settings {
            tools = tools.with_primitive_settings_source(source);
        }
        if let Some(source) = memory_embedding_source {
            tools = tools.with_memory_embedding_source(source);
        }
        if let Some(backend) = model_encoding_backend {
            tools = tools.with_model_encoding_backend(backend);
        }
        if let Some(backend) = source_inspection_backend {
            tools = tools.with_source_inspection_backend(backend);
        }
        if let Some(backend) = prefix_generation_backend {
            tools = tools.with_prefix_generation_backend(backend);
        }
        if let Some(backend) = prefix_source_backend {
            tools = tools.with_prefix_source_backend(backend);
        }
        if let Some(backend) = component_db_backend {
            tools = tools.with_component_db(backend);
        }
        if let Some((sweep, store)) = prefix_bundle_backends {
            tools = tools.with_prefix_bundle_backends(sweep, store);
        }
        return brassclaw_host_runtime::builtin_native_first_party_handlers_with_trigger(
            tools,
            trigger_repository,
            trigger_create_hook,
            preparation.max_native_artifact_bytes,
            verification,
        )
        .await
        .map_err(|error| RebornBuildError::InvalidConfig {
            reason: format!("native builtin registration failed: {error}"),
        });
    }
    let map_err = |error: brassclaw_host_api::HostApiError| RebornBuildError::InvalidConfig {
        reason: format!("built-in first-party handlers are invalid: {error}"),
    };
    if component_db_backend.is_some()
        || prefix_bundle_backends.is_some()
        || prefix_generation_backend.is_some()
        || prefix_source_backend.is_some()
        || source_inspection_backend.is_some()
        || model_encoding_backend.is_some()
        || primitive_settings.is_some()
        || memory_embedding_source.is_some()
    {
        let mut tools = brassclaw_host_runtime::BuiltinFirstPartyTools::default();
        if let Some(source) = primitive_settings {
            tools = tools.with_primitive_settings_source(source);
        }
        if let Some(source) = memory_embedding_source {
            tools = tools.with_memory_embedding_source(source);
        }
        if let Some(backend) = model_encoding_backend {
            tools = tools.with_model_encoding_backend(backend);
        }
        if let Some(backend) = source_inspection_backend {
            tools = tools.with_source_inspection_backend(backend);
        }
        if let Some(backend) = prefix_generation_backend {
            tools = tools.with_prefix_generation_backend(backend);
        }
        if let Some(backend) = prefix_source_backend {
            tools = tools.with_prefix_source_backend(backend);
        }
        if let Some(backend) = component_db_backend {
            tools = tools.with_component_db(backend);
        }
        if let Some((sweep, store)) = prefix_bundle_backends {
            tools = tools.with_prefix_bundle_backends(sweep, store);
        }
        brassclaw_host_runtime::builtin_first_party_handlers_from_tools_with_trigger(
            tools,
            trigger_repository,
            trigger_create_hook,
        )
        .map_err(map_err)
    } else {
        builtin_first_party_handlers_with_trigger_create_hook(
            trigger_repository,
            trigger_create_hook,
        )
        .map_err(map_err)
    }
}

fn local_dev_builtin_extension_registry() -> Result<ExtensionRegistry, RebornBuildError> {
    let mut registry = builtin_extension_registry()?;
    let builtin_id =
        ExtensionId::new("builtin").map_err(|error| RebornBuildError::InvalidConfig {
            reason: format!("built-in first-party package id is invalid: {error}"),
        })?;
    let package = registry
        .remove(&builtin_id)
        .ok_or_else(|| RebornBuildError::InvalidConfig {
            reason: "built-in first-party package is missing".to_string(),
        })?;
    let package = extend_builtin_first_party_package(package).map_err(|error| {
        RebornBuildError::InvalidConfig {
            reason: format!("local-dev extension lifecycle package is invalid: {error}"),
        }
    })?;
    registry
        .insert(package)
        .map_err(|error| RebornBuildError::InvalidConfig {
            reason: format!("local-dev built-in first-party registry is invalid: {error}"),
        })?;
    Ok(registry)
}

fn local_dev_first_party_trust_policy() -> Result<HostTrustPolicy, RebornBuildError> {
    let policy =
        local_dev_capability_policy().map_err(|error| RebornBuildError::InvalidConfig {
            reason: format!("local-dev capability policy is invalid: {error}"),
        })?;
    HostTrustPolicy::new(vec![Box::new(AdminConfig::with_entries(vec![
        AdminEntry::for_local_manifest(
            policy.provider.id,
            policy.provider.manifest_path,
            None,
            HostTrustAssignment::first_party(),
            policy.provider.authority_effects,
            None,
        ),
        AdminEntry::for_local_manifest(
            PackageId::new("web-access").map_err(|error| RebornBuildError::InvalidConfig {
                reason: format!("Web Access first-party package id is invalid: {error}"),
            })?,
            "/system/extensions/web-access/manifest.toml".to_string(),
            Some(web_access_manifest_digest()),
            HostTrustAssignment::first_party(),
            web_access_allowed_effects(),
            None,
        ),
        AdminEntry::for_local_manifest(
            PackageId::new("google-calendar").map_err(|error| RebornBuildError::InvalidConfig {
                reason: format!("Google Calendar first-party package id is invalid: {error}"),
            })?,
            "/system/extensions/google-calendar/manifest.toml".to_string(),
            Some(google_calendar_manifest_digest()),
            HostTrustAssignment::first_party(),
            gsuite_allowed_effects(),
            None,
        ),
        AdminEntry::for_local_manifest(
            PackageId::new("gmail").map_err(|error| RebornBuildError::InvalidConfig {
                reason: format!("Gmail first-party package id is invalid: {error}"),
            })?,
            "/system/extensions/gmail/manifest.toml".to_string(),
            Some(gmail_manifest_digest()),
            HostTrustAssignment::first_party(),
            gsuite_allowed_effects(),
            None,
        ),
        AdminEntry::for_local_manifest(
            PackageId::new("notion").map_err(|error| RebornBuildError::InvalidConfig {
                reason: format!("Notion MCP first-party package id is invalid: {error}"),
            })?,
            "/system/extensions/notion/manifest.toml".to_string(),
            Some(notion_mcp_manifest_digest()),
            HostTrustAssignment::first_party(),
            notion_mcp_allowed_effects(),
            None,
        ),
    ]))])
    .map_err(|error| RebornBuildError::InvalidConfig {
        reason: format!("built-in first-party trust policy is invalid: {error}"),
    })
}

fn gsuite_allowed_effects() -> Vec<EffectKind> {
    vec![
        EffectKind::DispatchCapability,
        EffectKind::Network,
        EffectKind::UseSecret,
        EffectKind::ExternalWrite,
    ]
}

fn web_access_allowed_effects() -> Vec<EffectKind> {
    vec![EffectKind::DispatchCapability, EffectKind::Network]
}

fn notion_mcp_allowed_effects() -> Vec<EffectKind> {
    vec![
        EffectKind::DispatchCapability,
        EffectKind::Network,
        EffectKind::UseSecret,
        EffectKind::ExternalWrite,
    ]
}

#[cfg(feature = "postgres")]
type FilesystemProductionHostRuntimeServices<F> = HostRuntimeServices<
    F,
    PersistentResourceGovernor<FilesystemResourceGovernorStore<F>>,
    brassclaw_processes::FilesystemProcessStore<F>,
    brassclaw_processes::FilesystemProcessResultStore<F>,
>;

#[cfg(feature = "postgres")]
pub(crate) async fn build_postgres_production_host_runtime_services<TPolicy, TWake>(
    config: crate::PostgresProductionSubstrateConfig<TPolicy, TWake>,
) -> Result<crate::PostgresProductionHostRuntimeServices, crate::RebornCompositionError>
where
    TPolicy: brassclaw_trust::TrustPolicy + 'static,
    TWake: brassclaw_turns::TurnRunWakeNotifier + 'static,
{
    let filesystem = Arc::new(brassclaw_filesystem::PostgresRootFilesystem::new(
        config.pool,
    ));
    filesystem.run_migrations().await?;
    build_filesystem_production_host_runtime_services(
        filesystem,
        config.event_store,
        config.secret_master_key,
        config.trust_policy,
        config.runtime_policy,
        config.turn_run_wake_notifier,
        config.surface_version,
    )
    .await
}

#[cfg(feature = "postgres")]
async fn build_filesystem_production_host_runtime_services<F, TPolicy, TWake>(
    filesystem: Arc<F>,
    event_store: brassclaw_reborn_event_store::RebornEventStoreConfig,
    secret_master_key: Option<brassclaw_secrets::SecretMaterial>,
    trust_policy: Arc<TPolicy>,
    runtime_policy: crate::RebornProductionRuntimePolicy,
    turn_run_wake_notifier: Arc<TWake>,
    surface_version: CapabilitySurfaceVersion,
) -> Result<FilesystemProductionHostRuntimeServices<F>, crate::RebornCompositionError>
where
    F: RootFilesystem + 'static,
    TPolicy: brassclaw_trust::TrustPolicy + 'static,
    TWake: brassclaw_turns::TurnRunWakeNotifier + 'static,
{
    let scoped_filesystem = crate::wrap_scoped(Arc::clone(&filesystem));
    let process_services = ProcessServices::filesystem(Arc::clone(&scoped_filesystem));
    let secret_credentials = build_filesystem_secret_credential_stores(
        Arc::clone(&scoped_filesystem),
        secret_master_key,
    )
    .await?;
    let resource_store = FilesystemResourceGovernorStore::new(Arc::clone(&scoped_filesystem));
    let governor = Arc::new(PersistentResourceGovernor::new(resource_store));
    let capability_leases = Arc::new(FilesystemCapabilityLeaseStore::new(Arc::clone(
        &scoped_filesystem,
    )));
    let (runtime_policy, process_binding) = runtime_policy.into_parts();

    let services = HostRuntimeServices::new(
        Arc::new(ExtensionRegistry::new()),
        filesystem,
        governor,
        Arc::new(GrantAuthorizer::new()),
        process_services,
        surface_version,
    )
    .with_trust_policy(trust_policy)
    .with_runtime_policy(runtime_policy)
    .with_capability_leases(capability_leases)
    .with_security_audit_sink(Arc::new(brassclaw_events::TracingSecurityAuditSink))
    .with_secret_store(Arc::clone(&secret_credentials.secret_store))
    .with_credential_broker(secret_credentials.credential_broker)
    .with_turn_run_wake_notifier(turn_run_wake_notifier)
    .with_filesystem_run_state(Arc::clone(&scoped_filesystem))
    .with_filesystem_turn_state_store(Arc::clone(&scoped_filesystem))
    .with_run_profile_resolver(Arc::new(
        brassclaw_reborn::planned_driver_factory::default_planned_run_profile_resolver()?,
    ))
    .with_reborn_event_store_config(
        brassclaw_reborn_event_store::RebornProfile::Production,
        event_store,
    )
    .await?;
    let services = apply_production_runtime_process_binding(services, process_binding);

    let services = services
        .try_with_hardened_http_transport_with_body_store(
            brassclaw_network::ReqwestNetworkTransport::default(),
            Arc::clone(&scoped_filesystem),
        )
        .map_err(crate::RebornCompositionError::from)?;

    Ok(services)
}

/// Central production secret/credential stores over the shared
/// [`ScopedFilesystem`].
///
/// Backend selection is now a property of the underlying
/// [`RootFilesystem`] (libSQL/Postgres/in-memory), not of each store itself.
/// The secret store and credential broker are deliberately built together from
/// one scoped filesystem and one crypto handle so production composition does
/// not grow parallel ad hoc secret/credential stores.
#[cfg(feature = "postgres")]
struct FilesystemSecretCredentialStores<F>
where
    F: RootFilesystem + 'static,
{
    secret_store: Arc<FilesystemSecretStore<F>>,
    credential_broker: Arc<FilesystemCredentialBroker<F>>,
}

#[cfg(feature = "postgres")]
impl<F> FilesystemSecretCredentialStores<F>
where
    F: RootFilesystem + 'static,
{
    fn new(
        scoped_filesystem: Arc<ScopedFilesystem<F>>,
        crypto: Arc<brassclaw_secrets::SecretsCrypto>,
    ) -> Self {
        Self {
            secret_store: Arc::new(FilesystemSecretStore::new(
                Arc::clone(&scoped_filesystem),
                Arc::clone(&crypto),
            )),
            credential_broker: Arc::new(FilesystemCredentialBroker::new(scoped_filesystem, crypto)),
        }
    }

    fn from_master_key(
        scoped_filesystem: Arc<ScopedFilesystem<F>>,
        master_key: brassclaw_secrets::SecretMaterial,
    ) -> Result<Self, crate::RebornCompositionError> {
        Ok(Self::new(
            scoped_filesystem,
            Arc::new(brassclaw_secrets::SecretsCrypto::new(master_key)?),
        ))
    }
}

#[cfg(feature = "postgres")]
async fn build_filesystem_secret_credential_stores<F>(
    scoped_filesystem: Arc<ScopedFilesystem<F>>,
    master_key: Option<brassclaw_secrets::SecretMaterial>,
) -> Result<FilesystemSecretCredentialStores<F>, crate::RebornCompositionError>
where
    F: RootFilesystem + 'static,
{
    let master_key = resolve_explicit_or_keychain_master_key(master_key)
        .await?
        .ok_or(crate::RebornCompositionError::MissingSecretMasterKey)?;
    FilesystemSecretCredentialStores::from_master_key(scoped_filesystem, master_key)
}

#[cfg(feature = "postgres")]
async fn resolve_explicit_or_keychain_master_key(
    explicit: Option<brassclaw_secrets::SecretMaterial>,
) -> Result<Option<brassclaw_secrets::SecretMaterial>, brassclaw_secrets::SecretError> {
    if let Some(master_key) = explicit {
        Ok(Some(master_key))
    } else if let Some(master_key) =
        brassclaw_secrets::keychain::resolve_master_key_material().await?
    {
        Ok(Some(master_key))
    } else {
        Ok(None)
    }
}

/// Resolve one embedding selection and its definition from the same committed
/// catalogue snapshot. Only an absent selection disables embeddings.
#[cfg(all(feature = "postgres", feature = "root-llm-provider"))]
pub(crate) async fn resolve_pg_embedding_provider_pub(
    pool: &deadpool_postgres::Pool,
    tenant_id: &str,
    runtime_storage_root: &Path,
    secret_store_tenant: &str,
) -> Result<
    Option<Arc<dyn brassclaw_memory::EmbeddingProvider>>,
    Box<dyn std::error::Error + Send + Sync>,
> {
    use brassclaw_llm::{SessionConfig, SessionManager};

    let admin = crate::RebornProviderAdmin::new(pool.clone(), tenant_id);
    // An unconfigured embedding role needs no master key. This preflight has
    // no effects; the configured path captures the role again with its key.
    let (snapshot, _) = admin.snapshot().await?;
    if snapshot
        .embedding
        .as_ref()
        .and_then(|selection| selection.provider_id.as_deref())
        .is_none_or(str::is_empty)
    {
        return Ok(None);
    }

    // Maintenance uses the same persisted master key and physical secret-store
    // owner as serve. It never generates a replacement key or copies ciphertext
    // into the chat-memory data owner's namespace.
    let master_key = std::fs::read_to_string(
        runtime_storage_root.join(LOCAL_DEV_SECRETS_MASTER_KEY_PATH),
    ).map_err(|_| crate::RebornLlmCatalogError::DbError {
        reason: "runtime secret master key is unavailable; initialize the instance before embedding maintenance".into(),
    })?;
    let secret_store = Arc::new(brassclaw_secrets::PgSecretStore::new(
        pool.clone(),
        secrecy::SecretString::from(master_key.trim().to_string()),
        secret_store_tenant,
    )?);
    let keys = crate::LlmKeyStore::new_postgres(secret_store);
    let Some(captured) = admin
        .capture_selection(
            crate::provider_admin::ProviderSelectionSource::Role(
                brassclaw_llm::ProviderRole::Embedding,
            ),
            &keys,
        )
        .await?
    else {
        return Ok(None);
    };
    let session = Arc::new(SessionManager::new(SessionConfig::default()));
    let guard = crate::provider_dispatch::PgProviderDispatchGuard::from_capture(
        pool.clone(),
        tenant_id,
        keys,
        &captured,
    )?;
    build_captured_embedding_provider(tenant_id, captured, session, guard)
        .await
        .map(|prepared| Some(prepared.provider))
}

#[cfg(all(feature = "postgres", feature = "root-llm-provider"))]
pub(crate) async fn build_captured_embedding_provider(
    tenant_id: &str,
    captured: crate::provider_admin::CapturedProviderSelection,
    session: Arc<brassclaw_llm::SessionManager>,
    guard: Arc<dyn brassclaw_embeddings::EmbeddingDispatchGuard>,
) -> Result<
    crate::embedding_role_adapter::PreparedMemoryEmbeddingProvider,
    Box<dyn std::error::Error + Send + Sync>,
> {
    use crate::embedding_providers::{ProviderDeps, create_provider};
    use crate::embedding_role_adapter::EmbeddingRoleAdapter;
    use brassclaw_embeddings::EmbeddingCacheConfig;
    use sha2::Digest as _;
    let config = build_embeddings_config_from_provider(
        &captured.definition,
        captured.selection.model,
        captured.credential,
    )?;
    let deps = ProviderDeps {
        session,
        #[cfg(feature = "bedrock")]
        bedrock_setup: None,
    };
    let raw_provider = tokio::time::timeout(
        std::time::Duration::from_secs(config.request_policy.timeout_secs),
        create_provider(&config, deps),
    )
    .await
    .map_err(|_| {
        brassclaw_embeddings::EmbeddingError::HttpError(
            "embedding provider construction timed out".into(),
        )
    })??
    .ok_or_else(|| {
        brassclaw_embeddings::EmbeddingError::InvalidResponse(
            "configured embedding selection unexpectedly disabled its adapter".into(),
        )
    })?;
    let contract = captured
        .definition
        .embedding_models
        .0
        .get(&config.model)
        .ok_or_else(|| {
            brassclaw_embeddings::EmbeddingError::InvalidResponse(
                "selected embedding contract missing".into(),
            )
        })?;
    let space_bytes = serde_json::to_vec(&(
        "brassclaw-embedding-space/1",
        tenant_id,
        &captured.definition.id,
        captured.definition.protocol,
        config
            .openai_base_url
            .as_deref()
            .unwrap_or(&config.ollama_base_url)
            .trim_end_matches('/'),
        &config.model,
        config.dimension,
        contract.vector_revision.get(),
    ))?;
    let space =
        brassclaw_memory::EmbeddingSpaceId::from_digest(sha2::Sha256::digest(&space_bytes).into());
    Ok(EmbeddingRoleAdapter::new_cached(
        raw_provider,
        EmbeddingCacheConfig {
            max_entries: config.cache_size,
        },
        space,
        guard,
    ))
}

#[cfg(all(feature = "postgres", feature = "root-llm-provider"))]
pub(crate) fn build_embeddings_config_from_provider(
    definition: &brassclaw_llm::ProviderDefinition,
    model_override: Option<String>,
    stored_key: Option<secrecy::SecretString>,
) -> Result<crate::embedding_providers::EmbeddingsConfig, brassclaw_embeddings::EmbeddingError> {
    use crate::embedding_providers::EmbeddingsConfig;
    use brassclaw_embeddings::EmbeddingError;
    use brassclaw_llm::registry::ProviderProtocol;
    use secrecy::ExposeSecret as _;

    let provider = match definition.protocol {
        ProviderProtocol::Ollama => "ollama",
        ProviderProtocol::NearAi => "nearai",
        ProviderProtocol::Bedrock => "bedrock",
        ProviderProtocol::OpenAiCompletions | ProviderProtocol::OpenRouter => "openai",
        _ => {
            return Err(EmbeddingError::InvalidResponse(
                "selected provider protocol has no supported embedding adapter".into(),
            ));
        }
    };
    let model = model_override.unwrap_or_else(|| definition.default_model.clone());
    if model.trim().is_empty() {
        return Err(EmbeddingError::InvalidResponse(
            "embedding model is empty".into(),
        ));
    }
    let contract = definition.embedding_models.0.get(&model).ok_or_else(|| {
        EmbeddingError::InvalidResponse(
            "configure this model's embedding dimension and cache limit in provider settings"
                .into(),
        )
    })?;
    // Match text-provider resolution: compatibility env names do not bypass
    // the authenticated host store or the captured credential revision.
    let key = stored_key;
    if key
        .as_ref()
        .is_some_and(|value| value.expose_secret().trim().is_empty())
        || (definition.api_key_required && key.is_none())
    {
        return Err(EmbeddingError::AuthFailed);
    }
    let base_url = definition
        .default_base_url
        .as_deref()
        .filter(|url| !url.trim().is_empty())
        .ok_or_else(|| {
            EmbeddingError::InvalidResponse(
                "embedding endpoint must be specified in the provider catalogue".into(),
            )
        })?;
    Ok(EmbeddingsConfig {
        enabled: true,
        provider: provider.into(),
        dimension: contract.dimension.get() as usize,
        cache_size: contract.cache_max_entries as usize,
        request_policy: definition.request_policy,
        model,
        openai_api_key: key,
        api_key_required: definition.api_key_required,
        openai_base_url: Some(base_url.into()),
        ollama_base_url: base_url.into(),
        nearai_base_url: base_url.into(),
    })
}

fn readiness_for(
    state: RebornReadinessState,
    host_runtime: bool,
    turn_coordinator: bool,
    product_auth: bool,
) -> RebornReadiness {
    RebornReadiness {
        state,
        facades: RebornFacadeReadiness {
            host_runtime,
            turn_coordinator,
            product_auth,
        },
        workers: RebornWorkerReadiness {
            turn_runner: false,
            trigger_poller: false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use brassclaw_auth::{
        AuthProductScope, AuthSurface, CredentialAccountLabel, CredentialAccountStatus,
        CredentialOwnership, GOOGLE_CALENDAR_EVENTS_SCOPE, GOOGLE_GMAIL_SEND_SCOPE,
        NewCredentialAccount, ProviderScope,
    };
    use brassclaw_filesystem::FilesystemError;

    use crate::extension_lifecycle::ExtensionActivationMode;
    use brassclaw_filesystem::{
        DirEntry, FileStat, FilesystemOperation, RootFilesystem, VersionedEntry,
    };
    use brassclaw_host_api::{
        CapabilityGrant, CapabilityGrantId, CapabilityId, CapabilitySet, EffectKind,
        ExecutionContext, ExtensionId, GrantConstraints, MountAlias, MountGrant, MountPermissions,
        NetworkPolicy, NetworkTargetPattern, Principal, ResourceEstimate, RuntimeKind,
        SecretHandle, TenantId, TrustClass, UserId, VirtualPath,
    };
    use brassclaw_host_runtime::{
        MEMORY_SEARCH_CAPABILITY_ID, MEMORY_TREE_CAPABILITY_ID, MEMORY_WRITE_CAPABILITY_ID,
        RuntimeCapabilityOutcome, RuntimeCapabilityRequest, RuntimeFailureKind,
        TRIGGER_CREATE_CAPABILITY_ID, TRIGGER_LIST_CAPABILITY_ID, TRIGGER_REMOVE_CAPABILITY_ID,
    };
    use brassclaw_product_workflow::{LifecyclePackageKind, LifecyclePackageRef};
    use brassclaw_trust::{AuthorityCeiling, EffectiveTrustClass, TrustDecision, TrustProvenance};

    struct FailingConversationActorPairingService;

    #[async_trait::async_trait]
    impl ConversationActorPairingService for FailingConversationActorPairingService {
        async fn pair_external_actor(
            &self,
            _tenant_id: TenantId,
            _adapter_kind: AdapterKind,
            _adapter_installation_id: AdapterInstallationId,
            _external_actor_ref: ExternalActorRef,
            _user_id: UserId,
        ) -> Result<(), brassclaw_conversations::InboundTurnError> {
            Err(brassclaw_conversations::InboundTurnError::DurableState {
                reason: "raw durable store error".to_string(),
            })
        }
    }

    struct FailingConversationStateFilesystem;

    #[async_trait::async_trait]
    impl RootFilesystem for FailingConversationStateFilesystem {
        async fn get(&self, path: &VirtualPath) -> Result<Option<VersionedEntry>, FilesystemError> {
            Err(FilesystemError::Backend {
                path: path.clone(),
                operation: FilesystemOperation::ReadFile,
                reason: "conversation state load failed".to_string(),
            })
        }

        async fn list_dir(&self, _path: &VirtualPath) -> Result<Vec<DirEntry>, FilesystemError> {
            Ok(Vec::new())
        }

        async fn stat(&self, path: &VirtualPath) -> Result<FileStat, FilesystemError> {
            Err(FilesystemError::NotFound {
                path: path.clone(),
                operation: FilesystemOperation::ReadFile,
            })
        }
    }

    fn trigger_record_for_pairing_test() -> TriggerRecord {
        TriggerRecord {
            trigger_id: brassclaw_triggers::TriggerId::new(),
            tenant_id: TenantId::new("pairing-test-tenant").expect("tenant id"),
            creator_user_id: UserId::new("pairing-test-user").expect("user id"),
            agent_id: None,
            project_id: None,
            name: "pairing test".to_string(),
            source: brassclaw_triggers::TriggerSourceKind::Schedule,
            schedule: brassclaw_triggers::TriggerSchedule::cron("* * * * *")
                .expect("valid cron expression"),
            completion_policy: brassclaw_triggers::TriggerCompletionPolicy::Recurring,
            prompt: "pairing test prompt".to_string(),
            state: brassclaw_triggers::TriggerState::Scheduled,
            next_run_at: crate::clock::observe().unwrap(),
            last_run_at: None,
            last_fired_slot: None,
            last_status: None,
            active_fire_slot: None,
            active_run_ref: None,
            created_at: crate::clock::observe().unwrap(),
        }
    }

    #[tokio::test]
    async fn pair_trigger_creator_maps_pairing_failure_to_sanitized_backend_error() {
        let record = trigger_record_for_pairing_test();

        let error = pair_trigger_creator(&FailingConversationActorPairingService, &record)
            .await
            .expect_err("pairing failure should surface");

        let TriggerError::Backend { reason } = error else {
            panic!("expected backend trigger error");
        };
        assert_eq!(reason, "trigger creator actor pairing failed");
    }

    async fn local_runtime_with_failing_trigger_conversations() -> Arc<RebornLocalRuntimeServices> {
        let local_dev_root = tempfile::tempdir().expect("tempdir");
        let owner_user_id = "pairing-owner";
        let services = build_reborn_services(
            RebornBuildInput::local_dev(owner_user_id, local_dev_root.path().join("local-dev"))
                .with_runtime_policy(crate::local_dev_runtime_policy().expect("local-dev policy")),
        )
        .await
        .expect("local-dev services build");

        let base_runtime = services.local_runtime.expect("local runtime");
        let mut failing_root = CompositeRootFilesystem::new();
        failing_root
            .mount(
                local_dev_mount_descriptor(
                    "/conversations",
                    "failing-conversation-state",
                    BackendKind::Custom("test".to_string()),
                    StorageClass::StructuredRecords,
                    ContentKind::StructuredRecord,
                    IndexPolicy::NotIndexed,
                    BackendCapabilities::default(),
                )
                .expect("mount descriptor"),
                Arc::new(FailingConversationStateFilesystem),
            )
            .expect("mount failing backend");
        Arc::new(RebornLocalRuntimeServices {
            approval_requests: Arc::clone(&base_runtime.approval_requests),
            capability_leases: Arc::clone(&base_runtime.capability_leases),
            turn_state: Arc::clone(&base_runtime.turn_state),
            trigger_repository: Arc::clone(&base_runtime.trigger_repository),
            trigger_conversation_services: tokio::sync::OnceCell::new(),
            checkpoint_state_store: Arc::clone(&base_runtime.checkpoint_state_store),
            loop_checkpoint_store: Arc::clone(&base_runtime.loop_checkpoint_store),
            thread_service: Arc::clone(&base_runtime.thread_service),
            resource_governor: Arc::clone(&base_runtime.resource_governor),
            budget_event_sink: Arc::clone(&base_runtime.budget_event_sink),
            in_memory_budget_event_sink: Arc::clone(&base_runtime.in_memory_budget_event_sink),
            broadcast_budget_event_sink: Arc::clone(&base_runtime.broadcast_budget_event_sink),
            budget_gate_store: Arc::clone(&base_runtime.budget_gate_store),
            extension_management: base_runtime.extension_management.clone(),
            runtime_http_egress: base_runtime.runtime_http_egress.clone(),
            host_runtime_http_egress: base_runtime.host_runtime_http_egress.clone(),
            skill_mounts: base_runtime.skill_mounts.clone(),
            memory_mounts: base_runtime.memory_mounts.clone(),
            subagent_goal_filesystem: Arc::new(ScopedFilesystem::with_fixed_view(
                Arc::new(failing_root),
                MountView::new(vec![MountGrant::new(
                    MountAlias::new("/conversations").expect("mount alias"),
                    VirtualPath::new("/conversations").expect("virtual path"),
                    MountPermissions::read_write_list_delete(),
                )])
                .expect("mount view"),
            )),
            extension_filesystem: Arc::clone(&base_runtime.extension_filesystem),
            workspace_mounts: base_runtime.workspace_mounts.clone(),
            local_dev_storage_root: base_runtime.local_dev_storage_root.clone(),
            default_system_prompt_path: base_runtime.default_system_prompt_path.clone(),
            event_log: Arc::clone(&base_runtime.event_log),
            audit_log: Arc::clone(&base_runtime.audit_log),
            extension_registry: Arc::clone(&base_runtime.extension_registry),
            content_cache_slot: brassclaw_reborn::content_cache_port::CurrentCacheBridgeSlot::new(),
            plan_state_slot: crate::plan_library::CurrentPlanStateSlot::new(),
        })
    }

    #[tokio::test]
    async fn durable_trigger_conversation_services_propagates_init_error() {
        let runtime = local_runtime_with_failing_trigger_conversations().await;

        let error = match runtime.durable_trigger_conversation_services().await {
            Ok(_) => panic!("conversation service init should fail"),
            Err(error) => error,
        };

        assert!(matches!(
            error,
            brassclaw_conversations::InboundTurnError::DurableState { .. }
        ));
    }

    #[tokio::test]
    async fn local_runtime_trigger_create_hook_maps_conversation_init_error_to_backend() {
        let hook = LocalRuntimeTriggerCreatorPairingHook {
            runtime: local_runtime_with_failing_trigger_conversations().await,
        };
        let record = trigger_record_for_pairing_test();

        let error = hook
            .after_trigger_persisted(&record)
            .await
            .expect_err("conversation init failure should surface as trigger backend error");

        let TriggerError::Backend { reason } = error else {
            panic!("expected backend trigger error");
        };
        assert_eq!(reason, "trigger creator actor pairing failed");
    }

    #[tokio::test]
    async fn local_dev_services_include_repl_runtime_substrate() {
        let dir = tempfile::tempdir().expect("tempdir");
        let services = build_reborn_services(
            RebornBuildInput::local_dev("local-dev-substrate-owner", dir.path().join("local-dev"))
                .with_runtime_policy(crate::local_dev_runtime_policy().expect("local-dev policy")),
        )
        .await
        .expect("local-dev services build");

        assert!(services.host_runtime.is_some());
        assert!(services.turn_coordinator.is_some());
        assert!(services.product_auth.is_some());
        assert!(services.local_runtime.is_some());
        assert!(
            services
                .local_runtime
                .as_ref()
                .expect("local runtime")
                .extension_management
                .is_some()
        );
        assert_eq!(services.readiness.state, RebornReadinessState::DevOnly);
    }

    #[tokio::test]
    async fn local_dev_memory_first_party_tools_use_mounted_memory_root() {
        let dir = tempfile::tempdir().expect("tempdir");
        let services = build_reborn_services(
            RebornBuildInput::local_dev("local-dev-memory-owner", dir.path().join("local-dev"))
                .with_runtime_policy(crate::local_dev_runtime_policy().expect("local-dev policy")),
        )
        .await
        .expect("local-dev services build");
        #[cfg(all(feature = "postgres", feature = "skills-db"))]
        assert!(services.primitive_settings.is_none());
        let runtime = services.host_runtime.expect("host runtime composed");

        invoke_json(
            runtime.as_ref(),
            MEMORY_WRITE_CAPABILITY_ID,
            memory_context(MEMORY_WRITE_CAPABILITY_ID),
            serde_json::json!({
                "target": "projects/alpha/notes.md",
                "content": "local dev mounted memory root search marker",
                "append": false
            }),
        )
        .await
        .expect("memory_write should use the mounted /memory root");

        let tree = invoke_json(
            runtime.as_ref(),
            MEMORY_TREE_CAPABILITY_ID,
            memory_context(MEMORY_TREE_CAPABILITY_ID),
            serde_json::json!({"path": "", "depth": 3}),
        )
        .await
        .expect("memory_tree should list the mounted /memory root");
        assert!(
            tree.to_string().contains("alpha/"),
            "memory_tree should include the written memory document: {tree}"
        );

        let search = invoke_json(
            runtime.as_ref(),
            MEMORY_SEARCH_CAPABILITY_ID,
            memory_context(MEMORY_SEARCH_CAPABILITY_ID),
            serde_json::json!({"query": "mounted memory root search marker", "limit": 5}),
        )
        .await
        .expect("memory_search should query the mounted /memory root");
        assert_eq!(search["result_count"], serde_json::json!(1));
        assert_eq!(
            search["results"][0]["path"],
            serde_json::json!("projects/alpha/notes.md")
        );
    }

    #[cfg(feature = "postgres")]
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn native_hybrid_memory_tools_preserve_documents_and_search_after_rebuild() {
        use brassclaw_conversations::{
            ConversationBindingService, ConversationRouteKind, ExternalConversationRef,
            ExternalEventId, ResolveConversationRequest,
        };
        use brassclaw_host_runtime::MEMORY_READ_CAPABILITY_ID;
        use brassclaw_memory::EmbeddingProviderSource as _;

        let rig = crate::runtime::test_pg::pg_rig().await;
        rig.configure_runtime_memory(brassclaw_product_workflow::MontyMemoryMode::Manual)
            .await;
        let home = tempfile::tempdir().expect("runtime home");
        let input = || {
            crate::RebornRuntimeInput::from_services(
                rig.build_input("durable-memory-owner", home.path())
                    .with_runtime_policy(
                        crate::local_dev_runtime_policy().expect("local-dev policy"),
                    ),
            )
            .with_identity(crate::RebornRuntimeIdentity {
                tenant_id: "default".into(),
                ..crate::RebornRuntimeIdentity::reborn_cli()
            })
        };
        let first_runtime = Box::pin(crate::build_reborn_runtime(input()))
            .await
            .expect("first runtime build");
        let first = first_runtime.services();
        if let Some(source) = &first.memory_embedding_source {
            assert!(
                source
                    .snapshot()
                    .await
                    .expect("attached DB embedding source")
                    .is_none(),
                "the unconfigured role must resolve through its real source"
            );
        }
        let binding_request = || ResolveConversationRequest {
            tenant_id: TenantId::new("durable-memory-tenant").expect("tenant"),
            adapter_kind: AdapterKind::new("telegram").expect("adapter"),
            adapter_installation_id: AdapterInstallationId::new("durable-installation")
                .expect("installation"),
            external_actor_ref: ExternalActorRef::new("user", "durable-actor").expect("actor"),
            external_conversation_ref: ExternalConversationRef::new(
                None,
                "durable-chat",
                None,
                None,
            )
            .expect("conversation"),
            external_event_id: ExternalEventId::new("durable-event").expect("event"),
            route_kind: ConversationRouteKind::Direct,
            requested_agent_id: None,
            requested_project_id: None,
        };
        let conversations = first
            .local_runtime
            .as_ref()
            .expect("first local substrate")
            .durable_trigger_conversation_services()
            .await
            .expect("conversation store attachment");
        let request = binding_request();
        conversations
            .pair_external_actor(
                request.tenant_id.clone(),
                request.adapter_kind.clone(),
                request.adapter_installation_id.clone(),
                request.external_actor_ref.clone(),
                UserId::new("durable-memory-owner").expect("owner"),
            )
            .await
            .expect("persist authorized actor pairing");
        let binding = conversations
            .resolve_or_create_binding(request)
            .await
            .expect("persist conversation binding");
        drop(conversations);
        invoke_json(
            first.host_runtime.as_ref().expect("first runtime").as_ref(),
            MEMORY_WRITE_CAPABILITY_ID,
            memory_context(MEMORY_WRITE_CAPABILITY_ID),
            serde_json::json!({
                "target": "projects/alpha/notes.md",
                "content": "durable memory restart marker",
                "append": false,
                "metadata": {"purpose": "restart-regression"}
            }),
        )
        .await
        .expect("write through the ordinary registered Tool");
        first_runtime
            .shutdown()
            .await
            .expect("first runtime shutdown");

        // The full runtime attaches the real DB embedding source before Tool
        // dispatch; an unconfigured role yields no provider, not an unattached
        // source slot. Shutdown must release every runtime before rebuilding.
        // No surviving runtime or repository may supply an in-memory cache.
        let second_runtime = Box::pin(crate::build_reborn_runtime(input()))
            .await
            .expect("second runtime build");
        let second = second_runtime.services();
        let conversations = second
            .local_runtime
            .as_ref()
            .expect("second local substrate")
            .durable_trigger_conversation_services()
            .await
            .expect("rehydrate conversation store");
        assert_eq!(
            conversations
                .lookup_binding(binding_request())
                .await
                .expect("persisted actor and route"),
            binding,
        );
        drop(conversations);
        let runtime = second.host_runtime.as_ref().expect("second runtime");
        let read = invoke_json(
            runtime.as_ref(),
            MEMORY_READ_CAPABILITY_ID,
            memory_context(MEMORY_READ_CAPABILITY_ID),
            serde_json::json!({"path": "projects/alpha/notes.md"}),
        )
        .await
        .expect("read persisted document after rebuilding all services");
        assert_eq!(read["content"], "durable memory restart marker");
        let search = invoke_json(
            runtime.as_ref(),
            MEMORY_SEARCH_CAPABILITY_ID,
            memory_context(MEMORY_SEARCH_CAPABILITY_ID),
            serde_json::json!({"query": "restart marker", "limit": 5}),
        )
        .await
        .expect("search persisted chunk projections after rebuild");
        assert_eq!(search["result_count"], 1);
        assert_eq!(search["results"][0]["path"], "projects/alpha/notes.md");

        invoke_json(
            runtime.as_ref(),
            MEMORY_WRITE_CAPABILITY_ID,
            memory_context(MEMORY_WRITE_CAPABILITY_ID),
            serde_json::json!({
                "target": "projects/alpha/notes.md",
                "old_string": "restart marker",
                "new_string": "updated marker"
            }),
        )
        .await
        .expect("CAS patch against the persistent repository");
        second_runtime
            .shutdown()
            .await
            .expect("second runtime shutdown");
        let third_runtime = Box::pin(crate::build_reborn_runtime(input()))
            .await
            .expect("third runtime build");
        let third = third_runtime.services();
        let read = invoke_json(
            third.host_runtime.as_ref().expect("third runtime").as_ref(),
            MEMORY_READ_CAPABILITY_ID,
            memory_context(MEMORY_READ_CAPABILITY_ID),
            serde_json::json!({"path": "projects/alpha/notes.md"}),
        )
        .await
        .expect("patched document survives another rebuild");
        assert_eq!(read["content"], "durable memory updated marker");
        third_runtime
            .shutdown()
            .await
            .expect("third runtime shutdown");

        rig.pool.close();
        let error =
            build_local_dev_root_filesystem(home.path(), home.path(), None, Some(&rig.pool))
                .await
                .err()
                .expect("an unavailable durable mount must abort attachment");
        assert!(matches!(error, RebornBuildError::Filesystem(_)));
    }

    #[tokio::test]
    async fn local_dev_gsuite_installs_activates_and_dispatches_through_host_runtime() {
        let dir = tempfile::tempdir().expect("tempdir");
        let services = build_reborn_services(
            RebornBuildInput::local_dev("local-dev-gsuite-owner", dir.path().join("local-dev"))
                .with_runtime_policy(crate::local_dev_runtime_policy().expect("local-dev policy")),
        )
        .await
        .expect("local-dev services build");
        let local_runtime = services.local_runtime.as_ref().expect("local runtime");
        let extension_management = local_runtime
            .extension_management
            .as_ref()
            .expect("extension management");
        let gmail_ref =
            LifecyclePackageRef::new(LifecyclePackageKind::Extension, "gmail").expect("valid ref");
        let calendar_ref =
            LifecyclePackageRef::new(LifecyclePackageKind::Extension, "google-calendar")
                .expect("valid ref");

        extension_management
            .install(gmail_ref.clone())
            .await
            .expect("install Gmail");
        extension_management
            .activate(gmail_ref, ExtensionActivationMode::Static)
            .await
            .expect("activate Gmail");
        extension_management
            .install(calendar_ref.clone())
            .await
            .expect("install Google Calendar");
        extension_management
            .activate(calendar_ref, ExtensionActivationMode::Static)
            .await
            .expect("activate Google Calendar");

        let gmail_context = gsuite_context("gmail.send_message");
        let auth_scope =
            AuthProductScope::new(gmail_context.resource_scope.clone(), AuthSurface::Api);
        services
            .product_auth
            .as_ref()
            .expect("product auth")
            .credential_account_service()
            .create_account(NewCredentialAccount {
                scope: auth_scope,
                provider: brassclaw_first_party_extensions::google_provider_id()
                    .expect("Google provider id"),
                label: CredentialAccountLabel::new("work google").expect("valid label"),
                status: CredentialAccountStatus::Configured,
                ownership: CredentialOwnership::UserReusable,
                owner_extension: None,
                granted_extensions: Vec::new(),
                access_secret: Some(SecretHandle::new("missing-google-access-token").unwrap()),
                access_expires_at: None,
                refresh_secret: None,
                scopes: vec![
                    ProviderScope::new(GOOGLE_GMAIL_SEND_SCOPE).unwrap(),
                    ProviderScope::new(GOOGLE_CALENDAR_EVENTS_SCOPE).unwrap(),
                ],
            })
            .await
            .expect("create Google account");

        let outcome = services
            .host_runtime
            .as_ref()
            .expect("host runtime")
            .invoke_capability(RuntimeCapabilityRequest::new(
                gmail_context,
                CapabilityId::new("gmail.send_message").unwrap(),
                ResourceEstimate::default(),
                serde_json::json!({ "message": { "raw": "base64url-rfc822" } }),
                trust_decision(),
            ))
            .await
            .expect("runtime invocation completes");

        let RuntimeCapabilityOutcome::Failed(failure) = outcome else {
            panic!("expected fail-closed handler outcome, got {outcome:?}");
        };
        assert_eq!(failure.capability_id.as_str(), "gmail.send_message");
        assert_ne!(failure.kind, RuntimeFailureKind::Authorization);
        assert_ne!(failure.kind, RuntimeFailureKind::MissingRuntime);

        let calendar_context = gsuite_context("google-calendar.create_event");
        let outcome = services
            .host_runtime
            .as_ref()
            .expect("host runtime")
            .invoke_capability(RuntimeCapabilityRequest::new(
                calendar_context,
                CapabilityId::new("google-calendar.create_event").unwrap(),
                ResourceEstimate::default(),
                serde_json::json!({
                    "calendar_id": "primary",
                    "event": { "summary": "Review" }
                }),
                trust_decision(),
            ))
            .await
            .expect("runtime invocation completes");

        let RuntimeCapabilityOutcome::Failed(failure) = outcome else {
            panic!("expected fail-closed handler outcome, got {outcome:?}");
        };
        assert_eq!(
            failure.capability_id.as_str(),
            "google-calendar.create_event"
        );
        assert_ne!(failure.kind, RuntimeFailureKind::Authorization);
        assert_ne!(failure.kind, RuntimeFailureKind::MissingRuntime);
    }

    #[tokio::test]
    async fn local_dev_legacy_outbound_mcp_stays_inactive() {
        let dir = tempfile::tempdir().unwrap();
        let services = build_reborn_services(
            RebornBuildInput::local_dev("disabled-mcp-owner", dir.path().join("local-dev"))
                .with_runtime_policy(crate::local_dev_runtime_policy().unwrap()),
        )
        .await
        .unwrap();
        let extension_management = services
            .local_runtime
            .as_ref()
            .unwrap()
            .extension_management
            .as_ref()
            .unwrap();
        for name in ["notion", "nearai"] {
            let package_ref =
                LifecyclePackageRef::new(LifecyclePackageKind::Extension, name).unwrap();
            extension_management
                .install(package_ref.clone())
                .await
                .unwrap();
            let error = extension_management
                .activate(package_ref, ExtensionActivationMode::Static)
                .await
                .expect_err("MCP client is suspended");
            assert!(
                error
                    .to_string()
                    .contains("outbound MCP client capability is disabled")
            );
        }
        let capabilities = extension_management
            .active_model_visible_capabilities()
            .await
            .unwrap();
        assert!(
            !capabilities
                .iter()
                .any(|capability| matches!(capability.provider.as_str(), "notion" | "nearai"))
        );
    }

    #[tokio::test]
    async fn local_dev_web_access_installs_activates_and_dispatches_through_host_runtime() {
        let dir = tempfile::tempdir().expect("tempdir");
        let services = build_reborn_services(
            RebornBuildInput::local_dev("local-dev-web-access-owner", dir.path().join("local-dev"))
                .with_runtime_policy(crate::local_dev_runtime_policy().expect("local-dev policy")),
        )
        .await
        .expect("local-dev services build");
        let local_runtime = services.local_runtime.as_ref().expect("local runtime");
        let extension_management = local_runtime
            .extension_management
            .as_ref()
            .expect("extension management");
        let web_access_ref =
            LifecyclePackageRef::new(LifecyclePackageKind::Extension, "web-access")
                .expect("valid ref");

        extension_management
            .install(web_access_ref.clone())
            .await
            .expect("install Web Access");
        extension_management
            .activate(web_access_ref, ExtensionActivationMode::Static)
            .await
            .expect("activate Web Access");

        let outcome = services
            .host_runtime
            .as_ref()
            .expect("host runtime")
            .invoke_capability(RuntimeCapabilityRequest::new(
                web_access_context("web-access.search"),
                CapabilityId::new("web-access.search").unwrap(),
                ResourceEstimate::default(),
                serde_json::json!({
                    "provider": "brave",
                    "query": "brassclaw reborn"
                }),
                trust_decision(),
            ))
            .await
            .expect("runtime invocation completes");

        let RuntimeCapabilityOutcome::Failed(failure) = outcome else {
            panic!("expected fail-closed handler outcome, got {outcome:?}");
        };
        assert_eq!(failure.capability_id.as_str(), "web-access.search");
        assert_eq!(failure.kind, RuntimeFailureKind::Backend);
    }

    #[tokio::test]
    async fn local_dev_workspace_mounts_do_not_authorize_skill_writes() {
        let dir = tempfile::tempdir().expect("tempdir");
        let storage_root = dir.path().join("local-dev");
        let services = build_reborn_services(
            RebornBuildInput::local_dev(
                "local-dev-workspace-skill-boundary-owner",
                storage_root.clone(),
            )
            .with_runtime_policy(crate::local_dev_runtime_policy().expect("local-dev policy")),
        )
        .await
        .expect("local-dev services build");
        let runtime = services.host_runtime.expect("host runtime composed");

        let failure = invoke_json(
            runtime.as_ref(),
            "builtin.write_file",
            workspace_context("builtin.write_file"),
            serde_json::json!({
                "path": "/skills/blocked/SKILL.md",
                "content": "---\nname: blocked\ndescription: blocked\n---\nBLOCKED\n"
            }),
        )
        .await
        .expect_err("workspace tool cannot write skill root");

        assert_eq!(failure, RuntimeFailureKind::Authorization);
        assert!(!storage_root.join("skills/blocked/SKILL.md").exists());
    }

    #[test]
    fn local_dev_workspace_root_overlapping_skill_root_is_rejected() {
        let dir = tempfile::tempdir().expect("tempdir");
        let storage_root = dir.path().join("local-dev");

        for skill_root in [
            storage_root.join("skills"),
            storage_root.join("tenant-shared/skills"),
            storage_root.join("system/skills"),
        ] {
            for workspace_root in [
                skill_root.clone(),
                skill_root
                    .parent()
                    .expect("skill root parent")
                    .to_path_buf(),
                skill_root.join("nested-workspace"),
            ] {
                let error =
                    validate_local_dev_workspace_skill_isolation(&storage_root, &workspace_root)
                        .expect_err("workspace root overlapping skill root should be rejected");
                assert!(
                    matches!(error, RebornBuildError::InvalidConfig { .. }),
                    "unexpected error: {error:?}"
                );
            }
        }
    }

    #[test]
    fn builtin_first_party_package_declares_trigger_management_tools() {
        let package = builtin_first_party_package().expect("built-in package builds");
        let ids = package
            .capabilities
            .iter()
            .map(|capability| capability.id.as_str())
            .collect::<Vec<_>>();
        assert!(ids.contains(&TRIGGER_CREATE_CAPABILITY_ID));
        assert!(ids.contains(&TRIGGER_LIST_CAPABILITY_ID));
        assert!(ids.contains(&TRIGGER_REMOVE_CAPABILITY_ID));

        let registry = brassclaw_host_runtime::builtin_first_party_handlers(Arc::new(
            brassclaw_triggers::InMemoryTriggerRepository::default(),
        ))
        .expect("built-in handlers build");
        for id in [
            TRIGGER_CREATE_CAPABILITY_ID,
            TRIGGER_LIST_CAPABILITY_ID,
            TRIGGER_REMOVE_CAPABILITY_ID,
        ] {
            assert!(registry.contains_handler(&brassclaw_host_api::CapabilityId::new(id).unwrap()));
        }
    }

    #[test]
    fn disabled_services_do_not_include_repl_runtime_substrate() {
        let services = RebornServices::disabled();

        assert!(services.host_runtime.is_none());
        assert!(services.turn_coordinator.is_none());
        assert!(services.product_auth.is_none());
        assert!(services.local_runtime.is_none());
        assert_eq!(services.readiness.state, RebornReadinessState::Disabled);
    }

    #[test]
    fn local_dev_readiness_reflects_product_auth_presence() {
        let without_auth = readiness_for(RebornReadinessState::DevOnly, true, true, false);
        assert_eq!(without_auth.state, RebornReadinessState::DevOnly);
        assert!(!without_auth.facades.product_auth);

        let with_auth = readiness_for(RebornReadinessState::DevOnly, true, true, true);
        assert_eq!(with_auth.state, RebornReadinessState::DevOnly);
        assert!(with_auth.facades.product_auth);
    }

    async fn invoke_json(
        runtime: &dyn brassclaw_host_runtime::HostRuntime,
        capability_id: &str,
        context: ExecutionContext,
        input: serde_json::Value,
    ) -> Result<serde_json::Value, RuntimeFailureKind> {
        let outcome = runtime
            .invoke_capability(RuntimeCapabilityRequest::new(
                context,
                CapabilityId::new(capability_id).expect("valid capability id"),
                ResourceEstimate::default(),
                input,
                trust_decision(),
            ))
            .await
            .expect("runtime invocation completes");
        match outcome {
            RuntimeCapabilityOutcome::Completed(completed) => Ok(completed.output),
            RuntimeCapabilityOutcome::Failed(failure) => Err(failure.kind),
            other => panic!("unexpected runtime outcome: {other:?}"),
        }
    }

    fn workspace_context(capability_id: &str) -> ExecutionContext {
        execution_context(capability_id, workspace_mounts())
    }

    fn memory_context(capability_id: &str) -> ExecutionContext {
        execution_context(
            capability_id,
            memory_mount_view(MountPermissions::read_write_list_delete())
                .expect("valid memory mounts"),
        )
    }

    fn gsuite_context(capability_id: &str) -> ExecutionContext {
        let extension_id = ExtensionId::new("caller").expect("valid extension id");
        ExecutionContext::local_default(
            UserId::new("local-dev-test-user").expect("valid user id"),
            extension_id.clone(),
            RuntimeKind::FirstParty,
            TrustClass::FirstParty,
            CapabilitySet {
                grants: vec![CapabilityGrant {
                    id: CapabilityGrantId::new(),
                    capability: CapabilityId::new(capability_id).expect("valid capability id"),
                    grantee: Principal::Extension(extension_id),
                    issued_by: Principal::HostRuntime,
                    constraints: GrantConstraints {
                        allowed_effects: gsuite_allowed_effects(),
                        mounts: MountView::new(Vec::new()).expect("valid empty mount view"),
                        network: NetworkPolicy::default(),
                        secrets: vec![SecretHandle::new("missing-google-access-token").unwrap()],
                        resource_ceiling: None,
                        expires_at: None,
                        max_invocations: None,
                    },
                }],
            },
            MountView::new(Vec::new()).expect("valid empty mount view"),
        )
        .expect("valid execution context")
    }

    fn web_access_context(capability_id: &str) -> ExecutionContext {
        let extension_id = ExtensionId::new("caller").expect("valid extension id");
        ExecutionContext::local_default(
            UserId::new("local-dev-test-user").expect("valid user id"),
            extension_id.clone(),
            RuntimeKind::FirstParty,
            TrustClass::FirstParty,
            CapabilitySet {
                grants: vec![CapabilityGrant {
                    id: CapabilityGrantId::new(),
                    capability: CapabilityId::new(capability_id).expect("valid capability id"),
                    grantee: Principal::Extension(extension_id),
                    issued_by: Principal::HostRuntime,
                    constraints: GrantConstraints {
                        allowed_effects: web_access_allowed_effects(),
                        mounts: MountView::new(Vec::new()).expect("valid empty mount view"),
                        network: web_access_network_policy(),
                        secrets: Vec::new(),
                        resource_ceiling: None,
                        expires_at: None,
                        max_invocations: None,
                    },
                }],
            },
            MountView::new(Vec::new()).expect("valid empty mount view"),
        )
        .expect("valid execution context")
    }

    /// Actual registered prefix primitives and PostgreSQL publication, including
    /// one-use receipt fencing. This does not qualify the complete v3 compiler.
    #[cfg(feature = "postgres")]
    #[tokio::test]
    async fn postgres_prefix_tools_dispatch_and_publish_exact_bundle_once() {
        use crate::pg_prefix_scope_ticket::{PgPrefixScopeTicketStore, PrefixScopeTicket};
        use brassclaw_host_api::ThreadId;
        use brassclaw_host_runtime::{
            STORE_PREFIX_BUNDLE_CAPABILITY_ID, SWEEP_VALIDATED_COMPONENTS_CAPABILITY_ID,
        };

        let rig = crate::runtime::test_pg::pg_rig().await;
        let root = tempfile::tempdir().expect("temporary runtime home");
        let context = execution_context(
            SWEEP_VALIDATED_COMPONENTS_CAPABILITY_ID,
            MountView::new(Vec::new()).expect("empty mounts"),
        );
        let ticket = PrefixScopeTicket {
            tenant_id: context.tenant_id.as_str().to_owned(),
            user_id: context.user_id.as_str().to_owned(),
            agent_id: context
                .agent_id
                .as_ref()
                .expect("agent")
                .as_str()
                .to_owned(),
            project_id: context
                .project_id
                .as_ref()
                .expect("project")
                .as_str()
                .to_owned(),
            conversation_id: "opaque-prefix-conversation".to_owned(),
            request_id: uuid::Uuid::new_v4(),
        };
        let services = build_reborn_services(
            rig.build_input(&ticket.user_id, root.path())
                .with_tenant_id(&ticket.tenant_id)
                .with_runtime_policy(crate::local_dev_runtime_policy().expect("runtime policy")),
        )
        .await
        .expect("PostgreSQL production registry builds");
        let host = services.host_runtime.as_ref().expect("host runtime");
        let tickets = PgPrefixScopeTicketStore::new(Arc::clone(&rig.pool));
        let raw_ticket = uuid::Uuid::new_v4().to_string();
        tickets
            .issue(&raw_ticket, &ticket)
            .await
            .expect("issue ticket");
        let client = rig.pool.get().await.expect("database client");
        // These are legacy storage-selection fixtures, not component approval
        // evidence. Pending and unrelated records must stay out of the sweep.
        for (name, content, status, project) in [
            (
                "prefix-visible",
                "Grüße 😀 exact eligible text",
                "validated",
                ticket.project_id.as_str(),
            ),
            (
                "prefix-pending",
                "pending sentinel",
                "pending",
                ticket.project_id.as_str(),
            ),
            (
                "prefix-other-project",
                "unrelated sentinel",
                "validated",
                "other-project",
            ),
        ] {
            client.execute(
                "INSERT INTO reborn_notes (tenant_id,user_id,agent_id,project_id,name,content,validation_status)
                 VALUES ($1,$2,$3,$4,$5,$6,$7)",
                &[&ticket.tenant_id, &ticket.user_id, &ticket.agent_id, &project, &name, &content, &status],
            ).await.expect("insert selection fixture");
        }
        let request = |capability: &str, conversation: &str, input| {
            let mut context = execution_context(
                capability,
                MountView::new(Vec::new()).expect("empty mounts"),
            );
            let thread = ThreadId::new(conversation).expect("opaque thread");
            context.thread_id = Some(thread.clone());
            context.resource_scope.thread_id = Some(thread);
            context.grants.grants[0]
                .constraints
                .allowed_effects
                .push(EffectKind::ExternalWrite);
            context.validate().expect("coherent trusted scope");
            let mut trust = trust_decision();
            trust
                .authority_ceiling
                .allowed_effects
                .push(EffectKind::ExternalWrite);
            RuntimeCapabilityRequest::new(
                context,
                CapabilityId::new(capability).expect("capability"),
                ResourceEstimate::default(),
                input,
                trust,
            )
        };
        let sweep_input = serde_json::json!({"scope_ticket": raw_ticket});
        let rejected = host
            .invoke_capability(request(
                SWEEP_VALIDATED_COMPONENTS_CAPABILITY_ID,
                "wrong-conversation",
                sweep_input.clone(),
            ))
            .await
            .expect("dispatch returns classified outcome");
        assert!(
            matches!(rejected, RuntimeCapabilityOutcome::Failed(_)),
            "{rejected:?}"
        );
        let sweep = host
            .invoke_capability(request(
                SWEEP_VALIDATED_COMPONENTS_CAPABILITY_ID,
                &ticket.conversation_id,
                sweep_input,
            ))
            .await
            .expect("sweep dispatch");
        let RuntimeCapabilityOutcome::Completed(sweep) = sweep else {
            panic!("expected registered sweep success, got {sweep:?}");
        };
        let bundle = sweep.output["bundle"].as_str().expect("bundle text");
        assert!(bundle.contains("Grüße 😀 exact eligible text"));
        assert!(!bundle.contains("pending sentinel"));
        assert!(!bundle.contains("unrelated sentinel"));
        assert_eq!(sweep.output["component_count"], 1);
        let generation_ms = sweep.output["generation_ms"]
            .as_i64()
            .expect("generation time");
        let store_input = serde_json::json!({
            "scope_ticket": raw_ticket, "bundle": bundle, "generation_ms": generation_ms,
        });
        let rejected = host
            .invoke_capability(request(
                STORE_PREFIX_BUNDLE_CAPABILITY_ID,
                "wrong-conversation",
                store_input.clone(),
            ))
            .await
            .expect("store returns classified outcome");
        assert!(
            matches!(rejected, RuntimeCapabilityOutcome::Failed(_)),
            "{rejected:?}"
        );
        assert_eq!(
            tickets
                .resolve(&raw_ticket)
                .await
                .expect("rollback preserves ticket")
                .request_id,
            ticket.request_id
        );
        let stored = host
            .invoke_capability(request(
                STORE_PREFIX_BUNDLE_CAPABILITY_ID,
                &ticket.conversation_id,
                store_input.clone(),
            ))
            .await
            .expect("store dispatch");
        let RuntimeCapabilityOutcome::Completed(stored) = stored else {
            panic!("expected registered store success, got {stored:?}");
        };
        let fingerprint = crate::pg_basic_prompt_store::compute_fingerprint(bundle);
        assert_eq!(stored.output["fingerprint"], fingerprint);
        assert_eq!(
            stored.output["generation_id"],
            ticket.request_id.to_string()
        );
        assert_eq!(stored.output["generation_ms"], generation_ms);
        assert!(tickets.resolve(&raw_ticket).await.is_err());
        let replay = host
            .invoke_capability(request(
                STORE_PREFIX_BUNDLE_CAPABILITY_ID,
                &ticket.conversation_id,
                store_input,
            ))
            .await
            .expect("replay dispatch");
        assert!(
            matches!(replay, RuntimeCapabilityOutcome::Failed(_)),
            "{replay:?}"
        );
        let row = client.query_one(
            "SELECT bundle_json #>> '{}',fingerprint,generation_ms,generation_id,is_stale
             FROM reborn_basic_prompt_store WHERE tenant_id=$1 AND user_id=$2 AND agent_id=$3 AND project_id=$4",
            &[&ticket.tenant_id, &ticket.user_id, &ticket.agent_id, &ticket.project_id],
        ).await.expect("published bundle row");
        assert_eq!(row.get::<_, String>(0), bundle);
        assert_eq!(row.get::<_, String>(1), fingerprint);
        assert_eq!(row.get::<_, i64>(2), generation_ms);
        assert_eq!(row.get::<_, uuid::Uuid>(3), ticket.request_id);
        assert!(!row.get::<_, bool>(4));
    }

    fn web_access_network_policy() -> NetworkPolicy {
        NetworkPolicy {
            allowed_targets: vec![NetworkTargetPattern {
                scheme: Some(brassclaw_host_api::NetworkScheme::Https),
                host_pattern: "mcp.exa.ai".to_string(),
                port: None,
            }],
            deny_private_ip_ranges: true,
            max_egress_bytes: None,
        }
    }

    fn execution_context(capability_id: &str, mounts: MountView) -> ExecutionContext {
        let extension_id = ExtensionId::new("caller").expect("valid extension id");
        ExecutionContext::local_default(
            UserId::new("local-dev-test-user").expect("valid user id"),
            extension_id.clone(),
            RuntimeKind::FirstParty,
            TrustClass::FirstParty,
            CapabilitySet {
                grants: vec![capability_grant(
                    capability_id,
                    extension_id,
                    mounts.clone(),
                )],
            },
            mounts,
        )
        .expect("valid execution context")
    }

    fn capability_grant(
        capability_id: &str,
        grantee: ExtensionId,
        mounts: MountView,
    ) -> CapabilityGrant {
        CapabilityGrant {
            id: CapabilityGrantId::new(),
            capability: CapabilityId::new(capability_id).expect("valid capability id"),
            grantee: Principal::Extension(grantee),
            issued_by: Principal::HostRuntime,
            constraints: GrantConstraints {
                allowed_effects: allowed_effects(),
                mounts,
                network: network_policy(),
                secrets: Vec::new(),
                resource_ceiling: None,
                expires_at: None,
                max_invocations: None,
            },
        }
    }

    fn workspace_mounts() -> MountView {
        MountView::new(vec![MountGrant::new(
            MountAlias::new("/workspace").expect("valid mount alias"),
            VirtualPath::new("/projects/workspace").expect("valid virtual path"),
            MountPermissions::read_write(),
        )])
        .expect("valid mount view")
    }

    fn allowed_effects() -> Vec<EffectKind> {
        vec![
            EffectKind::DispatchCapability,
            EffectKind::ReadFilesystem,
            EffectKind::WriteFilesystem,
            EffectKind::DeleteFilesystem,
            EffectKind::Network,
        ]
    }

    fn network_policy() -> NetworkPolicy {
        NetworkPolicy {
            allowed_targets: vec![NetworkTargetPattern {
                scheme: None,
                host_pattern: "*".to_string(),
                port: None,
            }],
            deny_private_ip_ranges: true,
            max_egress_bytes: None,
        }
    }

    fn trust_decision() -> TrustDecision {
        TrustDecision {
            effective_trust: EffectiveTrustClass::user_trusted(),
            authority_ceiling: AuthorityCeiling {
                allowed_effects: allowed_effects(),
                max_resource_ceiling: None,
            },
            provenance: TrustProvenance::Default,
            evaluated_at: crate::clock::observe().unwrap(),
        }
    }
}

#[cfg(test)]
mod auth_tests;
#[cfg(test)]
mod local_dev_host_tests;
