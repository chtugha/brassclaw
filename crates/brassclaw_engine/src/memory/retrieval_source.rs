//! `RetrievalSource` — abstraction over DB-backed prior-knowledge retrieval.
//!
//! - [`PostgresSource`] — reads all validated component tables via a single UNION ALL
//!   query (PERF-05 "single-query fetch"). Available when the `skills-db` feature is
//!   active and a `PgPool` is wired in.
//!
//! Enforces:
//!   `validation_status = 'validated'`
//!
//! # Token budget
//!
//! Components are accumulated in `(class_code ASC, prompt_uid ASC)` order.
//! `None` has no artificial ceiling; `Some` caps estimated tokens.
//! The entire budget is honoured — partial rows are not split.

#[cfg(feature = "skills-db")]
use std::sync::Arc;
#[cfg(feature = "skills-db")]
use std::sync::Mutex;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::types::error::EngineError;

/// Approximate tokens-per-byte for English prose (~4 bytes/token).
#[cfg(any(feature = "skills-db", test))]
const TOKENS_PER_BYTE: f64 = 0.25;

/// A single retrieved component row normalised across all class tables.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComponentItem {
    /// Unique component ID (UUID).
    pub id: uuid::Uuid,
    /// Class code (0–21, 50).  See `intent_system::class_label`.
    pub class_code: i32,
    /// Monotonic prompt-assembly ordinal.
    pub prompt_uid: i64,
    /// Human-readable name.
    pub name: String,
    /// Short description (may be empty).
    pub description: String,
    /// Effective prior-knowledge text.
    ///
    /// If the DB row has a non-NULL `prior_knowledge_content`, that is used
    /// (Solution Override path §3.13). Otherwise this is the row's `content`
    /// / `body` column value.
    pub effective_content: String,
    /// When true, this component's content replaces the normal assembly and
    /// should be returned verbatim to `default.py` (§3.13 Solution Override).
    pub override_prompt_creation: bool,
}

/// Scope for component retrieval — must match the 4-part scope tuple on all
/// component tables.
#[derive(Debug, Clone)]
pub struct ComponentScope {
    pub tenant_id: String,
    pub user_id: String,
    pub agent_id: String,
    pub project_id: String,
}

/// Error type for retrieval-source operations.
#[derive(Debug, thiserror::Error)]
pub enum RetrievalSourceError {
    #[error("retrieval DB error: {0}")]
    Db(String),
    #[error("retrieval engine error: {0}")]
    Engine(String),
}

impl From<EngineError> for RetrievalSourceError {
    fn from(e: EngineError) -> Self {
        Self::Engine(e.to_string())
    }
}

/// Tier-0 / Tier-1 routing signals harvested from the matched Recipe row by
/// `PostgresSource::fetch_for_turn` (v3 Phase E / plan §0.8).
///
/// Carried on [`FetchForTurnResult::SplitResult`] so the Phase-H Tier-0/Tier-1
/// consumer (the agent-loop `RecipeStage` via the composition
/// `PgRetrievalLookup` bridge) can dispatch without re-querying the DB. This is
/// a greenfield v3 type (FIND-08) — it does not extend any existing type.
#[derive(Debug, Clone)]
pub struct TurnRoutingSignals {
    /// From the matched Recipe row's own `override_prompt_column` column
    /// (Q4→A): when true the assembled prior knowledge replaces the normal
    /// prompt-assembly path (§3.13 Solution Override).
    pub override_prompt_creation: bool,
    /// Orchestrator-channel UUIDs (the `orchestrator_items` ids) serialized as
    /// strings — the orchestrator-channel identity set for the turn (Wilson
    /// scoring / `record_recipe_outcome`).
    pub matched_component_ids: Vec<String>,
    /// Human-readable label for the matched variant — the matched
    /// `RecipeVariant.variant_key` (no `label` field exists in the data model;
    /// Q1→A resolved this is the label source).
    pub variant_label: String,
    /// The `step_link` of the matched recipe variant (the IBS entry point).
    pub step_link: String,
    /// `!tier0_eligible` (Q3→A — always complements): when true the turn needs
    /// an LLM call (Tier-1); when false Tier-0 deterministic execution suffices.
    pub llm_call_required: bool,
    /// Wilson lower-bound from the matched Recipe row (for metrics / logging).
    pub wilson_lower: f64,
    /// Pre-computed Tier-0 eligibility. TRUE only when ALL of: tier ∈ {mature,
    /// candidate}, `wilson_lower ≥ 0.70`, `validation_status = 'validated'`,
    /// AND a validation hook is wired (`has_validation`). Computed by
    /// `fetch_for_turn` from the row via `Recipe::is_tier0_eligible()` (the
    /// FULL check in `types/recipe.rs`), NOT the stripped `PgRecipe::
    /// is_tier0_eligible()` which omits the `wilson_lower ≥ 0.70` guard
    /// (FIND-P9-09 / §0.8 discrepancy note). Under §0.23 `validated ⇒ has_
    /// validation`, so the `has_validation` guard is subsumed by the
    /// `validation_status = 'validated'` requirement (Q2→A).
    pub tier0_eligible: bool,
    /// The matched Recipe component UUID (class 21) as a string. `Some`
    /// whenever this `SplitResult` came from `fetch_recipe_split_result`
    /// (both construction sites there receive the `recipe_id` param), so
    /// the Model B/C agent-loop Tier-0 path can stamp it onto
    /// `recipe_tier_zero_*` events and the engine can surface it through
    /// the pkr dict + `OrchestratorResult.tier_zero_outcome` (v3 Phase
    /// H.4). Reused by Model B/C (the `LoopOrchestratorPort` driver + the
    /// engine `pub` fns extracted in H.8), NOT Model A — the `default.py`
    /// step-0 `tier_zero` branch that previously read this was removed in
    /// v3 Phase H.5 O3. `None` on non-recipe paths and in test fixtures
    /// (v3 Phase H4.3).
    pub recipe_id: Option<String>,
    /// The matched Recipe's display name (`reborn_recipes.name`, read at
    /// `fetch_recipe_split_result` line 810). Surfaced end-to-end (v3 Phase
    /// H4.5, Q-A) so the `recipe_tier_zero_*` `EventKind` variants carry a
    /// human-readable recipe name (not just the UUID) — the `variant_label`
    /// above is the matched variant key, NOT the recipe name. Always present
    /// on the recipe path (every `TurnRoutingSignals` is built inside
    /// `fetch_recipe_split_result` or a test fixture that supplies one).
    /// Reused by Model B/C (same emitter path as `recipe_id` above), NOT
    /// Model A (the `default.py` reader was removed in v3 Phase H.5 O3).
    pub recipe_name: String,
}

/// Result of an intent-driven `fetch_for_turn` call.
///
/// The common cases are a list of assembled components or a disambiguation
/// request (when multiple near-equal candidates exist in `reborn_intent_inputs`).
/// Phase E (§0.8) adds one Tier-0 routing variant: `SplitResult` (a Recipe
/// intent match with a `step_link` whose IBS-compiled steps are pre-fetched
/// into Rust / orchestrator channels with routing signals). Actions (class 16)
/// no longer short-circuit here — they route through `host.compose_orchestrator`
/// → `PgCompositionPort::compose_action_program` (HI.1).
#[derive(Debug)]
pub enum FetchForTurnResult {
    /// No-match UNION ALL path or non-recipe intent match (existing behaviour
    /// unchanged): one or more components retrieved and ready to assemble.
    Components(Vec<ComponentItem>),
    /// Multiple near-equal intent candidates — the orchestrator should surface
    /// a disambiguation message to the user (spec §3.12 Q11).
    Disambiguation(Vec<crate::memory::intent_system::IntentCandidate>),
    /// Intent matched a Recipe (class 21) with a `step_link`. The IBS compiled
    /// the recipe's `step_descriptions` + the matched variant's
    /// `variable_patterns` into Rust-only (`rust_steps`) and orchestrator
    /// (`orchestrator_steps`) channels; the component items for each channel
    /// are pre-fetched here, and `routing` carries the Tier-0/Tier-1 dispatch
    /// signals for the Phase-H consumer.
    SplitResult {
        /// ToolSkill bodies — Rust-only channel (Tier-0 deterministic dispatch).
        rust_items: Vec<ComponentItem>,
        /// Skill + PythonCode bodies — orchestrator channel (LLM prior knowledge).
        orchestrator_items: Vec<ComponentItem>,
        routing: TurnRoutingSignals,
        /// The compiled `BuildInstruction` carrying the per-step structure
        /// (channel split, `include` UUIDs, `tool_bindings` with
        /// `{{vars.name}}` already substituted into `params`) so the Phase-H
        /// `RecipeStage` / `TierZeroExecutionStage` consumer can dispatch
        /// Tier-0 tool invocations without re-compiling. `None` when
        /// `build_instruction` soft-failed (§7.4: empty channels +
        /// `llm_call_required = true`). Upgrade per subplan §7.5.
        /// Boxed to keep `FetchForTurnResult::SplitResult` under clippy's
        /// `large_enum_variant` threshold — `BuildInstruction` carries four
        /// `Vec`s (~96 bytes inline) and, together with the routing signals
        /// added in v3 Phase H.4, would otherwise dominate the whole enum's
        /// size. `FetchForTurnResult` is a one-shot transient return from
        /// `fetch_for_turn` (built once per turn, never bulk-stored), so the
        /// single heap indirection has no throughput cost. Matches the
        /// `ThreadOutcome::GatePaused.paused_lease` boxing precedent.
        instruction: Option<Box<crate::memory::instruction_builder::BuildInstruction>>,
    },
}

/// Trait for prior-knowledge component retrieval.
///
/// Both backends return components in `(class_code ASC, prompt_uid ASC)` order,
/// subject only to an explicitly supplied token budget (`None` is unbudgeted).
#[async_trait]
pub trait RetrievalSource: Send + Sync {
    /// Fetch validated components for the given scope, query, and consumer tag.
    ///
    /// `consumer_tag` is the numeric class-code prefix of the calling component
    /// (e.g. `"02"` for the orchestrator). The DB backend requires it in the row's
    /// `consumer_tags[]`; the RAM backend ignores it and returns all matching docs.
    ///
    /// `None` includes all eligible components, without an artificial token
    /// ceiling. `Some` caps estimated tokens. Ordering is deterministic:
    /// `(class_code ASC, prompt_uid ASC)`.
    async fn fetch_for_consumer(
        &self,
        scope: &ComponentScope,
        query: &str,
        token_budget: Option<usize>,
        consumer_tag: &str,
    ) -> Result<Vec<ComponentItem>, RetrievalSourceError>;

    /// Intent-driven retrieval for a live turn (Step 6.7).
    ///
    /// 1. Attempt intent resolution via `reborn_intent_inputs`.
    /// 2. On a unique match: fetch the specific component by ID + increment score.
    /// 3. On disambiguation: return the candidates for UX surfacing.
    /// 4. On no-match: fall back to `fetch_for_consumer` (keyword path).
    ///
    /// The default implementation delegates to `fetch_for_consumer`. DB-backed
    /// sources override this to use the intent store.
    async fn fetch_for_turn(
        &self,
        scope: &ComponentScope,
        query: &str,
        token_budget: Option<usize>,
        sender_class_code: &str,
    ) -> Result<FetchForTurnResult, RetrievalSourceError> {
        let items = self
            .fetch_for_consumer(scope, query, token_budget, sender_class_code)
            .await?;
        Ok(FetchForTurnResult::Components(items))
    }
}

// ---------------------------------------------------------------------------
// PostgresSource — DB-backed UNION ALL retrieval (skills-db feature)
// ---------------------------------------------------------------------------

/// DB-backed retrieval source.
///
/// Issues a single UNION ALL query across all validated component tables
/// (PERF-05) and returns results ordered by `(class_code ASC, prompt_uid ASC)`.
/// One cached `SplitResult` entry.
///
/// Stores the decomposed components of `FetchForTurnResult::SplitResult`
/// (all individually `Clone`) plus the wall-clock timestamp at which this
/// entry was stored, used for `last_graduation_at` eviction (§0.7 / Phase N.3).
#[cfg(feature = "skills-db")]
#[derive(Clone)]
struct CachedSplitResult {
    rust_items: Vec<ComponentItem>,
    orchestrator_items: Vec<ComponentItem>,
    routing: TurnRoutingSignals,
    instruction: Option<crate::memory::instruction_builder::BuildInstruction>,
    /// Wall-clock instant this entry was inserted.
    cached_at: brassclaw_host_api::Timestamp,
}

/// Enforces `validation_status = 'validated'`.
#[cfg(feature = "skills-db")]
pub struct PostgresSource {
    pool: Arc<brassclaw_pg::PgPool>,
    /// Per-process SplitResult memo-cache (§0.7 / Phase N.3).
    ///
    /// Key: `(scope_key, cache_key)` where
    /// - `scope_key`  = `"{tenant_id}|{user_id}|{agent_id}|{project_id}"`
    /// - `cache_key`  = `sha256(step_link + "|" + sha256(step_descriptions_json)
    ///                         + "|" + sha256(variable_patterns_sorted_json))`
    ///
    /// Eviction is event-driven: on every cache hit the store reads
    /// `last_graduation_at` from `reborn_monty_vm_settings` (one PK read,
    /// sub-millisecond). If `last_graduation_at > cached_at` the entry is
    /// removed and the full `fetch_recipe_split_result` pipeline re-runs.
    /// No TTL required as primary mechanism (§0.7).
    split_cache: Arc<Mutex<std::collections::HashMap<(String, String), CachedSplitResult>>>,
}

#[cfg(feature = "skills-db")]
impl PostgresSource {
    pub fn new(pool: Arc<brassclaw_pg::PgPool>) -> Self {
        Self {
            pool,
            split_cache: Arc::new(Mutex::new(std::collections::HashMap::new())),
        }
    }

    /// Read public prompt components through the ordinary consumer query in
    /// an owned snapshot. This does not grant approval or bypass tenant,
    /// validation, private-tag or consumer-tag filters. An explicit `None`
    /// budget keeps all eligible rows; the caller owns transaction custody.
    pub async fn fetch_for_consumer_with_client(
        client: &(impl tokio_postgres::GenericClient + Sync),
        scope: &ComponentScope,
        token_budget: Option<usize>,
        consumer_tag: &str,
    ) -> Result<Vec<ComponentItem>, RetrievalSourceError> {
        use tokio_postgres::types::ToSql;

        // PERF-05: single UNION ALL across all component tables.
        // Each sub-select projects to (id, class_code, prompt_uid, name,
        // description, effective_content, override_prompt_creation).
        //
        // Tables with a plain `content` column use COALESCE(prior_knowledge_content, content).
        // reborn_skills uses `body` as the content column.
        // reborn_extensions_unified uses `description` as the fallback (no plain content).
        // reborn_actions uses `description` as the fallback (no plain content — steps is JSONB).
        //
        // reborn_tools (class 00) is excluded — no prompt text.
        // Scope params: $1=tenant_id, $2=user_id, $3=agent_id, $4=project_id,
        // $5=consumer_tag (must be in consumer_tags[]).
        //
        // Builtin union (Phase C.2): each sub-select also returns
        // `source = 'system' AND validation_status = 'validated'` rows
        // tenant-globally — i.e. tenant-anchored ($1) but agnostic on
        // user_id/agent_id/project_id — so seeded builtins are visible to
        // every turn under the tenant without a per-scope seed. The
        // validator-tag + consumer-tag filters still apply to system rows.
        // Tenant isolation is preserved (no cross-tenant leak).
        let query_sql = "
            SELECT id, class_code, prompt_uid, name, description, effective_content,
                   override_prompt_creation
            FROM (
                -- reborn_skills (classes 1-3)
                -- `reborn_skills` has no `prior_knowledge_content` / `override_prompt_creation`
                -- columns (V027 lacks them; V046 added them to 8 other component tables but
                -- NOT reborn_skills). `body` is the content column; solution-override is N/A.
                SELECT id::text, class_code::int, prompt_uid::bigint,
                       name, description,
                       body AS effective_content,
                       false AS override_prompt_creation
                FROM reborn_skills
                WHERE tenant_id = $1
                  AND validation_status = 'validated'
                  AND NOT ('05:validator' = ANY(consumer_tags))
                  AND $5 = ANY(consumer_tags)
                  AND ( (user_id = $2 AND agent_id = $3 AND project_id = $4)
                        OR source = 'system' )

                UNION ALL

                -- reborn_extensions_unified (classes 4-9)
                SELECT id::text, class_code::int, prompt_uid::bigint,
                       name, description,
                       COALESCE(prior_knowledge_content, description) AS effective_content,
                       override_prompt_creation
                FROM reborn_extensions_unified
                WHERE tenant_id = $1
                  AND validation_status = 'validated'
                  AND NOT ('05:validator' = ANY(consumer_tags))
                  AND $5 = ANY(consumer_tags)
                  AND ( (user_id = $2 AND agent_id = $3 AND project_id = $4)
                        OR source = 'system' )

                UNION ALL

                -- reborn_actions (class 16)
                SELECT id::text, class_code::int, prompt_uid::bigint,
                       name, description,
                       COALESCE(prior_knowledge_content, description) AS effective_content,
                       override_prompt_creation
                FROM reborn_actions
                WHERE tenant_id = $1
                  AND validation_status = 'validated'
                  AND NOT ('05:validator' = ANY(consumer_tags))
                  AND $5 = ANY(consumer_tags)
                  AND ( (user_id = $2 AND agent_id = $3 AND project_id = $4)
                        OR source = 'system' )

                UNION ALL

                -- reborn_specs (class 12)
                SELECT id::text, class_code::int, prompt_uid::bigint,
                       name, '' AS description,
                       COALESCE(NULLIF(prior_knowledge_content, ''), content) AS effective_content,
                       override_prompt_creation
                FROM reborn_specs
                WHERE tenant_id = $1
                  AND validation_status = 'validated'
                  AND NOT ('05:validator' = ANY(consumer_tags))
                  AND $5 = ANY(consumer_tags)
                  AND ( (user_id = $2 AND agent_id = $3 AND project_id = $4)
                        OR source = 'system' )

                UNION ALL

                -- reborn_tool_skills (class 13)
                SELECT id::text, class_code::int, prompt_uid::bigint,
                       name, '' AS description,
                       COALESCE(NULLIF(prior_knowledge_content, ''), content) AS effective_content,
                       override_prompt_creation
                FROM reborn_tool_skills
                WHERE tenant_id = $1
                  AND validation_status = 'validated'
                  AND NOT ('05:validator' = ANY(consumer_tags))
                  AND $5 = ANY(consumer_tags)
                  AND ( (user_id = $2 AND agent_id = $3 AND project_id = $4)
                        OR source = 'system' )

                UNION ALL

                -- reborn_plans (class 14)
                SELECT id::text, class_code::int, prompt_uid::bigint,
                       name, '' AS description,
                       COALESCE(NULLIF(prior_knowledge_content, ''), content) AS effective_content,
                       override_prompt_creation
                FROM reborn_plans
                WHERE tenant_id = $1
                  AND validation_status = 'validated'
                  AND NOT ('05:validator' = ANY(consumer_tags))
                  AND $5 = ANY(consumer_tags)
                  AND ( (user_id = $2 AND agent_id = $3 AND project_id = $4)
                        OR source = 'system' )

                UNION ALL

                -- reborn_summaries (class 15)
                SELECT id::text, class_code::int, prompt_uid::bigint,
                       name, '' AS description,
                       COALESCE(NULLIF(prior_knowledge_content, ''), content) AS effective_content,
                       override_prompt_creation
                FROM reborn_summaries
                WHERE tenant_id = $1
                  AND validation_status = 'validated'
                  AND NOT ('05:validator' = ANY(consumer_tags))
                  AND $5 = ANY(consumer_tags)
                  AND ( (user_id = $2 AND agent_id = $3 AND project_id = $4)
                        OR source = 'system' )

                UNION ALL

                -- reborn_docus (class 17)
                SELECT id::text, class_code::int, prompt_uid::bigint,
                       name, '' AS description,
                       COALESCE(NULLIF(prior_knowledge_content, ''), content) AS effective_content,
                       override_prompt_creation
                FROM reborn_docus
                WHERE tenant_id = $1
                  AND validation_status = 'validated'
                  AND NOT ('05:validator' = ANY(consumer_tags))
                  AND $5 = ANY(consumer_tags)
                  AND ( (user_id = $2 AND agent_id = $3 AND project_id = $4)
                        OR source = 'system' )

                UNION ALL

                -- reborn_lessons (class 18)
                SELECT id::text, class_code::int, prompt_uid::bigint,
                       name, '' AS description,
                       COALESCE(NULLIF(prior_knowledge_content, ''), content) AS effective_content,
                       override_prompt_creation
                FROM reborn_lessons
                WHERE tenant_id = $1
                  AND validation_status = 'validated'
                  AND NOT ('05:validator' = ANY(consumer_tags))
                  AND $5 = ANY(consumer_tags)
                  AND ( (user_id = $2 AND agent_id = $3 AND project_id = $4)
                        OR source = 'system' )

                UNION ALL

                -- reborn_issues (class 19)
                SELECT id::text, class_code::int, prompt_uid::bigint,
                       name, '' AS description,
                       COALESCE(NULLIF(prior_knowledge_content, ''), content) AS effective_content,
                       override_prompt_creation
                FROM reborn_issues
                WHERE tenant_id = $1
                  AND validation_status = 'validated'
                  AND NOT ('05:validator' = ANY(consumer_tags))
                  AND $5 = ANY(consumer_tags)
                  AND ( (user_id = $2 AND agent_id = $3 AND project_id = $4)
                        OR source = 'system' )

                UNION ALL

                -- reborn_notes (class 20)
                SELECT id::text, class_code::int, prompt_uid::bigint,
                       name, '' AS description,
                       COALESCE(NULLIF(prior_knowledge_content, ''), content) AS effective_content,
                       override_prompt_creation
                FROM reborn_notes
                WHERE tenant_id = $1
                  AND validation_status = 'validated'
                  AND NOT ('05:validator' = ANY(consumer_tags))
                  AND $5 = ANY(consumer_tags)
                  AND ( (user_id = $2 AND agent_id = $3 AND project_id = $4)
                        OR source = 'system' )

                UNION ALL

                -- reborn_recipes (class 21)
                SELECT id::text, class_code::int, prompt_uid::bigint,
                       name, '' AS description,
                       COALESCE(NULLIF(prior_knowledge_content, ''), '') AS effective_content,
                       override_prompt_creation
                FROM reborn_recipes
                WHERE tenant_id = $1
                  AND validation_status = 'validated'
                  AND NOT ('05:validator' = ANY(consumer_tags))
                  AND $5 = ANY(consumer_tags)
                  AND ( (user_id = $2 AND agent_id = $3 AND project_id = $4)
                        OR source = 'system' )

                UNION ALL

                -- reborn_python_code (class 22)
                SELECT id::text, class_code::int, prompt_uid::bigint,
                       name, '' AS description,
                       COALESCE(NULLIF(prior_knowledge_content, ''), content) AS effective_content,
                       override_prompt_creation
                FROM reborn_python_code
                WHERE tenant_id = $1
                  AND validation_status = 'validated'
                  AND NOT ('05:validator' = ANY(consumer_tags))
                  AND $5 = ANY(consumer_tags)
                  AND ( (user_id = $2 AND agent_id = $3 AND project_id = $4)
                        OR source = 'system' )

                UNION ALL

                -- reborn_extension_catalogues (class 23)
                SELECT id::text, class_code::int, prompt_uid::bigint,
                       name, '' AS description,
                       COALESCE(NULLIF(prior_knowledge_content, ''), overview_doc) AS effective_content,
                       override_prompt_creation
                FROM reborn_extension_catalogues
                WHERE tenant_id = $1
                  AND validation_status = 'validated'
                  AND NOT ('05:validator' = ANY(consumer_tags))
                  AND $5 = ANY(consumer_tags)
                  AND ( (user_id = $2 AND agent_id = $3 AND project_id = $4)
                        OR source = 'system' )
            ) AS components
            ORDER BY class_code ASC, prompt_uid ASC, id ASC
        ";

        let params: &[&(dyn ToSql + Sync)] = &[
            &scope.tenant_id,
            &scope.user_id,
            &scope.agent_id,
            &scope.project_id,
            &consumer_tag,
        ];

        let rows = client
            .query(query_sql, params)
            .await
            .map_err(|e| RetrievalSourceError::Db(e.to_string()))?;

        let mut items = Vec::new();
        let mut tokens_used = 0usize;

        for row in rows {
            let effective_content: &str = row.get(5);

            let cost = estimate_tokens(effective_content.len());
            if token_budget.is_some_and(|budget| tokens_used.saturating_add(cost) > budget)
                && !items.is_empty()
            {
                break;
            }
            tokens_used = tokens_used.saturating_add(cost);

            items.push(component_item_from_row(&row)?);
        }

        Ok(items)
    }
}

#[cfg(feature = "skills-db")]
#[async_trait]
impl RetrievalSource for PostgresSource {
    async fn fetch_for_consumer(
        &self,
        scope: &ComponentScope,
        _query: &str,
        token_budget: Option<usize>,
        consumer_tag: &str,
    ) -> Result<Vec<ComponentItem>, RetrievalSourceError> {
        let client = self
            .pool
            .get()
            .await
            .map_err(|e| RetrievalSourceError::Db(e.to_string()))?;

        Self::fetch_for_consumer_with_client(&**client, scope, token_budget, consumer_tag).await
    }

    /// Intent-driven retrieval (v3 Phase E / plan §0.8 + subplan §7).
    ///
    /// Runs `resolve_intent` first. On a single `Match` it dispatches by
    /// class code BEFORE any component fetch (FIND-P5-06):
    ///   - class 21 (Recipe) with a `step_link` → `SplitResult` via
    ///     [`PostgresSource::fetch_recipe_split_result`] (IBS compile +
    ///     batched channel fetch + `{{vars.name}}` substitution).
    ///   - anything else (legacy / non-variant recipe / other class) → the
    ///     existing per-UUID `fetch_component_by_id` → `Components` path.
    ///   - class 16 (Action) → falls through to `Components` here; the
    ///     actual execution is via `host.compose_orchestrator` →
    ///     `PgCompositionPort::compose_action_program` (HI.1).
    /// `Disambiguation` is surfaced as-is; only `NoMatch` enters the full
    /// UNION ALL scan (`fetch_for_consumer`). Matching errors propagate. `resolve_intent`
    /// already atomically increments the matched row's score (PERF-03,
    /// SEC-05) — no separate increment is needed.
    async fn fetch_for_turn(
        &self,
        scope: &ComponentScope,
        query: &str,
        token_budget: Option<usize>,
        sender_class_code: &str,
    ) -> Result<FetchForTurnResult, RetrievalSourceError> {
        use crate::memory::intent_system::{IntentResolution, IntentScope, resolve_intent};

        let intent_scope = IntentScope {
            tenant_id: scope.tenant_id.clone(),
            user_id: scope.user_id.clone(),
            agent_id: scope.agent_id.clone(),
            project_id: scope.project_id.clone(),
        };

        match resolve_intent(&self.pool, &intent_scope, query).await {
            Ok(IntentResolution::Match {
                component_id,
                component_class_code,
                step_link,
                input_text,
                is_template: _is_template,
            }) => {
                // Score already incremented inside resolve_intent (PERF-03).
                // `input_text` is the matched intent row's expression — the
                // literal for a Path 0 exact match (input_text == query) or the
                // `%`-template for a Path 1/2/3 template match. Phase M.4 passes
                // it to `fetch_recipe_split_result` so `capture_variables` runs
                // `extract_template_slots(template, user_text)` against the real
                // template instead of the inert `(query, query)` exact-match
                // pair (§0.17.3).
                if component_class_code == 21
                    && let Some(step_link) = step_link
                {
                    return self
                        .fetch_recipe_split_result(
                            scope,
                            component_id,
                            step_link,
                            &input_text,
                            query,
                        )
                        .await;
                }
                // Legacy / non-variant recipe / other class: fetch the
                // specific component from its class table (SEC-01 gate).
                let items =
                    fetch_component_by_id(&self.pool, scope, component_id, component_class_code)
                        .await?;
                if items.is_empty() {
                    return Err(RetrievalSourceError::Engine(
                        "matched component is unavailable".into(),
                    ));
                }
                Ok(FetchForTurnResult::Components(items))
            }
            Ok(IntentResolution::Disambiguation { candidates }) => {
                // Multiple near-equal matches — the orchestrator must surface
                // a disambiguation message before proceeding.
                Ok(FetchForTurnResult::Disambiguation(candidates))
            }
            Ok(IntentResolution::NoMatch) => {
                // Only actual No-Match may enter broad retrieval.
                let items = self
                    .fetch_for_consumer(scope, query, token_budget, sender_class_code)
                    .await?;
                Ok(FetchForTurnResult::Components(items))
            }
            Err(crate::memory::intent_system::IntentSystemError::Db(reason)) => {
                Err(RetrievalSourceError::Db(reason))
            }
            Err(error) => Err(RetrievalSourceError::Engine(error.to_string())),
        }
    }
}

// ---------------------------------------------------------------------------
// N.3 SplitResult memo-cache helpers (§0.7 / Phase N.3)
// ---------------------------------------------------------------------------

/// Compute the scope key used as the first element of the cache map key.
///
/// Format: `"{tenant_id}|{user_id}|{agent_id}|{project_id}"` — the `|`
/// separator is safe because scope components are validated at input to
/// contain only alphanumeric / `_` / `-` characters.
#[cfg(feature = "skills-db")]
fn split_cache_scope_key(scope: &ComponentScope) -> String {
    format!(
        "{}|{}|{}|{}",
        scope.tenant_id, scope.user_id, scope.agent_id, scope.project_id
    )
}

/// Compute the content-addressed cache key for a `SplitResult`.
///
/// Key formula (DESIGN-02 / §0.7, corrected by FIND-P10-02):
/// `sha256(step_link + "|" + sha256(step_descriptions_json) + "|" +
///         sha256(variable_patterns_sorted_json))`
///
/// Using `sha256(step_descriptions_json)` (computable from the raw DB text
/// BEFORE IBS compilation) avoids the circular dependency of the old formula
/// that keyed on `sorted_include_uuids` (those only exist after compilation).
#[cfg(feature = "skills-db")]
fn sha256_hex(input: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let bytes = Sha256::digest(input);
    bytes.iter().fold(String::with_capacity(64), |mut s, b| {
        use std::fmt::Write;
        write!(s, "{b:02x}").expect("write to String is infallible");
        s
    })
}

#[cfg(feature = "skills-db")]
fn split_cache_content_key(
    step_link: &str,
    step_descriptions_text: &str,
    variable_patterns_json: &str,
) -> String {
    let desc_hash = sha256_hex(step_descriptions_text.as_bytes());
    let vpat_hash = sha256_hex(variable_patterns_json.as_bytes());
    let combined = format!("{step_link}|{desc_hash}|{vpat_hash}");
    sha256_hex(combined.as_bytes())
}

// ---------------------------------------------------------------------------
// PostgresSource inherent helpers — Phase E SplitResult assembly
// ---------------------------------------------------------------------------

#[cfg(feature = "skills-db")]
impl PostgresSource {
    /// Compatibility assembly for an already matched Recipe. Missing rows,
    /// variants, invalid metadata, IBS and dependency failures remain errors;
    /// they never become broad retrieval or an empty successful workflow. The
    /// ordinary v3 catalogue retains its separate immutable typed execution path.
    async fn fetch_recipe_split_result(
        &self,
        scope: &ComponentScope,
        recipe_id: uuid::Uuid,
        step_link: String,
        matched_template: &str,
        query: &str,
    ) -> Result<FetchForTurnResult, RetrievalSourceError> {
        use crate::memory::instruction_builder::{
            StepDescriptionEntry, build_instruction, capture_variables, substitute_vars,
            substitute_vars_in_value,
        };
        use crate::types::recipe::RecipeVariant;
        use tokio_postgres::types::ToSql;

        // 1. Already matched public Recipe; missing/private/nonvalidated rows
        // stay errors. Tenant-anchored system visibility matches other readers.
        // JSONB read as text +
        //    serde_json::from_str (engine idiom; avoids relying on
        //    tokio_postgres serde_json feature availability in this crate).
        let client = self
            .pool
            .get()
            .await
            .map_err(|e| RetrievalSourceError::Db(e.to_string()))?;
        let row = client
            .query_opt(
                "SELECT name, tier, wilson_lower, validation_status,
                        override_prompt_creation,
                        COALESCE(step_descriptions::text, 'null') AS step_descriptions_text,
                        COALESCE(variants::text, 'null') AS variants_text
                 FROM reborn_recipes
                 WHERE id = $1
                   AND tenant_id  = $2
                   AND (source = 'system' OR
                        (user_id = $3 AND agent_id = $4 AND project_id = $5))
                   AND validation_status = 'validated'
                   AND NOT ('05:validator' = ANY(consumer_tags))",
                &[
                    &recipe_id as &(dyn ToSql + Sync),
                    &scope.tenant_id,
                    &scope.user_id,
                    &scope.agent_id,
                    &scope.project_id,
                ],
            )
            .await
            .map_err(|e| RetrievalSourceError::Db(e.to_string()))?;

        let row = row
            .ok_or_else(|| RetrievalSourceError::Engine("matched recipe is unavailable".into()))?;

        let recipe_name: String = row.get(0);
        let tier: String = row.get(1);
        let wilson_lower: f64 = row.get(2);
        let validation_status: String = row.get(3);
        let override_prompt_creation: bool = row.get(4);
        let step_descriptions_text: String = row.get(5);
        let variants_text: String = row.get(6);

        // 2. Tier-0 eligibility (has_validation subsumed by validated, §0.23).
        let tier0_eligible = matches!(tier.as_str(), "mature" | "candidate")
            && validation_status == "validated"
            && wilson_lower >= 0.70;
        let llm_call_required = !tier0_eligible;

        // 3. Matched variant (§7.3).
        let variants: Vec<RecipeVariant> = serde_json::from_str(&variants_text).map_err(|_| {
            RetrievalSourceError::Engine("matched recipe variants are invalid".into())
        })?;
        let mut matching = variants
            .iter()
            .filter(|variant| variant.step_link.as_deref() == Some(step_link.as_str()));
        let variant = matching.next().ok_or_else(|| {
            RetrievalSourceError::Engine("matched recipe variant is unavailable".into())
        })?;
        if matching.next().is_some() {
            return Err(RetrievalSourceError::Engine(
                "matched recipe variant is ambiguous".into(),
            ));
        }
        let variable_patterns = variant.variable_patterns.clone();
        let variant_label = variant.variant_key.clone();
        let step_descs: Vec<StepDescriptionEntry> = serde_json::from_str(&step_descriptions_text)
            .map_err(|_| {
            RetrievalSourceError::Engine("matched recipe steps are invalid".into())
        })?;

        // Cache only complete metadata, before per-turn substitution.
        let vpat_json = serde_json::to_string(&variable_patterns).map_err(|_| {
            RetrievalSourceError::Engine("matched recipe patterns are invalid".into())
        })?;
        let scope_key = split_cache_scope_key(scope);
        let content_key = split_cache_content_key(&step_link, &step_descriptions_text, &vpat_json);
        let cache_map_key = (scope_key.clone(), content_key.clone());

        // Check cache — lock is held only for the lookup, released immediately.
        let cached = self
            .split_cache
            .lock()
            .map_err(|_| {
                RetrievalSourceError::Engine("recipe assembly cache is unavailable".into())
            })?
            .get(&cache_map_key)
            .cloned();

        if let Some(entry) = cached {
            // One PK read to check last_graduation_at (sub-millisecond).
            let graduation_row = client
                .query_opt(
                    "SELECT last_graduation_at FROM reborn_monty_vm_settings
                     WHERE tenant_id = $1 AND user_id = $2
                       AND agent_id  = $3 AND project_id = $4",
                    &[
                        &scope.tenant_id as &(dyn ToSql + Sync),
                        &scope.user_id,
                        &scope.agent_id,
                        &scope.project_id,
                    ],
                )
                .await
                .map_err(|e| RetrievalSourceError::Db(e.to_string()))?;
            let graduation_cursor = read_graduation_cursor(graduation_row)?;

            // Cache hit valid when no graduation has occurred since the entry
            // was stored (FIND-NEW-16: cursor is Option<DateTime>, not double-Option).
            let still_valid = match graduation_cursor {
                Some(grad_at) => grad_at <= entry.cached_at,
                None => true, // no graduations ever → always valid
            };

            if still_valid {
                // Reconstruct FetchForTurnResult from the cached components.
                // vars substitution still runs so per-turn slot values are applied.
                let vars = capture_variables(matched_template, query, &variable_patterns);
                let mut rust_items = entry.rust_items.clone();
                let mut orchestrator_items = entry.orchestrator_items.clone();
                for item in rust_items.iter_mut() {
                    item.effective_content = substitute_vars(&item.effective_content, &vars);
                }
                for item in orchestrator_items.iter_mut() {
                    item.effective_content = substitute_vars(&item.effective_content, &vars);
                }
                let mut routing = entry.routing.clone();
                routing.matched_component_ids = orchestrator_items
                    .iter()
                    .map(|i| i.id.to_string())
                    .collect();
                let instruction = entry.instruction.as_ref().map(|i| {
                    let mut inst = i.clone();
                    // Re-apply vars into tool_bindings params (per-turn slot values).
                    for step in inst.rust_steps.iter_mut() {
                        for tb in step.tool_bindings.iter_mut() {
                            tb.params = substitute_vars_in_value(&tb.params, &vars);
                        }
                    }
                    for step in inst.orchestrator_steps.iter_mut() {
                        for tb in step.tool_bindings.iter_mut() {
                            tb.params = substitute_vars_in_value(&tb.params, &vars);
                        }
                    }
                    Box::new(inst)
                });
                tracing::debug!(
                    recipe_id = %recipe_id,
                    "N.3: SplitResult cache hit (scope={scope_key})"
                );
                return Ok(FetchForTurnResult::SplitResult {
                    rust_items,
                    orchestrator_items,
                    routing,
                    instruction,
                });
            } else {
                // Stale — evict the scope's entries and fall through to recompute.
                self.split_cache
                    .lock()
                    .map_err(|_| {
                        RetrievalSourceError::Engine("recipe assembly cache is unavailable".into())
                    })?
                    .retain(|(sk, _), _| sk != &scope_key);
                tracing::debug!(
                    recipe_id = %recipe_id,
                    "N.3: SplitResult cache evicted (graduation since cached_at)"
                );
            }
        }

        // A matched workflow cannot be replaced with an empty LLM path.
        let mut instruction = build_instruction(
            &step_link,
            &step_descs,
            &variable_patterns,
            llm_call_required,
        )
        .map_err(|error| RetrievalSourceError::Engine(error.to_string()))?;

        // 6. Capture {{vars.name}} (Phase M.4: `matched_template` is the intent
        //    row's `input_text` — the literal for a Path 0 exact match (where
        //    matched_template == query, so capture_variables is inert) or the
        //    `%`-template for a Path 1/2/3 match (so extract_template_slots
        //    extracts the slot values, refined by variable_patterns — §0.17.3).
        let vars = capture_variables(matched_template, query, &variable_patterns);

        // 7. Per-channel include UUIDs (deduped within a channel) → registry
        //    class resolution (PERF-02: one indexed SELECT per UUID).
        let mut rust_uuids: std::collections::HashSet<uuid::Uuid> =
            std::collections::HashSet::new();
        for step in &instruction.rust_steps {
            for id in &step.include {
                rust_uuids.insert(*id);
            }
        }
        let mut orch_uuids: std::collections::HashSet<uuid::Uuid> =
            std::collections::HashSet::new();
        for step in &instruction.orchestrator_steps {
            for id in &step.include {
                orch_uuids.insert(*id);
            }
        }
        let mut rust_pairs: Vec<(uuid::Uuid, i32)> = Vec::with_capacity(rust_uuids.len());
        for id in &rust_uuids {
            let class_code = lookup_component_class(&self.pool, scope, *id)
                .await?
                .ok_or_else(|| {
                    RetrievalSourceError::Engine("matched recipe component is unavailable".into())
                })?;
            rust_pairs.push((*id, class_code));
        }
        let mut orch_pairs: Vec<(uuid::Uuid, i32)> = Vec::with_capacity(orch_uuids.len());
        for id in &orch_uuids {
            let class_code = lookup_component_class(&self.pool, scope, *id)
                .await?
                .ok_or_else(|| {
                    RetrievalSourceError::Engine("matched recipe component is unavailable".into())
                })?;
            orch_pairs.push((*id, class_code));
        }

        // 8. Two batched fetches — one per channel (PERF-02 / §0.8: "two
        //    batched fetches (one per channel) replace N per-UUID queries").
        //    A UUID included by both channels is fetched per-channel and so
        //    appears in both result lists (§0.8 fetches per-channel).
        let mut rust_items: Vec<ComponentItem> =
            fetch_components_by_ids(&self.pool, scope, &rust_pairs).await?;
        let mut orchestrator_items: Vec<ComponentItem> =
            fetch_components_by_ids(&self.pool, scope, &orch_pairs).await?;
        // A visibility/validation filter cannot remove a declared component
        // while allowing the rest of a matched workflow to continue.
        for (items, expected) in [
            (&rust_items, &rust_pairs),
            (&orchestrator_items, &orch_pairs),
        ] {
            let mut visible = std::collections::HashSet::new();
            visible.try_reserve(items.len()).map_err(|_| {
                RetrievalSourceError::Engine("recipe assembly capacity is unavailable".into())
            })?;
            visible.extend(items.iter().map(|item| (item.id, item.class_code)));
            if items.len() != expected.len()
                || expected
                    .iter()
                    .any(|reference| !visible.contains(reference))
            {
                return Err(RetrievalSourceError::Engine(
                    "matched recipe component is unavailable".into(),
                ));
            }
        }

        // 8b. Dependency traversal (§0.19 / Phase J.3).
        //     For each step in either channel that carries a non-empty
        //     `DependencyExpr`, call `resolve_dependencies` with a shared
        //     `visited` set so a UUID fetched in any earlier step is not
        //     re-fetched (cycle guard + deduplication per §0.19 algorithm).
        //     Results are partitioned by class_code: class 13 (ToolSkill) →
        //     rust_items; all others → orchestrator_items.
        {
            let mut dep_visited: std::collections::HashSet<uuid::Uuid> =
                std::collections::HashSet::new();
            // Seed visited with all UUIDs already fetched in step 7 (include
            // channel), so dependency traversal does not re-fetch them.
            for item in rust_items.iter().chain(orchestrator_items.iter()) {
                dep_visited.insert(item.id);
            }

            let all_steps = instruction
                .rust_steps
                .iter()
                .chain(instruction.orchestrator_steps.iter());
            for step in all_steps {
                if let Some(dep_expr) = &step.dependencies {
                    if dep_expr.is_empty() {
                        continue;
                    }
                    let root_id = step.include.first().copied().ok_or_else(|| {
                        RetrievalSourceError::Engine(
                            "matched recipe dependency owner is unavailable".into(),
                        )
                    })?;
                    let (dep_orch, dep_rust) = resolve_dependencies(
                        &self.pool,
                        scope,
                        root_id,
                        dep_expr,
                        &mut dep_visited,
                    )
                    .await?;
                    orchestrator_items.extend(dep_orch);
                    rust_items.extend(dep_rust);
                }
            }
        }

        // N.3 cache snapshot — clone pre-substitution so per-turn slot values
        // can be freshly applied on each cache hit without re-running DB fetches.
        let cache_rust_items = rust_items.clone();
        let cache_orch_items = orchestrator_items.clone();
        let cache_instruction = instruction.clone();

        // 9. Substitute {{vars.name}} into every fetched body (§0.20.3).
        for item in rust_items.iter_mut() {
            item.effective_content = substitute_vars(&item.effective_content, &vars);
        }
        for item in orchestrator_items.iter_mut() {
            item.effective_content = substitute_vars(&item.effective_content, &vars);
        }

        // 10. Substitute vars into tool_bindings[].params (§0.4.1), both
        //     channels (no-op on empty orchestrator bindings).
        for step in instruction.rust_steps.iter_mut() {
            for tb in step.tool_bindings.iter_mut() {
                tb.params = substitute_vars_in_value(&tb.params, &vars);
            }
        }
        for step in instruction.orchestrator_steps.iter_mut() {
            for tb in step.tool_bindings.iter_mut() {
                tb.params = substitute_vars_in_value(&tb.params, &vars);
            }
        }

        // 11. Routing signals + SplitResult. matched_component_ids are the
        //     orchestrator-channel UUIDs (the orchestrator-channel identity
        //     set for the turn — Wilson scoring / record_recipe_outcome).
        let matched_component_ids: Vec<String> = orchestrator_items
            .iter()
            .map(|i| i.id.to_string())
            .collect();

        let routing = TurnRoutingSignals {
            override_prompt_creation,
            matched_component_ids,
            variant_label,
            step_link,
            llm_call_required,
            wilson_lower,
            tier0_eligible,
            recipe_id: Some(recipe_id.to_string()),
            recipe_name: recipe_name.clone(),
        };

        // N.3 — store pre-substitution snapshot in cache so per-turn slot
        // values are freshly applied on each cache hit (§0.7 / Phase N.3).
        if let Some(cached_at) = crate::clock::observe() {
            self.split_cache
                .lock()
                .map_err(|_| {
                    RetrievalSourceError::Engine("recipe assembly cache is unavailable".into())
                })?
                .insert(
                    cache_map_key,
                    CachedSplitResult {
                        rust_items: cache_rust_items,
                        orchestrator_items: cache_orch_items,
                        routing: routing.clone(),
                        instruction: Some(cache_instruction),
                        cached_at,
                    },
                );
        }

        Ok(FetchForTurnResult::SplitResult {
            rust_items,
            orchestrator_items,
            routing,
            instruction: Some(Box::new(instruction)),
        })
    }
}

/// The actual cache-cursor query's binary row boundary. SQL NULL and a missing
/// row retain their original meaning; bad types/ranges are errors, never a cache
/// hit or a fabricated no-graduation observation.
#[cfg(feature = "skills-db")]
fn read_graduation_cursor(
    row: Option<tokio_postgres::Row>,
) -> Result<Option<brassclaw_host_api::Timestamp>, RetrievalSourceError> {
    row.map(|row| row.try_get::<_, Option<brassclaw_pg::timestamp::PgTimestamp>>(0))
        .transpose()
        .map(|value| value.flatten().map(Into::into))
        .map_err(|error| RetrievalSourceError::Db(error.to_string()))
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Estimate token cost from byte length.
#[cfg(any(feature = "skills-db", test))]
fn estimate_tokens(byte_len: usize) -> usize {
    ((byte_len as f64 * TOKENS_PER_BYTE) as usize).max(1)
}

/// Map a component `class_code` to its `(table_name, content_expr)` pair.
///
/// Shared by `fetch_component_by_id` and `fetch_components_by_ids` so the
/// literal class→table/column mapping lives in exactly one place (PERF-02 /
/// plan §0.8: "Extract the helper ... so both functions share the same mapping
/// — no duplication").
///
/// Tables with a `body` column (`reborn_skills`) use
/// `COALESCE(NULLIF(prior_knowledge_content,''), body)`; tables with a
/// `content` column use `COALESCE(NULLIF(prior_knowledge_content,''), content)`;
/// description-only tables (extensions, actions) use
/// `COALESCE(prior_knowledge_content, description)`; `reborn_extension_
/// catalogues` uses its `overview_doc` column. `reborn_tools` (class 0) has no
/// prompt text and returns `None`.
///
/// SECURITY: `table_name` and `content_expr` are ALWAYS `&'static str` literals
/// selected by this `match` — never user input. The callers interpolate them
/// into SQL via `format!()`, which is safe ONLY under this invariant. NEVER
/// extend this function (or its callers) to accept user-supplied table names or
/// column expressions. The `class_code` itself is an `i32` from the DB
/// (`reborn_components.class_code`), not from user input, so the dispatch is
/// safe. Document this constraint in any new caller.
#[cfg(feature = "skills-db")]
fn class_code_to_table(code: i32) -> Option<(&'static str, &'static str)> {
    match code {
        0 => None, // Tool — no prompt text in the component table.
        1..=3 => Some((
            "reborn_skills",
            "COALESCE(NULLIF(prior_knowledge_content,''), body)",
        )),
        4..=9 => Some((
            "reborn_extensions_unified",
            "COALESCE(prior_knowledge_content, description)",
        )),
        // ⚠️ FIND-NEW-AUDIT-06: classes 10 (Orchestrator) and 50 (Scaffold) map
        // to reborn_skills — confirmed from the live fetch_component_by_id.
        // MUST be present or Phase E silently loses retrieval for these classes.
        10 | 50 => Some((
            "reborn_skills",
            "COALESCE(NULLIF(prior_knowledge_content,''), body)",
        )),
        12 => Some((
            "reborn_specs",
            "COALESCE(NULLIF(prior_knowledge_content,''), content)",
        )),
        13 => Some((
            "reborn_tool_skills",
            "COALESCE(NULLIF(prior_knowledge_content,''), content)",
        )),
        14 => Some((
            "reborn_plans",
            "COALESCE(NULLIF(prior_knowledge_content,''), content)",
        )),
        15 => Some((
            "reborn_summaries",
            "COALESCE(NULLIF(prior_knowledge_content,''), content)",
        )),
        16 => Some((
            "reborn_actions",
            "COALESCE(prior_knowledge_content, description)",
        )),
        17 => Some((
            "reborn_docus",
            "COALESCE(NULLIF(prior_knowledge_content,''), content)",
        )),
        18 => Some((
            "reborn_lessons",
            "COALESCE(NULLIF(prior_knowledge_content,''), content)",
        )),
        19 => Some((
            "reborn_issues",
            "COALESCE(NULLIF(prior_knowledge_content,''), content)",
        )),
        20 => Some((
            "reborn_notes",
            "COALESCE(NULLIF(prior_knowledge_content,''), content)",
        )),
        21 => Some((
            "reborn_recipes",
            "COALESCE(NULLIF(prior_knowledge_content,''), '')",
        )),
        22 => Some((
            "reborn_python_code",
            "COALESCE(NULLIF(prior_knowledge_content,''), content)",
        )),
        23 => Some((
            "reborn_extension_catalogues",
            "COALESCE(NULLIF(prior_knowledge_content,''), overview_doc)",
        )),
        // ⚠️ WHEN ADDING A NEW CLASS CODE: ADD A MATCH ARM HERE.
        // A missing arm silently returns None → fetch_for_turn produces an empty
        // SplitResult item list → the recipe executes without the component.
        // There is NO compile-time enforcement. Always add the arm AND a test.
        _ => None,
    }
}

/// Build a [`ComponentItem`] from a 7-column fetch row produced by
/// [`fetch_component_by_id`] / [`fetch_component_by_name`].
///
/// Row shape (columns 0–6): `id::text, class_code::int, prompt_uid::bigint,
/// name, description, effective_content, override_prompt_creation`.
#[cfg(feature = "skills-db")]
fn component_item_from_row(
    row: &tokio_postgres::Row,
) -> Result<ComponentItem, RetrievalSourceError> {
    let id = row
        .get::<_, &str>(0)
        .parse::<uuid::Uuid>()
        .ok()
        .filter(|id| !id.is_nil())
        .ok_or_else(|| {
            RetrievalSourceError::Engine("retrieved component identity is invalid".into())
        })?;
    Ok(ComponentItem {
        id,
        class_code: row.get(1),
        prompt_uid: row.get(2),
        name: row.get::<_, &str>(3).to_owned(),
        description: row.get::<_, &str>(4).to_owned(),
        effective_content: row.get::<_, &str>(5).to_owned(),
        override_prompt_creation: row.get(6),
    })
}

/// Fetch a single component from its class-specific table by ID (Step 6.7).
///
/// Enforces the SEC-01 validation gate:
///   `validation_status = 'validated'` and no `05:validator` tag.
/// The actual class must also equal the caller's requested class.
///
/// Returns an empty vec if the component is not found or fails the gate (e.g.
/// it was demoted to pending/rejected between the intent lookup and this fetch).
#[cfg(feature = "skills-db")]
pub async fn fetch_component_by_id(
    pool: &brassclaw_pg::PgPool,
    scope: &ComponentScope,
    component_id: uuid::Uuid,
    component_class_code: i32,
) -> Result<Vec<ComponentItem>, RetrievalSourceError> {
    use tokio_postgres::types::ToSql;

    // Map class_code → (table_name, content_expr) via the shared helper so the
    // literal class→table/column mapping lives in exactly one place
    // (see `class_code_to_table`; PERF-02 / plan §0.8).
    let Some((table, content_expr)) = class_code_to_table(component_class_code) else {
        // Class 0 (tools) or unknown — no prompt text to retrieve.
        return Ok(vec![]);
    };

    let client = pool
        .get()
        .await
        .map_err(|e| RetrievalSourceError::Db(e.to_string()))?;

    let query_sql = format!(
        "SELECT id::text, class_code::int, prompt_uid::bigint,
                name, COALESCE(description,'') AS description,
                {content_expr} AS effective_content,
                override_prompt_creation
         FROM {table}
         WHERE id = $1
           AND tenant_id  = $2
           AND (source = 'system' OR
                (user_id = $3 AND agent_id = $4 AND project_id = $5))
           AND validation_status = 'validated'
           AND NOT ('05:validator' = ANY(consumer_tags))
           AND class_code::int = $6"
    );

    let params: &[&(dyn ToSql + Sync)] = &[
        &component_id,
        &scope.tenant_id,
        &scope.user_id,
        &scope.agent_id,
        &scope.project_id,
        &component_class_code,
    ];

    let rows = client
        .query(&query_sql, params)
        .await
        .map_err(|e| RetrievalSourceError::Db(e.to_string()))?;

    rows.iter().map(component_item_from_row).collect()
}

/// Fetch a single validated component from its class-specific table by
/// **name** (v3 Phase G.2 / Q-G4 — the Option B fallback the §0.9
/// `call_action` uses when it holds a step **name**, not a UUID).
///
/// Mirrors [`fetch_component_by_id`]: same `class_code_to_table` mapping,
/// the same SEC-01 validation gate
/// (`validation_status = 'validated'` without `05:validator`),
/// and the same tenant-anchored visibility: exact caller scope or validated
/// system components. A caller-scoped row takes precedence over a system row
/// with the same name; UUID ordering makes ties deterministic. The requested
/// class is checked even when several classes share a table.
///
/// Returns an empty vec if no validated component with that name exists
/// under the scope or the class code is unmapped (e.g. class 0 tools).
#[cfg(feature = "skills-db")]
pub async fn fetch_component_by_name(
    pool: &brassclaw_pg::PgPool,
    scope: &ComponentScope,
    name: &str,
    component_class_code: i32,
) -> Result<Vec<ComponentItem>, RetrievalSourceError> {
    use tokio_postgres::types::ToSql;

    let Some((table, content_expr)) = class_code_to_table(component_class_code) else {
        return Ok(vec![]);
    };

    let client = pool
        .get()
        .await
        .map_err(|e| RetrievalSourceError::Db(e.to_string()))?;

    let query_sql = format!(
        "SELECT id::text, class_code::int, prompt_uid::bigint,
                name, COALESCE(description,'') AS description,
                {content_expr} AS effective_content,
                override_prompt_creation
         FROM {table}
         WHERE name = $1
           AND tenant_id  = $2
           AND (source = 'system' OR
                (user_id = $3 AND agent_id = $4 AND project_id = $5))
           AND validation_status = 'validated'
           AND NOT ('05:validator' = ANY(consumer_tags))
           AND class_code::int = $6
         ORDER BY (user_id = $3 AND agent_id = $4 AND project_id = $5) DESC, id
         LIMIT 1"
    );

    let params: &[&(dyn ToSql + Sync)] = &[
        &name,
        &scope.tenant_id,
        &scope.user_id,
        &scope.agent_id,
        &scope.project_id,
        &component_class_code,
    ];

    let rows = client
        .query(&query_sql, params)
        .await
        .map_err(|e| RetrievalSourceError::Db(e.to_string()))?;

    rows.iter().map(component_item_from_row).collect()
}

/// Batch-fetch multiple components in O(tables) round-trips instead of O(N)
/// (PERF-02 / FIND-P9-04 — a Phase E requirement, not a future optimisation).
///
/// Groups `ids_by_class` by `(table, content_expr)` using the same
/// [`class_code_to_table`] match arm as [`fetch_component_by_id`], then emits
/// one paired UUID/class query per group, enforcing scope, validated status
/// and public delivery. Pairing is preserved even for classes sharing a table.
/// The returned rows are unique and ordered by class, prompt UID and UUID.
/// Unknown class codes yield no rows, matching `fetch_component_by_id`; callers
/// check whether the returned items cover their requested identities.
///
/// SECURITY: `table_name` and `content_expr` are ALWAYS `&'static str`
/// literals from the `class_code_to_table` match arm — never user input. This
/// is the same invariant as `fetch_component_by_id`. NEVER extend this
/// function to accept user-supplied table names or column expressions. The
/// `class_code` is bound as typed data; it never becomes SQL syntax. Uses
/// `tokio_postgres` directly (`pool.get()` +
/// `client.query()`) — this codebase does NOT use sqlx.
#[cfg(feature = "skills-db")]
pub async fn fetch_components_by_ids(
    pool: &brassclaw_pg::PgPool,
    scope: &ComponentScope,
    ids_by_class: &[(uuid::Uuid, i32)],
) -> Result<Vec<ComponentItem>, RetrievalSourceError> {
    use tokio_postgres::types::ToSql;

    // 1. Group by (table, content_expr) using the shared match arm. Unknown
    //    class codes are skipped (class 0 tools / unallocated codes have no
    //    prompt text).
    let mut groups: std::collections::BTreeMap<
        (&'static str, &'static str),
        Vec<(uuid::Uuid, i32)>,
    > = std::collections::BTreeMap::new();
    for (id, class_code) in ids_by_class {
        if let Some((table, content_expr)) = class_code_to_table(*class_code) {
            groups
                .entry((table, content_expr))
                .or_default()
                .push((*id, *class_code));
        }
    }

    if groups.is_empty() {
        return Ok(Vec::new());
    }

    let client = pool
        .get()
        .await
        .map_err(|e| RetrievalSourceError::Db(e.to_string()))?;

    let mut results = Vec::new();
    for ((table, content_expr), pairs) in &groups {
        // No requested pairs means no rows for this table.
        if pairs.is_empty() {
            continue;
        }
        let (ids, classes): (Vec<_>, Vec<_>) = pairs.iter().copied().unzip();
        // SECURITY: `table` + `content_expr` are &'static str literals from
        // class_code_to_table (never user input) — safe to interpolate.
        let sql = format!(
            "SELECT id::text, class_code::int, prompt_uid::bigint,
                    name, COALESCE(description,'') AS description,
                    {content_expr} AS effective_content,
                    override_prompt_creation
             FROM {table}
             WHERE (id, class_code::int) IN (SELECT * FROM unnest($1::uuid[], $6::int[]))
               AND tenant_id  = $2
               AND (source = 'system' OR
                    (user_id = $3 AND agent_id = $4 AND project_id = $5))
               AND validation_status = 'validated'
               AND NOT ('05:validator' = ANY(consumer_tags))
             ORDER BY class_code, prompt_uid, id"
        );
        let params: &[&(dyn ToSql + Sync)] = &[
            &ids,
            &scope.tenant_id,
            &scope.user_id,
            &scope.agent_id,
            &scope.project_id,
            &classes,
        ];
        let rows = client
            .query(&sql, params)
            .await
            .map_err(|e| RetrievalSourceError::Db(e.to_string()))?;
        for row in rows {
            results.push(component_item_from_row(&row)?);
        }
    }
    results.sort_by_key(|item| (item.class_code, item.prompt_uid, item.id));
    Ok(results)
}

/// Resolve a component UUID to its `class_code` via the `reborn_components`
/// registry (V061).
///
/// The registry is a flat UUID -> class_code + scope lookup kept in sync with
/// all 14 class tables by `maintain_components_registry` triggers. This closes
/// the FIND-IBS-02 gap: the IBS emits `IbsRecipeStep.include: Vec<Uuid>` with
/// no per-UUID `class_code`, but `fetch_component_by_id` needs the class to
/// pick the class-specific table. `fetch_for_turn` calls this once per step
/// include UUID (PERF-02: one indexed `SELECT` per UUID) before calling
/// `fetch_component_by_id`.
///
/// Exact caller scope or validated system visibility, always tenant-anchored:
/// the `WHERE` clause returns no row. `Ok(None)` reports an absent/invisible
/// UUID; callers assembling a matched workflow must reject that missing input.
#[cfg(feature = "skills-db")]
pub async fn lookup_component_class(
    pool: &brassclaw_pg::PgPool,
    scope: &ComponentScope,
    component_id: uuid::Uuid,
) -> Result<Option<i32>, RetrievalSourceError> {
    let client = pool
        .get()
        .await
        .map_err(|e| RetrievalSourceError::Db(e.to_string()))?;
    let row = client
        .query_opt(
            "SELECT class_code::int FROM reborn_components AS registry
             WHERE id = $1 AND tenant_id = $2
               AND ((user_id = $3 AND agent_id = $4 AND project_id = $5)
                 OR EXISTS (SELECT 1 FROM reborn_component_catalog AS component
                            WHERE component.id = registry.id AND component.tenant_id = $2
                              AND component.source = 'system'
                              AND component.validation_status = 'validated')
                 OR EXISTS (SELECT 1 FROM reborn_tools AS tool
                            WHERE tool.id = registry.id AND tool.tenant_id = $2
                              AND tool.source = 'system'
                              AND tool.validation_status = 'validated'))",
            &[
                &component_id,
                &scope.tenant_id,
                &scope.user_id,
                &scope.agent_id,
                &scope.project_id,
            ],
        )
        .await
        .map_err(|e| RetrievalSourceError::Db(e.to_string()))?;
    Ok(row.map(|r| r.get::<_, i32>(0)))
}

/// Map a `DocType` to its class code.
#[cfg(any(feature = "skills-db", test))]
#[allow(dead_code)] // only test callers remain after C.7 Model-A retirement; kept for future skills-db use
fn doc_type_to_class_code(doc_type: crate::types::memory::DocType) -> (i32, &'static str) {
    use crate::types::memory::DocType;
    match doc_type {
        DocType::Skill => (3, "skill_llm"),
        DocType::Spec => (12, "spec"),
        DocType::ToolSkill => (13, "tool_skill"),
        DocType::Plan => (14, "plan"),
        DocType::Summary => (15, "summary"),
        DocType::Lesson => (18, "lesson"),
        DocType::Issue => (19, "issue"),
        DocType::Note => (20, "note"),
        DocType::Recipe => (21, "recipe"),
    }
}

// ---------------------------------------------------------------------------
// resolve_dependencies — Phase J.3 (§0.19)
// ---------------------------------------------------------------------------

/// One entry in a component's `dependency_registry` JSONB array.
///
/// Schema mirrors §0.19:
/// `[{ "idx": 0, "component_id": "<uuid>", "class_code": N, "label": "..." }, ...]`
#[derive(Debug, Clone, serde::Deserialize)]
pub struct DependencyEntry {
    /// Positional index in this component's `dependency_registry`.
    pub idx: usize,
    /// UUID of the dependent component.
    pub component_id: uuid::Uuid,
    /// Class code of the dependent component (drives channel routing).
    pub class_code: i32,
    /// Human-readable label (authoring aid; not used at runtime).
    #[serde(default)]
    pub label: String,
}

/// Resolve the dependency traversal expression `expr` rooted at `root_id`
/// against the `dependency_registry` JSONB column on the root component's row
/// in the `reborn_components` registry (V061).
///
/// # Algorithm (§0.19)
/// For each [`DependencyNode`] in `expr`:
/// 1. Query the root component's `dependency_registry[node.idx]` → `(dep_uuid, dep_class)`.
/// 2. If `dep_uuid ∈ visited` → skip (dedup / cycle guard).
/// 3. `visited.insert(dep_uuid)`
/// 4. `fetch_component_by_id(dep_uuid, dep_class)` → [`ComponentItem`].
/// 5. If `node.sub == All` → fetch dep's full registry and recurse over each entry.
/// 6. If `node.sub == Selective(sub_nodes)` → recurse with `dep_uuid` + `sub_nodes`.
///
/// Returns `(orchestrator_items, rust_items)` — split by class code using the
/// same rule as `fetch_recipe_split_result` (class 13 ToolSkill → rust; all
/// others → orchestrator).
///
/// `visited` is shared across a whole `fetch_for_turn` call so a UUID fetched
/// by any earlier step is not re-fetched. Pass the same `visited` set through
/// the entire turn.
#[cfg(feature = "skills-db")]
pub async fn resolve_dependencies(
    pool: &brassclaw_pg::PgPool,
    scope: &ComponentScope,
    root_id: uuid::Uuid,
    expr: &crate::memory::instruction_builder::DependencyExpr,
    visited: &mut std::collections::HashSet<uuid::Uuid>,
) -> Result<(Vec<ComponentItem>, Vec<ComponentItem>), RetrievalSourceError> {
    use crate::memory::instruction_builder::DependencySubExpr;

    let mut orchestrator_items: Vec<ComponentItem> = Vec::new();
    let mut rust_items: Vec<ComponentItem> = Vec::new();

    // Fetch the root component's dependency_registry from the reborn_components
    // registry table (V061 — maintains a class_code-indexed mirror of all
    // component IDs).  We then join to the class-specific table to get the
    // actual dependency_registry JSONB column.
    //
    // To load the root's registry we must know its class_code (so we can read
    // the correct table).  `lookup_component_class` provides that.
    let root_class = lookup_component_class(pool, scope, root_id)
        .await?
        .ok_or_else(|| {
            RetrievalSourceError::Engine("recipe dependency owner is unavailable".into())
        })?;

    let root_registry: Vec<DependencyEntry> =
        fetch_dependency_registry(pool, scope, root_id, root_class).await?;

    // The owner is already present at this traversal boundary. A dependency
    // cycle back to it must not return a duplicate copy of the owner itself.
    visited.insert(root_id);

    for node in expr.iter() {
        let mut matching = root_registry.iter().filter(|entry| entry.idx == node.idx);
        let entry = matching.next().ok_or_else(|| {
            RetrievalSourceError::Engine("recipe dependency index is unavailable".into())
        })?;
        if matching.next().is_some() {
            return Err(RetrievalSourceError::Engine(
                "recipe dependency index is ambiguous".into(),
            ));
        }

        let dep_uuid = entry.component_id;
        if !visited.insert(dep_uuid) {
            continue; // already collected or cycle
        }

        // Fetch the dependent component (returns Vec — empty when not found).
        let mut dep_items = fetch_component_by_id(pool, scope, dep_uuid, entry.class_code).await?;
        if dep_items.len() != 1 {
            return Err(RetrievalSourceError::Engine(
                "recipe dependency is unavailable".into(),
            ));
        }
        let dep_item = dep_items.pop().ok_or_else(|| {
            RetrievalSourceError::Engine("recipe dependency is unavailable".into())
        })?;

        // Channel routing: class 13 (ToolSkill) → rust; everything else → orchestrator.
        let is_rust = dep_item.class_code == 13;

        // Recurse into sub-dependencies before pushing the item, so that
        // dependencies appear before the component that references them.
        match &node.sub {
            None => {} // leaf node — no recursion
            Some(DependencySubExpr::All) => {
                // Recursively load the dep's full registry.
                let dep_class = entry.class_code;
                let dep_registry =
                    fetch_dependency_registry(pool, scope, dep_uuid, dep_class).await?;
                if !dep_registry.is_empty() {
                    // Build a DependencyExpr covering all indices.
                    let all_nodes: crate::memory::instruction_builder::DependencyExpr =
                        dep_registry
                            .iter()
                            .map(|e| crate::memory::instruction_builder::DependencyNode {
                                idx: e.idx,
                                sub: Some(DependencySubExpr::All),
                            })
                            .collect();
                    let (sub_orch, sub_rust) = Box::pin(resolve_dependencies(
                        pool, scope, dep_uuid, &all_nodes, visited,
                    ))
                    .await?;
                    orchestrator_items.extend(sub_orch);
                    rust_items.extend(sub_rust);
                }
            }
            Some(DependencySubExpr::Selective(sub_nodes)) => {
                let (sub_orch, sub_rust) = Box::pin(resolve_dependencies(
                    pool, scope, dep_uuid, sub_nodes, visited,
                ))
                .await?;
                orchestrator_items.extend(sub_orch);
                rust_items.extend(sub_rust);
            }
        }

        if is_rust {
            rust_items.push(dep_item);
        } else {
            orchestrator_items.push(dep_item);
        }
    }

    Ok((orchestrator_items, rust_items))
}

/// Fetch the `dependency_registry` JSONB for a component of known class.
///
/// A NULL registry denotes an empty declared dependency list. Missing owners,
/// unsupported storage and malformed registry data remain errors. They cannot
/// remove required data from an already matched workflow.
#[cfg(feature = "skills-db")]
async fn fetch_dependency_registry(
    pool: &brassclaw_pg::PgPool,
    scope: &ComponentScope,
    component_id: uuid::Uuid,
    class_code: i32,
) -> Result<Vec<DependencyEntry>, RetrievalSourceError> {
    let table = match class_code_to_table(class_code) {
        Some((t, _)) => t,
        None => {
            return Err(RetrievalSourceError::Engine(
                "recipe dependency storage is unsupported".into(),
            ));
        }
    };

    let client = pool
        .get()
        .await
        .map_err(|e| RetrievalSourceError::Db(e.to_string()))?;

    let sql = format!(
        "SELECT dependency_registry \
         FROM {table} \
         WHERE id = $1 AND tenant_id = $2 AND user_id = $3 AND agent_id = $4 AND project_id = $5"
    );
    let row = client
        .query_opt(
            &sql,
            &[
                &component_id,
                &scope.tenant_id,
                &scope.user_id,
                &scope.agent_id,
                &scope.project_id,
            ],
        )
        .await
        .map_err(|e| RetrievalSourceError::Db(e.to_string()))?;

    let row = row.ok_or_else(|| {
        RetrievalSourceError::Engine("recipe dependency owner is unavailable".into())
    })?;

    let json: Option<serde_json::Value> = row.get(0);
    let json = match json {
        Some(j) => j,
        None => return Ok(vec![]),
    };

    serde_json::from_value::<Vec<DependencyEntry>>(json)
        .map_err(|_| RetrievalSourceError::Engine("recipe dependency registry is invalid".into()))
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::memory::DocType;

    #[test]
    fn estimate_tokens_never_zero() {
        assert!(estimate_tokens(0) >= 1);
        assert!(estimate_tokens(4) >= 1);
        assert_eq!(estimate_tokens(4000), 1000);
        assert_eq!(estimate_tokens(8000), 2000);
    }

    #[test]
    fn doc_type_class_codes_match_intent_system() {
        // Verify our mapping matches the authoritative table in intent_system::class_label.
        assert_eq!(doc_type_to_class_code(DocType::Spec).0, 12);
        assert_eq!(doc_type_to_class_code(DocType::ToolSkill).0, 13);
        assert_eq!(doc_type_to_class_code(DocType::Plan).0, 14);
        assert_eq!(doc_type_to_class_code(DocType::Summary).0, 15);
        assert_eq!(doc_type_to_class_code(DocType::Lesson).0, 18);
        assert_eq!(doc_type_to_class_code(DocType::Issue).0, 19);
        assert_eq!(doc_type_to_class_code(DocType::Note).0, 20);
        assert_eq!(doc_type_to_class_code(DocType::Recipe).0, 21);
    }

    // ⚠️ WHEN ADDING A NEW CLASS CODE: ADD A MATCH ARM in `class_code_to_table`
    // AND extend this test with the new arm's expected (table, content_expr).
    // A missing arm silently returns None → fetch_for_turn drops the component.
    #[cfg(feature = "skills-db")]
    #[test]
    fn class_code_to_table_covers_every_class_and_includes_10_50() {
        // Class 0 (Tool) has no prompt text in the component table → None.
        assert_eq!(class_code_to_table(0), None);

        // Skills (classes 1-3) + Orchestrator/Scaffold (10, 50) share
        // reborn_skills with the body-fallback content expression.
        // ⚠️ FIND-NEW-AUDIT-06: 10 | 50 MUST be present or Phase E silently
        // loses retrieval for these classes (regression guard).
        let skills_table = (
            "reborn_skills",
            "COALESCE(NULLIF(prior_knowledge_content,''), body)",
        );
        for code in [1, 2, 3, 10, 50] {
            assert_eq!(
                class_code_to_table(code),
                Some(skills_table),
                "class {code} must map to reborn_skills (FIND-NEW-AUDIT-06)"
            );
        }

        // Extensions (classes 4-9) → reborn_extensions_unified, description fallback.
        let exts_table = (
            "reborn_extensions_unified",
            "COALESCE(prior_knowledge_content, description)",
        );
        for code in 4..=9 {
            assert_eq!(
                class_code_to_table(code),
                Some(exts_table),
                "class {code} must map to reborn_extensions_unified"
            );
        }

        // Description-only / content-column tables.
        assert_eq!(
            class_code_to_table(16),
            Some((
                "reborn_actions",
                "COALESCE(prior_knowledge_content, description)"
            ))
        );

        // Content-column tables (specs/tool_skills/plans/summaries/docus/
        // lessons/issues/notes + Phases B/C additions python_code/catalogues).
        let content_pairs = [
            (12, "reborn_specs", "content"),
            (13, "reborn_tool_skills", "content"),
            (14, "reborn_plans", "content"),
            (15, "reborn_summaries", "content"),
            (17, "reborn_docus", "content"),
            (18, "reborn_lessons", "content"),
            (19, "reborn_issues", "content"),
            (20, "reborn_notes", "content"),
            (22, "reborn_python_code", "content"),
        ];
        for (code, table, col) in content_pairs {
            let expected_expr = format!("COALESCE(NULLIF(prior_knowledge_content,''), {col})");
            assert_eq!(
                class_code_to_table(code),
                Some((table, expected_expr.as_str())),
                "class {code} must map to {table}"
            );
        }

        // Recipes (class 21) — empty-string fallback (no body/content column).
        assert_eq!(
            class_code_to_table(21),
            Some((
                "reborn_recipes",
                "COALESCE(NULLIF(prior_knowledge_content,''), '')"
            ))
        );

        // Extension catalogues (class 23, Phase C) — overview_doc column.
        assert_eq!(
            class_code_to_table(23),
            Some((
                "reborn_extension_catalogues",
                "COALESCE(NULLIF(prior_knowledge_content,''), overview_doc)"
            ))
        );

        // Unknown / unallocated class codes → None (no silent fall-through).
        assert_eq!(class_code_to_table(11), None);
        assert_eq!(class_code_to_table(24), None);
        assert_eq!(class_code_to_table(49), None);
        assert_eq!(class_code_to_table(51), None);
        assert_eq!(class_code_to_table(-1), None);
        assert_eq!(class_code_to_table(999), None);
    }

    /// Split a class-code cell (`16`, or a range such as `4–9`) into codes.
    #[cfg(feature = "skills-db")]
    fn parse_documented_class_codes(cell: &str) -> Vec<i32> {
        let normalised = cell.replace(['–', '—'], "-");
        let spec = normalised.trim();
        match spec.split_once('-') {
            Some((start, end)) => match (start.trim().parse::<i32>(), end.trim().parse::<i32>()) {
                (Ok(first), Ok(last)) if first <= last => (first..=last).collect(),
                _ => Vec::new(),
            },
            None => spec.parse::<i32>().into_iter().collect(),
        }
    }

    /// Extract `(class_code, table)` pairs from the `| Class code | Type |
    /// Table |` markdown table in the repo-root `CLAUDE.md`.
    #[cfg(feature = "skills-db")]
    fn parse_claude_md_class_table(doc: &str) -> Vec<(i32, String)> {
        let mut rows = Vec::new();
        let mut in_table = false;
        for line in doc.lines() {
            let line = line.trim();
            if line.starts_with("| Class code |") {
                in_table = true;
                continue;
            }
            if !in_table {
                continue;
            }
            if !line.starts_with('|') {
                break;
            }
            let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
            let (Some(code_cell), Some(table_cell)) = (cells.first(), cells.get(2)) else {
                continue;
            };
            let Some(table) = table_cell.split('`').nth(1) else {
                continue;
            };
            for code in parse_documented_class_codes(code_cell) {
                rows.push((code, table.to_string()));
            }
        }
        rows
    }

    /// The class→table mapping is documented in `CLAUDE.md` and implemented in
    /// [`class_code_to_table`]. The two drifted (the doc claimed Actions = 11
    /// while the code has always said 16, and omitted classes 4–9 and 17), so
    /// this test parses the doc table and asserts agreement in both
    /// directions: every documented class maps to the documented table, and
    /// every class the code maps is documented.
    #[cfg(feature = "skills-db")]
    #[test]
    fn class_code_to_table_matches_claude_md_table() {
        const CLAUDE_MD: &str =
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../CLAUDE.md"));

        let documented = parse_claude_md_class_table(CLAUDE_MD);
        assert!(
            documented.len() >= 20,
            "class-code table not found in CLAUDE.md (parsed {} rows)",
            documented.len()
        );

        for (code, table) in &documented {
            match class_code_to_table(*code) {
                Some((actual, _)) => assert_eq!(
                    actual, table,
                    "CLAUDE.md documents class {code} as `{table}`, code maps it to `{actual}`"
                ),
                // Class 0 (Tool) is the one documented class with no prompt
                // text, so the code deliberately returns None for it.
                None => assert_eq!(
                    *code, 0,
                    "CLAUDE.md documents class {code} as `{table}`, code has no mapping for it"
                ),
            }
        }

        for code in -1..=60 {
            if let Some((table, _)) = class_code_to_table(code) {
                assert!(
                    documented.iter().any(|(c, t)| *c == code && t == table),
                    "class {code} → `{table}` is missing from the CLAUDE.md class-code table"
                );
            }
        }
    }

    #[test]
    fn turn_routing_signals_recipe_id_carried_through_split_result() {
        // v3 Phase H4.3: a SplitResult built on the recipe path carries
        // `recipe_id == Some(uuid)` so the Tier-0 consumers downstream of
        // this struct can read it: H4.4 surfaces it into the pkr dict,
        // H4.5 stamps it onto `recipe_tier_zero_*` events, and H4.6 builds
        // `OrchestratorResult.tier_zero_outcome` from it. Both
        // successful `fetch_recipe_split_result` construction sets
        // `Some(recipe_id.to_string())`; non-recipe paths + fixtures use
        // `None`. The DB-backed assertion that the recipe sites actually
        // populate `Some` is the Phase-H.5 composition integration test;
        // this unit test locks in the field's presence + accessibility
        // (guards against accidental removal / silent drop).
        let recipe_uuid = uuid::Uuid::nil();
        let routing = TurnRoutingSignals {
            override_prompt_creation: false,
            matched_component_ids: Vec::new(),
            variant_label: "default".to_string(),
            step_link: "recipe#greet".to_string(),
            llm_call_required: false,
            wilson_lower: 0.85,
            tier0_eligible: true,
            recipe_id: Some(recipe_uuid.to_string()),
            recipe_name: "greet-recipe".to_string(),
        };
        let split = FetchForTurnResult::SplitResult {
            rust_items: Vec::new(),
            orchestrator_items: Vec::new(),
            routing,
            instruction: None,
        };
        match split {
            FetchForTurnResult::SplitResult { routing, .. } => {
                assert_eq!(
                    routing.recipe_id.as_deref(),
                    Some(recipe_uuid.to_string()).as_deref(),
                    "recipe_id must be carried through the SplitResult variant"
                );
                assert_eq!(
                    routing.recipe_name, "greet-recipe",
                    "recipe_name must be carried through the SplitResult variant"
                );
            }
            _ => panic!("expected SplitResult"),
        }
    }

    // ── DependencyEntry (Phase J.2 / §0.19) ────────────────────────────────

    /// DependencyEntry deserializes from the canonical JSONB registry shape.
    #[test]
    fn dependency_entry_deserializes_from_registry_json() {
        let uuid_str = "550e8400-e29b-41d4-a716-446655440000";
        let json = serde_json::json!([
            {
                "idx": 0,
                "component_id": uuid_str,
                "class_code": 1,
                "label": "pipe-skill"
            }
        ]);
        let entries: Vec<DependencyEntry> = serde_json::from_value(json).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].idx, 0);
        assert_eq!(entries[0].class_code, 1);
        assert_eq!(entries[0].label, "pipe-skill");
        assert_eq!(entries[0].component_id.to_string(), uuid_str);
    }

    /// DependencyEntry: missing label defaults to empty string.
    #[test]
    fn dependency_entry_missing_label_defaults_to_empty() {
        let uuid_str = "550e8400-e29b-41d4-a716-446655440001";
        let json = serde_json::json!([
            {"idx": 2, "component_id": uuid_str, "class_code": 22}
        ]);
        let entries: Vec<DependencyEntry> = serde_json::from_value(json).unwrap();
        assert_eq!(entries[0].label, "");
        assert_eq!(entries[0].idx, 2);
        assert_eq!(entries[0].class_code, 22);
    }

    /// Empty dependency_registry array deserializes to empty Vec.
    #[test]
    fn dependency_entry_empty_array_gives_empty_vec() {
        let json = serde_json::json!([]);
        let entries: Vec<DependencyEntry> = serde_json::from_value(json).unwrap();
        assert!(entries.is_empty());
    }
}

#[cfg(all(test, feature = "skills-db"))]
mod temporal_pg_tests {
    use super::*;
    use brassclaw_host_api::Timestamp;

    #[tokio::test]
    async fn graduation_cursor_binary_rows_keep_null_and_refuse_invalid_dates() {
        let rig = crate::native_pg::NativePostgres::start().await;
        let client = rig.pool.get().await.unwrap();
        assert_eq!(read_graduation_cursor(None).unwrap(), None);
        let row = client
            .query_one("SELECT NULL::TIMESTAMPTZ", &[])
            .await
            .unwrap();
        assert_eq!(read_graduation_cursor(Some(row)).unwrap(), None);
        for input in ["1969-12-31T23:59:59.123456Z", "+12000-01-01T00:00:00Z"] {
            let value: Timestamp = input.parse().unwrap();
            let row = client
                .query_one(
                    "SELECT $1::TIMESTAMPTZ",
                    &[&brassclaw_pg::timestamp::PgTimestamp(value)],
                )
                .await
                .unwrap();
            assert_eq!(read_graduation_cursor(Some(row)).unwrap(), Some(value));
        }
        for query in [
            "SELECT TIMESTAMPTZ 'infinity'",
            "SELECT TIMESTAMPTZ '-infinity'",
            "SELECT TIMESTAMPTZ '262143-01-01 00:00:00+00'",
            "SELECT 1::BIGINT",
            "SELECT TIMESTAMP '2026-01-01 00:00:00'",
        ] {
            let row = client.query_one(query, &[]).await.unwrap();
            assert!(
                matches!(
                    read_graduation_cursor(Some(row)),
                    Err(RetrievalSourceError::Db(_))
                ),
                "{query}"
            );
        }
        drop(client);
        drop(rig);
    }
}
