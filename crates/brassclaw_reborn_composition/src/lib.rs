#![forbid(unsafe_code)]

//! Reborn composition root.
//!
//! Two entry points:
//!
//! - [`build_reborn_services`] — substrate/product facades (host runtime,
//!   turn coordinator, product auth). Useful when an outer harness wires the loop
//!   drivers / turn-runner itself (e.g. v1 `AppBuilder`).
//! - [`build_reborn_runtime`] — full runtime assembly: substrate + loop
//!   driver registry + LLM model gateway (under `root-llm-provider`) +
//!   turn-runner worker, spawned as one unit. This is the single entry
//!   point used by the standalone `brassclaw-reborn` binary and any
//!   future Reborn ingress.
//!
//! Downstream callers should not name internal Reborn types directly:
//! [`RebornRuntime`] exposes only task-level methods, so callers never
//! import `TurnCoordinator`, `SessionThreadService`, `HostManagedModel
//! Gateway`, etc.

use std::sync::Arc;

/// Native test tooling may run a cross-built harness outside its compiler's
/// checkout. Runtime resources use the verified local snapshot; compile-time
/// include_str!/include_bytes! inputs keep their original embedded bytes.
#[cfg(all(test, feature = "postgres", feature = "skills-db"))]
fn test_manifest_dir() -> std::path::PathBuf {
    if let Some(root) = std::env::var_os("BRASSCLAW_TEST_SOURCE_ROOT") {
        let root = std::path::PathBuf::from(root);
        assert!(root.is_absolute(), "test source root must be absolute");
        let manifest = root.join("crates/brassclaw_reborn_composition");
        assert!(
            manifest.join("Cargo.toml").is_file(),
            "test source manifest missing"
        );
        manifest
    } else {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }
}

mod auth;
mod auth_dcr_custody;
mod auth_dcr_retirement;
#[cfg(test)]
mod auth_dcr_tests;
mod auth_flow_custody;
mod auth_oauth_setup_custody;
mod auth_prompt;
mod automation;
mod available_extensions;
mod budget;
mod budget_events;
#[cfg(all(
    feature = "postgres",
    feature = "skills-db",
    feature = "root-llm-provider"
))]
mod completed_turn_review;
#[cfg(feature = "postgres")]
mod component_boot;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
pub mod component_import;
mod credential_cleanup_custody;
#[cfg(test)]
mod credential_cleanup_custody_tests;
pub mod db_config;
mod default_system_prompt;
// Ownership candidate remains isolated until the global-hosting lifecycle gate.
mod clock;
#[cfg(feature = "postgres")]
pub(crate) mod docplan_dissector;
mod error;
mod extension_installation_store;
mod extension_lifecycle;
mod extension_lifecycle_capabilities;
mod extension_lifecycle_command;
mod factory;
#[cfg(all(
    feature = "postgres",
    feature = "root-llm-provider",
    feature = "skills-db"
))]
pub mod final_model_encoding;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod global_root_seed;
mod google_oauth;
mod gsuite;
#[cfg(all(test, feature = "postgres"))]
mod history_contract_tests;
mod hooks;
mod input;
#[cfg(all(feature = "postgres", feature = "root-llm-provider"))]
pub mod interceptor_config_service;
mod lifecycle;
#[cfg(feature = "root-llm-provider")]
mod llm_catalog;
#[cfg(feature = "root-llm-provider")]
mod llm_config_service;
#[cfg(feature = "root-llm-provider")]
mod llm_key_store;
#[cfg(feature = "root-llm-provider")]
mod llm_reload;
mod local_dev_capability_policy;
mod local_dev_mounts;
mod local_runtime_profile;
mod manual_token_flow;
mod mcp;
mod mcp_discovery;
#[cfg(all(feature = "postgres", any(test, feature = "skills-db")))]
mod monty_instance_owner;
#[cfg(feature = "root-llm-provider")]
mod nearai_login_serve;
mod nearai_mcp;
mod notion_oauth;
mod oauth_dcr;
mod oauth_dcr_protocol;
mod oauth_gate;
mod oauth_provider_client;
#[cfg(feature = "root-llm-provider")]
pub mod pg_provider_repo;
#[cfg(all(
    feature = "postgres",
    feature = "root-llm-provider",
    feature = "skills-db"
))]
mod prefix_acceptances;
mod product_auth_durable;
mod product_auth_providers;
mod product_auth_runtime_credentials;
mod product_auth_serve;
mod product_live_adapters;
mod production_runtime_policy;
mod projection;
#[cfg(feature = "skills-db")]
pub use auth_prompt::{AuthChallengeProvider, AuthChallengeView};
#[cfg(feature = "postgres")]
pub mod builtin_bootstrap;
#[cfg(test)]
#[path = "../../brassclaw_auth/tests/support/credential_expiry.rs"]
mod credential_expiry_test_support;
#[cfg(test)]
mod credential_requirement_custody_tests;
/// Phase P Step 9: doc-sync file-watcher + PG listener.
#[cfg(feature = "postgres")]
pub(crate) mod doc_sync_watcher;
#[cfg(all(feature = "postgres", feature = "root-llm-provider"))]
pub(crate) mod embedding_providers;
#[cfg(feature = "postgres")]
pub(crate) mod embedding_role_adapter;
mod fetch_cached_content;
#[cfg(feature = "postgres")]
pub(crate) mod instance_tool_settings;
#[cfg(feature = "skills-db")]
pub mod mcp_chat_bridge;
#[cfg(feature = "skills-db")]
mod mcp_provider_gateway;
#[cfg(feature = "skills-db")]
pub mod mcp_recipe_catalogue;
/// Phase V: McpServerService — lifecycle management (start/stop) for the MCP server.
pub mod mcp_server_service;
#[cfg(all(feature = "postgres", feature = "root-llm-provider"))]
mod memory_embedding_source;
#[cfg(feature = "migrate-from-libsql")]
pub mod migration;
#[cfg(feature = "skills-db")]
mod monty_task_input;
/// Inbound MCP transport: qualified Recipe commands through ordinary chat.
pub mod orchestrator_mcp_server;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
pub(crate) mod pg_association_review;
#[cfg(feature = "postgres")]
pub(crate) mod pg_auth_product_services;
#[cfg(feature = "postgres")]
pub(crate) mod pg_basic_prompt_store;
#[cfg(feature = "postgres")]
pub(crate) mod pg_chat_memory_record_store;
#[cfg(feature = "postgres")]
pub(crate) mod pg_component_db_backend;
pub(crate) mod pg_composition_port;
#[cfg(feature = "postgres")]
pub(crate) mod pg_config_store;
#[cfg(feature = "postgres")]
pub(crate) mod pg_docus_store;
#[cfg(feature = "postgres")]
pub(crate) mod pg_extension_catalogue_store;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
pub(crate) mod pg_intent_inputs_store;
pub(crate) mod pg_kohai_port;
pub(crate) mod pg_monty_vm_settings;
#[cfg(feature = "postgres")]
pub(crate) mod pg_prefix_bundle_backends;
#[cfg(feature = "postgres")]
pub(crate) mod pg_prefix_scope_ticket;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
pub(crate) mod pg_pure_approval_store;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
pub mod pg_pure_component_approval;
#[cfg(feature = "postgres")]
pub(crate) mod pg_python_code_store;
#[cfg(feature = "postgres")]
pub(crate) mod pg_recipe_store;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
pub(crate) mod pg_retained_q1;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
pub(crate) mod pg_review_admission_source;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
pub(crate) mod pg_review_inspection;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
pub(crate) mod pg_review_submission;
#[cfg(feature = "postgres")]
pub(crate) mod pg_review_submission_io;
pub(crate) mod pg_security_settings_store;
#[cfg(feature = "postgres")]
pub(crate) mod pg_settings_listing;
#[cfg(feature = "postgres")]
pub(crate) mod pg_skill_store;
#[cfg(feature = "postgres")]
pub(crate) mod pg_token_settings_store;
#[cfg(feature = "postgres")]
pub(crate) mod pg_tool_skill_store;
#[cfg(feature = "postgres")]
pub(crate) mod pg_tool_store;
#[cfg(all(
    feature = "postgres",
    any(feature = "skills-db", feature = "test-support")
))]
mod pg_transcript_admission;
#[cfg(feature = "postgres")]
pub(crate) mod pg_user_preference_store;
#[cfg(all(test, feature = "postgres", feature = "skills-db"))]
pub(crate) mod pg_validator_q1_admission;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
pub(crate) mod pg_validator_q1_evidence;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
pub(crate) mod pg_workflow_review;
pub(crate) mod plan_library;
#[cfg(all(feature = "root-llm-provider", feature = "postgres"))]
mod provider_admin;
#[cfg(all(feature = "root-llm-provider", feature = "postgres"))]
mod provider_admin_product_command;
#[cfg(all(feature = "root-llm-provider", feature = "postgres"))]
pub(crate) mod provider_codex_credentials;
#[cfg(all(feature = "root-llm-provider", feature = "postgres"))]
mod provider_dispatch;
#[cfg(all(feature = "root-llm-provider", feature = "postgres"))]
mod provider_mutation;
mod readiness;
pub mod recipe_outcome_listener;
#[cfg(feature = "postgres")]
pub(crate) mod reduction_rules_store;
#[cfg(feature = "postgres")]
pub mod retention_sweep;
pub(crate) mod retrieval_lookup_impl;
mod runtime;
mod runtime_input;
#[cfg(feature = "postgres")]
pub mod secrets_master;
#[cfg(feature = "postgres")]
pub mod seed_builtin_host;
#[cfg(feature = "postgres")]
pub(crate) mod seed_review_cleanup;
#[cfg(all(feature = "postgres", feature = "root-llm-provider"))]
pub(crate) mod sempai_proposal_sink;
#[cfg(feature = "postgres")]
pub(crate) mod system_seed;
#[cfg(all(feature = "root-llm-provider", feature = "skills-db"))]
mod task_memory_embeddings;
#[cfg(feature = "skills-db")]
mod task_model_capture;
#[cfg(feature = "skills-db")]
mod task_model_capture_record;
#[cfg(all(feature = "root-llm-provider", feature = "postgres"))]
mod task_model_provider;
#[cfg(feature = "test-support")]
pub mod test_support;
mod trigger_poller;
mod trigger_poller_trusted_submit;
mod web_access;
mod webui;
mod webui_body_limit;
mod webui_extension_credentials;
mod webui_rate_limit;
mod webui_route_match;
mod webui_serve;
mod webui_ws_origin;
// zencoder_bootstrap removed — archived to docs/archive/zencoder_bootstrap.rs.archived

#[cfg(feature = "postgres")]
pub(crate) mod boot_integrity;
#[cfg(feature = "postgres")]
pub mod booted_db;
#[cfg(feature = "postgres")]
pub(crate) mod checksum;
#[cfg(feature = "postgres")]
pub mod content_integrity;
#[cfg(feature = "postgres")]
pub mod q1_orchestrator;
#[cfg(feature = "postgres")]
mod queue_original_projection;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod queued_review_submission;
#[cfg(feature = "postgres")]
pub mod repair;
#[cfg(feature = "postgres")]
pub mod validation_queue;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
pub(crate) mod validator_task_driver;

pub use auth::{
    RebornAuthContinuationDispatcher, RebornAuthCustodyState, RebornAuthCustodyStatus,
    RebornAuthProductError, RebornCredentialLifecycleError, RebornManualTokenChallenge,
    RebornManualTokenError, RebornManualTokenSetupReceipt, RebornManualTokenSetupRequest,
    RebornManualTokenSubmitRequest, RebornManualTokenSubmitResponse, RebornOAuthCallbackError,
    RebornOAuthCallbackOutcome, RebornOAuthCallbackRequest, RebornOAuthCallbackResponse,
    RebornProductAuthServicePorts, RebornProductAuthServices,
};
pub use automation::RebornWebuiAutomationFacade;
pub use brassclaw_auth::GoogleOAuthRouteConfig;
pub use brassclaw_product_workflow::{
    LifecycleExtensionSource, LifecycleExtensionSummary, LifecyclePhase, LifecycleProductPayload,
    LifecycleProductResponse,
};
pub use brassclaw_triggers::TriggerId;
pub use budget::build_default_budget_accountant;
pub use budget_events::{BudgetEventObserver, TracingBudgetEventObserver};
pub use error::RebornBuildError;
pub use extension_lifecycle_command::{
    RebornExtensionLifecycleCommand, RebornExtensionLifecycleCommandError,
    execute_reborn_extension_lifecycle_command, render_reborn_extension_lifecycle_response,
};
pub use factory::{RebornServices, build_reborn_services};
pub use gsuite::{bundled_gsuite_extension_packages, bundled_gsuite_first_party_handlers};
pub use hooks::{
    HOOKS_ENABLED_ENV, HOOKS_THIRD_PARTY_ENABLED_ENV, HookDispatcherBuilderFactory,
    HookProjectionRegistry, HooksActivationConfig, MAX_INSTALLED_EXTENSIONS_CONSIDERED,
    MAX_TOTAL_HOOKS_PER_TENANT, ThirdPartyDiscoveryInput, build_hook_dispatcher_builder_factory,
    build_hook_dispatcher_builder_factory_for_tenant, build_hook_projection_registry,
    tenant_extension_root,
};
pub use input::{OAuthClientConfig, RebornBuildInput, RebornRuntimeProcessBinding};
#[cfg(feature = "root-llm-provider")]
pub use llm_catalog::RebornLlmCatalogError;
#[cfg(all(feature = "root-llm-provider", feature = "postgres"))]
pub use llm_catalog::resolve_llm_selection_against_catalog_db;
#[cfg(feature = "root-llm-provider")]
pub use llm_config_service::{LlmReloadTrigger, RebornLlmConfigService};
#[cfg(feature = "root-llm-provider")]
pub use llm_key_store::{LlmKeyStore, LlmKeyStoreError};
pub use local_runtime_profile::{
    RebornLocalRuntimeProfileError, RebornLocalRuntimeProfileOptions, local_dev_runtime_policy,
    local_dev_yolo_runtime_policy, local_runtime_build_input,
    local_runtime_build_input_for_profile, local_runtime_build_input_with_options,
};
#[cfg(all(feature = "root-llm-provider", feature = "postgres"))]
pub use pg_provider_repo::PgProviderRepo;
pub use product_live_adapters::{
    ProductLiveCapabilityAuthorityResolver, ProductLiveCapabilityIo, ProductLiveModelRouteSettings,
    ProductLivePlannedRuntimeAdapterConfig, ProductLivePlannedRuntimeAdapterError,
    ProductLivePlannedRuntimeAdapters, ProductLiveVisibleCapabilityRequestConfig,
    capability_allowlist, visible_capability_request_for_run,
};
pub use production_runtime_policy::RebornProductionRuntimePolicy;
#[cfg(all(feature = "root-llm-provider", feature = "postgres"))]
pub use provider_admin::{
    ProviderLiveObservation, RebornModelRoutesState, RebornProviderAdmin, RebornProviderAdminError,
    RebornProviderInfo, RebornProviderList, RebornProviderMetadata, RebornProviderSelection,
    RebornProviderStatus, RebornV1State,
};
#[cfg(all(feature = "root-llm-provider", feature = "postgres"))]
pub use provider_admin_product_command::RebornProviderAdminProductCommandService;
pub use readiness::{
    RebornFacadeReadiness, RebornReadiness, RebornReadinessState, RebornWorkerReadiness,
};
pub use runtime::{
    AssistantReply, ConversationId, InternalTurnOptions, RebornRuntime, RebornRuntimeError,
    build_reborn_runtime,
};
#[cfg(feature = "root-llm-provider")]
pub use runtime_input::ResolvedRebornLlm;
pub use runtime_input::{
    DEFAULT_TURN_RUNNER_HEARTBEAT_INTERVAL, DEFAULT_TURN_RUNNER_POLL_INTERVAL, PollSettings,
    RebornRuntimeIdentity, RebornRuntimeInput, TriggerFireAccessCheck, TriggerFireAccessChecker,
    TriggerFireAccessDecision, TriggerFireAccessError, TriggerPollerSettings, TurnRunnerSettings,
};
pub use webui::{RebornWebuiBundle, build_webui_services};
pub use webui_rate_limit::RateLimitConfigError;
pub use webui_serve::{
    PublicRouteDrain, PublicRouteDrains, PublicRouteMount, WebuiAuthenticator, WebuiServeConfig,
    WebuiServeConfigError, WebuiServeError, WebuiV2App, webui_v2_app, webui_v2_app_with_lifecycle,
};

/// Re-exported identity vocabulary host binaries need to construct
/// [`WebuiServeConfig`] (and any other public type on this crate whose
/// signature mentions a host-api identity). Kept narrow on purpose —
/// the composition CLAUDE.md says "Expose facade-shaped handles only";
/// these four newtypes are the WebUI gateway's host-identity facade.
pub mod host_api {
    pub use brassclaw_host_api::runtime_policy::RuntimeProfile;
    pub use brassclaw_host_api::{AgentId, ProjectId, TenantId, UserId};
}

/// Reborn-owned local trigger-fire access store, re-exported so host
/// binaries reach it through this composition facade instead of taking a
/// direct `brassclaw_reborn` dependency (the
/// `reborn_cli_binary_crate_stays_separate_from_v1_root` architecture
/// boundary forbids that).
pub use brassclaw_reborn::local_trigger_access::{
    LocalTriggerAccessReconciliation, LocalTriggerAccessRole, LocalTriggerAccessSeed,
    LocalTriggerAccessSource, PgRebornLocalTriggerAccessStore, RebornLocalTriggerAccessStoreError,
};

#[async_trait::async_trait]
impl runtime_input::TriggerFireAccessChecker for PgRebornLocalTriggerAccessStore {
    async fn check_trigger_fire_access(
        &self,
        request: runtime_input::TriggerFireAccessCheck,
    ) -> Result<runtime_input::TriggerFireAccessDecision, runtime_input::TriggerFireAccessError>
    {
        self.has_active_local_access(
            &request.tenant_id,
            &request.creator_user_id,
            request.agent_id.as_ref(),
            request.project_id.as_ref(),
        )
        .await
        .map_err(|error| runtime_input::TriggerFireAccessError::Unavailable {
            reason: error.to_string(),
        })
        .map(|allowed| {
            if allowed {
                runtime_input::TriggerFireAccessDecision::Allowed
            } else {
                runtime_input::TriggerFireAccessDecision::Denied {
                    reason: "trigger creator does not have active local access for this scope"
                        .to_string(),
                }
            }
        })
    }
}

/// Canonical Reborn identity resolver vocabulary (issue #4381): the one
/// boundary that maps every external identity — WebUI OAuth logins and
/// external channel/product actors — to a stable `UserId` before runtime
/// state is touched. Only the resolver trait, request, surface, and error
/// types are re-exported so host wiring (`brassclaw-reborn serve`, the CLI
/// `UserDirectory` adapter) depends on the facade vocabulary, never on
/// `brassclaw_reborn_identity` directly. The concrete filesystem-backed store
/// stays private to this composition layer (composition CLAUDE.md: "keep
/// lower substrate handles private").
pub use brassclaw_reborn_identity::{
    ExternalSubjectId, IdentityKeyError, ProviderInstanceId, ProviderKind, RebornIdentityError,
    RebornIdentityResolver, ResolveExternalIdentity, SurfaceKind,
};

/// Test-support: build a standalone canonical Reborn identity resolver on an
/// in-memory host filesystem under `tenant_id`.
///
/// This mirrors the production path
/// [`RebornRuntime::open_reborn_identity_resolver`](crate::RebornRuntime::open_reborn_identity_resolver),
/// which builds the same filesystem-backed store on the runtime's durable
/// scoped filesystem. Production callers must use that accessor; this free
/// function exists only so tests (and downstream integration crates via
/// `test-support`) can build a resolver without standing up a full runtime.
/// Gated so it ships zero bytes in production binaries.
#[cfg(any(test, feature = "test-support"))]
pub fn open_reborn_identity_resolver(
    tenant_id: &brassclaw_host_api::TenantId,
) -> std::sync::Arc<dyn RebornIdentityResolver> {
    use brassclaw_host_api::{
        AgentId, MountAlias, MountGrant, MountPermissions, MountView, UserId, VirtualPath,
    };

    let root = std::sync::Arc::new(brassclaw_filesystem::InMemoryBackend::default());
    let view = MountView::new(vec![MountGrant::new(
        MountAlias::new("/tenant-shared").expect("mount alias"),
        VirtualPath::new("/tenants/test/shared").expect("virtual path"),
        MountPermissions::read_write_list_delete(),
    )])
    .expect("mount view");
    let filesystem = std::sync::Arc::new(brassclaw_filesystem::ScopedFilesystem::with_fixed_view(
        root, view,
    ));
    std::sync::Arc::new(
        brassclaw_reborn_identity::FilesystemRebornIdentityStore::new(
            filesystem,
            tenant_id.clone(),
            UserId::new("test-owner").expect("user"),
            AgentId::new("test-agent").expect("agent"),
            None,
        ),
    )
}

/// Build the reborn-owned local trigger access store over a Postgres pool.
pub fn open_local_trigger_access_store(
    pool: deadpool_postgres::Pool,
) -> std::sync::Arc<PgRebornLocalTriggerAccessStore> {
    std::sync::Arc::new(PgRebornLocalTriggerAccessStore::new(pool))
}

/// Reborn model purpose slot names exposed for diagnostic callers.
///
/// This keeps CLI diagnostics on the composition boundary instead of making
/// the CLI mirror `brassclaw_reborn::model_routes::ModelSlot`.
pub fn reborn_model_slot_names() -> Vec<&'static str> {
    brassclaw_reborn::model_routes::ModelSlot::all()
        .iter()
        .map(|slot| slot.as_str())
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebornRuntimeReadinessSnapshot {
    pub text_only_driver: RebornRuntimeComponentStatus,
    pub planned_driver: RebornRuntimeComponentStatus,
    pub subagent_planned_driver: RebornRuntimeComponentStatus,
    pub planned_default_profile: RebornRuntimeComponentStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RebornRuntimeComponentStatus {
    Initialized,
    Failed(String),
}

impl RebornRuntimeComponentStatus {
    pub fn from_result<T, E: std::fmt::Display>(result: Result<T, E>) -> Self {
        match result {
            Ok(_) => Self::Initialized,
            Err(error) => Self::Failed(error.to_string()),
        }
    }

    pub fn is_initialized(&self) -> bool {
        matches!(self, Self::Initialized)
    }

    pub fn render(&self, ok_label: &str) -> String {
        match self {
            Self::Initialized => ok_label.to_string(),
            Self::Failed(reason) => format!("unavailable: {reason}"),
        }
    }
}

/// Side-effect-free runtime readiness snapshot for diagnostic callers.
pub fn reborn_runtime_readiness_snapshot() -> RebornRuntimeReadinessSnapshot {
    let mut registry = brassclaw_reborn::driver_registry::DriverRegistry::new();
    let text_only_driver = RebornRuntimeComponentStatus::from_result(
        brassclaw_reborn::planned_driver_factory::register_default_text_only_driver(
            &mut registry,
            brassclaw_reborn::text_loop_driver::TextOnlyModelReplyDriverConfig::default(),
        ),
    );
    let family_registry = brassclaw_reborn::app_loop_family::build_loop_family_registry();
    let planned_driver = match &family_registry {
        Ok(family_registry) => RebornRuntimeComponentStatus::from_result(
            brassclaw_reborn::planned_driver_factory::register_default_planned_driver(
                &mut registry,
                Arc::clone(family_registry),
            ),
        ),
        Err(error) => RebornRuntimeComponentStatus::Failed(error.to_string()),
    };
    let subagent_planned_driver = match family_registry {
        Ok(family_registry) => RebornRuntimeComponentStatus::from_result(
            brassclaw_reborn::planned_driver_factory::register_subagent_planned_driver(
                &mut registry,
                family_registry,
            ),
        ),
        Err(error) => RebornRuntimeComponentStatus::Failed(error.to_string()),
    };
    let planned_default_profile = RebornRuntimeComponentStatus::from_result(
        brassclaw_reborn::planned_driver_factory::default_planned_run_profile_resolver(),
    );
    RebornRuntimeReadinessSnapshot {
        text_only_driver,
        planned_driver,
        subagent_planned_driver,
        planned_default_profile,
    }
}

use brassclaw_authorization::CapabilityLeaseError;
#[cfg(feature = "postgres")]
use brassclaw_filesystem::PostgresRootFilesystem;
use brassclaw_filesystem::{RootFilesystem, ScopedFilesystem};
use brassclaw_host_api::ProcessBackendKind;
use brassclaw_host_api::{
    MountAlias, MountGrant, MountPermissions, MountView, ResourceScope, SYSTEM_RESERVED_ID,
    VirtualPath,
};
#[cfg(feature = "postgres")]
use brassclaw_host_runtime::{CapabilitySurfaceVersion, HostRuntimeServices};
#[cfg(feature = "postgres")]
use brassclaw_processes::{FilesystemProcessResultStore, FilesystemProcessStore};
#[cfg(feature = "postgres")]
use brassclaw_reborn_event_store::RebornEventStoreConfig;
use brassclaw_reborn_event_store::RebornEventStoreError;
use brassclaw_resources::ResourceError;
#[cfg(feature = "postgres")]
use brassclaw_resources::{FilesystemResourceGovernorStore, PersistentResourceGovernor};
use brassclaw_run_state::RunStateError;
use brassclaw_secrets::SecretError;
#[cfg(feature = "postgres")]
use brassclaw_secrets::SecretMaterial;
#[cfg(feature = "postgres")]
use brassclaw_trust::TrustPolicy;
use brassclaw_turns::TurnError;
#[cfg(feature = "postgres")]
use brassclaw_turns::TurnRunWakeNotifier;
use thiserror::Error;

#[cfg(feature = "postgres")]
pub type PostgresProductionHostRuntimeServices = HostRuntimeServices<
    PostgresRootFilesystem,
    PersistentResourceGovernor<FilesystemResourceGovernorStore<PostgresRootFilesystem>>,
    FilesystemProcessStore<PostgresRootFilesystem>,
    FilesystemProcessResultStore<PostgresRootFilesystem>,
>;

/// Consumer-store mount aliases that are tenant-rewritten by
/// [`invocation_mount_view`]. Each alias resolves to
/// `/tenants/<tenant>/users/<user>/<alias>` for the caller's scope, so
/// two tenants sharing one underlying [`RootFilesystem`] cannot collide
/// on identically-shaped paths.
const PER_USER_ALIASES: &[&str] = &[
    "/processes",
    "/secrets",
    "/authorization",
    "/outbound",
    "/run-state",
    "/approvals",
    "/threads",
    "/conversations",
    "/turns",
    "/checkpoint-state",
    "/resources",
    "/engine",
    "/skills",
    "/workspace",
];

/// Per-invocation [`MountView`] used as the production resolver.
///
/// Every call rebuilds the alias→VirtualPath table for the caller's
/// scope so consumer-store records land under
/// `/tenants/<tenant>/users/<user>/<alias>` virtual paths — cross-tenant
/// isolation is structural rather than a convention. `/tenant-shared`
/// resolves to `/tenants/<tenant>/shared`; `/system/{settings,
/// extensions, skills}` route globally as read-only. See
/// `docs/plans/2026-05-16-scoped-filesystem-tenant-isolation.md`.
///
/// The system sentinel scope (see
/// [`brassclaw_host_api::ResourceScope::system`]) routes records under
/// `/tenants/__system__/users/__system__/<alias>`. Production code uses
/// it for process-global records whose paths already encode per-tenant
/// identity (event-log stream keys, conversation singleton state).
pub fn invocation_mount_view(
    scope: &ResourceScope,
) -> Result<MountView, brassclaw_host_api::HostApiError> {
    invocation_mount_view_for_segments(
        resource_scope_path_segment(scope.tenant_id.as_str()),
        resource_scope_path_segment(scope.user_id.as_str()),
    )
}

fn resource_scope_path_segment(value: &str) -> &str {
    if value == SYSTEM_RESERVED_ID {
        "__system__"
    } else {
        value
    }
}

fn invocation_mount_view_for_segments(
    tenant_id: &str,
    user_id: &str,
) -> Result<MountView, brassclaw_host_api::HostApiError> {
    let tenant_user_prefix = format!("/tenants/{tenant_id}/users/{user_id}");
    // Capacity: PER_USER_ALIASES.len() per-user grants
    //         + 1 tenant-shared grant (/tenant-shared)
    //         + 3 read-only system grants (/system/settings, /system/extensions, /system/skills)
    let mut grants = Vec::with_capacity(PER_USER_ALIASES.len() + 4);
    for alias in PER_USER_ALIASES {
        let target = format!("{tenant_user_prefix}{alias}");
        grants.push(MountGrant::new(
            MountAlias::new(*alias)?,
            VirtualPath::new(target)?,
            MountPermissions::read_write_list_delete(),
        ));
    }
    grants.push(MountGrant::new(
        MountAlias::new("/tenant-shared")?,
        VirtualPath::new(format!("/tenants/{tenant_id}/shared"))?,
        MountPermissions::read_write(),
    ));
    for system_subroot in ["/system/settings", "/system/extensions", "/system/skills"] {
        grants.push(MountGrant::new(
            MountAlias::new(system_subroot)?,
            VirtualPath::new(system_subroot)?,
            MountPermissions::read_only(),
        ));
    }
    MountView::new(grants)
}

/// Wrap `root` in a tenant-aware [`ScopedFilesystem`] whose resolver is
/// [`invocation_mount_view`]. The returned filesystem is the single
/// production handle — every consumer-store call routes per-scope
/// through this one instance.
pub fn wrap_scoped<F>(root: Arc<F>) -> Arc<ScopedFilesystem<F>>
where
    F: RootFilesystem,
{
    Arc::new(ScopedFilesystem::new(root, invocation_mount_view))
}

/// PostgreSQL substrate handles needed to build production host-runtime services.
#[cfg(feature = "postgres")]
pub struct PostgresProductionSubstrateConfig<TPolicy, TWake>
where
    TPolicy: TrustPolicy + 'static,
    TWake: TurnRunWakeNotifier + 'static,
{
    pub pool: deadpool_postgres::Pool,
    pub event_store: RebornEventStoreConfig,
    pub secret_master_key: Option<SecretMaterial>,
    pub trust_policy: Arc<TPolicy>,
    pub runtime_policy: RebornProductionRuntimePolicy,
    pub turn_run_wake_notifier: Arc<TWake>,
    pub surface_version: CapabilitySurfaceVersion,
}

#[derive(Debug, Error)]
pub enum RebornCompositionError {
    #[error(
        "reborn production composition requires a configured or keychain-resolvable secret master key"
    )]
    MissingSecretMasterKey,
    #[error("reborn mount view construction failed: {0}")]
    Mount(#[from] brassclaw_host_api::HostApiError),
    #[error("reborn filesystem substrate failed: {0}")]
    Filesystem(#[from] brassclaw_filesystem::FilesystemError),
    #[error("reborn resource governor substrate failed: {0}")]
    Resource(#[from] ResourceError),
    #[error("reborn run-state substrate failed: {0}")]
    RunState(#[from] RunStateError),
    #[error("reborn capability lease substrate failed: {0}")]
    CapabilityLease(#[from] CapabilityLeaseError),
    #[error("reborn secret substrate failed: {0}")]
    Secret(#[from] SecretError),
    #[error("reborn event store substrate failed: {0}")]
    EventStore(#[from] RebornEventStoreError),
    #[error("reborn turn substrate failed: {0}")]
    Turn(#[from] TurnError),
    #[error("reborn run-profile resolver substrate failed: {0}")]
    RunProfile(#[from] brassclaw_turns::run_profile::RunProfileRegistryError),
    #[error("production tenant-sandbox process backend requires a tenant sandbox process binding")]
    MissingTenantSandboxProcessPort,
    #[error(
        "production runtime policy uses {process_backend:?} but a tenant sandbox process binding was supplied"
    )]
    UnexpectedTenantSandboxProcessPort { process_backend: ProcessBackendKind },
    #[error("reborn production wiring failed: {report:?}")]
    ProductionWiring {
        report: brassclaw_host_runtime::ProductionWiringReport,
    },
}

/// Build production-wired host-runtime services over PostgreSQL-backed substrates.
///
/// Initialization runs substrate migrations and secret decryptability checks
/// sequentially against the shared database. Earlier successful migrations are
/// not rolled back if a later substrate fails; each migration is expected to be
/// idempotent so callers can fix the underlying failure and retry composition.
#[cfg(feature = "postgres")]
pub async fn build_postgres_production_host_runtime_services<TPolicy, TWake>(
    config: PostgresProductionSubstrateConfig<TPolicy, TWake>,
) -> Result<PostgresProductionHostRuntimeServices, RebornCompositionError>
where
    TPolicy: TrustPolicy + 'static,
    TWake: TurnRunWakeNotifier + 'static,
{
    factory::build_postgres_production_host_runtime_services(config).await
}

#[cfg(all(test, feature = "postgres"))]
mod mount_view_tests {
    use super::*;
    use brassclaw_filesystem::{FilesystemError, FilesystemOperation, InMemoryBackend};
    use brassclaw_host_api::{
        AgentId, InvocationId, ProjectId, ScopedPath, TenantId, ThreadId, UserId,
    };

    fn sample_scope() -> ResourceScope {
        ResourceScope {
            tenant_id: TenantId::new("tenant-a").unwrap(),
            user_id: UserId::new("user-1").unwrap(),
            agent_id: Some(AgentId::new("agent-x").unwrap()),
            project_id: Some(ProjectId::new("project-y").unwrap()),
            thread_id: Some(ThreadId::new("thread-z").unwrap()),
            invocation_id: InvocationId::new(),
        }
    }

    fn other_tenant_scope() -> ResourceScope {
        ResourceScope {
            tenant_id: TenantId::new("tenant-b").unwrap(),
            ..sample_scope()
        }
    }

    #[test]
    fn invocation_mount_view_rewrites_per_user_aliases_to_tenant_user_paths() {
        let scope = sample_scope();
        let view = invocation_mount_view(&scope).unwrap();
        for alias in PER_USER_ALIASES {
            let resolved = view
                .resolve(&ScopedPath::new(format!("{alias}/foo")).unwrap())
                .unwrap();
            assert_eq!(
                resolved.as_str(),
                &format!(
                    "/tenants/{}/users/{}{alias}/foo",
                    scope.tenant_id.as_str(),
                    scope.user_id.as_str()
                )
            );
        }
    }

    #[test]
    fn invocation_mount_view_isolates_tenants_with_same_user() {
        let view_a = invocation_mount_view(&sample_scope()).unwrap();
        let view_b = invocation_mount_view(&other_tenant_scope()).unwrap();
        let path = ScopedPath::new("/engine/threads/x").unwrap();
        let a = view_a.resolve(&path).unwrap();
        let b = view_b.resolve(&path).unwrap();
        assert_ne!(a.as_str(), b.as_str());
        assert!(a.as_str().contains("tenant-a"));
        assert!(b.as_str().contains("tenant-b"));
    }

    #[test]
    fn invocation_mount_view_routes_tenant_shared_to_tenant_root() {
        let scope = sample_scope();
        let view = invocation_mount_view(&scope).unwrap();
        let resolved = view
            .resolve(&ScopedPath::new("/tenant-shared/foo").unwrap())
            .unwrap();
        assert_eq!(
            resolved.as_str(),
            &format!("/tenants/{}/shared/foo", scope.tenant_id.as_str())
        );
    }

    #[test]
    fn invocation_mount_view_sanitizes_system_scope_segments() {
        let view = invocation_mount_view(&ResourceScope::system()).unwrap();
        let resolved = view
            .resolve(&ScopedPath::new("/turns/state.json").unwrap())
            .unwrap();
        assert_eq!(
            resolved.as_str(),
            "/tenants/__system__/users/__system__/turns/state.json"
        );
    }

    #[test]
    fn invocation_mount_view_routes_system_globally() {
        let scope = sample_scope();
        let view = invocation_mount_view(&scope).unwrap();
        // Each canonical /system subroot is exposed as its own
        // read-only alias and resolves to the same VirtualPath
        // regardless of tenant — system data is global, not
        // per-tenant.
        for system_subroot in ["/system/settings", "/system/extensions", "/system/skills"] {
            let resolved = view
                .resolve(&ScopedPath::new(format!("{system_subroot}/foo")).unwrap())
                .unwrap();
            assert_eq!(resolved.as_str(), &format!("{system_subroot}/foo"));
        }
    }

    #[test]
    fn invocation_mount_view_routes_user_skills_to_tenant_user_root() {
        let scope = sample_scope();
        let view = invocation_mount_view(&scope).unwrap();
        let (resolved, grant) = view
            .resolve_with_grant(&ScopedPath::new("/skills/code-review/SKILL.md").unwrap())
            .unwrap();
        assert_eq!(
            resolved.as_str(),
            &format!(
                "/tenants/{}/users/{}/skills/code-review/SKILL.md",
                scope.tenant_id.as_str(),
                scope.user_id.as_str()
            )
        );
        assert!(grant.permissions.read);
        assert!(grant.permissions.write);
        assert!(grant.permissions.list);
        assert!(grant.permissions.delete);
        assert!(!grant.permissions.execute);
    }

    #[test]
    fn invocation_mount_view_keeps_user_skills_isolated_from_system_skills() {
        let scope = sample_scope();
        let view = invocation_mount_view(&scope).unwrap();
        let user_skill = view
            .resolve(&ScopedPath::new("/skills/code-review/SKILL.md").unwrap())
            .unwrap();
        let system_skill = view
            .resolve(&ScopedPath::new("/system/skills/code-review/SKILL.md").unwrap())
            .unwrap();
        assert_ne!(user_skill.as_str(), system_skill.as_str());
        assert!(
            user_skill
                .as_str()
                .starts_with("/tenants/tenant-a/users/user-1/skills/")
        );
        assert_eq!(system_skill.as_str(), "/system/skills/code-review/SKILL.md");
    }

    #[test]
    fn invocation_mount_view_isolates_user_skills_between_tenants() {
        let view_a = invocation_mount_view(&sample_scope()).unwrap();
        let view_b = invocation_mount_view(&other_tenant_scope()).unwrap();
        let path = ScopedPath::new("/skills/code-review/SKILL.md").unwrap();
        let a = view_a.resolve(&path).unwrap();
        let b = view_b.resolve(&path).unwrap();
        assert_ne!(a.as_str(), b.as_str());
        assert!(a.as_str().contains("tenant-a"));
        assert!(b.as_str().contains("tenant-b"));
    }

    #[tokio::test]
    async fn scoped_filesystem_rejects_system_skill_writes_but_allows_user_skill_writes() {
        let root = Arc::new(InMemoryBackend::default());
        let scoped = wrap_scoped(root);
        let scope = sample_scope();
        let system_path = ScopedPath::new("/system/skills/code-review/SKILL.md").unwrap();
        let user_path = ScopedPath::new("/skills/code-review/SKILL.md").unwrap();

        let error = scoped
            .write_bytes(&scope, &system_path, b"system skill".to_vec())
            .await
            .expect_err("system skills must remain read-only");
        assert!(matches!(
            error,
            FilesystemError::PermissionDenied {
                operation: FilesystemOperation::WriteFile,
                ..
            }
        ));

        scoped
            .write_bytes(&scope, &user_path, b"user skill".to_vec())
            .await
            .expect("user skills should be writable through the scoped alias");
        let content = scoped
            .read_bytes(&scope, &user_path)
            .await
            .expect("user skill should be readable");
        assert_eq!(content, b"user skill");
    }

    /// Maintenance tripwire: `PER_USER_ALIASES` must contain exactly the
    /// aliases listed below, in any order.
    ///
    /// Any new filesystem-backed consumer store wired by composition must
    /// update both the `PER_USER_ALIASES` constant **and** the expected
    /// set in this test in the same change. The test exists to make that
    /// requirement explicit and to catch accidental omissions early.
    ///
    /// It does NOT automatically discover new stores; it is a deliberate
    /// pinning of the known alias set.
    #[test]
    fn per_user_aliases_contains_exactly_the_canonical_set() {
        let expected: std::collections::HashSet<&str> = [
            "/processes",
            "/secrets",
            "/authorization",
            "/outbound",
            "/run-state",
            "/approvals",
            "/threads",
            "/conversations",
            "/turns",
            "/checkpoint-state",
            "/resources",
            "/engine",
            "/skills",
            "/workspace",
        ]
        .iter()
        .copied()
        .collect();
        let actual: std::collections::HashSet<&str> = PER_USER_ALIASES.iter().copied().collect();
        assert_eq!(
            actual, expected,
            "PER_USER_ALIASES diverged from the canonical alias set — \
             update both the constant and this test when adding or removing \
             a filesystem-backed consumer store"
        );
    }

    /// The `invocation_mount_view` must return exactly
    /// `PER_USER_ALIASES.len() + 4` grants:
    /// - one per user alias
    /// - one tenant-shared (`/tenant-shared`)
    /// - three read-only system grants (`/system/settings`,
    ///   `/system/extensions`, `/system/skills`)
    ///
    /// Confirms that the `Vec::with_capacity` on line 571 matches the
    /// actual push count and that no grant is silently dropped.
    #[test]
    fn invocation_mount_view_grant_count_equals_aliases_plus_four() {
        let scope = sample_scope();
        let view = invocation_mount_view(&scope).unwrap();
        let expected_count = PER_USER_ALIASES.len() + 4;
        assert_eq!(
            view.mounts.len(),
            expected_count,
            "mount view must have exactly {expected_count} grants \
             (PER_USER_ALIASES.len()={} + 4 for tenant-shared and three system grants)",
            PER_USER_ALIASES.len()
        );
    }
}

#[cfg(all(test, feature = "postgres"))]
mod two_tenant_isolation_tests {
    //! Regression test for the cross-tenant collision finding from the
    //! 2026-05-17 serrrfirat review.
    //!
    //! Drives the public `SecretStore` surface from two distinct
    //! `(tenant, user)` scopes that share identical agent/project/handle,
    //! against the production-shape `wrap_scoped`/`invocation_mount_view`
    //! wiring over an `InMemoryBackend`. Without per-tenant path
    //! rewriting both `put`s would land at the same backend row;
    //! Alice's `consume` would then decrypt to Bob's ciphertext (or
    //! fail with DecryptionFailed via AAD mismatch). The resolver in
    //! place gives each tenant their own subtree — both reads succeed
    //! with their own plaintext.
    //!
    //! A regression that puts the old singleton (identity-mapping)
    //! resolver back into production wiring trips this test directly.
    use super::*;
    use brassclaw_filesystem::InMemoryBackend;
    use brassclaw_host_api::{AgentId, InvocationId, ProjectId, SecretHandle, TenantId, UserId};
    use brassclaw_secrets::{FilesystemSecretStore, SecretMaterial, SecretStore, SecretsCrypto};
    use secrecy::ExposeSecret;

    fn scope(tenant: &str, user: &str) -> ResourceScope {
        ResourceScope {
            tenant_id: TenantId::new(tenant).unwrap(),
            user_id: UserId::new(user).unwrap(),
            agent_id: Some(AgentId::new("github").unwrap()),
            project_id: Some(ProjectId::new("default").unwrap()),
            thread_id: None,
            invocation_id: InvocationId::new(),
        }
    }

    fn test_crypto() -> Arc<SecretsCrypto> {
        Arc::new(
            SecretsCrypto::new(SecretMaterial::from(
                "test-master-key-32-bytes-aaaaaaaaa".to_string(),
            ))
            .expect("crypto"),
        )
    }

    #[tokio::test]
    async fn two_tenants_with_same_agent_project_handle_do_not_collide_on_put() {
        let backend = Arc::new(InMemoryBackend::new());
        let scoped = wrap_scoped(Arc::clone(&backend));
        let store = FilesystemSecretStore::new(Arc::clone(&scoped), test_crypto());

        let handle = SecretHandle::new("oauth_token").unwrap();
        let scope_a = scope("tenant_a", "alice");
        let scope_b = scope("tenant_b", "bob");

        store
            .put(
                scope_a.clone(),
                handle.clone(),
                SecretMaterial::from("alice-secret".to_string()),
            )
            .await
            .unwrap();
        store
            .put(
                scope_b.clone(),
                handle.clone(),
                SecretMaterial::from("bob-secret".to_string()),
            )
            .await
            .unwrap();

        let lease_a = store.lease_once(&scope_a, &handle).await.unwrap();
        let material_a = store.consume(&scope_a, lease_a.id).await.unwrap();
        assert_eq!(material_a.expose_secret(), "alice-secret");

        let lease_b = store.lease_once(&scope_b, &handle).await.unwrap();
        let material_b = store.consume(&scope_b, lease_b.id).await.unwrap();
        assert_eq!(material_b.expose_secret(), "bob-secret");
    }
}

#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod global_monty_owner;

#[cfg(all(test, feature = "postgres", feature = "skills-db"))]
use pg_association_review::tests::native_evidence::support as monty_test_support;

#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod global_monty_driver;

#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod global_recipe_ports;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod monty_result_evidence;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod monty_result_reference;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod prefix_job_definitions;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod prefix_job_execution;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod prefix_measurement_capture;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod prefix_reference_seeds;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod prefix_source_capture;

#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod normal_match_evidence;

#[cfg(feature = "skills-db")]
mod mcp_command_qualification;

#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod bootstrap_compiler_approval;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod bootstrap_compiler_fixture;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod bootstrap_compiler_validation;
#[cfg(feature = "skills-db")]
mod bootstrap_encoding_approval;
#[cfg(feature = "skills-db")]
mod bootstrap_encoding_fixture;
#[cfg(feature = "skills-db")]
mod bootstrap_encoding_validation;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod bootstrap_evidence;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod bootstrap_free_workflow_approval;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod bootstrap_generation_approval;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod bootstrap_generation_validation;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod bootstrap_measurement_approval;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod bootstrap_pair_approval;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod bootstrap_quiescence_wire;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod bootstrap_recipe_flow;
#[cfg(feature = "skills-db")]
mod bootstrap_reply_approval;
#[cfg(feature = "skills-db")]
mod bootstrap_reply_validation;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod bootstrap_setup_approval;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod bootstrap_validation;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod bootstrap_validator_approval;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod bootstrap_workflow_evidence;
#[cfg(feature = "postgres")]
mod pg_transaction_client;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod prefix_bootstrap_setup;
#[cfg(feature = "skills-db")]
mod public_recipe_population;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod shipped_validation;

#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod global_task_factory;

#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod monty_attempt_retention;

#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod pg_monty_admission;

#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod host_primitive_settings;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod model_encoding;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod model_quote_settings;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod monty_kernel;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod pure_behavior_plan;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod pure_behavior_review;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod pure_case_evidence;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod pure_case_execution;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod pure_case_original;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod pure_case_qualification;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod pure_case_settlement;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod pure_case_source;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod resource_store_settings;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod source_inspection;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod source_inspection_components;

// Closed contained review support only; ordinary private Work remains B3-owned.
#[cfg(all(feature = "postgres", feature = "skills-db"))]
pub(crate) mod validator_inventory_review;

#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod catalogue_review_preparation;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod installed_monty_catalogue;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod original_human_review;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod private_work_definition;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod review_phase_inspection;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod review_work_confirmation;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod review_work_reconciliation;

#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod task_tool_credentials;

#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod native_tool_auth;

#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod authored_monty_catalogue;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod catalogue_source_export;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod component_deployment;
#[cfg(all(test, feature = "postgres", feature = "skills-db"))]
mod http_get_usage_tests;
#[cfg(all(
    test,
    feature = "postgres",
    feature = "skills-db",
    feature = "root-llm-provider"
))]
mod model_token_limit_tests;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod pg_prefix_generation_backend;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod pg_prefix_source_backend;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod prefix_compiler_candidates;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod prefix_design_candidates;
#[cfg(feature = "skills-db")]
mod prefix_encoding_candidates;
#[cfg(all(test, feature = "postgres", feature = "skills-db"))]
mod prefix_generation_behavior_tests;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod prefix_generation_binding;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod prefix_generation_candidates;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod prefix_generations;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
pub mod prefix_installation_baseline;
#[cfg(feature = "skills-db")]
mod prefix_measurement_candidates;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod prefix_model_artifacts;
#[cfg(all(test, feature = "postgres", feature = "skills-db"))]
mod prefix_model_budget_tests;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod prefix_model_configuration;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod prefix_model_designs;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod prefix_pair_candidates;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod prefix_pair_case_capture;
#[cfg(all(test, feature = "postgres", feature = "skills-db"))]
mod prefix_pair_cases_tests;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod prefix_pair_construction;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod prefix_profile_seeds;
#[cfg(all(test, feature = "skills-db"))]
mod prefix_reference_tests;
#[cfg(all(test, feature = "postgres", feature = "skills-db"))]
mod prefix_registered_source_tests;
#[cfg(all(test, feature = "postgres", feature = "skills-db"))]
mod prefix_source_storage_tests;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod prefix_sources;
#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod recipe_catalogue_detail;
#[cfg(all(test, feature = "postgres", feature = "skills-db"))]
#[path = "../tests/common/loopback_http.rs"]
mod test_loopback_http;
#[cfg(all(test, feature = "skills-db"))]
mod validator_component_tests;
#[cfg(all(test, feature = "skills-db"))]
mod validator_preload_tests;
#[cfg(all(test, feature = "skills-db"))]
mod validator_pure_behavior_tests;
#[cfg(all(test, feature = "skills-db"))]
mod validator_python_contract_tests;
#[cfg(all(test, feature = "skills-db"))]
mod validator_recursive_contract_tests;
#[cfg(all(test, feature = "skills-db"))]
mod validator_skill_interface_tests;

#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod global_monty_startup;

#[cfg(all(feature = "postgres", feature = "skills-db"))]
mod live_monty_settings;

#[cfg(all(test, feature = "postgres"))]
mod pg_resource_gate_tests;

#[cfg(all(test, feature = "postgres"))]
mod instance_policy_loop_tests;

#[cfg(all(test, feature = "postgres"))]
mod pending_seed_metadata_tests;

#[cfg(all(test, feature = "postgres"))]
mod subagent_goal_storage_tests;

#[cfg(all(test, feature = "postgres"))]
mod claimed_child_admission_tests;

#[cfg(all(test, feature = "postgres", feature = "skills-db"))]
#[path = "../../../tests/monty_control/tests/support/admission.rs"]
mod native_admission_fixture;

#[cfg(all(test, feature = "postgres", feature = "skills-db"))]
#[path = "tests/retained_execution.rs"]
mod retained_execution_tests;

#[cfg(all(
    test,
    feature = "postgres",
    feature = "skills-db",
    feature = "root-llm-provider"
))]
mod native_model_usage_tests;

#[cfg(all(test, feature = "skills-db"))]
#[path = "native_secret_reference_tests.rs"]
mod native_secret_reference_tests;

#[cfg(all(test, feature = "skills-db"))]
#[path = "native_bounded_record_tests.rs"]
mod native_bounded_record_tests;

#[cfg(all(test, feature = "skills-db"))]
mod native_event_scope_tests;

#[cfg(all(test, feature = "skills-db"))]
#[path = "native_entry_delete_tests.rs"]
mod native_entry_delete_tests;

#[cfg(all(test, feature = "skills-db"))]
#[path = "native_secret_custody_tests.rs"]
mod native_secret_custody_tests;

/// Shared manual-token setup/publication and confirmed continuation boundary.
#[doc(hidden)]
pub use manual_token_flow::RebornManualTokenFlowService;
