//! Convenience constructor for an axum [`Router`] wired to the
//! WebChat v2 handlers.
//!
//! Host composition is free to ignore this and mount each handler directly
//! against its own router; the descriptors in [`crate::descriptors`] are
//! the canonical contract. This module exists so handler-level tests can
//! drive the full route table without re-stating the path/method table.

use std::sync::Arc;

use axum::Router;
use axum::routing::{delete, get, post, put};
use brassclaw_product_workflow::RebornServicesApi;

use crate::descriptors::WEBUI_V2_PATTERN_START_NEARAI_WALLET_LOGIN;
use crate::descriptors::{
    WEBUI_V2_PATTERN_ACTIVATE_EXTENSION, WEBUI_V2_PATTERN_AUTOMATION_FIRE,
    WEBUI_V2_PATTERN_AUTOMATION_ID, WEBUI_V2_PATTERN_AUTOMATION_RUNS,
    WEBUI_V2_PATTERN_AUTOMATION_STATE, WEBUI_V2_PATTERN_CANCEL_RUN, WEBUI_V2_PATTERN_CATALOGUE,
    WEBUI_V2_PATTERN_CATALOGUE_SOURCES, WEBUI_V2_PATTERN_CHAT_PREFERENCE,
    WEBUI_V2_PATTERN_CODEX_LOGIN_STATUS, WEBUI_V2_PATTERN_COMPLETE_NEARAI_WALLET_LOGIN,
    WEBUI_V2_PATTERN_COMPONENT_DEPLOYMENT, WEBUI_V2_PATTERN_CREATE_THREAD,
    WEBUI_V2_PATTERN_DELETE_COMPONENT, WEBUI_V2_PATTERN_DELETE_LLM_PROVIDER,
    WEBUI_V2_PATTERN_DELETE_THREAD, WEBUI_V2_PATTERN_GET_COMPONENT_AUDIT_STATUS,
    WEBUI_V2_PATTERN_GET_COMPONENT_REVIEW_SUBMISSION, WEBUI_V2_PATTERN_GET_COMPONENT_REVISION_HEAD,
    WEBUI_V2_PATTERN_GET_DOCUS, WEBUI_V2_PATTERN_GET_INTERCEPTOR_CONFIG,
    WEBUI_V2_PATTERN_GET_LLM_CONFIG, WEBUI_V2_PATTERN_GET_RECIPE, WEBUI_V2_PATTERN_GET_TIMELINE,
    WEBUI_V2_PATTERN_GET_TOOL_SKILL, WEBUI_V2_PATTERN_INSTALL_EXTENSION,
    WEBUI_V2_PATTERN_LIST_AUTOMATIONS, WEBUI_V2_PATTERN_LIST_CONNECTABLE_CHANNELS,
    WEBUI_V2_PATTERN_LIST_DOCUS, WEBUI_V2_PATTERN_LIST_EXTENSION_REGISTRY,
    WEBUI_V2_PATTERN_LIST_EXTENSIONS, WEBUI_V2_PATTERN_LIST_INSTANCE_TOOL_SETTINGS,
    WEBUI_V2_PATTERN_LIST_LLM_MODELS, WEBUI_V2_PATTERN_LIST_PREFIXES,
    WEBUI_V2_PATTERN_LIST_RECIPES, WEBUI_V2_PATTERN_LIST_TOOL_SKILLS, WEBUI_V2_PATTERN_LIST_TOOLS,
    WEBUI_V2_PATTERN_PREFIX_GENERATION, WEBUI_V2_PATTERN_PREFIX_GENERATIONS,
    WEBUI_V2_PATTERN_PREFIX_JOB, WEBUI_V2_PATTERN_PREFIX_SOURCES,
    WEBUI_V2_PATTERN_RE_REVIEW_COMPONENT, WEBUI_V2_PATTERN_RECONCILE_CATALOGUE,
    WEBUI_V2_PATTERN_RECORD_RECIPE_OUTCOME, WEBUI_V2_PATTERN_REGENERATE_PREFIX,
    WEBUI_V2_PATTERN_REJECT_COMPONENT, WEBUI_V2_PATTERN_REMOVE_EXTENSION,
    WEBUI_V2_PATTERN_RESOLVE_GATE, WEBUI_V2_PATTERN_SEND_COMPONENT_TO_REVISION,
    WEBUI_V2_PATTERN_SEND_MESSAGE, WEBUI_V2_PATTERN_SET_ACTIVE_LLM,
    WEBUI_V2_PATTERN_SETTINGS_ACTIONS, WEBUI_V2_PATTERN_SETTINGS_COMPONENT,
    WEBUI_V2_PATTERN_SETTINGS_COMPONENT_GRAPH, WEBUI_V2_PATTERN_SETTINGS_CONFIG,
    WEBUI_V2_PATTERN_SETTINGS_CONFIG_KEY, WEBUI_V2_PATTERN_SETTINGS_EXTENSION_CATALOGUES,
    WEBUI_V2_PATTERN_SETTINGS_EXTENSIONS, WEBUI_V2_PATTERN_SETTINGS_INTENT_INPUTS,
    WEBUI_V2_PATTERN_SETTINGS_INTENT_INPUTS_DELETE, WEBUI_V2_PATTERN_SETTINGS_MCP_SERVER,
    WEBUI_V2_PATTERN_SETTINGS_MCP_SERVER_START, WEBUI_V2_PATTERN_SETTINGS_MCP_SERVER_STATUS,
    WEBUI_V2_PATTERN_SETTINGS_MCP_SERVER_STOP, WEBUI_V2_PATTERN_SETTINGS_MONTY_VM,
    WEBUI_V2_PATTERN_SETTINGS_MONTY_VM_RESTART, WEBUI_V2_PATTERN_SETTINGS_MONTY_VM_STATUS,
    WEBUI_V2_PATTERN_SETTINGS_ORCHESTRATORS, WEBUI_V2_PATTERN_SETTINGS_PYTHON_CODE,
    WEBUI_V2_PATTERN_SETTINGS_RECIPES, WEBUI_V2_PATTERN_SETTINGS_SCAFFOLDS,
    WEBUI_V2_PATTERN_SETTINGS_SECURITY, WEBUI_V2_PATTERN_SETTINGS_SKILLS,
    WEBUI_V2_PATTERN_SETTINGS_TOOL_SKILLS, WEBUI_V2_PATTERN_SETTINGS_TOOLS,
    WEBUI_V2_PATTERN_SETUP_EXTENSION, WEBUI_V2_PATTERN_START_CODEX_LOGIN,
    WEBUI_V2_PATTERN_START_NEARAI_LOGIN, WEBUI_V2_PATTERN_STREAM_EVENTS,
    WEBUI_V2_PATTERN_STREAM_EVENTS_WS, WEBUI_V2_PATTERN_SUBMIT_COMPONENT_REVIEW,
    WEBUI_V2_PATTERN_SUBMIT_PURE_COMPONENT_APPROVAL, WEBUI_V2_PATTERN_TEST_LLM_CONNECTION,
    WEBUI_V2_PATTERN_UPDATE_INSTANCE_TOOL_SETTING, WEBUI_V2_PATTERN_UPDATE_TOOL_PERMISSION,
    WEBUI_V2_PATTERN_VALIDATE_COMPONENT, WEBUI_V2_PATTERN_VALIDATION_QUEUE,
    WEBUI_V2_PATTERN_VALIDATION_QUEUE_COUNT,
};
use crate::descriptors::{
    WEBUI_V2_PATTERN_ACTIVATE_PREFIX_ACCEPTANCE, WEBUI_V2_PATTERN_APPROVE_PREFIX_ACCEPTANCE,
    WEBUI_V2_PATTERN_APPROVE_PREFIX_PAIR_ACCEPTANCE, WEBUI_V2_PATTERN_PREFIX_DESIGN_PROPOSALS,
    WEBUI_V2_PATTERN_PREFIX_MODEL_ARTIFACT_DETAIL, WEBUI_V2_PATTERN_PREFIX_MODEL_ARTIFACTS,
    WEBUI_V2_PATTERN_PREFIX_MODEL_DESIGNS, WEBUI_V2_PATTERN_PREFIX_MODEL_SETUP_DRAFT,
    WEBUI_V2_PATTERN_PREFIX_MODEL_SETUP_JOB, WEBUI_V2_PATTERN_PREFIX_MODEL_SPECIFICATIONS,
    WEBUI_V2_PATTERN_PREFIX_PAIR_ACCEPTANCE, WEBUI_V2_PATTERN_PREFIX_PAIR_CASES,
    WEBUI_V2_PATTERN_PREFIX_PAIR_CONSTRUCTION, WEBUI_V2_PATTERN_PREFIX_PAIR_JOB,
    WEBUI_V2_PATTERN_PREPARE_PREFIX_ACCEPTANCE, WEBUI_V2_PATTERN_PREPARE_PREFIX_PAIR_ACCEPTANCE,
    WEBUI_V2_PATTERN_RECONCILE_PREFIX_PAIR_ACCEPTANCE,
};
use crate::descriptors::{
    WEBUI_V2_PATTERN_APPROVE_ASSOCIATION, WEBUI_V2_PATTERN_POST_TURN_REVIEW,
    WEBUI_V2_PATTERN_POST_TURN_REVIEWS, WEBUI_V2_PATTERN_PREPARE_ASSOCIATION_REVIEW,
    WEBUI_V2_PATTERN_RECONCILE_POST_TURN_REVIEW, WEBUI_V2_PATTERN_REVIEW_DISPOSITION,
};
use crate::handlers;
use crate::sse_capacity::{DEFAULT_SSE_MAX_CONCURRENT_PER_CALLER, SseCapacity};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WebUiV2RouteOptions {
    /// Historical name: also controls instance-operator human Q2 routes.
    pub mount_llm_config_routes: bool,
}

impl WebUiV2RouteOptions {
    pub const fn all() -> Self {
        Self {
            mount_llm_config_routes: true,
        }
    }

    pub const fn without_llm_config_routes() -> Self {
        Self {
            mount_llm_config_routes: false,
        }
    }
}

/// Shared state injected into every WebChat v2 handler.
///
/// Handlers receive a single facade so they can never reach into the
/// dispatcher, run-state, or any runtime lane directly. The state also
/// owns the [`SseCapacity`] gate that bounds concurrent SSE streams per
/// `(tenant, user)`; cloning the state shares the same gate so all
/// handler invocations enforce one cap process-wide.
#[derive(Clone)]
pub struct WebUiV2State {
    services: Arc<dyn RebornServicesApi>,
    sse_capacity: Arc<SseCapacity>,
}

impl WebUiV2State {
    /// Build state with the default per-caller SSE concurrency cap
    /// ([`DEFAULT_SSE_MAX_CONCURRENT_PER_CALLER`]).
    pub fn new(services: Arc<dyn RebornServicesApi>) -> Self {
        Self::with_sse_concurrency_limit(services, DEFAULT_SSE_MAX_CONCURRENT_PER_CALLER)
    }

    /// Build state with a custom per-caller SSE concurrency cap. Use
    /// from host composition or tests that want to tune the ceiling.
    pub fn with_sse_concurrency_limit(
        services: Arc<dyn RebornServicesApi>,
        max_concurrent_streams_per_caller: usize,
    ) -> Self {
        Self {
            services,
            sse_capacity: Arc::new(SseCapacity::new(max_concurrent_streams_per_caller)),
        }
    }

    pub fn services(&self) -> &Arc<dyn RebornServicesApi> {
        &self.services
    }

    pub(crate) fn sse_capacity(&self) -> &Arc<SseCapacity> {
        &self.sse_capacity
    }
}

/// Build a [`Router`] mounting the WebChat v2 routes against the supplied
/// facade. Path patterns match
/// [`crate::descriptors::webui_v2_routes`] exactly; host composition is
/// expected to apply its own auth / CORS / body-limit middleware in front
/// of this router.
pub fn webui_v2_router(state: WebUiV2State) -> Router {
    webui_v2_router_with_options(state, WebUiV2RouteOptions::all())
}

pub fn webui_v2_router_with_options(state: WebUiV2State, options: WebUiV2RouteOptions) -> Router {
    let mut router = Router::new()
        // GET and POST share the `/api/webchat/v2/threads` path
        // (`WEBUI_V2_PATTERN_CREATE_THREAD == WEBUI_V2_PATTERN_LIST_THREADS`);
        // mount both verbs in one `.route()` so axum's matcher
        // dispatches by method.
        .route(
            WEBUI_V2_PATTERN_CREATE_THREAD,
            post(handlers::create_thread).get(handlers::list_threads),
        )
        .route(
            WEBUI_V2_PATTERN_DELETE_THREAD,
            delete(handlers::delete_thread),
        )
        .route(WEBUI_V2_PATTERN_SEND_MESSAGE, post(handlers::send_message))
        .route(WEBUI_V2_PATTERN_GET_TIMELINE, get(handlers::get_timeline))
        .route(WEBUI_V2_PATTERN_STREAM_EVENTS, get(handlers::stream_events))
        .route(
            WEBUI_V2_PATTERN_STREAM_EVENTS_WS,
            get(handlers::stream_events_ws),
        )
        .route(WEBUI_V2_PATTERN_CANCEL_RUN, post(handlers::cancel_run))
        .route(WEBUI_V2_PATTERN_RESOLVE_GATE, post(handlers::resolve_gate))
        .route(
            WEBUI_V2_PATTERN_LIST_AUTOMATIONS,
            get(handlers::list_automations).post(handlers::create_automation),
        )
        // Sub-paths must be mounted before the base `automation_id` path so axum
        // resolves the more specific patterns first.
        .route(
            WEBUI_V2_PATTERN_AUTOMATION_STATE,
            post(handlers::set_automation_state),
        )
        .route(
            WEBUI_V2_PATTERN_AUTOMATION_FIRE,
            post(handlers::fire_automation_now),
        )
        .route(
            WEBUI_V2_PATTERN_AUTOMATION_RUNS,
            get(handlers::get_automation_run_history),
        )
        .route(
            WEBUI_V2_PATTERN_AUTOMATION_ID,
            get(handlers::get_automation)
                .patch(handlers::update_automation)
                .delete(handlers::delete_automation),
        )
        .route(
            WEBUI_V2_PATTERN_LIST_CONNECTABLE_CHANNELS,
            get(handlers::list_connectable_channels),
        )
        .route(
            WEBUI_V2_PATTERN_LIST_EXTENSIONS,
            get(handlers::list_extensions),
        )
        .route(
            WEBUI_V2_PATTERN_LIST_EXTENSION_REGISTRY,
            get(handlers::list_extension_registry),
        )
        .route(
            WEBUI_V2_PATTERN_INSTALL_EXTENSION,
            post(handlers::install_extension),
        )
        .route(
            WEBUI_V2_PATTERN_ACTIVATE_EXTENSION,
            post(handlers::activate_extension),
        )
        .route(
            WEBUI_V2_PATTERN_REMOVE_EXTENSION,
            post(handlers::remove_extension),
        )
        .route(
            WEBUI_V2_PATTERN_SETUP_EXTENSION,
            get(handlers::get_extension_setup).post(handlers::setup_extension),
        )
        .route(WEBUI_V2_PATTERN_LIST_TOOLS, get(handlers::list_tools))
        .route(
            WEBUI_V2_PATTERN_UPDATE_TOOL_PERMISSION,
            put(handlers::update_tool_permission),
        )
        // Phase 7 — Recipe-Skill-Tool library surface. The listing
        // endpoints catalogue what the agent has already learned;
        // per-id GETs back the Recipe Manager detail pane; the
        // validation queue + status transition routes drive the
        // post-extraction review tab; outcomes feed the engine
        // `MetricRecorder` for Wilson + tier math.
        .route(WEBUI_V2_PATTERN_LIST_RECIPES, get(handlers::list_recipes))
        .route(
            WEBUI_V2_PATTERN_LIST_TOOL_SKILLS,
            get(handlers::list_tool_skills),
        )
        .route(WEBUI_V2_PATTERN_GET_RECIPE, get(handlers::get_recipe))
        .route(
            WEBUI_V2_PATTERN_GET_TOOL_SKILL,
            get(handlers::get_tool_skill),
        )
        .route(
            WEBUI_V2_PATTERN_VALIDATION_QUEUE,
            get(handlers::list_validation_queue),
        )
        .route(
            WEBUI_V2_PATTERN_VALIDATION_QUEUE_COUNT,
            get(handlers::count_validation_queue),
        )
        .route(
            WEBUI_V2_PATTERN_RECORD_RECIPE_OUTCOME,
            post(handlers::record_recipe_outcome),
        )
        // Phase 3 (Step 3.5) — Generalized component validation routes.
        .route(
            WEBUI_V2_PATTERN_VALIDATE_COMPONENT,
            put(handlers::validate_component),
        )
        .route(
            WEBUI_V2_PATTERN_REJECT_COMPONENT,
            put(handlers::reject_component),
        )
        .route(
            WEBUI_V2_PATTERN_SEND_COMPONENT_TO_REVISION,
            put(handlers::send_component_to_revision),
        )
        .route(
            WEBUI_V2_PATTERN_RE_REVIEW_COMPONENT,
            put(handlers::re_review_component),
        )
        .route(
            WEBUI_V2_PATTERN_DELETE_COMPONENT,
            delete(handlers::delete_component),
        )
        .route(
            WEBUI_V2_PATTERN_GET_COMPONENT_AUDIT_STATUS,
            get(handlers::get_component_audit_status),
        )
        // Safety configuration endpoints
        .route(
            "/api/webchat/v2/safety/sensitive-paths",
            get(handlers::safety::get_sensitive_paths)
                .put(handlers::safety::update_sensitive_paths),
        )
        .route(
            "/api/webchat/v2/safety/workspace-rules",
            get(handlers::safety::get_workspace_rules)
                .put(handlers::safety::update_workspace_rules),
        )
        .route(
            "/api/webchat/v2/safety/blocked-paths",
            get(handlers::safety::get_blocked_paths).put(handlers::safety::update_blocked_paths),
        )
        // Per-provider token settings endpoint
        .route(
            "/api/webchat/v2/providers/{provider_id}/tokens",
            get(handlers::tokens::get_provider_token_settings)
                .put(handlers::tokens::update_provider_token_settings),
        )
        // Reduction-rule endpoints — once-per-user/per-project storage
        // backing `__get_reduction_rules__()` in the orchestrator. Mutating
        // routes invalidate the engine cache via the composer-wired hook
        // on `RebornServices`; the GET path is read-only and hits the
        // store every time so a fresh operator-authored rule surfaces in
        // the WebUI on the next refresh without a server restart.
        // 400-by-contract: a caller without an authenticated `project_id`
        // is rejected at the handler boundary, so the orchestrator cache
        // never sees rules filed under an empty bucket.
        .route(
            "/api/webchat/v2/tokens/reduction-rules",
            get(handlers::reduction_rules::list_reduction_rules)
                .put(handlers::reduction_rules::replace_reduction_rules),
        )
        .route(
            "/api/webchat/v2/tokens/reduction-rules/author",
            post(handlers::reduction_rules::author_reduction_rule),
        )
        // Phase 5.5 — Interceptor configuration routes.
        // GET and POST share `/api/webchat/v2/interceptor/config`.
        .route(
            WEBUI_V2_PATTERN_GET_INTERCEPTOR_CONFIG,
            get(handlers::get_interceptor_config).post(handlers::update_interceptor_config),
        )
        .route(WEBUI_V2_PATTERN_LIST_PREFIXES, get(handlers::list_prefixes))
        .route(
            WEBUI_V2_PATTERN_REGENERATE_PREFIX,
            post(handlers::regenerate_prefix),
        )
        // Phase 6 — Settings UI routes (10-tab editor).
        // Note: /api/settings/monty-vm/restart and /api/settings/monty-vm/status
        // must be mounted BEFORE /api/settings/monty-vm so axum's router resolves
        // the more specific paths first.
        .route(
            WEBUI_V2_PATTERN_SETTINGS_MONTY_VM_RESTART,
            post(handlers::post_settings_monty_vm_restart),
        )
        .route(
            WEBUI_V2_PATTERN_SETTINGS_MONTY_VM_STATUS,
            get(handlers::get_settings_monty_vm_status),
        )
        .route(
            WEBUI_V2_PATTERN_SETTINGS_SKILLS,
            get(handlers::get_settings_skills),
        )
        .route(
            WEBUI_V2_PATTERN_SETTINGS_TOOLS,
            get(handlers::get_settings_tools),
        )
        .route(
            WEBUI_V2_PATTERN_SETTINGS_EXTENSIONS,
            get(handlers::get_settings_extensions),
        )
        .route(
            WEBUI_V2_PATTERN_SETTINGS_ACTIONS,
            get(handlers::get_settings_actions),
        )
        .route(
            WEBUI_V2_PATTERN_SETTINGS_ORCHESTRATORS,
            get(handlers::get_settings_orchestrators),
        )
        .route(
            WEBUI_V2_PATTERN_SETTINGS_SCAFFOLDS,
            get(handlers::get_settings_scaffolds),
        )
        .route(
            WEBUI_V2_PATTERN_SETTINGS_RECIPES,
            get(handlers::get_settings_recipes),
        )
        .route(
            WEBUI_V2_PATTERN_SETTINGS_TOOL_SKILLS,
            get(handlers::get_settings_tool_skills),
        )
        .route(
            WEBUI_V2_PATTERN_SETTINGS_PYTHON_CODE,
            get(handlers::get_settings_python_code),
        )
        .route(
            WEBUI_V2_PATTERN_SETTINGS_EXTENSION_CATALOGUES,
            get(handlers::get_settings_extension_catalogues),
        )
        .route(
            WEBUI_V2_PATTERN_SETTINGS_COMPONENT_GRAPH,
            get(handlers::get_settings_component_graph),
        )
        .route(
            WEBUI_V2_PATTERN_SETTINGS_MONTY_VM,
            get(handlers::get_settings_monty_vm).put(handlers::put_settings_monty_vm),
        )
        .route(
            WEBUI_V2_PATTERN_SETTINGS_SECURITY,
            get(handlers::get_settings_security).put(handlers::put_settings_security),
        )
        .route(
            WEBUI_V2_PATTERN_CHAT_PREFERENCE,
            put(handlers::put_chat_preference),
        )
        // Phase 6 — intent inputs CRUD.
        .route(
            WEBUI_V2_PATTERN_SETTINGS_INTENT_INPUTS,
            get(handlers::list_intent_inputs).put(handlers::upsert_intent_input),
        )
        .route(
            WEBUI_V2_PATTERN_SETTINGS_INTENT_INPUTS_DELETE,
            delete(handlers::delete_intent_inputs),
        )
        // Phase P Step 10 — Docs settings tab.
        .route(WEBUI_V2_PATTERN_LIST_DOCUS, get(handlers::list_docus))
        .route(
            WEBUI_V2_PATTERN_GET_DOCUS,
            get(handlers::get_docus).put(handlers::update_docus),
        )
        // Pure-component approval submission.
        .route(
            WEBUI_V2_PATTERN_SUBMIT_PURE_COMPONENT_APPROVAL,
            post(handlers::submit_pure_component_approval),
        )
        // Phase V — Orchestrator MCP Server settings tab.
        // Sub-paths (/status, /start, /stop) MUST be mounted before the
        // base /mcp-server path so axum resolves them first.
        .route(
            WEBUI_V2_PATTERN_SETTINGS_MCP_SERVER_STATUS,
            get(handlers::get_settings_mcp_server_status),
        )
        .route(
            WEBUI_V2_PATTERN_SETTINGS_MCP_SERVER_START,
            post(handlers::post_settings_mcp_server_start),
        )
        .route(
            WEBUI_V2_PATTERN_SETTINGS_MCP_SERVER_STOP,
            post(handlers::post_settings_mcp_server_stop),
        )
        .route(
            WEBUI_V2_PATTERN_SETTINGS_MCP_SERVER,
            get(handlers::get_settings_mcp_server).put(handlers::put_settings_mcp_server),
        )
        // Config persistence (Agent + Networking tabs).
        // GET /api/settings/config must be mounted BEFORE PUT /api/settings/config/{key}
        // so axum resolves the exact path first.
        .route(
            WEBUI_V2_PATTERN_SETTINGS_CONFIG,
            get(handlers::get_settings_config),
        )
        .route(
            WEBUI_V2_PATTERN_SETTINGS_CONFIG_KEY,
            put(handlers::put_settings_config_key),
        )
        // Catalog component detail. Mounted last: it is the only
        // /api/settings/{a}/{b} wildcard, and every static two-segment
        // settings path above out-prioritises it in axum's matcher.
        .route(
            WEBUI_V2_PATTERN_SETTINGS_COMPONENT,
            get(handlers::get_settings_component),
        );
    if options.mount_llm_config_routes {
        router = router
            .route(
                WEBUI_V2_PATTERN_LIST_INSTANCE_TOOL_SETTINGS,
                get(handlers::list_instance_tool_settings),
            )
            .route(
                WEBUI_V2_PATTERN_UPDATE_INSTANCE_TOOL_SETTING,
                put(handlers::update_instance_tool_setting),
            )
            .route(
                WEBUI_V2_PATTERN_PREFIX_MODEL_DESIGNS,
                get(handlers::prefix_model_designs),
            )
            .route(
                WEBUI_V2_PATTERN_PREFIX_MODEL_SETUP_DRAFT,
                get(handlers::get_prefix_model_setup_draft)
                    .put(handlers::update_prefix_model_setup_draft),
            )
            .route(
                WEBUI_V2_PATTERN_PREFIX_MODEL_SPECIFICATIONS,
                post(handlers::capture_prefix_model),
            )
            .route(
                WEBUI_V2_PATTERN_PREFIX_MODEL_ARTIFACT_DETAIL,
                get(handlers::get_prefix_model_artifacts),
            )
            .route(
                WEBUI_V2_PATTERN_PREFIX_MODEL_ARTIFACTS,
                post(handlers::retain_prefix_model_artifacts)
                    .layer(axum::extract::DefaultBodyLimit::max(64 * 1024 * 1024)),
            )
            .route(
                WEBUI_V2_PATTERN_PREFIX_PAIR_CASES,
                get(handlers::get_prefix_pair_cases),
            )
            .route(
                WEBUI_V2_PATTERN_PREFIX_MODEL_SETUP_JOB,
                get(handlers::get_prefix_model_setup_job),
            )
            .route(
                WEBUI_V2_PATTERN_PREFIX_PAIR_JOB,
                get(handlers::get_prefix_pair_job).post(handlers::check_prefix_pair_cases),
            )
            .route(
                WEBUI_V2_PATTERN_PREFIX_PAIR_CONSTRUCTION,
                post(handlers::retain_prefix_pair_construction)
                    .layer(axum::extract::DefaultBodyLimit::max(1024 * 1024)),
            )
            .route(
                WEBUI_V2_PATTERN_PREFIX_PAIR_ACCEPTANCE,
                get(handlers::get_prefix_pair_acceptance),
            )
            .route(
                WEBUI_V2_PATTERN_RECONCILE_PREFIX_PAIR_ACCEPTANCE,
                post(handlers::reconcile_prefix_pair_acceptance),
            )
            .route(
                WEBUI_V2_PATTERN_PREPARE_PREFIX_PAIR_ACCEPTANCE,
                post(handlers::prepare_prefix_pair_acceptance),
            )
            .route(
                WEBUI_V2_PATTERN_APPROVE_PREFIX_PAIR_ACCEPTANCE,
                post(handlers::approve_prefix_pair_acceptance),
            )
            .route(
                WEBUI_V2_PATTERN_PREPARE_PREFIX_ACCEPTANCE,
                post(handlers::prepare_prefix_acceptance),
            )
            .route(
                WEBUI_V2_PATTERN_APPROVE_PREFIX_ACCEPTANCE,
                post(handlers::approve_prefix_acceptance),
            )
            .route(
                WEBUI_V2_PATTERN_ACTIVATE_PREFIX_ACCEPTANCE,
                post(handlers::activate_prefix_acceptance),
            )
            .route(
                WEBUI_V2_PATTERN_PREFIX_DESIGN_PROPOSALS,
                post(handlers::retain_prefix_design)
                    .layer(axum::extract::DefaultBodyLimit::max(1024 * 1024)),
            )
            .route(
                WEBUI_V2_PATTERN_PREFIX_SOURCES,
                get(handlers::list_prefix_sources)
                    .post(handlers::register_prefix_source)
                    .layer(axum::extract::DefaultBodyLimit::max(16 * 1024)),
            )
            .route(
                WEBUI_V2_PATTERN_PREFIX_GENERATIONS,
                get(handlers::list_prefix_generations)
                    .post(handlers::import_prefix_generation)
                    .layer(axum::extract::DefaultBodyLimit::max(64 * 1024 * 1024)),
            )
            .route(
                WEBUI_V2_PATTERN_PREFIX_JOB,
                get(handlers::get_prefix_job)
                    .post(handlers::measure_prefix)
                    .layer(axum::extract::DefaultBodyLimit::max(64 * 1024 * 1024)),
            )
            .route(
                WEBUI_V2_PATTERN_PREFIX_GENERATION,
                get(handlers::get_prefix_generation),
            )
            .route(
                WEBUI_V2_PATTERN_COMPONENT_DEPLOYMENT,
                post(handlers::prepare_component_deployment),
            )
            .route(
                WEBUI_V2_PATTERN_CATALOGUE_SOURCES,
                get(handlers::catalogue_sources),
            )
            .route(
                WEBUI_V2_PATTERN_CATALOGUE,
                get(handlers::catalogue_status)
                    .post(handlers::activate_catalogue)
                    .layer(axum::extract::DefaultBodyLimit::disable()),
            )
            .route(
                WEBUI_V2_PATTERN_RECONCILE_CATALOGUE,
                post(handlers::reconcile_catalogue),
            )
            .route(
                WEBUI_V2_PATTERN_POST_TURN_REVIEWS,
                get(handlers::list_post_turn_reviews),
            )
            .route(
                WEBUI_V2_PATTERN_POST_TURN_REVIEW,
                get(handlers::inspect_post_turn_review),
            )
            .route(
                WEBUI_V2_PATTERN_REVIEW_DISPOSITION,
                post(handlers::record_review_disposition),
            )
            .route(
                WEBUI_V2_PATTERN_RECONCILE_POST_TURN_REVIEW,
                post(handlers::reconcile_post_turn_review),
            )
            .route(
                crate::descriptors::WEBUI_V2_PATTERN_PREPARE_PURE_BEHAVIOR_PLAN,
                get(handlers::prepare_pure_behavior_plan),
            )
            .route(
                crate::descriptors::WEBUI_V2_PATTERN_SUBMIT_PURE_BEHAVIOR_PLAN,
                post(handlers::submit_pure_behavior_plan)
                    .layer(axum::extract::DefaultBodyLimit::disable()),
            )
            .route(
                crate::descriptors::WEBUI_V2_PATTERN_GET_PURE_BEHAVIOR_PLAN,
                get(handlers::get_pure_behavior_plan),
            )
            .route(
                crate::descriptors::WEBUI_V2_PATTERN_ADMIT_PURE_BEHAVIOR_PLAN_CASES,
                post(handlers::admit_pure_behavior_plan_cases),
            )
            .route(
                crate::descriptors::WEBUI_V2_PATTERN_SUBMIT_ORIGINAL_PURE_CASE,
                post(handlers::submit_original_pure_case)
                    .layer(axum::extract::DefaultBodyLimit::disable()),
            )
            .route(
                crate::descriptors::WEBUI_V2_PATTERN_GET_ORIGINAL_PURE_CASE,
                get(handlers::get_original_pure_case),
            )
            .route(
                WEBUI_V2_PATTERN_SUBMIT_COMPONENT_REVIEW,
                post(handlers::submit_component_review)
                    .layer(axum::extract::DefaultBodyLimit::disable()),
            )
            .route(
                WEBUI_V2_PATTERN_GET_COMPONENT_REVISION_HEAD,
                get(handlers::get_component_revision_head),
            )
            .route(
                WEBUI_V2_PATTERN_GET_COMPONENT_REVIEW_SUBMISSION,
                get(handlers::get_component_review_submission),
            )
            .route(
                crate::descriptors::WEBUI_V2_PATTERN_DECIDE_COMPONENT_REVIEW,
                post(handlers::decide_component_review)
                    .layer(axum::extract::DefaultBodyLimit::disable()),
            )
            .route(
                WEBUI_V2_PATTERN_PREPARE_ASSOCIATION_REVIEW,
                post(handlers::prepare_association_review),
            )
            .route(
                WEBUI_V2_PATTERN_APPROVE_ASSOCIATION,
                post(handlers::approve_association),
            )
            // `WEBUI_V2_PATTERN_GET_LLM_CONFIG == WEBUI_V2_PATTERN_UPSERT_LLM_PROVIDER`
            .route(
                crate::descriptors::WEBUI_V2_PATTERN_GET_LLM_MUTATION,
                get(handlers::get_llm_provider_mutation),
            )
            .route(
                crate::descriptors::WEBUI_V2_PATTERN_RECONCILE_LLM_MUTATION,
                post(handlers::reconcile_llm_provider_mutation),
            )
            // (`/llm/providers`); mount GET + POST in one `.route()`.
            .route(
                WEBUI_V2_PATTERN_GET_LLM_CONFIG,
                get(handlers::get_llm_config).post(handlers::upsert_llm_provider),
            )
            .route(
                WEBUI_V2_PATTERN_DELETE_LLM_PROVIDER,
                post(handlers::delete_llm_provider),
            )
            .route(
                WEBUI_V2_PATTERN_SET_ACTIVE_LLM,
                post(handlers::set_active_llm),
            )
            .route(
                WEBUI_V2_PATTERN_TEST_LLM_CONNECTION,
                post(handlers::test_llm_connection),
            )
            .route(
                WEBUI_V2_PATTERN_LIST_LLM_MODELS,
                post(handlers::list_llm_models),
            )
            .route(
                WEBUI_V2_PATTERN_START_NEARAI_LOGIN,
                post(handlers::start_nearai_login),
            )
            .route(
                WEBUI_V2_PATTERN_START_NEARAI_WALLET_LOGIN,
                post(handlers::start_nearai_wallet_login),
            )
            .route(
                WEBUI_V2_PATTERN_COMPLETE_NEARAI_WALLET_LOGIN,
                post(handlers::complete_nearai_wallet_login),
            )
            .route(
                WEBUI_V2_PATTERN_START_CODEX_LOGIN,
                post(handlers::start_codex_login),
            )
            .route(
                WEBUI_V2_PATTERN_CODEX_LOGIN_STATUS,
                get(handlers::codex_login_status),
            );
    }
    router.with_state(state)
}
