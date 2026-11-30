//! Settings facade types for the Phase 6 10-tab Settings UI.
//!
//! These types cover the REST surface for `/api/settings/*` routes and
//! `PUT /api/chat/preferences/{key}` (ai_before_user persistence).

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

// ── Shared component list item ────────────────────────────────────────────────

/// Minimal summary row returned by the settings list endpoints.
/// Enough for the list view — name, class, validation status, tags.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsComponentSummary {
    pub id: String,
    pub name: String,
    pub class_code: u16,
    /// The stored PostgreSQL BIGINT, preserved without an unsigned wrap.
    pub prompt_uid: Option<i64>,
    pub validation_status: String,
    pub tier: Option<String>,
    pub consumer_tags: Vec<String>,
    pub description: Option<String>,
    pub version: Option<String>,
}

/// Response body for list endpoints (`GET /api/settings/*`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsListResponse {
    pub items: Vec<SettingsComponentSummary>,
}

// ── Component detail ──────────────────────────────────────────────────────────

/// The class-coded catalog tabs that have a detail endpoint
/// (`GET /api/settings/{type}/{id}`).
///
/// One variant per catalog tab, mapping 1:1 onto the list endpoints:
/// Skills (1/2/3), Tools (0), Actions (16), Orchestrators (10),
/// Scaffolds (50), Recipes (21), ToolSkills (13), PythonCode (22),
/// ExtensionCatalogues (23).
///
/// `extensions` is deliberately absent: `/api/settings/extensions` lists
/// `reborn_extensions_unified` (classes 4–8) — installable packages, not
/// class-coded catalog components — and those have their own lifecycle API
/// under `/api/webchat/v2/extensions/*`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SettingsComponentType {
    Skills,
    Tools,
    Actions,
    Orchestrators,
    Scaffolds,
    Recipes,
    ToolSkills,
    PythonCode,
    ExtensionCatalogues,
}

impl SettingsComponentType {
    /// Parse the `{type}` path segment of `GET /api/settings/{type}/{id}`.
    /// Returns `None` for any segment that is not a catalog tab, so the
    /// caller can answer 404 instead of guessing a table.
    pub fn from_path_segment(segment: &str) -> Option<Self> {
        match segment {
            "skills" => Some(Self::Skills),
            "tools" => Some(Self::Tools),
            "actions" => Some(Self::Actions),
            "orchestrators" => Some(Self::Orchestrators),
            "scaffolds" => Some(Self::Scaffolds),
            "recipes" => Some(Self::Recipes),
            "tool-skills" => Some(Self::ToolSkills),
            "python-code" => Some(Self::PythonCode),
            "extension-catalogues" => Some(Self::ExtensionCatalogues),
            _ => None,
        }
    }

    /// The path segment this type is addressed by — the inverse of
    /// [`Self::from_path_segment`].
    pub fn as_path_segment(self) -> &'static str {
        match self {
            Self::Skills => "skills",
            Self::Tools => "tools",
            Self::Actions => "actions",
            Self::Orchestrators => "orchestrators",
            Self::Scaffolds => "scaffolds",
            Self::Recipes => "recipes",
            Self::ToolSkills => "tool-skills",
            Self::PythonCode => "python-code",
            Self::ExtensionCatalogues => "extension-catalogues",
        }
    }
}

/// Full row for one catalog component — `GET /api/settings/{type}/{id}`.
///
/// `component` is the entire DB row as opaque JSON, the same deliberate
/// shape as [`crate::recipes::RecipeDetail`]: the class-specific fields the
/// detail pane renders (a Recipe's `step_descriptions` / `variants`, a
/// PythonCode body, a ToolSkill's `param_schema`, …) differ per class and
/// grow with the engine, so they are passed through untyped instead of
/// forcing a product-workflow recompile per added column.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsComponentDetail {
    pub id: String,
    pub class_code: u16,
    pub component: serde_json::Value,
}

// ── Component graph ───────────────────────────────────────────────────────────

/// One catalog component as a node of the cross-reference graph.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsComponentGraphNode {
    pub id: String,
    pub name: String,
    pub class_code: u16,
    pub validation_status: String,
}

/// A directed reference from one catalog component to another.
///
/// `kind` says where the reference was read from:
/// - `step_include` — a Recipe `step_descriptions` step lists the target in
///   its `include[]`; `channel` (`rust` / `orchestrator` / `both`),
///   `step_ref` and `step_label` describe the step it came from.
/// - `tool_binding` — a ToolSkill's `tool_name` resolves to a class-0 Tool.
/// - `dependency` — an entry of the source's `dependency_registry`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsComponentGraphEdge {
    pub from: String,
    pub to: String,
    pub kind: String,
    pub channel: Option<String>,
    pub step_ref: Option<String>,
    pub step_label: Option<String>,
}

/// Response body for `GET /api/settings/component-graph`.
///
/// The whole catalog's wiring in one payload so the detail pane can resolve
/// both directions of a reference — "what does this Recipe include" and
/// "which Recipes include this PythonCode" — without fetching every row.
///
/// An edge whose `to` matches no node is kept: an `include[]` entry pointing
/// at a component that was never seeded is exactly the drift an operator
/// needs to see, not something to silently drop.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsComponentGraph {
    pub nodes: Vec<SettingsComponentGraphNode>,
    pub edges: Vec<SettingsComponentGraphEdge>,
}

// ── Monty VM settings ─────────────────────────────────────────────────────────

/// Configured startup/manual heap budgets cannot be smaller than the default.
/// This ceiling does not reserve or eagerly allocate memory.
pub const DEFAULT_MONTY_HEAP_BYTES: u64 = 512 * 1024 * 1024;

/// Memory measurement is optional after startup; the default has no monitor.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MontyMemoryMode {
    #[default]
    Startup,
    Manual,
    Automatic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MontyMemoryPolicy {
    pub mode: MontyMemoryMode,
    pub reserve_bytes: u64,
    pub sample_interval_secs: u64,
    pub growth_step_bytes: u64,
    pub growth_headroom_bytes: u64,
}
impl Default for MontyMemoryPolicy {
    fn default() -> Self {
        Self {
            mode: MontyMemoryMode::Startup,
            reserve_bytes: 512 * 1024 * 1024,
            sample_interval_secs: 60,
            growth_step_bytes: 64 * 1024 * 1024,
            growth_headroom_bytes: 64 * 1024 * 1024,
        }
    }
}
impl MontyMemoryPolicy {
    pub fn validate(self) -> Result<(), &'static str> {
        if self.reserve_bytes > i64::MAX as u64
            || self.sample_interval_secs < 60
            || self.sample_interval_secs > u32::MAX as u64
            || self.growth_step_bytes == 0
            || self.growth_step_bytes > i64::MAX as u64
            || self.growth_headroom_bytes == 0
            || self.growth_headroom_bytes > i64::MAX as u64
        {
            return Err(
                "invalid memory policy; automatic sampling interval must be at least 60 seconds",
            );
        }
        Ok(())
    }
}

/// The Monty VM runtime settings, backed by `reborn_monty_vm_settings`.
/// All fields are immediate-write except `active_orchestrator_id`
/// (gated: only `Validated` orchestrators are accepted).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MontyVmSettings {
    /// Live capacity for distinct Recipe selections retained by one task.
    #[serde(default = "default_max_recipes_per_task")]
    pub max_recipes_per_task: u32,
    #[serde(default)]
    pub memory_policy: MontyMemoryPolicy,
    /// Live execution limits, distinct from shared heap and task compute time.
    #[serde(default)]
    pub execution_limits: brassclaw_host_api::MontyExecutionLimits,
    /// Durable desired settings revision; zero denotes an absent row.
    /// This is not evidence of runtime uptake.
    pub revision: u64,
    /// Maximum active VM compute time per task in whole seconds (default: 600).
    /// Positive PostgreSQL INT range, 1..=2147483647; no fixed one-hour cap.
    pub max_duration_secs: u64,
    /// Compatibility response field. Always None: Monty 1.0 removed this limit.
    pub max_allocations: Option<u64>,
    /// Explicit support status; historical values do not configure execution.
    pub allocation_count_limit_supported: bool,
    /// Original stored count preserved by the upgrade, read-only and not bytes.
    #[serde(default)]
    pub retired_max_allocations: Option<u64>,
    /// Shared Monty heap ceiling in bytes; excludes host process memory.
    pub max_memory_bytes: Option<u64>,
    /// Number of consecutive failures before the VM is auto-rolled back.
    pub failure_rollback_threshold: u32,
    /// Token budget for prior-knowledge injection into each prompt.
    pub prior_knowledge_token_budget: u32,
    /// Retention window for Q4 (rejected, attempts >= 3) components in days.
    pub q4_retention_days: u32,
    /// Retention window for forensic packets in days.
    pub forensic_packet_retention_days: u32,
    /// ID of the currently active orchestrator component (`Validated`).
    pub active_orchestrator_id: Option<String>,
    /// Global kill switch for all token budgets (§0.21 / Phase O).
    /// When `false`, every token-budget check in the system is bypassed —
    /// retrieval uses explicit unlimited budgets. Time and USD limits
    /// remain enforced regardless.  Defaults to `false`.
    #[serde(default = "default_false")]
    pub token_budgets_enabled: bool,
}

/// Request body for `PUT /api/settings/monty-vm`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateMontyVmSettingsRequest {
    pub max_recipes_per_task: Option<u32>,
    pub memory_policy: Option<MontyMemoryPolicy>,
    /// Full replacement when present. Database compatibility defaults must not
    /// silently overwrite an operator's limits in an incomplete API request.
    #[serde(default, deserialize_with = "deserialize_execution_limits_update")]
    pub execution_limits: Option<brassclaw_host_api::MontyExecutionLimits>,
    /// Compare-and-set revision from GET. Required by durable stores.
    pub expected_revision: Option<u64>,
    pub max_duration_secs: Option<u64>,
    /// Retained to explicitly reject old API clients; positive values are unsupported.
    pub max_allocations: Option<u64>,
    pub max_memory_bytes: Option<u64>,
    pub failure_rollback_threshold: Option<u32>,
    pub prior_knowledge_token_budget: Option<u32>,
    pub q4_retention_days: Option<u32>,
    pub forensic_packet_retention_days: Option<u32>,
    /// Only `Validated` orchestrators are accepted; others return 400.
    pub active_orchestrator_id: Option<String>,
    /// Toggle the global token-budget kill switch (§0.21).
    pub token_budgets_enabled: Option<bool>,
}

fn deserialize_execution_limits_update<'de, D>(
    deserializer: D,
) -> Result<Option<brassclaw_host_api::MontyExecutionLimits>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(transparent)]
    struct CompleteLimits(
        #[serde(deserialize_with = "deserialize_complete_execution_limits")]
        brassclaw_host_api::MontyExecutionLimits,
    );
    Option::<CompleteLimits>::deserialize(deserializer).map(|value| value.map(|value| value.0))
}

fn deserialize_complete_execution_limits<'de, D>(
    deserializer: D,
) -> Result<brassclaw_host_api::MontyExecutionLimits, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct CompleteLimitsVisitor;
    impl<'de> serde::de::Visitor<'de> for CompleteLimitsVisitor {
        type Value = brassclaw_host_api::MontyExecutionLimits;
        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("a complete Monty execution limits object")
        }
        fn visit_map<M>(self, mut incoming: M) -> Result<Self::Value, M::Error>
        where
            M: serde::de::MapAccess<'de>,
        {
            use serde::de::Error;
            // Derive required names from the canonical DTO, without a second
            // field list that could miss the next settings migration. Values
            // from this template are never used as request defaults.
            let template =
                serde_json::to_value(Self::Value::default()).map_err(M::Error::custom)?;
            let required = template
                .as_object()
                .ok_or_else(|| M::Error::custom("execution limits definition is not an object"))?;
            let mut values = serde_json::Map::new();
            while let Some(key) = incoming.next_key::<String>()? {
                if !required.contains_key(&key) {
                    return Err(M::Error::custom("unknown execution limits field"));
                }
                if values.contains_key(&key) {
                    return Err(M::Error::custom("duplicate execution limits field"));
                }
                values.insert(key, incoming.next_value::<serde_json::Value>()?);
            }
            if values.len() != required.len() {
                return Err(M::Error::custom(
                    "execution_limits requires every field from the current settings response",
                ));
            }
            serde_json::from_value(serde_json::Value::Object(values)).map_err(M::Error::custom)
        }
    }
    deserializer.deserialize_map(CompleteLimitsVisitor)
}

/// Response for both GET and PUT of Monty VM settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MontyVmSettingsResponse {
    pub settings: MontyVmSettings,
    /// Actual runtime observation; absent for a persistence-only store.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<MontyVmStatusResponse>,
}

// ── Monty VM restart ──────────────────────────────────────────────────────────

/// Request body for `POST /api/settings/monty-vm/restart`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MontyVmRestartRequest {
    /// When `true`, abort any in-flight turns before restarting.
    #[serde(default)]
    pub force: bool,
}

/// Response for `POST /api/settings/monty-vm/restart`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MontyVmRestartResponse {
    /// New VM state immediately after issuing the restart.
    pub state: MontyVmState,
}

// ── Monty VM status ───────────────────────────────────────────────────────────

/// Live Monty VM state values.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MontyVmState {
    Running,
    Draining,
    Restarting,
    Stopped,
    Error,
}

/// Response for `GET /api/settings/monty-vm/status`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MontyVmStatusResponse {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipe_budget: Option<MontyRecipeBudgetStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_budget: Option<MontyMemoryBudgetStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_limits: Option<MontyExecutionLimitsStatus>,
    pub state: MontyVmState,
    /// Version of the currently active orchestrator (e.g. `"1.2.3"`).
    pub orchestrator_version: Option<String>,
    /// SHA-256 hash (hex) of the settings row as applied to the running
    /// instance — lets the operator detect drift vs the DB values.
    pub settings_hash: Option<String>,
    #[serde(default)]
    pub restart_supported: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_budget: Option<MontyTaskBudgetStatus>,
}

/// Rust retained-selection capacity from the acknowledged settings generation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MontyRecipeBudgetStatus {
    pub desired_revision: u64,
    pub effective_revision: u64,
    pub max_recipes_per_task: u32,
    pub uptake: MontyBudgetUptake,
    pub failure_reason: Option<String>,
}

/// Heap revisions are worker publication sequences, separate from DB revisions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MontyMemoryBudgetStatus {
    pub mode: MontyMemoryMode,
    pub desired_settings_revision: u64,
    pub effective_settings_revision: u64,
    pub effective_heap_revision: u64,
    pub max_memory_bytes: u64,
    pub live_heap_bytes: u64,
    pub pending_reduction: bool,
    pub admission_paused: bool,
    pub measurement_status: String,
    pub memory_sample_count: u64,
    pub uptake: MontyBudgetUptake,
    pub failure_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MontyExecutionLimitsStatus {
    pub effective_workers: u32,
    pub dependent_workers: u32,
    pub workers_draining: bool,
    pub pending_host_calls: u32,
    pub withheld_host_answers: u32,
    pub minimum_pending_host_calls: u32,
    pub configured_ipc_frame_bytes: u64,
    pub required_ipc_frame_capacity_bytes: u64,
    pub effective_ipc_frame_capacity_bytes: u64,
    pub max_retained_ipc_frame_bytes: u64,
    pub ipc_frame_capacity_pending_reduction: bool,
    /// Acknowledged budget above the worker allocator baseline; not RSS.
    pub worker_memory_budget_bytes: u64,
    /// Two transport frames plus configured adapter/exception headroom.
    pub worker_non_vm_reserve_bytes: u64,
    pub pending_ownership_checks: u64,
    pub ownership_over_capacity: bool,
    pub ownership_effective_revision: u64,
    pub actor_requests: u64,
    pub actor_reserved_bytes: u64,
    pub actor_over_capacity: bool,
    pub actor_control_requests: u64,
    pub actor_control_reserved_bytes: u64,
    pub actor_control_over_capacity: bool,
    pub retained_attempts: u32,
    pub retention_over_capacity: bool,
    pub pending_settings: u32,
    pub settings_over_capacity: bool,
    /// Owned backlog, including pending admission; excludes running VM tasks.
    pub queued_tasks: u32,
    pub queued_bytes: u64,
    pub queue_over_capacity: bool,
    /// Actual worker-owned contexts; existing usage survives a reduction.
    pub active_recipe_contexts: u64,
    pub recipe_contexts_over_capacity: bool,
    pub desired_revision: u64,
    pub effective_revision: u64,
    pub limits: brassclaw_host_api::MontyExecutionLimits,
    pub uptake: MontyBudgetUptake,
    pub failure_reason: Option<String>,
}

/// Uptake covers task compute time and token mode, not catalogue activation or
/// adaptive heap policy. Effective values come from the worker acknowledgement.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MontyTaskBudgetStatus {
    pub desired_revision: u64,
    pub effective_revision: u64,
    pub max_duration_secs: u64,
    pub token_budgets_enabled: bool,
    pub uptake: MontyBudgetUptake,
    pub failure_reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MontyBudgetUptake {
    Applied,
    Pending,
    Failed,
}

// ── Chat preference ───────────────────────────────────────────────────────────

/// Request body for `PUT /api/chat/preferences/{key}`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateChatPreferenceRequest {
    pub value: serde_json::Value,
}

/// Response for `PUT /api/chat/preferences/{key}`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateChatPreferenceResponse {
    pub key: String,
    pub value: serde_json::Value,
}

// ── ChatPreferenceStore ──────────────────────────────────────────────────────

/// Persistence port for per-user chat preferences (`reborn_user_preferences`).
#[async_trait]
pub trait ChatPreferenceStore: Send + Sync {
    /// Persist a chat preference for `user_id`.
    /// Returns `(key, stored_value)` on success, or an error if the key is
    /// not allowed or the store is unavailable.
    async fn upsert(
        &self,
        user_id: &str,
        key: &str,
        value: &serde_json::Value,
    ) -> Result<serde_json::Value, Box<dyn std::error::Error + Send + Sync>>;
}

// ── MontyVmSettingsStore ─────────────────────────────────────────────────────

/// Storage error for Monty VM settings operations.
#[derive(Debug, Clone, thiserror::Error)]
pub enum MontyVmSettingsError {
    #[error("store unavailable: {0}")]
    Unavailable(String),
    #[error("invalid request: {0}")]
    Invalid(String),
    #[error("internal error: {0}")]
    Internal(String),
    #[error("Monty settings revision conflict")]
    RevisionConflict,
}

/// Persistence port for `reborn_monty_vm_settings`.
///
/// Backed by `PgMontyVmSettingsStore` in Postgres builds. In DB-less mode
/// the `default_monty_vm_settings()` function provides compiled-in defaults.
#[async_trait]
pub trait MontyVmSettingsStore: Send + Sync {
    /// Describe actual runtime uptake of this desired generation. Persistence
    /// alone must not report Running or claim an effective settings revision.
    fn runtime_observation(&self, _desired: &MontyVmSettings) -> Option<MontyVmStatusResponse> {
        None
    }

    async fn runtime_status(&self) -> Result<Option<MontyVmStatusResponse>, MontyVmSettingsError> {
        Ok(None)
    }

    /// Load settings for `(user_id, project_id)`.
    /// Returns compiled-in defaults when no DB row exists (first-run).
    async fn get(
        &self,
        user_id: &str,
        project_id: &str,
    ) -> Result<MontyVmSettings, MontyVmSettingsError>;

    /// Upsert settings for `(user_id, project_id)`.
    /// Returns the full updated settings row.
    async fn upsert(
        &self,
        user_id: &str,
        project_id: &str,
        update: &UpdateMontyVmSettingsRequest,
    ) -> Result<MontyVmSettings, MontyVmSettingsError>;
}

fn default_max_recipes_per_task() -> u32 {
    8
}

fn default_false() -> bool {
    false
}

/// Compiled-in defaults, used when no DB row exists or in DB-less mode.
pub fn default_monty_vm_settings() -> MontyVmSettings {
    MontyVmSettings {
        max_recipes_per_task: default_max_recipes_per_task(),
        memory_policy: Default::default(),
        execution_limits: Default::default(),
        revision: 0,
        max_duration_secs: 600,
        max_allocations: None,
        allocation_count_limit_supported: false,
        retired_max_allocations: None,
        max_memory_bytes: Some(DEFAULT_MONTY_HEAP_BYTES),
        failure_rollback_threshold: 3,
        prior_knowledge_token_budget: 100_000,
        q4_retention_days: 30,
        forensic_packet_retention_days: 90,
        active_orchestrator_id: None,
        token_budgets_enabled: false,
    }
}

// ── SecuritySettingsStore ────────────────────────────────────────────────────

/// Storage error for operator-level security-settings operations.
#[derive(Debug, thiserror::Error)]
pub enum SecuritySettingsError {
    #[error("store unavailable: {0}")]
    Unavailable(String),
    #[error("invalid request: {0}")]
    Invalid(String),
    #[error("internal error: {0}")]
    Internal(String),
}

/// Persistence port for `reborn_security_settings` (V068).
///
/// Operator-level and tenant-scoped: the tenant is captured at construction by
/// the backing `PgSecuritySettingsStore` in composition, so the trait carries no
/// tenant argument. A missing row yields
/// [`brassclaw_turns::run_profile::SecurityModeConfig::default`] (all `Auto`).
/// The C.6 cross-turn driver consumes the same row through the turns-layer
/// [`brassclaw_turns::run_profile::SecurityConfigSource`] port; this trait is
/// the WebUI CRUD surface over it.
#[async_trait]
pub trait SecuritySettingsStore: Send + Sync {
    /// Load the operator-level security config for the store's tenant.
    async fn get(
        &self,
    ) -> Result<brassclaw_turns::run_profile::SecurityModeConfig, SecuritySettingsError>;

    /// Upsert the operator-level security config for the store's tenant.
    /// Returns the full updated config (re-read after write).
    async fn upsert(
        &self,
        config: &brassclaw_turns::run_profile::SecurityModeConfig,
    ) -> Result<brassclaw_turns::run_profile::SecurityModeConfig, SecuritySettingsError>;
}

// ── IntentInputsStore ─────────────────────────────────────────────────────────

/// A single row from `reborn_intent_inputs`, returned by the Settings UI API.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentInputRow {
    pub id: String,
    pub input_text: String,
    /// Class code: 1=Word, 2=Partial, 3=Sentence, 4=KeywordFallback.
    pub input_class: i16,
    pub component_id: String,
    pub component_class_code: i16,
    pub score: i32,
    pub source: String,
    pub needs_review: bool,
}

/// Response body for `GET /api/settings/intent-inputs`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentInputListResponse {
    pub items: Vec<IntentInputRow>,
}

/// Request body for `PUT /api/settings/intent-inputs`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertIntentInputRequest {
    pub project_id: String,
    pub component_id: String,
    pub component_class_code: u16,
    pub input_text: String,
    /// Class code: 1=Word, 2=Partial, 3=Sentence.
    pub input_class: i16,
}

/// Storage port for `reborn_intent_inputs`.
///
/// Backed by `PgIntentInputsStore` when Postgres + skills-db are active.
/// Default trait methods return 501 so DB-less builds fail safe.
#[async_trait]
pub trait IntentInputsStore: Send + Sync {
    /// List intent inputs for a scope, optionally filtered by component.
    async fn list(
        &self,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
        component_id: Option<&str>,
    ) -> Result<Vec<IntentInputRow>, Box<dyn std::error::Error + Send + Sync>>;

    /// Upsert an intent input (idempotent by unique index).
    async fn upsert(
        &self,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
        req: &UpsertIntentInputRequest,
    ) -> Result<IntentInputRow, Box<dyn std::error::Error + Send + Sync>>;

    /// Delete all intent inputs for a specific component.
    async fn purge_for_component(
        &self,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
        component_id: &str,
    ) -> Result<u64, Box<dyn std::error::Error + Send + Sync>>;
}

// ── Orchestrator MCP Server settings ─────────────────────────────────────────

/// Current state of the Orchestrator MCP Server.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum McpServerState {
    /// Server is listening and accepting connections.
    Running,
    /// Server is stopped / not yet started.
    Stopped,
    /// Server failed to start or encountered a fatal error.
    Error,
}

/// Process-local compatibility settings for the inbound MCP server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerSettings {
    /// TCP port the MCP server listens on. Default: 9090.
    pub port: u16,
    /// Compatibility field: always true. Server lifetime is instance-owned,
    /// independent of Kohai's request-local provider connection.
    pub auto_start: bool,
}

impl Default for McpServerSettings {
    fn default() -> Self {
        Self {
            port: 9090,
            auto_start: true,
        }
    }
}

/// Request body for `PUT /api/settings/mcp-server`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateMcpServerSettingsRequest {
    /// New port (1024–65535). Ignored if already running; restart required
    /// to apply.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    /// Compatibility field; false is rejected by the inbound service.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_start: Option<bool>,
}

/// Response for `GET /api/settings/mcp-server` and `PUT /api/settings/mcp-server`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerSettingsResponse {
    pub settings: McpServerSettings,
}

/// Response for `GET /api/settings/mcp-server/status`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerStatusResponse {
    pub state: McpServerState,
    /// Port currently being listened on. `None` when stopped.
    pub port: Option<u16>,
    /// Full authenticated endpoint URL when running.
    pub endpoint_url: Option<String>,
    /// Human-readable error message when `state == "error"`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Request body for `POST /api/settings/mcp-server/start`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct McpServerStartRequest {
    /// Override port for this start only (does not persist settings).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
}

/// Response for `POST /api/settings/mcp-server/start` and `.../stop`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerActionResponse {
    pub state: McpServerState,
    pub message: String,
}

/// Error type for MCP server service operations.
#[derive(Debug, thiserror::Error)]
pub enum McpServerServiceError {
    #[error("service unavailable: {0}")]
    Unavailable(String),
    #[error("invalid request: {0}")]
    Invalid(String),
    #[error("internal error: {0}")]
    Internal(String),
}

/// Inbound MCP settings/readiness facade. Instance startup/shutdown owns the
/// server lifetime; provider connections must not start or stop its listener.
///
/// Backed by `McpServerServiceImpl` in `brassclaw_reborn_composition`.
/// In DB-less / no-composition mode the default trait impl returns 501.
#[async_trait]
pub trait McpServerService: Send + Sync {
    /// Get current settings and running state.
    async fn get_settings(&self) -> Result<McpServerSettingsResponse, McpServerServiceError>;

    /// Update settings (persisted in-memory; survives until process restart).
    /// Port change requires a restart to take effect if server is running.
    async fn update_settings(
        &self,
        req: UpdateMcpServerSettingsRequest,
    ) -> Result<McpServerSettingsResponse, McpServerServiceError>;

    /// Get the live status (running/stopped/error, port, endpoint URL).
    async fn get_status(&self) -> Result<McpServerStatusResponse, McpServerServiceError>;

    /// Start the MCP server. No-op if already running.
    async fn start(
        &self,
        req: McpServerStartRequest,
    ) -> Result<McpServerActionResponse, McpServerServiceError>;

    /// Stop the MCP server. No-op if already stopped.
    async fn stop(&self) -> Result<McpServerActionResponse, McpServerServiceError>;
}

// ── ConfigStore (Agent / Networking settings) ─────────────────────────────────

/// Key prefixes that are safe to expose via `GET /api/settings/config`.
///
/// Any key not matching one of these prefixes is silently excluded from reads
/// and rejected on writes, preventing exposure of internal secrets.
pub const CONFIG_ALLOWED_PREFIXES: &[&str] = &[
    "agent.",
    "heartbeat.",
    "sandbox.",
    "routines.",
    "safety.",
    "skills.",
    "search.",
    "channels.",
    "tunnel.",
];

/// Response body for `GET /api/settings/config`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SettingsConfigResponse {
    pub settings: std::collections::HashMap<String, String>,
}

/// Request body for `PUT /api/settings/config/{key}`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UpdateSettingRequest {
    /// New value.  Pass an empty string to delete the key.
    pub value: String,
}

/// Response body for `PUT /api/settings/config/{key}`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UpdateSettingResponse {
    pub key: String,
    pub value: Option<String>,
    pub success: bool,
}

/// Error type returned by [`ConfigStore`] methods.
#[derive(Debug, thiserror::Error)]
pub enum ConfigStoreError {
    #[error("config store DB unavailable: {0}")]
    Unavailable(String),
    #[error("config store query failed: {0}")]
    QueryFailed(String),
    #[error("config key not allowed: {key}")]
    KeyNotAllowed { key: String },
}

/// Port backing `GET /api/settings/config` and `PUT /api/settings/config/{key}`.
///
/// Reads and writes the `brassclaw_config` table (same backing store used by
/// the interceptor persona and LLM config).  Only keys matching
/// [`CONFIG_ALLOWED_PREFIXES`] are exposed.
///
/// Default implementations return 503 so DB-less builds fail visibly.
#[async_trait]
pub trait ConfigStore: Send + Sync {
    /// Read all allowed config keys for this tenant.
    async fn get_all(&self) -> Result<SettingsConfigResponse, ConfigStoreError>;
    /// Write (or delete when `value` is empty) a single allowed key.
    async fn set_key(
        &self,
        key: &str,
        value: &str,
    ) -> Result<UpdateSettingResponse, ConfigStoreError>;
}

// ── SettingsListingService ────────────────────────────────────────────────────

/// Trait that backs the six `GET /api/settings/{type}` listing endpoints.
///
/// Each method corresponds to one Settings UI tab that shows a flat list of
/// component rows from a Postgres table.  Default implementations return
/// `501 Not Implemented` so DB-less builds fail visibly rather than silently.
///
/// The Postgres-backed implementation lives in
/// `brassclaw_reborn_composition::pg_settings_listing`.
#[async_trait]
pub trait SettingsListingService: Send + Sync {
    async fn list_recipes(&self) -> Result<SettingsListResponse, SettingsListingError>;
    async fn list_skills(&self) -> Result<SettingsListResponse, SettingsListingError>;
    async fn list_tools(&self) -> Result<SettingsListResponse, SettingsListingError>;
    async fn list_actions(&self) -> Result<SettingsListResponse, SettingsListingError>;
    async fn list_extensions(&self) -> Result<SettingsListResponse, SettingsListingError>;
    async fn list_orchestrators(&self) -> Result<SettingsListResponse, SettingsListingError>;
    async fn list_scaffolds(&self) -> Result<SettingsListResponse, SettingsListingError>;
    /// List ToolSkills (class 13, `reborn_tool_skills`) for the Settings UI.
    async fn list_tool_skills(&self) -> Result<SettingsListResponse, SettingsListingError>;
    /// List PythonCode (class 22, `reborn_python_code`) for the Settings UI.
    async fn list_python_code(&self) -> Result<SettingsListResponse, SettingsListingError>;
    /// List ExtensionCatalogues (class 23, `reborn_extension_catalogues`) for
    /// the Settings UI.
    async fn list_extension_catalogues(&self)
    -> Result<SettingsListResponse, SettingsListingError>;

    /// Read one catalog component's full row for the Settings UI detail pane
    /// (`GET /api/settings/{type}/{id}`).
    ///
    /// Unlike the list endpoints this does not filter on `validation_status`:
    /// the row is addressed by explicit id, and the Q2 reviewer needs to see
    /// rejected and pending components too.
    async fn get_component(
        &self,
        component_type: SettingsComponentType,
        id: &str,
    ) -> Result<SettingsComponentDetail, SettingsListingError>;

    /// Read the whole catalog's cross-reference graph
    /// (`GET /api/settings/component-graph`).
    ///
    /// Returned in one payload because reverse references ("which Recipes
    /// include this PythonCode") are only answerable with every Recipe's
    /// `step_descriptions` in hand.
    async fn component_graph(&self) -> Result<SettingsComponentGraph, SettingsListingError>;
}

/// Error type returned by [`SettingsListingService`] methods.
#[derive(Debug, thiserror::Error)]
pub enum SettingsListingError {
    #[error("settings listing DB unavailable: {0}")]
    Unavailable(String),
    #[error("settings listing query failed: {0}")]
    QueryFailed(String),
    /// The table backing this Settings tab does not exist in the connected
    /// database. This is a backend configuration bug — a tab wired to a
    /// table name that was never migrated — never a normal empty state, and
    /// must be surfaced as a hard error rather than silently rendering an
    /// empty tab.
    #[error("settings listing table missing: {0}")]
    MissingTable(String),
    /// The requested component id is not a UUID. Every catalog table keys on
    /// `id UUID`, so this is a malformed request, not a missing row.
    #[error("settings component id is not a valid UUID: {0}")]
    InvalidId(String),
    /// No row with that id in this tenant's scope for the requested type.
    #[error("settings component not found: {0}")]
    NotFound(String),
}

#[cfg(test)]
mod execution_limits_update_tests {
    use super::UpdateMontyVmSettingsRequest;
    use brassclaw_host_api::MontyExecutionLimits;

    #[test]
    fn execution_limit_updates_require_every_current_field() {
        let limits = MontyExecutionLimits {
            worker_adapter_reserve_bytes: 0,
            max_pending_ownership_checks: 17,
            status_poll_interval_millis: 7000,
            ..Default::default()
        };
        let complete = serde_json::to_value(limits).unwrap();
        let update: UpdateMontyVmSettingsRequest = serde_json::from_value(
            serde_json::json!({"expected_revision":7,"execution_limits":complete}),
        )
        .unwrap();
        assert_eq!(update.execution_limits, Some(limits));
        for field in complete.as_object().unwrap().keys() {
            let mut incomplete = complete.clone();
            incomplete.as_object_mut().unwrap().remove(field);
            let body = serde_json::json!({"expected_revision":7,"execution_limits":incomplete});
            assert!(
                serde_json::from_value::<UpdateMontyVmSettingsRequest>(body.clone()).is_err(),
                "missing {field} must not reset that field to its default"
            );
            assert!(
                serde_json::from_str::<UpdateMontyVmSettingsRequest>(&body.to_string()).is_err(),
                "raw JSON missing {field} must not reset that field to its default"
            );
        }
        // Legacy database decoding still has its migration defaults. Only the
        // API replacement contract requires all fields, not stored old rows.
        let mut legacy = complete;
        legacy
            .as_object_mut()
            .unwrap()
            .remove("max_pending_ownership_checks");
        let stored: MontyExecutionLimits = serde_json::from_value(legacy).unwrap();
        assert_eq!(stored.max_pending_ownership_checks, 8);
    }

    #[test]
    fn execution_limit_updates_keep_patch_and_strict_json_semantics() {
        for body in ["{}", r#"{"execution_limits":null}"#] {
            let update: UpdateMontyVmSettingsRequest = serde_json::from_str(body).unwrap();
            assert_eq!(update.execution_limits, None);
        }
        let complete = serde_json::to_value(MontyExecutionLimits::default()).unwrap();
        for invalid in [
            serde_json::Value::Null,
            serde_json::json!("17"),
            serde_json::json!(1.5),
        ] {
            let mut value = complete.clone();
            value["max_pending_ownership_checks"] = invalid;
            assert!(
                serde_json::from_value::<UpdateMontyVmSettingsRequest>(
                    serde_json::json!({"execution_limits":value})
                )
                .is_err()
            );
        }
        let mut unknown = complete.clone();
        unknown["unsupported_limit"] = serde_json::json!(1);
        assert!(
            serde_json::from_value::<UpdateMontyVmSettingsRequest>(
                serde_json::json!({"execution_limits":unknown})
            )
            .is_err()
        );
        // Converting directly through Value would silently discard duplicate
        // keys. The request visitor must retain the original parser's error.
        let duplicate = format!(
            "{{\"execution_limits\":{{\"max_pending_ownership_checks\":17,{}}}}}",
            serde_json::to_string(&complete)
                .unwrap()
                .trim_start_matches('{')
                .trim_end_matches('}')
        );
        assert!(serde_json::from_str::<UpdateMontyVmSettingsRequest>(&duplicate).is_err());
    }
}
