//! Host-owned route descriptors for the Reborn WebChat v2 surface.
//!
//! Host composition consumes [`webui_v2_routes`] and mounts the matching
//! handler from [`crate::handlers`] under each descriptor's pattern. The
//! descriptor is the contract: changing a route's policy here changes what
//! host composition enforces before the handler runs.

use brassclaw_host_api::ingress::{
    AllowedEffectPath, AuditTraceClass, BodyLimitPolicy, CorsPolicy, IngressAuthPolicy,
    IngressAuthScheme, IngressPolicy, IngressPolicyParts, IngressRouteDescriptor, ListenerClass,
    RateLimitPolicy, RateLimitScope, StreamingMode, WebSocketOriginPolicy,
};
use brassclaw_host_api::{IngressScopeSource, NetworkMethod};
use std::num::{NonZeroU32, NonZeroU64};

pub const WEBUI_V2_ROUTE_CREATE_THREAD: &str = "webui.v2.create_thread";
pub const WEBUI_V2_ROUTE_DELETE_THREAD: &str = "webui.v2.delete_thread";
pub const WEBUI_V2_ROUTE_SEND_MESSAGE: &str = "webui.v2.send_message";
pub const WEBUI_V2_ROUTE_LIST_THREADS: &str = "webui.v2.list_threads";
pub const WEBUI_V2_ROUTE_GET_TIMELINE: &str = "webui.v2.get_timeline";
pub const WEBUI_V2_ROUTE_STREAM_EVENTS: &str = "webui.v2.stream_events";
pub const WEBUI_V2_ROUTE_STREAM_EVENTS_WS: &str = "webui.v2.stream_events_ws";
pub const WEBUI_V2_ROUTE_CANCEL_RUN: &str = "webui.v2.cancel_run";
pub const WEBUI_V2_ROUTE_RESOLVE_GATE: &str = "webui.v2.resolve_gate";
pub const WEBUI_V2_ROUTE_LIST_AUTOMATIONS: &str = "webui.v2.list_automations";
pub const WEBUI_V2_ROUTE_LIST_CONNECTABLE_CHANNELS: &str = "webui.v2.list_connectable_channels";
pub const WEBUI_V2_ROUTE_LIST_EXTENSIONS: &str = "webui.v2.list_extensions";
pub const WEBUI_V2_ROUTE_LIST_EXTENSION_REGISTRY: &str = "webui.v2.list_extension_registry";
pub const WEBUI_V2_ROUTE_INSTALL_EXTENSION: &str = "webui.v2.install_extension";
pub const WEBUI_V2_ROUTE_ACTIVATE_EXTENSION: &str = "webui.v2.activate_extension";
pub const WEBUI_V2_ROUTE_REMOVE_EXTENSION: &str = "webui.v2.remove_extension";
pub const WEBUI_V2_ROUTE_GET_EXTENSION_SETUP: &str = "webui.v2.get_extension_setup";
pub const WEBUI_V2_ROUTE_SETUP_EXTENSION: &str = "webui.v2.setup_extension";
pub const WEBUI_V2_ROUTE_GET_LLM_CONFIG: &str = "webui.v2.get_llm_config";
pub const WEBUI_V2_ROUTE_GET_LLM_MUTATION: &str = "webui.v2.get_llm_mutation";
pub const WEBUI_V2_ROUTE_RECONCILE_LLM_MUTATION: &str = "webui.v2.reconcile_llm_mutation";
pub const WEBUI_V2_PATTERN_GET_LLM_MUTATION: &str = "/api/webchat/v2/llm/mutations/{mutation_id}";
pub const WEBUI_V2_PATTERN_RECONCILE_LLM_MUTATION: &str =
    "/api/webchat/v2/llm/mutations/{mutation_id}/reconcile";
pub const WEBUI_V2_ROUTE_UPSERT_LLM_PROVIDER: &str = "webui.v2.upsert_llm_provider";
pub const WEBUI_V2_ROUTE_DELETE_LLM_PROVIDER: &str = "webui.v2.delete_llm_provider";
pub const WEBUI_V2_ROUTE_SET_ACTIVE_LLM: &str = "webui.v2.set_active_llm";
pub const WEBUI_V2_ROUTE_TEST_LLM_CONNECTION: &str = "webui.v2.test_llm_connection";
pub const WEBUI_V2_ROUTE_LIST_LLM_MODELS: &str = "webui.v2.list_llm_models";
pub const WEBUI_V2_ROUTE_START_NEARAI_LOGIN: &str = "webui.v2.start_nearai_login";
pub const WEBUI_V2_ROUTE_START_NEARAI_WALLET_LOGIN: &str = "webui.v2.start_nearai_wallet_login";
pub const WEBUI_V2_ROUTE_COMPLETE_NEARAI_WALLET_LOGIN: &str =
    "webui.v2.complete_nearai_wallet_login";
pub const WEBUI_V2_ROUTE_START_CODEX_LOGIN: &str = "webui.v2.start_codex_login";
pub const WEBUI_V2_ROUTE_CODEX_LOGIN_STATUS: &str = "webui.v2.codex_login_status";
pub const WEBUI_V2_ROUTE_LIST_TOOLS: &str = "webui.v2.list_tools";
pub const WEBUI_V2_ROUTE_UPDATE_TOOL_PERMISSION: &str = "webui.v2.update_tool_permission";
pub const WEBUI_V2_ROUTE_LIST_INSTANCE_TOOL_SETTINGS: &str = "webui.v2.list_instance_tool_settings";
pub const WEBUI_V2_ROUTE_UPDATE_INSTANCE_TOOL_SETTING: &str =
    "webui.v2.update_instance_tool_setting";

// Automations CRUD routes.
pub const WEBUI_V2_ROUTE_CREATE_AUTOMATION: &str = "webui.v2.create_automation";
pub const WEBUI_V2_ROUTE_GET_AUTOMATION: &str = "webui.v2.get_automation";
pub const WEBUI_V2_ROUTE_UPDATE_AUTOMATION: &str = "webui.v2.update_automation";
pub const WEBUI_V2_ROUTE_SET_AUTOMATION_STATE: &str = "webui.v2.set_automation_state";
pub const WEBUI_V2_ROUTE_DELETE_AUTOMATION: &str = "webui.v2.delete_automation";
pub const WEBUI_V2_ROUTE_FIRE_AUTOMATION_NOW: &str = "webui.v2.fire_automation_now";
pub const WEBUI_V2_ROUTE_GET_AUTOMATION_RUNS: &str = "webui.v2.get_automation_run_history";

// Phase 7 — Recipe-Skill-Tool library. Each mutating route is a
// state-machine transition on a `MemoryDoc.metadata.validation_status`
// field; review endpoints that fail the agent's structured JSON
// extraction fall through to the LLM review mission registered at
// runtime startup.
pub const WEBUI_V2_ROUTE_LIST_RECIPES: &str = "webui.v2.list_recipes";
pub const WEBUI_V2_ROUTE_LIST_TOOL_SKILLS: &str = "webui.v2.list_tool_skills";
pub const WEBUI_V2_ROUTE_GET_RECIPE: &str = "webui.v2.get_recipe";
pub const WEBUI_V2_ROUTE_GET_TOOL_SKILL: &str = "webui.v2.get_tool_skill";
pub const WEBUI_V2_ROUTE_LIST_VALIDATION_QUEUE: &str = "webui.v2.list_validation_queue";
pub const WEBUI_V2_ROUTE_COUNT_VALIDATION_QUEUE: &str = "webui.v2.count_validation_queue";
pub const WEBUI_V2_ROUTE_RECORD_RECIPE_OUTCOME: &str = "webui.v2.record_recipe_outcome";

// Phase 3 (Step 3.5) — Generalized component validation routes for all ~20 class codes.
pub const WEBUI_V2_ROUTE_VALIDATE_COMPONENT: &str = "webui.v2.validate_component";
pub const WEBUI_V2_ROUTE_REJECT_COMPONENT: &str = "webui.v2.reject_component";
pub const WEBUI_V2_ROUTE_SEND_COMPONENT_TO_REVISION: &str = "webui.v2.send_component_to_revision";
pub const WEBUI_V2_ROUTE_RE_REVIEW_COMPONENT: &str = "webui.v2.re_review_component";
pub const WEBUI_V2_ROUTE_DELETE_COMPONENT: &str = "webui.v2.delete_component";
pub const WEBUI_V2_ROUTE_GET_COMPONENT_AUDIT_STATUS: &str = "webui.v2.get_component_audit_status";
pub const WEBUI_V2_ROUTE_CATALOGUE_SOURCES: &str = "webui.v2.catalogue_sources";
pub const WEBUI_V2_PATTERN_CATALOGUE_SOURCES: &str =
    "/api/webchat/v2/catalogue/{generation}/sources";
pub const WEBUI_V2_ROUTE_CATALOGUE_STATUS: &str = "webui.v2.catalogue_status";
pub const WEBUI_V2_ROUTE_RECONCILE_CATALOGUE: &str = "webui.v2.reconcile_catalogue";
pub const WEBUI_V2_PATTERN_RECONCILE_CATALOGUE: &str =
    "/api/webchat/v2/catalogue/{activation_id}/reconcile";
pub const WEBUI_V2_ROUTE_ACTIVATE_CATALOGUE: &str = "webui.v2.activate_catalogue";
pub const WEBUI_V2_ROUTE_PREPARE_COMPONENT_DEPLOYMENT: &str =
    "webui.v2.prepare_component_deployment";
pub const WEBUI_V2_PATTERN_COMPONENT_DEPLOYMENT: &str = "/api/webchat/v2/component-deployment";
pub const WEBUI_V2_PATTERN_CATALOGUE: &str = "/api/webchat/v2/catalogue";
pub const WEBUI_V2_ROUTE_PREPARE_ASSOCIATION_REVIEW: &str = "webui.v2.prepare_association_review";
pub const WEBUI_V2_ROUTE_APPROVE_ASSOCIATION: &str = "webui.v2.approve_association";
pub const WEBUI_V2_ROUTE_LIST_POST_TURN_REVIEWS: &str = "webui.v2.list_post_turn_reviews";
pub const WEBUI_V2_ROUTE_INSPECT_POST_TURN_REVIEW: &str = "webui.v2.inspect_post_turn_review";
pub const WEBUI_V2_ROUTE_RECONCILE_POST_TURN_REVIEW: &str = "webui.v2.reconcile_post_turn_review";
pub const WEBUI_V2_PATTERN_RECONCILE_POST_TURN_REVIEW: &str =
    "/api/webchat/v2/post-turn-reviews/{attempt_id}/reconcile";
pub const WEBUI_V2_ROUTE_RECORD_REVIEW_DISPOSITION: &str = "webui.v2.record_review_disposition";
pub const WEBUI_V2_PATTERN_POST_TURN_REVIEWS: &str = "/api/webchat/v2/post-turn-reviews";
pub const WEBUI_V2_PATTERN_POST_TURN_REVIEW: &str =
    "/api/webchat/v2/post-turn-reviews/{attempt_id}";
pub const WEBUI_V2_PATTERN_REVIEW_DISPOSITION: &str =
    "/api/webchat/v2/post-turn-reviews/{attempt_id}/dispositions";
pub const WEBUI_V2_ROUTE_GET_COMPONENT_REVISION_HEAD: &str = "webui.v2.get_component_revision_head";
pub const WEBUI_V2_PATTERN_GET_COMPONENT_REVISION_HEAD: &str =
    "/api/webchat/v2/component-revision-heads/{component_id}";
pub const WEBUI_V2_ROUTE_SUBMIT_COMPONENT_REVIEW: &str = "webui.v2.submit_component_review";
pub const WEBUI_V2_ROUTE_GET_COMPONENT_REVIEW_SUBMISSION: &str =
    "webui.v2.get_component_review_submission";
pub const WEBUI_V2_ROUTE_DECIDE_COMPONENT_REVIEW: &str = "webui.v2.decide_component_review";
pub const WEBUI_V2_PATTERN_DECIDE_COMPONENT_REVIEW: &str =
    "/api/webchat/v2/component-review-submissions/{submission_id}/decision";
pub const WEBUI_V2_PATTERN_SUBMIT_COMPONENT_REVIEW: &str =
    "/api/webchat/v2/component-review-submissions";
pub const WEBUI_V2_PATTERN_GET_COMPONENT_REVIEW_SUBMISSION: &str =
    "/api/webchat/v2/component-review-submissions/{submission_id}";
pub const WEBUI_V2_ROUTE_SUBMIT_ORIGINAL_PURE_CASE: &str = "webui.v2.submit_original_pure_case";
pub const WEBUI_V2_ROUTE_PREPARE_PURE_BEHAVIOR_PLAN: &str = "webui.v2.prepare_pure_behavior_plan";
pub const WEBUI_V2_PATTERN_PREPARE_PURE_BEHAVIOR_PLAN: &str =
    "/api/webchat/v2/component-review-submissions/{submission_id}/pure-behavior-source";
pub const WEBUI_V2_ROUTE_SUBMIT_PURE_BEHAVIOR_PLAN: &str = "webui.v2.submit_pure_behavior_plan";
pub const WEBUI_V2_PATTERN_SUBMIT_PURE_BEHAVIOR_PLAN: &str = "/api/webchat/v2/pure-behavior-plans";
pub const WEBUI_V2_ROUTE_GET_PURE_BEHAVIOR_PLAN: &str = "webui.v2.get_pure_behavior_plan";
pub const WEBUI_V2_PATTERN_GET_PURE_BEHAVIOR_PLAN: &str =
    "/api/webchat/v2/pure-behavior-plans/{plan_id}";
pub const WEBUI_V2_ROUTE_ADMIT_PURE_BEHAVIOR_PLAN_CASES: &str =
    "webui.v2.admit_pure_behavior_plan_cases";
pub const WEBUI_V2_PATTERN_ADMIT_PURE_BEHAVIOR_PLAN_CASES: &str =
    "/api/webchat/v2/pure-behavior-plans/{plan_id}/admit";
pub const WEBUI_V2_ROUTE_GET_ORIGINAL_PURE_CASE: &str = "webui.v2.get_original_pure_case";
pub const WEBUI_V2_PATTERN_SUBMIT_ORIGINAL_PURE_CASE: &str = "/api/webchat/v2/original-pure-cases";
pub const WEBUI_V2_PATTERN_GET_ORIGINAL_PURE_CASE: &str =
    "/api/webchat/v2/original-pure-cases/{case_id}";
pub const WEBUI_V2_PATTERN_PREPARE_ASSOCIATION_REVIEW: &str =
    "/api/webchat/v2/skills/{skill_id}/association-review";
pub const WEBUI_V2_PATTERN_APPROVE_ASSOCIATION: &str =
    "/api/webchat/v2/skills/{skill_id}/association-approval";

// Phase 5.5 — Interceptor configuration routes.
pub const WEBUI_V2_ROUTE_GET_INTERCEPTOR_CONFIG: &str = "webui.v2.get_interceptor_config";
pub const WEBUI_V2_ROUTE_UPDATE_INTERCEPTOR_CONFIG: &str = "webui.v2.update_interceptor_config";
pub const WEBUI_V2_ROUTE_PREFIX_MODEL_DESIGNS: &str = "webui.v2.prefix_model_designs";
pub const WEBUI_V2_ROUTE_GET_PREFIX_MODEL_SETUP_DRAFT: &str =
    "webui.v2.get_prefix_model_setup_draft";
pub const WEBUI_V2_ROUTE_UPDATE_PREFIX_MODEL_SETUP_DRAFT: &str =
    "webui.v2.update_prefix_model_setup_draft";
pub(crate) const WEBUI_V2_PATTERN_PREFIX_MODEL_SETUP_DRAFT: &str =
    "/api/webchat/v2/prefix-model-specifications/{specification}/setup-draft";
pub const WEBUI_V2_ROUTE_CAPTURE_PREFIX_MODEL: &str = "webui.v2.capture_prefix_model";
pub const WEBUI_V2_ROUTE_RETAIN_PREFIX_MODEL_ARTIFACTS: &str =
    "webui.v2.retain_prefix_model_artifacts";
pub const WEBUI_V2_PATTERN_PREFIX_MODEL_ARTIFACTS: &str = "/api/webchat/v2/prefix-model-artifacts";
pub const WEBUI_V2_ROUTE_GET_PREFIX_MODEL_ARTIFACTS: &str = "webui.v2.get_prefix_model_artifacts";
pub const WEBUI_V2_PATTERN_PREFIX_MODEL_ARTIFACT_DETAIL: &str =
    "/api/webchat/v2/prefix-model-artifacts/{specification}/{artifact_set}";
pub const WEBUI_V2_ROUTE_RETAIN_PREFIX_DESIGN: &str = "webui.v2.retain_prefix_design";
pub const WEBUI_V2_ROUTE_GET_PREFIX_PAIR_ACCEPTANCE: &str = "webui.v2.get_prefix_pair_acceptance";
pub const WEBUI_V2_ROUTE_RECONCILE_PREFIX_PAIR_ACCEPTANCE: &str =
    "webui.v2.reconcile_prefix_pair_acceptance";
pub const WEBUI_V2_ROUTE_PREPARE_PREFIX_PAIR_ACCEPTANCE: &str =
    "webui.v2.prepare_prefix_pair_acceptance";
pub const WEBUI_V2_PATTERN_PREFIX_PAIR_ACCEPTANCE: &str =
    "/api/webchat/v2/prefix-model-designs/proposals/{specification}/{proposal}/acceptance";
pub const WEBUI_V2_PATTERN_RECONCILE_PREFIX_PAIR_ACCEPTANCE: &str =
    "/api/webchat/v2/prefix-model-designs/pair-acceptance/reconcile";
pub const WEBUI_V2_PATTERN_PREPARE_PREFIX_PAIR_ACCEPTANCE: &str =
    "/api/webchat/v2/prefix-model-designs/pair-acceptance/review";
pub const WEBUI_V2_ROUTE_APPROVE_PREFIX_PAIR_ACCEPTANCE: &str =
    "webui.v2.approve_prefix_pair_acceptance";
pub const WEBUI_V2_PATTERN_APPROVE_PREFIX_PAIR_ACCEPTANCE: &str =
    "/api/webchat/v2/prefix-model-designs/pair-acceptance/approve";
pub const WEBUI_V2_ROUTE_PREPARE_PREFIX_ACCEPTANCE: &str = "webui.v2.prepare_prefix_acceptance";
pub const WEBUI_V2_ROUTE_APPROVE_PREFIX_ACCEPTANCE: &str = "webui.v2.approve_prefix_acceptance";
pub const WEBUI_V2_ROUTE_ACTIVATE_PREFIX_ACCEPTANCE: &str = "webui.v2.activate_prefix_acceptance";
pub const WEBUI_V2_PATTERN_PREPARE_PREFIX_ACCEPTANCE: &str =
    "/api/webchat/v2/prefix-model-designs/acceptance/review";
pub const WEBUI_V2_PATTERN_APPROVE_PREFIX_ACCEPTANCE: &str =
    "/api/webchat/v2/prefix-model-designs/acceptance/approve";
pub const WEBUI_V2_PATTERN_ACTIVATE_PREFIX_ACCEPTANCE: &str =
    "/api/webchat/v2/prefix-model-designs/acceptance/activate";
pub const WEBUI_V2_ROUTE_GET_PREFIX_PAIR_CASES: &str = "webui.v2.get_prefix_pair_cases";
pub const WEBUI_V2_PATTERN_PREFIX_PAIR_CASES: &str =
    "/api/webchat/v2/prefix-model-designs/proposals/{specification}/{proposal}/cases";
pub const WEBUI_V2_ROUTE_CHECK_PREFIX_PAIR_CASES: &str = "webui.v2.check_prefix_pair_cases";
pub const WEBUI_V2_ROUTE_GET_PREFIX_MODEL_SETUP_JOB: &str = "webui.v2.get_prefix_model_setup_job";
pub(crate) const WEBUI_V2_PATTERN_PREFIX_MODEL_SETUP_JOB: &str =
    "/api/webchat/v2/prefix-model-designs/{specification}/setups/{revision}/jobs/{job}";
pub const WEBUI_V2_ROUTE_GET_PREFIX_PAIR_JOB: &str = "webui.v2.get_prefix_pair_job";
pub const WEBUI_V2_PATTERN_PREFIX_PAIR_JOB: &str =
    "/api/webchat/v2/prefix-model-designs/proposals/{specification}/{proposal}/jobs/{job}";
pub const WEBUI_V2_ROUTE_RETAIN_PREFIX_PAIR_CONSTRUCTION: &str =
    "webui.v2.retain_prefix_pair_construction";
pub const WEBUI_V2_PATTERN_PREFIX_PAIR_CONSTRUCTION: &str =
    "/api/webchat/v2/prefix-model-designs/proposals";
pub(crate) const WEBUI_V2_PATTERN_PREFIX_MODEL_DESIGNS: &str =
    "/api/webchat/v2/prefix-model-designs";
pub(crate) const WEBUI_V2_PATTERN_PREFIX_MODEL_SPECIFICATIONS: &str =
    "/api/webchat/v2/prefix-model-specifications";
pub(crate) const WEBUI_V2_PATTERN_PREFIX_DESIGN_PROPOSALS: &str =
    "/api/webchat/v2/prefixes/{name}/design-proposals";
pub const WEBUI_V2_ROUTE_LIST_PREFIX_SOURCES: &str = "webui.v2.list_prefix_sources";
pub const WEBUI_V2_ROUTE_REGISTER_PREFIX_SOURCE: &str = "webui.v2.register_prefix_source";
pub(crate) const WEBUI_V2_PATTERN_PREFIX_SOURCES: &str = "/api/webchat/v2/prefixes/{name}/sources";
pub const WEBUI_V2_ROUTE_LIST_PREFIX_GENERATIONS: &str = "webui.v2.list_prefix_generations";
pub const WEBUI_V2_ROUTE_GET_PREFIX_GENERATION: &str = "webui.v2.get_prefix_generation";
pub const WEBUI_V2_ROUTE_GET_PREFIX_JOB: &str = "webui.v2.get_prefix_job";
pub const WEBUI_V2_ROUTE_MEASURE_PREFIX: &str = "webui.v2.measure_prefix";
pub(crate) const WEBUI_V2_PATTERN_PREFIX_JOB: &str = "/api/webchat/v2/prefixes/{name}/jobs/{job}";
pub const WEBUI_V2_ROUTE_IMPORT_PREFIX_GENERATION: &str = "webui.v2.import_prefix_generation";
pub(crate) const WEBUI_V2_PATTERN_PREFIX_GENERATIONS: &str =
    "/api/webchat/v2/prefixes/{name}/generations";
pub(crate) const WEBUI_V2_PATTERN_PREFIX_GENERATION: &str =
    "/api/webchat/v2/prefixes/{name}/generations/{generation}";
pub const WEBUI_V2_ROUTE_LIST_PREFIXES: &str = "webui.v2.list_prefixes";
pub const WEBUI_V2_ROUTE_REGENERATE_PREFIX: &str = "webui.v2.regenerate_prefix";
// Automation sub-resource URL patterns.
// Note: WEBUI_V2_PATTERN_LIST_AUTOMATIONS ("/api/webchat/v2/automations") is reused for GET + POST.
pub(crate) const WEBUI_V2_PATTERN_AUTOMATION_ID: &str =
    "/api/webchat/v2/automations/{automation_id}";
pub(crate) const WEBUI_V2_PATTERN_AUTOMATION_STATE: &str =
    "/api/webchat/v2/automations/{automation_id}/state";
pub(crate) const WEBUI_V2_PATTERN_AUTOMATION_FIRE: &str =
    "/api/webchat/v2/automations/{automation_id}/fire";
pub(crate) const WEBUI_V2_PATTERN_AUTOMATION_RUNS: &str =
    "/api/webchat/v2/automations/{automation_id}/runs";

pub(crate) const WEBUI_V2_PATTERN_GET_INTERCEPTOR_CONFIG: &str =
    "/api/webchat/v2/interceptor/config";
pub(crate) const WEBUI_V2_PATTERN_LIST_PREFIXES: &str = "/api/webchat/v2/prefixes";
pub(crate) const WEBUI_V2_PATTERN_REGENERATE_PREFIX: &str =
    "/api/webchat/v2/prefixes/{name}/regenerate";

// Phase 6 — Settings UI routes (10-tab editor).
pub const WEBUI_V2_ROUTE_GET_SETTINGS_SKILLS: &str = "webui.v2.get_settings_skills";
pub const WEBUI_V2_ROUTE_GET_SETTINGS_TOOLS: &str = "webui.v2.get_settings_tools";
pub const WEBUI_V2_ROUTE_GET_SETTINGS_EXTENSIONS: &str = "webui.v2.get_settings_extensions";
pub const WEBUI_V2_ROUTE_GET_SETTINGS_ACTIONS: &str = "webui.v2.get_settings_actions";
pub const WEBUI_V2_ROUTE_GET_SETTINGS_ORCHESTRATORS: &str = "webui.v2.get_settings_orchestrators";
pub const WEBUI_V2_ROUTE_GET_SETTINGS_SCAFFOLDS: &str = "webui.v2.get_settings_scaffolds";
pub const WEBUI_V2_ROUTE_GET_SETTINGS_RECIPES: &str = "webui.v2.get_settings_recipes";
pub const WEBUI_V2_ROUTE_GET_SETTINGS_TOOL_SKILLS: &str = "webui.v2.get_settings_tool_skills";
pub const WEBUI_V2_ROUTE_GET_SETTINGS_PYTHON_CODE: &str = "webui.v2.get_settings_python_code";
pub const WEBUI_V2_ROUTE_GET_SETTINGS_EXTENSION_CATALOGUES: &str =
    "webui.v2.get_settings_extension_catalogues";
pub const WEBUI_V2_ROUTE_GET_SETTINGS_COMPONENT: &str = "webui.v2.get_settings_component";
pub const WEBUI_V2_ROUTE_GET_SETTINGS_COMPONENT_GRAPH: &str =
    "webui.v2.get_settings_component_graph";
pub const WEBUI_V2_ROUTE_GET_SETTINGS_MONTY_VM: &str = "webui.v2.get_settings_monty_vm";
pub const WEBUI_V2_ROUTE_PUT_SETTINGS_MONTY_VM: &str = "webui.v2.put_settings_monty_vm";
pub const WEBUI_V2_ROUTE_POST_SETTINGS_MONTY_VM_RESTART: &str =
    "webui.v2.post_settings_monty_vm_restart";
pub const WEBUI_V2_ROUTE_GET_SETTINGS_MONTY_VM_STATUS: &str =
    "webui.v2.get_settings_monty_vm_status";
pub const WEBUI_V2_ROUTE_GET_SETTINGS_SECURITY: &str = "webui.v2.get_settings_security";
pub const WEBUI_V2_ROUTE_PUT_SETTINGS_SECURITY: &str = "webui.v2.put_settings_security";
pub const WEBUI_V2_ROUTE_PUT_CHAT_PREFERENCE: &str = "webui.v2.put_chat_preference";
pub const WEBUI_V2_ROUTE_LIST_INTENT_INPUTS: &str = "webui.v2.list_intent_inputs";
pub const WEBUI_V2_ROUTE_UPSERT_INTENT_INPUT: &str = "webui.v2.upsert_intent_input";
pub const WEBUI_V2_ROUTE_DELETE_INTENT_INPUTS: &str = "webui.v2.delete_intent_inputs";

pub(crate) const WEBUI_V2_PATTERN_SETTINGS_SKILLS: &str = "/api/settings/skills";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_TOOLS: &str = "/api/settings/tools";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_EXTENSIONS: &str = "/api/settings/extensions";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_ACTIONS: &str = "/api/settings/actions";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_ORCHESTRATORS: &str = "/api/settings/orchestrators";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_SCAFFOLDS: &str = "/api/settings/scaffolds";
pub const WEBUI_V2_PATTERN_SETTINGS_RECIPES: &str = "/api/settings/recipes";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_TOOL_SKILLS: &str = "/api/settings/tool-skills";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_PYTHON_CODE: &str = "/api/settings/python-code";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_EXTENSION_CATALOGUES: &str =
    "/api/settings/extension-catalogues";
/// Cross-reference graph of the whole catalog. One path segment, so it does
/// not collide with the two-segment component-detail wildcard below.
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_COMPONENT_GRAPH: &str = "/api/settings/component-graph";
/// Detail read for one catalog component. The static settings patterns above
/// take routing precedence over this two-segment wildcard, so `monty-vm/status`
/// and friends keep resolving to their own handlers.
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_COMPONENT: &str = "/api/settings/{component_type}/{id}";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_MONTY_VM: &str = "/api/settings/monty-vm";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_MONTY_VM_RESTART: &str =
    "/api/settings/monty-vm/restart";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_MONTY_VM_STATUS: &str = "/api/settings/monty-vm/status";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_SECURITY: &str = "/api/settings/security";
pub(crate) const WEBUI_V2_PATTERN_CHAT_PREFERENCE: &str = "/api/chat/preferences/{key}";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_INTENT_INPUTS: &str = "/api/settings/intent-inputs";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_INTENT_INPUTS_DELETE: &str =
    "/api/settings/intent-inputs/{class_code}/{component_id}";

// Phase V — Orchestrator MCP Server settings tab.
pub const WEBUI_V2_ROUTE_GET_SETTINGS_MCP_SERVER: &str = "webui.v2.get_settings_mcp_server";
pub const WEBUI_V2_ROUTE_PUT_SETTINGS_MCP_SERVER: &str = "webui.v2.put_settings_mcp_server";
pub const WEBUI_V2_ROUTE_GET_SETTINGS_MCP_SERVER_STATUS: &str =
    "webui.v2.get_settings_mcp_server_status";
pub const WEBUI_V2_ROUTE_POST_SETTINGS_MCP_SERVER_START: &str =
    "webui.v2.post_settings_mcp_server_start";
pub const WEBUI_V2_ROUTE_POST_SETTINGS_MCP_SERVER_STOP: &str =
    "webui.v2.post_settings_mcp_server_stop";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_MCP_SERVER: &str = "/api/settings/mcp-server";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_MCP_SERVER_STATUS: &str =
    "/api/settings/mcp-server/status";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_MCP_SERVER_START: &str =
    "/api/settings/mcp-server/start";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_MCP_SERVER_STOP: &str = "/api/settings/mcp-server/stop";

// Agent + Networking config persistence.
pub const WEBUI_V2_ROUTE_GET_SETTINGS_CONFIG: &str = "webui.v2.get_settings_config";
pub const WEBUI_V2_ROUTE_PUT_SETTINGS_CONFIG_KEY: &str = "webui.v2.put_settings_config_key";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_CONFIG: &str = "/api/settings/config";
pub(crate) const WEBUI_V2_PATTERN_SETTINGS_CONFIG_KEY: &str = "/api/settings/config/{key}";

// Phase P Step 10 — Docs settings tab.
pub const WEBUI_V2_ROUTE_LIST_DOCUS: &str = "webui.v2.list_docus";
pub const WEBUI_V2_ROUTE_GET_DOCUS: &str = "webui.v2.get_docus";
pub const WEBUI_V2_ROUTE_UPDATE_DOCUS: &str = "webui.v2.update_docus";
pub(crate) const WEBUI_V2_PATTERN_LIST_DOCUS: &str = "/api/webchat/v2/docus";
pub(crate) const WEBUI_V2_PATTERN_GET_DOCUS: &str = "/api/webchat/v2/docus/{id}";

// Pure-component approval submission.
pub const WEBUI_V2_ROUTE_SUBMIT_PURE_COMPONENT_APPROVAL: &str =
    "webui.v2.submit_pure_component_approval";
pub(crate) const WEBUI_V2_PATTERN_SUBMIT_PURE_COMPONENT_APPROVAL: &str =
    "/api/webchat/v2/pure-component-approvals";

pub(crate) const WEBUI_V2_PATTERN_CREATE_THREAD: &str = "/api/webchat/v2/threads";
pub(crate) const WEBUI_V2_PATTERN_LIST_THREADS: &str = "/api/webchat/v2/threads";
pub(crate) const WEBUI_V2_PATTERN_DELETE_THREAD: &str = "/api/webchat/v2/threads/{thread_id}";
pub(crate) const WEBUI_V2_PATTERN_SEND_MESSAGE: &str =
    "/api/webchat/v2/threads/{thread_id}/messages";
pub(crate) const WEBUI_V2_PATTERN_GET_TIMELINE: &str =
    "/api/webchat/v2/threads/{thread_id}/timeline";
pub(crate) const WEBUI_V2_PATTERN_STREAM_EVENTS: &str =
    "/api/webchat/v2/threads/{thread_id}/events";
pub(crate) const WEBUI_V2_PATTERN_STREAM_EVENTS_WS: &str = "/api/webchat/v2/threads/{thread_id}/ws";
pub(crate) const WEBUI_V2_PATTERN_CANCEL_RUN: &str =
    "/api/webchat/v2/threads/{thread_id}/runs/{run_id}/cancel";
pub(crate) const WEBUI_V2_PATTERN_RESOLVE_GATE: &str =
    "/api/webchat/v2/threads/{thread_id}/runs/{run_id}/gates/{gate_ref}/resolve";
pub(crate) const WEBUI_V2_PATTERN_LIST_AUTOMATIONS: &str = "/api/webchat/v2/automations";
pub(crate) const WEBUI_V2_PATTERN_LIST_CONNECTABLE_CHANNELS: &str =
    "/api/webchat/v2/channels/connectable";
pub(crate) const WEBUI_V2_PATTERN_LIST_EXTENSIONS: &str = "/api/webchat/v2/extensions";
pub(crate) const WEBUI_V2_PATTERN_LIST_EXTENSION_REGISTRY: &str =
    "/api/webchat/v2/extensions/registry";
pub(crate) const WEBUI_V2_PATTERN_INSTALL_EXTENSION: &str = "/api/webchat/v2/extensions/install";
pub(crate) const WEBUI_V2_PATTERN_ACTIVATE_EXTENSION: &str =
    "/api/webchat/v2/extensions/{package_id}/activate";
pub(crate) const WEBUI_V2_PATTERN_REMOVE_EXTENSION: &str =
    "/api/webchat/v2/extensions/{package_id}/remove";
pub(crate) const WEBUI_V2_PATTERN_SETUP_EXTENSION: &str =
    "/api/webchat/v2/extensions/{package_id}/setup";
pub(crate) const WEBUI_V2_PATTERN_GET_LLM_CONFIG: &str = "/api/webchat/v2/llm/providers";
pub(crate) const WEBUI_V2_PATTERN_UPSERT_LLM_PROVIDER: &str = "/api/webchat/v2/llm/providers";
pub(crate) const WEBUI_V2_PATTERN_DELETE_LLM_PROVIDER: &str =
    "/api/webchat/v2/llm/providers/{provider_id}/delete";
pub(crate) const WEBUI_V2_PATTERN_SET_ACTIVE_LLM: &str = "/api/webchat/v2/llm/active";
pub(crate) const WEBUI_V2_PATTERN_TEST_LLM_CONNECTION: &str = "/api/webchat/v2/llm/test-connection";
pub(crate) const WEBUI_V2_PATTERN_LIST_LLM_MODELS: &str = "/api/webchat/v2/llm/list-models";
pub(crate) const WEBUI_V2_PATTERN_START_NEARAI_LOGIN: &str = "/api/webchat/v2/llm/nearai/login";
pub(crate) const WEBUI_V2_PATTERN_START_NEARAI_WALLET_LOGIN: &str =
    "/api/webchat/v2/llm/nearai/wallet/start";
pub(crate) const WEBUI_V2_PATTERN_COMPLETE_NEARAI_WALLET_LOGIN: &str =
    "/api/webchat/v2/llm/nearai/wallet";
pub(crate) const WEBUI_V2_PATTERN_START_CODEX_LOGIN: &str = "/api/webchat/v2/llm/codex/login";
pub const WEBUI_V2_PATTERN_CODEX_LOGIN_STATUS: &str =
    "/api/webchat/v2/llm/codex/login/{mutation_id}";
pub(crate) const WEBUI_V2_PATTERN_LIST_TOOLS: &str = "/api/webchat/v2/tools";
pub const WEBUI_V2_PATTERN_LIST_INSTANCE_TOOL_SETTINGS: &str = "/api/settings/tool-policies";
pub const WEBUI_V2_PATTERN_UPDATE_INSTANCE_TOOL_SETTING: &str =
    "/api/settings/tool-policies/{tool_id}";
pub(crate) const WEBUI_V2_PATTERN_UPDATE_TOOL_PERMISSION: &str =
    "/api/webchat/v2/tools/{capability_id}/permission";

// Phase 7 — Recipe-Skill-Tool learning pipeline.
//
// The Recipe Library is the agent's persistent cookbook; the validation
// queue surfaces post-extraction rows that need an operator review pass,
// and the outcome endpoint feeds back into the engine `MetricRecorder`
// for Wilson lower-bound + tier reclassifications.
pub(crate) const WEBUI_V2_PATTERN_LIST_RECIPES: &str = "/api/webchat/v2/recipes";
pub(crate) const WEBUI_V2_PATTERN_LIST_TOOL_SKILLS: &str = "/api/webchat/v2/tool-skills";
pub(crate) const WEBUI_V2_PATTERN_GET_RECIPE: &str =
    "/api/webchat/v2/recipes/{project_id}/{recipe_id}";
pub(crate) const WEBUI_V2_PATTERN_GET_TOOL_SKILL: &str =
    "/api/webchat/v2/tool-skills/{project_id}/{skill_id}";
pub(crate) const WEBUI_V2_PATTERN_RECORD_RECIPE_OUTCOME: &str =
    "/api/webchat/v2/recipes/{project_id}/{recipe_id}/outcomes";
pub(crate) const WEBUI_V2_PATTERN_VALIDATION_QUEUE: &str = "/api/webchat/v2/validation-queue";
pub(crate) const WEBUI_V2_PATTERN_VALIDATION_QUEUE_COUNT: &str =
    "/api/webchat/v2/validation-queue/count";

// Generalized component routes — `{class_code}` is the integer class code
// (e.g. 0=Tool, 1=Skill/Rusty, 21=Recipe).
pub(crate) const WEBUI_V2_PATTERN_VALIDATE_COMPONENT: &str =
    "/api/webchat/v2/components/{class_code}/{component_id}/validate";
pub(crate) const WEBUI_V2_PATTERN_REJECT_COMPONENT: &str =
    "/api/webchat/v2/components/{class_code}/{component_id}/reject";
pub(crate) const WEBUI_V2_PATTERN_SEND_COMPONENT_TO_REVISION: &str =
    "/api/webchat/v2/components/{class_code}/{component_id}/send-to-revision";
pub(crate) const WEBUI_V2_PATTERN_RE_REVIEW_COMPONENT: &str =
    "/api/webchat/v2/components/{class_code}/{component_id}/re-review";
pub(crate) const WEBUI_V2_PATTERN_DELETE_COMPONENT: &str =
    "/api/webchat/v2/components/{class_code}/{component_id}";
pub(crate) const WEBUI_V2_PATTERN_GET_COMPONENT_AUDIT_STATUS: &str =
    "/api/webchat/v2/components/{class_code}/{component_id}/audit-status";

/// Return the canonical [`IngressRouteDescriptor`] set for the WebChat v2
/// beta route surface.
///
/// Host composition calls this once at startup, validates the descriptors
/// against its own mount table, and refuses to bind any route whose policy
/// the host cannot enforce.
pub fn webui_v2_routes() -> Vec<IngressRouteDescriptor> {
    vec![
        create_thread_descriptor(),
        delete_thread_descriptor(),
        send_message_descriptor(),
        list_threads_descriptor(),
        get_timeline_descriptor(),
        stream_events_descriptor(),
        stream_events_ws_descriptor(),
        cancel_run_descriptor(),
        resolve_gate_descriptor(),
        list_automations_descriptor(),
        list_connectable_channels_descriptor(),
        list_extensions_descriptor(),
        list_extension_registry_descriptor(),
        install_extension_descriptor(),
        activate_extension_descriptor(),
        remove_extension_descriptor(),
        get_extension_setup_descriptor(),
        setup_extension_descriptor(),
        get_llm_config_descriptor(),
        descriptor(
            WEBUI_V2_ROUTE_GET_LLM_MUTATION,
            NetworkMethod::Get,
            WEBUI_V2_PATTERN_GET_LLM_MUTATION,
            read_policy(
                read_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProjectionOnly,
                StreamingMode::None,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_RECONCILE_LLM_MUTATION,
            NetworkMethod::Post,
            WEBUI_V2_PATTERN_RECONCILE_LLM_MUTATION,
            mutation_policy(
                BodyLimitPolicy::NoBody,
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProductWorkflow,
            ),
        ),
        upsert_llm_provider_descriptor(),
        delete_llm_provider_descriptor(),
        set_active_llm_descriptor(),
        test_llm_connection_descriptor(),
        list_llm_models_descriptor(),
        start_nearai_login_descriptor(),
        start_nearai_wallet_login_descriptor(),
        complete_nearai_wallet_login_descriptor(),
        start_codex_login_descriptor(),
        descriptor(
            WEBUI_V2_ROUTE_CODEX_LOGIN_STATUS,
            NetworkMethod::Get,
            WEBUI_V2_PATTERN_CODEX_LOGIN_STATUS,
            read_policy(
                read_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProjectionOnly,
                StreamingMode::None,
            ),
        ),
        list_tools_descriptor(),
        update_tool_permission_descriptor(),
        descriptor(
            WEBUI_V2_ROUTE_LIST_INSTANCE_TOOL_SETTINGS,
            NetworkMethod::Get,
            WEBUI_V2_PATTERN_LIST_INSTANCE_TOOL_SETTINGS,
            read_policy(
                read_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProjectionOnly,
                StreamingMode::None,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_UPDATE_INSTANCE_TOOL_SETTING,
            NetworkMethod::Put,
            WEBUI_V2_PATTERN_UPDATE_INSTANCE_TOOL_SETTING,
            mutation_policy(
                body_limit_kib(4),
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProductWorkflow,
            ),
        ),
        list_recipes_descriptor(),
        list_tool_skills_descriptor(),
        get_recipe_descriptor(),
        get_tool_skill_descriptor(),
        list_validation_queue_descriptor(),
        count_validation_queue_descriptor(),
        record_recipe_outcome_descriptor(),
        // Phase 3 (Step 3.5) — generalized component validation routes.
        validate_component_descriptor(),
        descriptor(
            WEBUI_V2_ROUTE_CATALOGUE_SOURCES,
            NetworkMethod::Get,
            WEBUI_V2_PATTERN_CATALOGUE_SOURCES,
            read_policy(
                read_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProjectionOnly,
                StreamingMode::None,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_CATALOGUE_STATUS,
            NetworkMethod::Get,
            WEBUI_V2_PATTERN_CATALOGUE,
            read_policy(
                read_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProjectionOnly,
                StreamingMode::None,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_RECONCILE_CATALOGUE,
            NetworkMethod::Post,
            WEBUI_V2_PATTERN_RECONCILE_CATALOGUE,
            mutation_policy(
                BodyLimitPolicy::NoBody,
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProductWorkflow,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_ACTIVATE_CATALOGUE,
            NetworkMethod::Post,
            WEBUI_V2_PATTERN_CATALOGUE,
            mutation_policy(
                BodyLimitPolicy::ComponentPreparation,
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProductWorkflow,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_PREPARE_COMPONENT_DEPLOYMENT,
            NetworkMethod::Post,
            WEBUI_V2_PATTERN_COMPONENT_DEPLOYMENT,
            mutation_policy(
                BodyLimitPolicy::ComponentPreparation,
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProjectionOnly,
            ),
        ),
        association_review_descriptor(),
        association_approval_descriptor(),
        list_post_turn_reviews_descriptor(),
        inspect_post_turn_review_descriptor(),
        record_review_disposition_descriptor(),
        reconcile_post_turn_review_descriptor(),
        submit_component_review_descriptor(),
        submit_original_pure_case_descriptor(),
        get_original_pure_case_descriptor(),
        prepare_pure_behavior_plan_descriptor(),
        submit_pure_behavior_plan_descriptor(),
        get_pure_behavior_plan_descriptor(),
        admit_pure_behavior_plan_cases_descriptor(),
        get_component_review_submission_descriptor(),
        decide_component_review_descriptor(),
        get_component_revision_head_descriptor(),
        reject_component_descriptor(),
        send_component_to_revision_descriptor(),
        re_review_component_descriptor(),
        delete_component_descriptor(),
        get_component_audit_status_descriptor(),
        // Phase 5.5 — Interceptor configuration routes.
        get_interceptor_config_descriptor(),
        update_interceptor_config_descriptor(),
        descriptor(
            WEBUI_V2_ROUTE_LIST_PREFIX_GENERATIONS,
            NetworkMethod::Get,
            WEBUI_V2_PATTERN_PREFIX_GENERATIONS,
            read_policy(
                read_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProjectionOnly,
                StreamingMode::None,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_GET_PREFIX_GENERATION,
            NetworkMethod::Get,
            WEBUI_V2_PATTERN_PREFIX_GENERATION,
            read_policy(
                read_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProjectionOnly,
                StreamingMode::None,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_GET_PREFIX_JOB,
            NetworkMethod::Get,
            WEBUI_V2_PATTERN_PREFIX_JOB,
            read_policy(
                read_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProjectionOnly,
                StreamingMode::None,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_IMPORT_PREFIX_GENERATION,
            NetworkMethod::Post,
            WEBUI_V2_PATTERN_PREFIX_GENERATIONS,
            mutation_policy(
                body_limit_kib(64 * 1024),
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProductWorkflow,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_MEASURE_PREFIX,
            NetworkMethod::Post,
            WEBUI_V2_PATTERN_PREFIX_JOB,
            mutation_policy(
                body_limit_kib(64 * 1024),
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProductWorkflow,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_LIST_PREFIX_SOURCES,
            NetworkMethod::Get,
            WEBUI_V2_PATTERN_PREFIX_SOURCES,
            read_policy(
                read_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProjectionOnly,
                StreamingMode::None,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_REGISTER_PREFIX_SOURCE,
            NetworkMethod::Post,
            WEBUI_V2_PATTERN_PREFIX_SOURCES,
            mutation_policy(
                body_limit_kib(16),
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProductWorkflow,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_PREFIX_MODEL_DESIGNS,
            NetworkMethod::Get,
            WEBUI_V2_PATTERN_PREFIX_MODEL_DESIGNS,
            read_policy(
                read_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProjectionOnly,
                StreamingMode::None,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_GET_PREFIX_MODEL_ARTIFACTS,
            NetworkMethod::Get,
            WEBUI_V2_PATTERN_PREFIX_MODEL_ARTIFACT_DETAIL,
            read_policy(
                read_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProjectionOnly,
                StreamingMode::None,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_RETAIN_PREFIX_MODEL_ARTIFACTS,
            NetworkMethod::Post,
            WEBUI_V2_PATTERN_PREFIX_MODEL_ARTIFACTS,
            mutation_policy(
                body_limit_kib(64 * 1024),
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProductWorkflow,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_GET_PREFIX_MODEL_SETUP_DRAFT,
            NetworkMethod::Get,
            WEBUI_V2_PATTERN_PREFIX_MODEL_SETUP_DRAFT,
            read_policy(
                read_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProjectionOnly,
                StreamingMode::None,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_UPDATE_PREFIX_MODEL_SETUP_DRAFT,
            NetworkMethod::Put,
            WEBUI_V2_PATTERN_PREFIX_MODEL_SETUP_DRAFT,
            mutation_policy(
                body_limit_kib(16),
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProductWorkflow,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_CAPTURE_PREFIX_MODEL,
            NetworkMethod::Post,
            WEBUI_V2_PATTERN_PREFIX_MODEL_SPECIFICATIONS,
            mutation_policy(
                body_limit_kib(16),
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProductWorkflow,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_GET_PREFIX_PAIR_CASES,
            NetworkMethod::Get,
            WEBUI_V2_PATTERN_PREFIX_PAIR_CASES,
            read_policy(
                read_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProjectionOnly,
                StreamingMode::None,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_RETAIN_PREFIX_PAIR_CONSTRUCTION,
            NetworkMethod::Post,
            WEBUI_V2_PATTERN_PREFIX_PAIR_CONSTRUCTION,
            mutation_policy(
                body_limit_kib(1024),
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProductWorkflow,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_GET_PREFIX_PAIR_ACCEPTANCE,
            NetworkMethod::Get,
            WEBUI_V2_PATTERN_PREFIX_PAIR_ACCEPTANCE,
            read_policy(
                read_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProjectionOnly,
                StreamingMode::None,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_RECONCILE_PREFIX_PAIR_ACCEPTANCE,
            NetworkMethod::Post,
            WEBUI_V2_PATTERN_RECONCILE_PREFIX_PAIR_ACCEPTANCE,
            mutation_policy(
                body_limit_kib(64),
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProductWorkflow,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_PREPARE_PREFIX_PAIR_ACCEPTANCE,
            NetworkMethod::Post,
            WEBUI_V2_PATTERN_PREPARE_PREFIX_PAIR_ACCEPTANCE,
            mutation_policy(
                body_limit_kib(4),
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProductWorkflow,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_APPROVE_PREFIX_PAIR_ACCEPTANCE,
            NetworkMethod::Post,
            WEBUI_V2_PATTERN_APPROVE_PREFIX_PAIR_ACCEPTANCE,
            mutation_policy(
                body_limit_kib(64),
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProductWorkflow,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_PREPARE_PREFIX_ACCEPTANCE,
            NetworkMethod::Post,
            WEBUI_V2_PATTERN_PREPARE_PREFIX_ACCEPTANCE,
            mutation_policy(
                body_limit_kib(4),
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProductWorkflow,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_APPROVE_PREFIX_ACCEPTANCE,
            NetworkMethod::Post,
            WEBUI_V2_PATTERN_APPROVE_PREFIX_ACCEPTANCE,
            mutation_policy(
                body_limit_kib(64),
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProductWorkflow,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_ACTIVATE_PREFIX_ACCEPTANCE,
            NetworkMethod::Post,
            WEBUI_V2_PATTERN_ACTIVATE_PREFIX_ACCEPTANCE,
            mutation_policy(
                body_limit_kib(4),
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProductWorkflow,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_CHECK_PREFIX_PAIR_CASES,
            NetworkMethod::Post,
            WEBUI_V2_PATTERN_PREFIX_PAIR_JOB,
            mutation_policy(
                BodyLimitPolicy::NoBody,
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProductWorkflow,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_GET_PREFIX_MODEL_SETUP_JOB,
            NetworkMethod::Get,
            WEBUI_V2_PATTERN_PREFIX_MODEL_SETUP_JOB,
            read_policy(
                read_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProjectionOnly,
                StreamingMode::None,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_GET_PREFIX_PAIR_JOB,
            NetworkMethod::Get,
            WEBUI_V2_PATTERN_PREFIX_PAIR_JOB,
            read_policy(
                read_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProjectionOnly,
                StreamingMode::None,
            ),
        ),
        descriptor(
            WEBUI_V2_ROUTE_RETAIN_PREFIX_DESIGN,
            NetworkMethod::Post,
            WEBUI_V2_PATTERN_PREFIX_DESIGN_PROPOSALS,
            mutation_policy(
                body_limit_kib(1024),
                mutation_rate_limit(),
                AuditTraceClass::UserAction,
                AllowedEffectPath::ProductWorkflow,
            ),
        ),
        list_prefixes_descriptor(),
        regenerate_prefix_descriptor(),
        // Phase 6 — Settings UI routes (10-tab editor).
        get_settings_skills_descriptor(),
        get_settings_tools_descriptor(),
        get_settings_extensions_descriptor(),
        get_settings_actions_descriptor(),
        get_settings_orchestrators_descriptor(),
        get_settings_scaffolds_descriptor(),
        get_settings_recipes_descriptor(),
        get_settings_tool_skills_descriptor(),
        get_settings_python_code_descriptor(),
        get_settings_extension_catalogues_descriptor(),
        get_settings_component_descriptor(),
        get_settings_component_graph_descriptor(),
        get_settings_monty_vm_descriptor(),
        put_settings_monty_vm_descriptor(),
        post_settings_monty_vm_restart_descriptor(),
        get_settings_monty_vm_status_descriptor(),
        get_settings_security_descriptor(),
        put_settings_security_descriptor(),
        put_chat_preference_descriptor(),
        // Phase 6 — intent inputs CRUD (GET/PUT/DELETE /api/settings/intent-inputs).
        list_intent_inputs_descriptor(),
        upsert_intent_input_descriptor(),
        delete_intent_inputs_descriptor(),
        // Phase P Step 10 — Docs settings tab.
        list_docus_descriptor(),
        get_docus_descriptor(),
        update_docus_descriptor(),
        // Pure-component approval submission.
        submit_pure_component_approval_descriptor(),
        // Phase V — Orchestrator MCP Server settings tab.
        get_settings_mcp_server_descriptor(),
        put_settings_mcp_server_descriptor(),
        get_settings_mcp_server_status_descriptor(),
        post_settings_mcp_server_start_descriptor(),
        post_settings_mcp_server_stop_descriptor(),
        // Config persistence (Agent + Networking tabs).
        get_settings_config_descriptor(),
        put_settings_config_key_descriptor(),
        // Automations CRUD routes.
        create_automation_descriptor(),
        get_automation_descriptor(),
        update_automation_descriptor(),
        set_automation_state_descriptor(),
        delete_automation_descriptor(),
        fire_automation_now_descriptor(),
        get_automation_run_history_descriptor(),
    ]
}

/// Returns whether a route id belongs to the operator-wide LLM config surface.
/// Host composition uses this to keep route mounting and descriptor policy
/// filtering in sync when non-operator authenticators leave those routes
/// unmounted.
pub fn is_webui_v2_llm_config_route_id(route_id: &str) -> bool {
    matches!(
        route_id,
        WEBUI_V2_ROUTE_GET_LLM_CONFIG
            | WEBUI_V2_ROUTE_GET_LLM_MUTATION
            | WEBUI_V2_ROUTE_RECONCILE_LLM_MUTATION
            | WEBUI_V2_ROUTE_UPSERT_LLM_PROVIDER
            | WEBUI_V2_ROUTE_DELETE_LLM_PROVIDER
            | WEBUI_V2_ROUTE_SET_ACTIVE_LLM
            | WEBUI_V2_ROUTE_TEST_LLM_CONNECTION
            | WEBUI_V2_ROUTE_LIST_LLM_MODELS
            | WEBUI_V2_ROUTE_START_NEARAI_LOGIN
            | WEBUI_V2_ROUTE_COMPLETE_NEARAI_WALLET_LOGIN
            | WEBUI_V2_ROUTE_START_CODEX_LOGIN
            | WEBUI_V2_ROUTE_CODEX_LOGIN_STATUS
    )
}

/// Exact human Q2 is reachable only from the trusted instance-operator ingress.
/// Keep descriptor filtering and router mounting governed by the same set.
pub fn is_webui_v2_operator_route_id(route_id: &str) -> bool {
    is_webui_v2_llm_config_route_id(route_id)
        || matches!(
            route_id,
            WEBUI_V2_ROUTE_LIST_INSTANCE_TOOL_SETTINGS
                | WEBUI_V2_ROUTE_UPDATE_INSTANCE_TOOL_SETTING
                | WEBUI_V2_ROUTE_PREFIX_MODEL_DESIGNS
                | WEBUI_V2_ROUTE_RETAIN_PREFIX_MODEL_ARTIFACTS
                | WEBUI_V2_ROUTE_GET_PREFIX_MODEL_ARTIFACTS
                | WEBUI_V2_ROUTE_GET_PREFIX_MODEL_SETUP_DRAFT
                | WEBUI_V2_ROUTE_UPDATE_PREFIX_MODEL_SETUP_DRAFT
                | WEBUI_V2_ROUTE_CAPTURE_PREFIX_MODEL
                | WEBUI_V2_ROUTE_GET_PREFIX_PAIR_CASES
                | WEBUI_V2_ROUTE_CHECK_PREFIX_PAIR_CASES
                | WEBUI_V2_ROUTE_GET_PREFIX_MODEL_SETUP_JOB
                | WEBUI_V2_ROUTE_GET_PREFIX_PAIR_JOB
                | WEBUI_V2_ROUTE_RETAIN_PREFIX_PAIR_CONSTRUCTION
                | WEBUI_V2_ROUTE_RETAIN_PREFIX_DESIGN
                | WEBUI_V2_ROUTE_GET_PREFIX_PAIR_ACCEPTANCE
                | WEBUI_V2_ROUTE_RECONCILE_PREFIX_PAIR_ACCEPTANCE
                | WEBUI_V2_ROUTE_PREPARE_PREFIX_PAIR_ACCEPTANCE
                | WEBUI_V2_ROUTE_APPROVE_PREFIX_PAIR_ACCEPTANCE
                | WEBUI_V2_ROUTE_PREPARE_PREFIX_ACCEPTANCE
                | WEBUI_V2_ROUTE_APPROVE_PREFIX_ACCEPTANCE
                | WEBUI_V2_ROUTE_ACTIVATE_PREFIX_ACCEPTANCE
                | WEBUI_V2_ROUTE_LIST_PREFIX_SOURCES
                | WEBUI_V2_ROUTE_REGISTER_PREFIX_SOURCE
                | WEBUI_V2_ROUTE_LIST_PREFIX_GENERATIONS
                | WEBUI_V2_ROUTE_GET_PREFIX_JOB
                | WEBUI_V2_ROUTE_MEASURE_PREFIX
                | WEBUI_V2_ROUTE_GET_PREFIX_GENERATION
                | WEBUI_V2_ROUTE_IMPORT_PREFIX_GENERATION
                | WEBUI_V2_ROUTE_PREPARE_COMPONENT_DEPLOYMENT
                | WEBUI_V2_ROUTE_CATALOGUE_STATUS
                | WEBUI_V2_ROUTE_CATALOGUE_SOURCES
                | WEBUI_V2_ROUTE_ACTIVATE_CATALOGUE
                | WEBUI_V2_ROUTE_RECONCILE_CATALOGUE
                | WEBUI_V2_ROUTE_PREPARE_ASSOCIATION_REVIEW
                | WEBUI_V2_ROUTE_APPROVE_ASSOCIATION
                | WEBUI_V2_ROUTE_LIST_POST_TURN_REVIEWS
                | WEBUI_V2_ROUTE_INSPECT_POST_TURN_REVIEW
                | WEBUI_V2_ROUTE_RECONCILE_POST_TURN_REVIEW
                | WEBUI_V2_ROUTE_RECORD_REVIEW_DISPOSITION
                | WEBUI_V2_ROUTE_SUBMIT_ORIGINAL_PURE_CASE
                | WEBUI_V2_ROUTE_GET_ORIGINAL_PURE_CASE
                | WEBUI_V2_ROUTE_PREPARE_PURE_BEHAVIOR_PLAN
                | WEBUI_V2_ROUTE_SUBMIT_PURE_BEHAVIOR_PLAN
                | WEBUI_V2_ROUTE_GET_PURE_BEHAVIOR_PLAN
                | WEBUI_V2_ROUTE_ADMIT_PURE_BEHAVIOR_PLAN_CASES
                | WEBUI_V2_ROUTE_SUBMIT_COMPONENT_REVIEW
                | WEBUI_V2_ROUTE_GET_COMPONENT_REVIEW_SUBMISSION
                | WEBUI_V2_ROUTE_DECIDE_COMPONENT_REVIEW
                | WEBUI_V2_ROUTE_GET_COMPONENT_REVISION_HEAD
        )
}

fn list_post_turn_reviews_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_LIST_POST_TURN_REVIEWS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_POST_TURN_REVIEWS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}
fn inspect_post_turn_review_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_INSPECT_POST_TURN_REVIEW,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_POST_TURN_REVIEW,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}
fn reconcile_post_turn_review_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_RECONCILE_POST_TURN_REVIEW,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_RECONCILE_POST_TURN_REVIEW,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}
fn record_review_disposition_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_RECORD_REVIEW_DISPOSITION,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_REVIEW_DISPOSITION,
        mutation_policy(
            body_limit_kib(32),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn submit_component_review_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_SUBMIT_COMPONENT_REVIEW,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_SUBMIT_COMPONENT_REVIEW,
        mutation_policy(
            BodyLimitPolicy::ComponentPreparation,
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn get_component_revision_head_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_COMPONENT_REVISION_HEAD,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_GET_COMPONENT_REVISION_HEAD,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn get_component_review_submission_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_COMPONENT_REVIEW_SUBMISSION,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_GET_COMPONENT_REVIEW_SUBMISSION,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn decide_component_review_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_DECIDE_COMPONENT_REVIEW,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_DECIDE_COMPONENT_REVIEW,
        mutation_policy(
            BodyLimitPolicy::ComponentPreparation,
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn association_review_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_PREPARE_ASSOCIATION_REVIEW,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_PREPARE_ASSOCIATION_REVIEW,
        mutation_policy(
            body_limit_kib(32),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
        ),
    )
}

fn association_approval_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_APPROVE_ASSOCIATION,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_APPROVE_ASSOCIATION,
        mutation_policy(
            body_limit_kib(64),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn create_thread_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_CREATE_THREAD,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_CREATE_THREAD,
        mutation_policy(
            body_limit_kib(16),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn send_message_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_SEND_MESSAGE,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_SEND_MESSAGE,
        mutation_policy(
            // Message bodies carry user content. 1 MiB is the same cap the
            // existing turn admission layer enforces.
            body_limit_kib(1024),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::TurnCoordinator,
        ),
    )
}

fn delete_thread_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_DELETE_THREAD,
        NetworkMethod::Delete,
        WEBUI_V2_PATTERN_DELETE_THREAD,
        mutation_policy(
            BodyLimitPolicy::NoBody,
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn get_timeline_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_TIMELINE,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_GET_TIMELINE,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn stream_events_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_STREAM_EVENTS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_STREAM_EVENTS,
        read_policy(
            stream_rate_limit(),
            AuditTraceClass::StreamingSubscription,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::Sse,
        ),
    )
}

fn cancel_run_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_CANCEL_RUN,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_CANCEL_RUN,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::TurnCoordinator,
        ),
    )
}

fn resolve_gate_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_RESOLVE_GATE,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_RESOLVE_GATE,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::TurnCoordinator,
        ),
    )
}

fn list_threads_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_LIST_THREADS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_LIST_THREADS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn stream_events_ws_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_STREAM_EVENTS_WS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_STREAM_EVENTS_WS,
        ws_read_policy(
            stream_rate_limit(),
            AuditTraceClass::StreamingSubscription,
            AllowedEffectPath::ProjectionOnly,
        ),
    )
}

fn list_automations_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_LIST_AUTOMATIONS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_LIST_AUTOMATIONS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
            StreamingMode::None,
        ),
    )
}

fn list_connectable_channels_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_LIST_CONNECTABLE_CHANNELS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_LIST_CONNECTABLE_CHANNELS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn list_extensions_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_LIST_EXTENSIONS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_LIST_EXTENSIONS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn list_extension_registry_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_LIST_EXTENSION_REGISTRY,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_LIST_EXTENSION_REGISTRY,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn install_extension_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_INSTALL_EXTENSION,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_INSTALL_EXTENSION,
        mutation_policy(
            body_limit_kib(16),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn activate_extension_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_ACTIVATE_EXTENSION,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_ACTIVATE_EXTENSION,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn remove_extension_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_REMOVE_EXTENSION,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_REMOVE_EXTENSION,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn get_extension_setup_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_EXTENSION_SETUP,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETUP_EXTENSION,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn setup_extension_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_SETUP_EXTENSION,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_SETUP_EXTENSION,
        mutation_policy(
            body_limit_kib(16),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn get_llm_config_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_LLM_CONFIG,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_GET_LLM_CONFIG,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn upsert_llm_provider_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_UPSERT_LLM_PROVIDER,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_UPSERT_LLM_PROVIDER,
        mutation_policy(
            body_limit_kib(16),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn delete_llm_provider_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_DELETE_LLM_PROVIDER,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_DELETE_LLM_PROVIDER,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn set_active_llm_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_SET_ACTIVE_LLM,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_SET_ACTIVE_LLM,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn test_llm_connection_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_TEST_LLM_CONNECTION,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_TEST_LLM_CONNECTION,
        mutation_policy(
            body_limit_kib(16),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn list_llm_models_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_LIST_LLM_MODELS,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_LIST_LLM_MODELS,
        mutation_policy(
            body_limit_kib(16),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn start_nearai_login_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_START_NEARAI_LOGIN,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_START_NEARAI_LOGIN,
        nearai_login_mutation_policy(),
    )
}

fn complete_nearai_wallet_login_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_COMPLETE_NEARAI_WALLET_LOGIN,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_COMPLETE_NEARAI_WALLET_LOGIN,
        nearai_login_mutation_policy(),
    )
}

fn start_nearai_wallet_login_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_START_NEARAI_WALLET_LOGIN,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_START_NEARAI_WALLET_LOGIN,
        nearai_login_mutation_policy(),
    )
}

fn nearai_login_mutation_policy() -> IngressPolicy {
    mutation_policy(
        body_limit_kib(4),
        mutation_rate_limit(),
        AuditTraceClass::UserAction,
        AllowedEffectPath::ProductWorkflow,
    )
}

fn start_codex_login_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_START_CODEX_LOGIN,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_START_CODEX_LOGIN,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn list_tools_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_LIST_TOOLS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_LIST_TOOLS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn update_tool_permission_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_UPDATE_TOOL_PERMISSION,
        NetworkMethod::Put,
        WEBUI_V2_PATTERN_UPDATE_TOOL_PERMISSION,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn list_recipes_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_LIST_RECIPES,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_LIST_RECIPES,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn list_tool_skills_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_LIST_TOOL_SKILLS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_LIST_TOOL_SKILLS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn get_recipe_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_RECIPE,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_GET_RECIPE,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn get_tool_skill_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_TOOL_SKILL,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_GET_TOOL_SKILL,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn list_validation_queue_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_LIST_VALIDATION_QUEUE,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_VALIDATION_QUEUE,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn count_validation_queue_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_COUNT_VALIDATION_QUEUE,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_VALIDATION_QUEUE_COUNT,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn record_recipe_outcome_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_RECORD_RECIPE_OUTCOME,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_RECORD_RECIPE_OUTCOME,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn validate_component_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_VALIDATE_COMPONENT,
        NetworkMethod::Put,
        WEBUI_V2_PATTERN_VALIDATE_COMPONENT,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn reject_component_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_REJECT_COMPONENT,
        NetworkMethod::Put,
        WEBUI_V2_PATTERN_REJECT_COMPONENT,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn send_component_to_revision_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_SEND_COMPONENT_TO_REVISION,
        NetworkMethod::Put,
        WEBUI_V2_PATTERN_SEND_COMPONENT_TO_REVISION,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn re_review_component_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_RE_REVIEW_COMPONENT,
        NetworkMethod::Put,
        WEBUI_V2_PATTERN_RE_REVIEW_COMPONENT,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn delete_component_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_DELETE_COMPONENT,
        NetworkMethod::Delete,
        WEBUI_V2_PATTERN_DELETE_COMPONENT,
        mutation_policy(
            BodyLimitPolicy::NoBody,
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn get_component_audit_status_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_COMPONENT_AUDIT_STATUS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_GET_COMPONENT_AUDIT_STATUS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn get_interceptor_config_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_INTERCEPTOR_CONFIG,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_GET_INTERCEPTOR_CONFIG,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
            StreamingMode::None,
        ),
    )
}

fn update_interceptor_config_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_UPDATE_INTERCEPTOR_CONFIG,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_GET_INTERCEPTOR_CONFIG,
        mutation_policy(
            body_limit_kib(16),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn list_prefixes_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_LIST_PREFIXES,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_LIST_PREFIXES,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn regenerate_prefix_descriptor() -> IngressRouteDescriptor {
    // regenerate_prefix has a 1/min per-caller rate limit (enforced in the service).
    descriptor(
        WEBUI_V2_ROUTE_REGENERATE_PREFIX,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_REGENERATE_PREFIX,
        mutation_policy(
            BodyLimitPolicy::NoBody,
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

// Phase 6 — Settings UI descriptor builder functions.

fn get_settings_skills_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_SETTINGS_SKILLS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETTINGS_SKILLS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn get_settings_tools_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_SETTINGS_TOOLS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETTINGS_TOOLS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn get_settings_extensions_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_SETTINGS_EXTENSIONS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETTINGS_EXTENSIONS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn get_settings_actions_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_SETTINGS_ACTIONS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETTINGS_ACTIONS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn get_settings_orchestrators_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_SETTINGS_ORCHESTRATORS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETTINGS_ORCHESTRATORS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn get_settings_scaffolds_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_SETTINGS_SCAFFOLDS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETTINGS_SCAFFOLDS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn get_settings_recipes_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_SETTINGS_RECIPES,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETTINGS_RECIPES,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn get_settings_tool_skills_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_SETTINGS_TOOL_SKILLS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETTINGS_TOOL_SKILLS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn get_settings_python_code_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_SETTINGS_PYTHON_CODE,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETTINGS_PYTHON_CODE,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn get_settings_extension_catalogues_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_SETTINGS_EXTENSION_CATALOGUES,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETTINGS_EXTENSION_CATALOGUES,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn get_settings_component_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_SETTINGS_COMPONENT,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETTINGS_COMPONENT,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn get_settings_component_graph_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_SETTINGS_COMPONENT_GRAPH,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETTINGS_COMPONENT_GRAPH,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn get_settings_monty_vm_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_SETTINGS_MONTY_VM,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETTINGS_MONTY_VM,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn put_settings_monty_vm_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_PUT_SETTINGS_MONTY_VM,
        NetworkMethod::Put,
        WEBUI_V2_PATTERN_SETTINGS_MONTY_VM,
        mutation_policy(
            body_limit_kib(16),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn post_settings_monty_vm_restart_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_POST_SETTINGS_MONTY_VM_RESTART,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_SETTINGS_MONTY_VM_RESTART,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn get_settings_monty_vm_status_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_SETTINGS_MONTY_VM_STATUS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETTINGS_MONTY_VM_STATUS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn get_settings_security_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_SETTINGS_SECURITY,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETTINGS_SECURITY,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn put_settings_security_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_PUT_SETTINGS_SECURITY,
        NetworkMethod::Put,
        WEBUI_V2_PATTERN_SETTINGS_SECURITY,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn put_chat_preference_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_PUT_CHAT_PREFERENCE,
        NetworkMethod::Put,
        WEBUI_V2_PATTERN_CHAT_PREFERENCE,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn ws_read_policy(
    rate_limit: RateLimitPolicy,
    audit: AuditTraceClass,
    effect_path: AllowedEffectPath,
) -> IngressPolicy {
    IngressPolicy::new(IngressPolicyParts {
        listener_class: ListenerClass::LocalGateway,
        auth: bearer_required(),
        scope_source: IngressScopeSource::AuthenticatedCaller,
        body_limit: BodyLimitPolicy::NoBody,
        rate_limit,
        cors: CorsPolicy::SameOriginOnly,
        // WS upgrade is gated by host composition's same-origin
        // check; declared here so the descriptor is the contract a
        // future allowlist-based deployment overrides.
        websocket_origin: WebSocketOriginPolicy::SameOriginRequired,
        streaming: StreamingMode::WebSocket,
        audit,
        effect_path,
    })
    .expect("webui v2 WS read policy must validate") // safety: combination LocalGateway + bearer + AuthenticatedCaller + WebSocket + SameOriginRequired is a permitted shape; other parts are crate-local constants
}

fn descriptor(
    route_id: &str,
    method: NetworkMethod,
    pattern: &str,
    policy: IngressPolicy,
) -> IngressRouteDescriptor {
    IngressRouteDescriptor::new(route_id.to_string(), method, pattern.to_string(), policy)
        .expect("webui v2 route descriptor must validate at startup") // safety: route_id/pattern are crate-local literals known to satisfy IngressRouteId / IngressRoutePattern; policy is constructed by sibling helpers that validate their own inputs
}

fn mutation_policy(
    body_limit: BodyLimitPolicy,
    rate_limit: RateLimitPolicy,
    audit: AuditTraceClass,
    effect_path: AllowedEffectPath,
) -> IngressPolicy {
    IngressPolicy::new(IngressPolicyParts {
        listener_class: ListenerClass::LocalGateway,
        auth: bearer_required(),
        scope_source: IngressScopeSource::AuthenticatedCaller,
        body_limit,
        rate_limit,
        cors: CorsPolicy::SameOriginOnly,
        websocket_origin: WebSocketOriginPolicy::NotApplicable,
        streaming: StreamingMode::None,
        audit,
        effect_path,
    })
    .expect("webui v2 mutation policy must validate") // safety: all parts are crate-local constants; the combination (LocalGateway + bearer required + AuthenticatedCaller + None streaming) is a permitted shape, locked in by the descriptor contract test
}

fn read_policy(
    rate_limit: RateLimitPolicy,
    audit: AuditTraceClass,
    effect_path: AllowedEffectPath,
    streaming: StreamingMode,
) -> IngressPolicy {
    IngressPolicy::new(IngressPolicyParts {
        listener_class: ListenerClass::LocalGateway,
        auth: bearer_required(),
        scope_source: IngressScopeSource::AuthenticatedCaller,
        body_limit: BodyLimitPolicy::NoBody,
        rate_limit,
        cors: CorsPolicy::SameOriginOnly,
        websocket_origin: WebSocketOriginPolicy::NotApplicable,
        streaming,
        audit,
        effect_path,
    })
    .expect("webui v2 read policy must validate") // safety: streaming is either None or Sse (both permitted with bearer + AuthenticatedCaller); other parts are crate-local constants
}

fn bearer_required() -> IngressAuthPolicy {
    IngressAuthPolicy::Required {
        schemes: vec![IngressAuthScheme::BearerToken],
    }
}

fn body_limit_kib(kib: u64) -> BodyLimitPolicy {
    let bytes = kib
        .checked_mul(1024)
        .and_then(NonZeroU64::new)
        .expect("body limit must be non-zero"); // safety: all call sites pass crate-local positive constants (4, 16, 1024); overflow at u64 * 1024 is impossible for these
    BodyLimitPolicy::Limited { max_bytes: bytes }
}

fn mutation_rate_limit() -> RateLimitPolicy {
    rate_limit_per_caller(60, 60)
}

fn read_rate_limit() -> RateLimitPolicy {
    rate_limit_per_caller(120, 60)
}

fn stream_rate_limit() -> RateLimitPolicy {
    // Shared budget for the SSE (`stream_events`) and WebSocket
    // (`stream_events_ws`) routes. SSE sessions are long-lived; the
    // per-tenant/user concurrency cap (3 streams, enforced in
    // `WebUiV2State::SseCapacity`) does the real bounding. The
    // request-rate window here is just for burst protection against
    // reconnect storms.
    //
    // Set to 30/60s — the SSE route additionally accepts `?token=…`
    // because `EventSource` can't set headers, which leaks the
    // bearer into browser history, server access logs, and proxy
    // logs. Keeping the request rate higher than necessary widens
    // the replay surface for a logged token, so the budget is capped
    // at 2x a worst-case exponential-backoff reconnect cycle (≈ 1,
    // 2, 4, 8, 16, 32s per minute = 6 opens) rather than parity with
    // the mutation budget. The WS route doesn't carry the same
    // URL-token risk (headers + `WebSocketOriginPolicy::SameOriginRequired`),
    // but the lower limit costs it nothing — the same reconnect-storm
    // math applies, the same concurrency cap is the real load gate,
    // and using one helper for both keeps the descriptors aligned.
    rate_limit_per_caller(30, 60)
}

fn rate_limit_per_caller(max: u32, window_secs: u32) -> RateLimitPolicy {
    RateLimitPolicy::Limited {
        scope: RateLimitScope::PerCaller,
        max_requests: NonZeroU32::new(max).expect("max_requests must be non-zero"), // safety: all call sites pass crate-local positive constants (12, 60, 120)
        window_seconds: NonZeroU32::new(window_secs).expect("window_seconds must be non-zero"), // safety: all call sites pass crate-local positive constants (60)
    }
}

fn list_intent_inputs_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_LIST_INTENT_INPUTS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETTINGS_INTENT_INPUTS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn upsert_intent_input_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_UPSERT_INTENT_INPUT,
        NetworkMethod::Put,
        WEBUI_V2_PATTERN_SETTINGS_INTENT_INPUTS,
        mutation_policy(
            body_limit_kib(16),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn delete_intent_inputs_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_DELETE_INTENT_INPUTS,
        NetworkMethod::Delete,
        WEBUI_V2_PATTERN_SETTINGS_INTENT_INPUTS_DELETE,
        mutation_policy(
            BodyLimitPolicy::NoBody,
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

// Phase P Step 10 — Docs settings tab descriptor builder functions.

fn list_docus_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_LIST_DOCUS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_LIST_DOCUS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn get_docus_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_DOCUS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_GET_DOCUS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn update_docus_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_UPDATE_DOCUS,
        NetworkMethod::Put,
        WEBUI_V2_PATTERN_GET_DOCUS,
        mutation_policy(
            body_limit_kib(512),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn submit_pure_component_approval_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_SUBMIT_PURE_COMPONENT_APPROVAL,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_SUBMIT_PURE_COMPONENT_APPROVAL,
        mutation_policy(
            body_limit_kib(512),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

// ── Phase V — Orchestrator MCP Server descriptors ─────────────────────────────

fn get_settings_mcp_server_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_SETTINGS_MCP_SERVER,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETTINGS_MCP_SERVER,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn put_settings_mcp_server_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_PUT_SETTINGS_MCP_SERVER,
        NetworkMethod::Put,
        WEBUI_V2_PATTERN_SETTINGS_MCP_SERVER,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn get_settings_mcp_server_status_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_SETTINGS_MCP_SERVER_STATUS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETTINGS_MCP_SERVER_STATUS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn post_settings_mcp_server_start_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_POST_SETTINGS_MCP_SERVER_START,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_SETTINGS_MCP_SERVER_START,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn post_settings_mcp_server_stop_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_POST_SETTINGS_MCP_SERVER_STOP,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_SETTINGS_MCP_SERVER_STOP,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

// ── Config persistence descriptors (Agent + Networking tabs) ─────────────────

fn get_settings_config_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_SETTINGS_CONFIG,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_SETTINGS_CONFIG,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn put_settings_config_key_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_PUT_SETTINGS_CONFIG_KEY,
        NetworkMethod::Put,
        WEBUI_V2_PATTERN_SETTINGS_CONFIG_KEY,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

// ── Automations CRUD descriptors ────────────────────────────────────────────

fn create_automation_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_CREATE_AUTOMATION,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_LIST_AUTOMATIONS,
        mutation_policy(
            body_limit_kib(32),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn get_automation_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_AUTOMATION,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_AUTOMATION_ID,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
            StreamingMode::None,
        ),
    )
}

fn update_automation_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_UPDATE_AUTOMATION,
        NetworkMethod::Patch,
        WEBUI_V2_PATTERN_AUTOMATION_ID,
        mutation_policy(
            body_limit_kib(32),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn set_automation_state_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_SET_AUTOMATION_STATE,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_AUTOMATION_STATE,
        mutation_policy(
            body_limit_kib(4),
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn delete_automation_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_DELETE_AUTOMATION,
        NetworkMethod::Delete,
        WEBUI_V2_PATTERN_AUTOMATION_ID,
        mutation_policy(
            BodyLimitPolicy::NoBody,
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn fire_automation_now_descriptor() -> IngressRouteDescriptor {
    // Tighter rate limit (10/min) for manual fire to prevent abuse.
    descriptor(
        WEBUI_V2_ROUTE_FIRE_AUTOMATION_NOW,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_AUTOMATION_FIRE,
        mutation_policy(
            BodyLimitPolicy::NoBody,
            rate_limit_per_caller(10, 60),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn get_automation_run_history_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_AUTOMATION_RUNS,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_AUTOMATION_RUNS,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
            StreamingMode::None,
        ),
    )
}

fn submit_original_pure_case_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_SUBMIT_ORIGINAL_PURE_CASE,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_SUBMIT_ORIGINAL_PURE_CASE,
        mutation_policy(
            BodyLimitPolicy::ComponentPreparation,
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}
fn get_original_pure_case_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_ORIGINAL_PURE_CASE,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_GET_ORIGINAL_PURE_CASE,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn prepare_pure_behavior_plan_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_PREPARE_PURE_BEHAVIOR_PLAN,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_PREPARE_PURE_BEHAVIOR_PLAN,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn submit_pure_behavior_plan_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_SUBMIT_PURE_BEHAVIOR_PLAN,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_SUBMIT_PURE_BEHAVIOR_PLAN,
        mutation_policy(
            BodyLimitPolicy::ComponentPreparation,
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}

fn get_pure_behavior_plan_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_GET_PURE_BEHAVIOR_PLAN,
        NetworkMethod::Get,
        WEBUI_V2_PATTERN_GET_PURE_BEHAVIOR_PLAN,
        read_policy(
            read_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProjectionOnly,
            StreamingMode::None,
        ),
    )
}

fn admit_pure_behavior_plan_cases_descriptor() -> IngressRouteDescriptor {
    descriptor(
        WEBUI_V2_ROUTE_ADMIT_PURE_BEHAVIOR_PLAN_CASES,
        NetworkMethod::Post,
        WEBUI_V2_PATTERN_ADMIT_PURE_BEHAVIOR_PLAN_CASES,
        mutation_policy(
            BodyLimitPolicy::NoBody,
            mutation_rate_limit(),
            AuditTraceClass::UserAction,
            AllowedEffectPath::ProductWorkflow,
        ),
    )
}
