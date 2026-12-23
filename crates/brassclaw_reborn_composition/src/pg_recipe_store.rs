//! Postgres-native store and [`RecipeLookup`] adapter for `reborn_recipes`
//! (Phase 4, Step 4.3 / Step 5 — class 21).
//!
//! Provides:
//! - [`PgRecipeStore`]: CRUD over `reborn_recipes` (V033).
//! - [`PgRecipeLibrary`]: implements `brassclaw_turns::run_profile::RecipeLookup`
//!   reading directly from `reborn_recipes`.  Replaces the MemoryDoc-backed
//!   `RecipeLibrary` for class-21 rows once V033 is applied.
//!
//! # Delivery filter
//!
//! `find_recipe` / `find_skills` only return rows with
//! `validation_status = 'validated'`; consumer tags route the rows.
//!
//! # Scope
//!
//! All queries are scoped by `(tenant_id, user_id, agent_id, project_id)`.
//! The `PgRecipeLibrary` is wired with the default local-dev scope (`local` /
//! `default`) to preserve backward compat with the existing `RecipeLibrary`
//! adapter.  Callers that need a different scope construct `PgRecipeStore`
//! directly and pass explicit scope parameters.
//!
//! # Feature gate
//!
//! Both types require the `postgres` feature.

// Phase-5 postgres wiring — items unused until factory wiring lands.
#![allow(dead_code)]
#![forbid(unsafe_code)]

use std::sync::Arc;

use async_trait::async_trait;
use brassclaw_agent_loop::plan_scoring::{SkillMaturityTier, classify_tier, wilson_lower_bound};
use brassclaw_engine::memory::retrieval_source::ComponentScope;
use brassclaw_pg::PgPool;
use brassclaw_turns::run_profile::{
    RecipeLookup, RecipeLookupError, RecipeMatchDto, RecipeStepDto, ToolSkillMatchDto,
};
use serde_json::Value;
use thiserror::Error;
use tracing::debug;
use uuid::Uuid;

use crate::validation_queue::{ValidationQueueError, ValidationQueueStore};

/// Hard cap on how many recipes `list_all` / `fetch_validated` may return in a
/// single call.  Guards against accidental full-table scans on large tenants.
pub(crate) const MAX_RECIPE_LIST_ROWS: i64 = 1_000;
/// Consumer tag that marks a recipe as being evaluated by the validator;
/// delivery filter excludes rows carrying this tag (SEC-01, §3.9).
const VALIDATOR_CONSUMER_TAG: &str = "05:validator";
/// Maximum regex size in bytes accepted by the pattern-match scorer.
/// Guards against ReDoS via pathological patterns.
const PATTERN_SCORER_REGEX_SIZE_LIMIT: usize = 10_000;

// ---------------------------------------------------------------------------
// Error
// ---------------------------------------------------------------------------

/// Errors raised by `reborn_recipes` store operations.
#[derive(Debug, Error)]
pub(crate) enum PgRecipeStoreError {
    #[error(transparent)]
    OriginalReview(#[from] crate::validation_queue::ValidationQueueError),

    #[error("pool error: {reason}")]
    Pool { reason: String },
    #[error("database error: {reason}")]
    Db { reason: String },
    #[error("serialization error: {reason}")]
    Serialize { reason: String },
    #[error("recipe not found: {id}")]
    NotFound { id: String },
    #[error("invalid transition or data: {reason}")]
    Invalid { reason: String },
    #[error("validation queue error: {reason}")]
    Queue { reason: String },
}

fn map_pool(e: deadpool_postgres::PoolError) -> PgRecipeStoreError {
    PgRecipeStoreError::Pool {
        reason: e.to_string(),
    }
}

fn map_rejection_queue_error(error: ValidationQueueError) -> PgRecipeStoreError {
    match error {
        ValidationQueueError::Pool { reason } | ValidationQueueError::Db { reason } => {
            PgRecipeStoreError::Db { reason }
        }
        other => PgRecipeStoreError::Invalid {
            reason: other.to_string(),
        },
    }
}

fn map_pg(e: tokio_postgres::Error) -> PgRecipeStoreError {
    PgRecipeStoreError::Db {
        // Constraint details can contain the entire private proposed row.
        reason: match e.code() {
            Some(code) => format!("SQLSTATE {}", code.code()),
            None => e.to_string(),
        },
    }
}

// ---------------------------------------------------------------------------
// Row types
// ---------------------------------------------------------------------------

/// A fully-decoded `reborn_recipes` row.
#[derive(Debug, Clone)]
pub(crate) struct PgRecipe {
    pub(crate) id: Uuid,
    pub(crate) tenant_id: String,
    pub(crate) user_id: String,
    pub(crate) agent_id: String,
    pub(crate) project_id: String,
    pub(crate) name: String,
    pub(crate) description: String,
    /// Trigger JSON — `{type: "exact"|"pattern"|"keyword", payload: ...}`.
    pub(crate) trigger: Option<Value>,
    /// Ordered step array — `[{skill: name, params: {...}}]`.
    pub(crate) steps: Value,
    pub(crate) status: String,
    pub(crate) prior_knowledge_content: Option<String>,
    pub(crate) override_prompt_creation: bool,
    pub(crate) class_code: i16,
    pub(crate) prompt_uid: i64,
    pub(crate) consumer_tags: Vec<String>,
    pub(crate) intent_examples: Option<Value>,
    pub(crate) tier: String,
    pub(crate) usage_count: i32,
    pub(crate) success_count: i32,
    pub(crate) failure_count: i32,
    pub(crate) wilson_lower: f64,
    pub(crate) validation_status: String,
    pub(crate) source: String,
    pub(crate) content_hash: Option<String>,
    pub(crate) created_at: brassclaw_host_api::Timestamp,
    pub(crate) updated_at: brassclaw_host_api::Timestamp,

    // v3 authoring model (Phase A / V050). NULLable JSONB → Option so legacy
    // rows (NULL) decode without a runtime NULL-into-non-Option panic
    // (FIND-IBS-07: the plan's "Files to modify" text said non-Option
    // `serde_json::Value`, but V050's columns are NULLable, so Option is
    // required for correctness).
    pub(crate) step_descriptions: Option<Value>,
    pub(crate) variants: Option<Value>,
    pub(crate) dependency_registry: Option<Value>,

    /// Phase P.0 (V079): which component class this Recipe validates.
    /// `None` = general-purpose Recipe (not a validator).
    /// `Some(N)` = validator Recipe for component class N.
    /// Used by `find_validator_recipe` in `q1_orchestrator.rs`.
    pub(crate) validates_class_code: Option<i16>,
}

impl PgRecipe {
    /// Returns true iff the row carries the `05:validator` consumer tag.
    pub(crate) fn has_validator_tag(&self) -> bool {
        self.consumer_tags.iter().any(|t| t == "05:validator")
    }

    /// Returns true iff this recipe has passed validation.
    pub(crate) fn is_deliverable(&self) -> bool {
        self.validation_status == "validated"
    }

    /// Returns true iff this recipe is eligible for Tier-0 direct execution.
    ///
    /// Requires the same `wilson_lower >= 0.70` guard that the engine-domain
    /// [`brassclaw_engine::types::recipe::Recipe::is_tier0_eligible`] applies,
    /// so a `mature`/`candidate` row that has never been used (wilson 0.0) is
    /// never silently escalated to Tier 0 (FIND-P7-11 / FIND-05).
    pub(crate) fn is_tier0_eligible(&self) -> bool {
        self.is_deliverable()
            && matches!(self.tier.as_str(), "mature" | "candidate")
            && self.wilson_lower >= 0.70
    }
}

/// Minimal data required to insert a new recipe row.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct NewPgRecipe {
    pub(crate) tenant_id: String,
    pub(crate) user_id: String,
    pub(crate) agent_id: String,
    pub(crate) project_id: String,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) trigger: Option<Value>,
    pub(crate) steps: Value,
    pub(crate) prior_knowledge_content: Option<String>,
    pub(crate) override_prompt_creation: bool,
    /// Consumer tags — caller must include `05:validator` for new rows.
    pub(crate) consumer_tags: Vec<String>,
    pub(crate) intent_examples: Option<Value>,
    pub(crate) source: String,
    // v3 authoring model (Phase A / V050). None = leave column NULL.
    pub(crate) step_descriptions: Option<Value>,
    pub(crate) variants: Option<Value>,
    pub(crate) dependency_registry: Option<Value>,
    /// Phase P.0 (V079): which component class this Recipe validates.
    /// `None` = general-purpose Recipe. `Some(N)` = validator for class N.
    pub(crate) validates_class_code: Option<i16>,
}

// ---------------------------------------------------------------------------
// Parameter structs (keep argument counts under the clippy threshold)
// ---------------------------------------------------------------------------

/// Grouped parameters for [`PgRecipeStore::update_validation_status`].
#[derive(Debug)]
pub(crate) struct RecipeValidationStatusUpdate<'a> {
    pub(crate) validation_status: &'a str,
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

/// Map a [`SkillMaturityTier`] to the DB tier label used by `reborn_recipes`.
fn tier_label(tier: SkillMaturityTier) -> &'static str {
    match tier {
        SkillMaturityTier::Seedling => "seedling",
        SkillMaturityTier::Growing => "growing",
        SkillMaturityTier::Mature => "mature",
        SkillMaturityTier::Candidate => "candidate",
    }
}

// ---------------------------------------------------------------------------
// PgRecipeStore
// ---------------------------------------------------------------------------

/// Postgres-backed store for `reborn_recipes` (class 21).
#[derive(Clone)]
pub(crate) struct PgRecipeStore {
    pool: Arc<PgPool>,
}

impl PgRecipeStore {
    pub(crate) fn new(pool: Arc<PgPool>) -> Self {
        Self { pool }
    }
}

/// Canonical SELECT column list — order must match [`decode_recipe_row`].
/// Indices 0–28: existing columns. Index 29: validates_class_code (V079).
const RECIPE_SELECT: &str = "
    id, tenant_id, user_id, agent_id, project_id,
    name, description, trigger, steps, status,
    prior_knowledge_content, override_prompt_creation,
    class_code, prompt_uid, consumer_tags, intent_examples,
    tier, usage_count, success_count, failure_count, wilson_lower,
    validation_status, source, content_hash,
    created_at, updated_at,
    step_descriptions, variants, dependency_registry,
    validates_class_code
";

fn decode_recipe_row(row: &tokio_postgres::Row) -> Result<PgRecipe, PgRecipeStoreError> {
    Ok(PgRecipe {
        id: row.get(0),
        tenant_id: row.get(1),
        user_id: row.get(2),
        agent_id: row.get(3),
        project_id: row.get(4),
        name: row.get(5),
        description: row.get(6),
        trigger: row.get(7),
        steps: row.get(8),
        status: row.get(9),
        prior_knowledge_content: row.get(10),
        override_prompt_creation: row.get(11),
        class_code: row.get(12),
        prompt_uid: row.get(13),
        consumer_tags: row.get(14),
        intent_examples: row.get(15),
        tier: row.get(16),
        usage_count: row.get(17),
        success_count: row.get(18),
        failure_count: row.get(19),
        wilson_lower: row.get(20),
        validation_status: row.get(21),
        source: row.get(22),
        content_hash: row.get(23),
        created_at: row
            .try_get::<_, brassclaw_pg::timestamp::PgTimestamp>(24)
            .map_err(map_pg)?
            .0,
        updated_at: row
            .try_get::<_, brassclaw_pg::timestamp::PgTimestamp>(25)
            .map_err(map_pg)?
            .0,
        step_descriptions: row.get(26),
        variants: row.get(27),
        dependency_registry: row.get(28),
        validates_class_code: row.get(29),
    })
}

impl PgRecipeStore {
    /// Insert pending authored metadata, independently of its source label.
    /// Returns the assigned UUID without granting tier or v3 approval.
    pub(crate) async fn insert(&self, row: NewPgRecipe) -> Result<Uuid, PgRecipeStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        Self::insert_on(&**client, row, false, false, Uuid::new_v4()).await
    }

    /// Explicit installation-owned legacy projection, not immutable v3 approval.
    /// Initialize the declared legacy tier atomically; existing rows are recovered
    /// by the owner and are never rewritten here. Source is a consistency check,
    /// not bootstrap provenance. Actual qualification remains separate.
    pub(crate) async fn insert_installation_projection(
        &self,
        row: NewPgRecipe,
        tier0_builtin: bool,
    ) -> Result<Uuid, PgRecipeStoreError> {
        if row.source != "system" {
            return Err(PgRecipeStoreError::Db {
                reason: "installation projection requires system metadata".into(),
            });
        }
        let client = self.pool.get().await.map_err(map_pool)?;
        Self::insert_on(&**client, row, true, tier0_builtin, Uuid::new_v4()).await
    }

    async fn insert_on(
        client: &(impl tokio_postgres::GenericClient + Sync),
        row: NewPgRecipe,
        installation_projection: bool,
        tier0_builtin: bool,
        id: Uuid,
    ) -> Result<Uuid, PgRecipeStoreError> {
        let validation_status = if installation_projection {
            "validated"
        } else {
            "pending"
        };
        let mature = installation_projection && tier0_builtin;
        let db_row = client
            .query_one(
                "INSERT INTO reborn_recipes
                    (id, tenant_id, user_id, agent_id, project_id,
                     name, description, trigger, steps,
                     prior_knowledge_content, override_prompt_creation,
                     consumer_tags, intent_examples, source,
                     step_descriptions, variants, dependency_registry,
                     validates_class_code, validation_status, tier, wilson_lower)
                 VALUES ($20,$1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,
                         $19,
                         CASE WHEN $18 THEN 'mature' ELSE 'seedling' END,
                         CASE WHEN $18 THEN 1.0 ELSE 0.0 END)
                 RETURNING id",
                &[
                    &row.tenant_id,
                    &row.user_id,
                    &row.agent_id,
                    &row.project_id,
                    &row.name,
                    &row.description,
                    &row.trigger,
                    &row.steps,
                    &row.prior_knowledge_content,
                    &row.override_prompt_creation,
                    &row.consumer_tags,
                    &row.intent_examples,
                    &row.source,
                    &row.step_descriptions,
                    &row.variants,
                    &row.dependency_registry,
                    &row.validates_class_code,
                    &mature,
                    &validation_status,
                    &id,
                ],
            )
            .await
            .map_err(map_pg)?;
        Ok(db_row.get(0))
    }

    /// Complete immutable authoring path. Caller retains the original request ID
    /// and full revision bytes; constructor fields are independently compared by
    /// the DB binding verifier before either row or subject may commit.
    pub(crate) async fn create_and_submit_review(
        &self,
        row: NewPgRecipe,
        draft: &brassclaw_skills::review_submission_store::ReviewSubmissionDraft,
        queue_store: &ValidationQueueStore,
        io: &crate::pg_review_submission_io::SubmissionIo,
    ) -> Result<
        brassclaw_skills::review_submission_store::RetainedReviewSubmission,
        PgRecipeStoreError,
    > {
        let scope = ComponentScope {
            tenant_id: row.tenant_id.clone(),
            user_id: row.user_id.clone(),
            agent_id: row.agent_id.clone(),
            project_id: row.project_id.clone(),
        };
        let id = draft.candidate().uuid;
        if draft.candidate().class_code != 21 || draft.candidate().version != 1 {
            return Err(
                crate::validation_queue::ValidationQueueError::InvalidPayload { component_id: id }
                    .into(),
            );
        }
        let write = io.run("queue_authoring_transaction", async {
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(map_pool)?,
        );
        let tx = client
            .build_transaction()
            .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
            .start()
            .await
            .map_err(map_pg)?;
        ValidationQueueStore::lock_queue_key(&tx, &scope, id).await?;
        if let Some(original) =
            ValidationQueueStore::read_original_create(&tx, draft, &scope).await?
        {
            tx.commit().await.map_err(map_pg)?;
            client.recycle_after_commit();
            return Ok(Some((original, false)));
        }
        Self::insert_on(&*tx, row, false, false, id).await?;
        queue_store
            .submit_in_transaction(&tx, &scope, id, 21, None)
            .await?;
        let queue_id:Uuid=tx.query_one("SELECT id FROM reborn_validation_queue WHERE tenant_id=$1 AND user_id=$2 AND agent_id=$3 AND project_id=$4 AND component_id=$5",&[&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id,&id]).await.map_err(map_pg)?.get(0);
        let subject = ValidationQueueStore::submit_original_in_transaction(
            &tx,
            draft,
            &[(scope.clone(), id, queue_id)],
            &[queue_id],
            "create_queue",
        )
        .await?;
        io.note("queue_author_commit", "started");
        if tx.commit().await.is_err() {
            io.note("queue_author_commit", "commit_acknowledgement_lost");
            drop(client);
            Ok::<_, PgRecipeStoreError>(None)
        } else {
            client.recycle_after_commit();
            Ok(Some((subject, true)))
        }
        }).await.map_err(|_| PgRecipeStoreError::Db { reason: "original queue authoring deadline; outcome unresolved".into() })??;
        let (subject, created) = match write {
            Some(original) => original,
            None => (
                io.run("queue_original_readback", async {
                    let mut readback = crate::pg_transaction_client::TransactionClient::from_client(
                        self.pool.get().await.map_err(map_pool)?,
                    );
                    let original = readback
                        .build_transaction()
                        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
                        .read_only(true)
                        .start()
                        .await
                        .map_err(map_pg)?;
                    let saved =
                        ValidationQueueStore::read_original_create(&original, draft, &scope)
                            .await?
                            .ok_or_else(|| {
                                PgRecipeStoreError::Db {
                        reason:
                            "original queue COMMIT unresolved; retain original request for readback"
                                .into(),
                    }
                            })?;
                    original.commit().await.map_err(map_pg)?;
                    readback.recycle_after_commit();
                    Ok::<_, PgRecipeStoreError>(saved)
                })
                .await
                .map_err(|_| PgRecipeStoreError::Db {
                    reason: "original queue readback deadline; outcome unresolved".into(),
                })??,
                true,
            ),
        };
        if created {
            #[cfg(feature = "skills-db")]
            queue_store.fire_q1_kick_if_wired(&scope, id, 21);
        }
        Ok(subject)
    }
    /// Insert a new recipe and submit it to the Q1 validation queue (state 1)
    /// in one transaction. This is the legacy constructor-only save path for
    /// recipe authoring (WebUI manual, Sempai auto-creation, DocPlan dissector).
    /// Returns the new component UUID.
    ///
    /// Mirrors the still-live `PgPythonCodeStore::create_and_submit` legacy
    /// surface. Catalogue creation instead uses its original-bound writer.
    /// All non-builtin
    /// components use the queue; builtin installation projections use
    /// `builtin_bootstrap.rs`. This queue entry remains visibly unresolved and
    /// cannot acknowledge an immutable v3 review submission or approval.
    /// Complete review callers use [`Self::create_and_submit_review`] with
    /// original bytes.
    pub(crate) async fn create_and_submit(
        &self,
        row: NewPgRecipe,
        queue_store: &ValidationQueueStore,
    ) -> Result<Uuid, PgRecipeStoreError> {
        let scope = ComponentScope {
            tenant_id: row.tenant_id.clone(),
            user_id: row.user_id.clone(),
            agent_id: row.agent_id.clone(),
            project_id: row.project_id.clone(),
        };
        let mut client = self.pool.get().await.map_err(map_pool)?;
        let transaction = client.transaction().await.map_err(map_pg)?;
        let id = Uuid::new_v4();
        ValidationQueueStore::lock_queue_key(&transaction, &scope, id)
            .await
            .map_err(|e| PgRecipeStoreError::Queue {
                reason: e.to_string(),
            })?;
        let id = Self::insert_on(&*transaction, row, false, false, id).await?;
        queue_store
            .submit_in_transaction(&transaction, &scope, id, 21, None)
            .await
            .map_err(|e| PgRecipeStoreError::Queue {
                reason: e.to_string(),
            })?;
        transaction.commit().await.map_err(map_pg)?;
        // PKG-C+ fire-and-forget retained Q1 kick after commit — same path as
        // ValidationQueueStore::submit(). No-op when no bridge is wired.
        #[cfg(feature = "skills-db")]
        queue_store.fire_q1_kick_if_wired(&scope, id, 21);
        Ok(id)
    }

    /// Upsert a recipe by name AND ensure it has a queue row (state 1).
    ///
    /// If the row is fresh or its content changed (`pending` reset), a new
    /// queue row is submitted.  If one already exists for this component
    /// (`AlreadyQueued`), the error is silently ignored — the existing queue
    /// entry is the correct state. Returns the recipe UUID.
    pub(crate) async fn upsert_and_submit(
        &self,
        row: NewPgRecipe,
        content_hash: &str,
        queue_store: &ValidationQueueStore,
    ) -> Result<Uuid, PgRecipeStoreError> {
        let scope = ComponentScope {
            tenant_id: row.tenant_id.clone(),
            user_id: row.user_id.clone(),
            agent_id: row.agent_id.clone(),
            project_id: row.project_id.clone(),
        };
        let id = self.upsert(row, content_hash).await?;
        // Submit to the queue. AlreadyQueued is benign — the component is
        // already tracked; any other error is surfaced.
        match queue_store.submit(&scope, id, 21, None).await {
            Ok(()) => {}
            Err(crate::validation_queue::ValidationQueueError::AlreadyQueued { .. }) => {}
            Err(e) => {
                return Err(PgRecipeStoreError::Queue {
                    reason: e.to_string(),
                });
            }
        }
        Ok(id)
    }

    /// Fetch a single recipe by id + scope.
    pub(crate) async fn get(
        &self,
        tenant_id: &str,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
        id: Uuid,
    ) -> Result<Option<PgRecipe>, PgRecipeStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let q = format!(
            "SELECT {RECIPE_SELECT} FROM reborn_recipes
             WHERE id = $1
               AND tenant_id = $2 AND user_id = $3
               AND agent_id  = $4 AND project_id = $5"
        );
        let row = client
            .query_opt(&q, &[&id, &tenant_id, &user_id, &agent_id, &project_id])
            .await
            .map_err(map_pg)?;
        row.as_ref().map(decode_recipe_row).transpose()
    }

    /// Fetch a single recipe by name + scope.
    pub(crate) async fn get_by_name(
        &self,
        tenant_id: &str,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
        name: &str,
    ) -> Result<Option<PgRecipe>, PgRecipeStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let q = format!(
            "SELECT {RECIPE_SELECT} FROM reborn_recipes
             WHERE name = $1
               AND tenant_id = $2 AND user_id = $3
               AND agent_id  = $4 AND project_id = $5
             LIMIT 1"
        );
        let row = client
            .query_opt(&q, &[&name, &tenant_id, &user_id, &agent_id, &project_id])
            .await
            .map_err(map_pg)?;
        row.as_ref().map(decode_recipe_row).transpose()
    }

    /// List all recipes for the scope (admin / validation-queue path).
    pub(crate) async fn list_all(
        &self,
        tenant_id: &str,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
    ) -> Result<Vec<PgRecipe>, PgRecipeStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let q = format!(
            "SELECT {RECIPE_SELECT} FROM reborn_recipes
             WHERE tenant_id = $1 AND user_id = $2
               AND agent_id  = $3 AND project_id = $4
             ORDER BY prompt_uid ASC
             LIMIT {MAX_RECIPE_LIST_ROWS}"
        );
        let rows = client
            .query(&q, &[&tenant_id, &user_id, &agent_id, &project_id])
            .await
            .map_err(map_pg)?;
        rows.iter().map(decode_recipe_row).collect()
    }

    /// List deliverable recipes for a consumer (§3.9 SEC-01 delivery filter).
    pub(crate) async fn fetch_validated(
        &self,
        tenant_id: &str,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
    ) -> Result<Vec<PgRecipe>, PgRecipeStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let q = format!(
            "SELECT {RECIPE_SELECT} FROM reborn_recipes
             WHERE tenant_id = $1 AND user_id = $2
               AND agent_id  = $3 AND project_id = $4
               AND validation_status = 'validated'
             ORDER BY prompt_uid ASC
             LIMIT {MAX_RECIPE_LIST_ROWS}"
        );
        let rows = client
            .query(&q, &[&tenant_id, &user_id, &agent_id, &project_id])
            .await
            .map_err(map_pg)?;
        rows.iter().map(decode_recipe_row).collect()
    }

    /// Update validation status.
    pub(crate) async fn update_validation_status(
        &self,
        tenant_id: &str,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
        id: Uuid,
        update: RecipeValidationStatusUpdate<'_>,
    ) -> Result<(), PgRecipeStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let scope = ComponentScope {
            tenant_id: tenant_id.into(),
            user_id: user_id.into(),
            agent_id: agent_id.into(),
            project_id: project_id.into(),
        };
        Self::update_validation_status_on(&**client, &scope, id, update).await
    }

    async fn update_validation_status_on(
        client: &(impl tokio_postgres::GenericClient + Sync),
        scope: &ComponentScope,
        id: Uuid,
        update: RecipeValidationStatusUpdate<'_>,
    ) -> Result<(), PgRecipeStoreError> {
        let updated = client
            .execute(
                "UPDATE reborn_recipes
                 SET validation_status = $1,
                     updated_at        = NOW()
                 WHERE id = $2
                   AND tenant_id = $3 AND user_id = $4
                   AND agent_id  = $5 AND project_id = $6",
                &[
                    &update.validation_status,
                    &id,
                    &scope.tenant_id,
                    &scope.user_id,
                    &scope.agent_id,
                    &scope.project_id,
                ],
            )
            .await
            .map_err(map_pg)?;
        if updated != 1 {
            return Err(PgRecipeStoreError::NotFound { id: id.to_string() });
        }
        Ok(())
    }

    /// Preserve manual legacy metadata rejection without requiring Q1. When
    /// an eligible Q2 review exists, commit its transition with the projection.
    /// A proposed upgrade is queue-only and never changes the live row.
    async fn reject_review(
        &self,
        queue: &ValidationQueueStore,
        scope: &ComponentScope,
        id: Uuid,
        feedback: &str,
    ) -> Result<(String, String), PgRecipeStoreError> {
        let mut client = self.pool.get().await.map_err(map_pool)?;
        let tx = client.transaction().await.map_err(map_pg)?;
        // Preserve the existing scoped NotFound contract without a component
        // row lock; actual writes still take queue-before-component locks.
        if tx
            .query_opt(
                "SELECT 1 FROM reborn_recipes
             WHERE id=$1 AND tenant_id=$2 AND user_id=$3 AND agent_id=$4 AND project_id=$5",
                &[
                    &id,
                    &scope.tenant_id,
                    &scope.user_id,
                    &scope.agent_id,
                    &scope.project_id,
                ],
            )
            .await
            .map_err(map_pg)?
            .is_none()
        {
            return Err(PgRecipeStoreError::NotFound { id: id.to_string() });
        }
        let queued = queue
            .lock_for_rejection(&tx, scope, id)
            .await
            .map_err(map_rejection_queue_error)?;
        if queued.as_ref().is_some_and(|row| row.component_class != 21) {
            return Err(PgRecipeStoreError::Invalid {
                reason: "Recipe review queue class mismatch".into(),
            });
        }
        let is_upgrade = queued
            .as_ref()
            .is_some_and(|row| row.proposed_payload.is_some());
        // Manual metadata rejection is supported with no queue or before Q1.
        // Only an actual state-2 ticket receives Q2 counter/feedback changes.
        // A proposed upgrade always belongs to that stricter queue operation:
        // pending/rejected proposals cannot become a new cancellation route.
        if is_upgrade
            || queued
                .as_ref()
                .is_some_and(|row| row.state == crate::validation_queue::STATE_Q1_PASSED)
        {
            queue
                .reject_in_transaction(&tx, scope, id, feedback)
                .await
                .map_err(map_rejection_queue_error)?;
        }
        let current = tx
            .query_opt(
                "SELECT validation_status FROM reborn_recipes
             WHERE id=$1 AND tenant_id=$2 AND user_id=$3 AND agent_id=$4 AND project_id=$5
             FOR UPDATE",
                &[
                    &id,
                    &scope.tenant_id,
                    &scope.user_id,
                    &scope.agent_id,
                    &scope.project_id,
                ],
            )
            .await
            .map_err(map_pg)?
            .ok_or_else(|| PgRecipeStoreError::NotFound { id: id.to_string() })?;
        let previous_status: String = current.get(0);
        let new_status = if is_upgrade {
            previous_status.clone()
        } else {
            if previous_status != "rejected" {
                Self::update_validation_status_on(
                    &*tx,
                    scope,
                    id,
                    RecipeValidationStatusUpdate {
                        validation_status: "rejected",
                    },
                )
                .await?;
            }
            "rejected".to_string()
        };
        tx.commit().await.map_err(map_pg)?;
        Ok((previous_status, new_status))
    }

    /// Preserve the existing manual rejected-to-pending metadata action while
    /// committing its status and validator-tag writes together. This neither
    /// changes a queue verdict nor establishes Q1, Q2 or activation evidence.
    async fn re_review_metadata(
        &self,
        scope: &ComponentScope,
        id: Uuid,
    ) -> Result<String, PgRecipeStoreError> {
        let mut client = self.pool.get().await.map_err(map_pool)?;
        let tx = client.transaction().await.map_err(map_pg)?;
        let row = tx
            .query_opt(
                "SELECT validation_status FROM reborn_recipes
             WHERE id=$1 AND tenant_id=$2 AND user_id=$3 AND agent_id=$4 AND project_id=$5
             FOR UPDATE",
                &[
                    &id,
                    &scope.tenant_id,
                    &scope.user_id,
                    &scope.agent_id,
                    &scope.project_id,
                ],
            )
            .await
            .map_err(map_pg)?
            .ok_or_else(|| PgRecipeStoreError::NotFound { id: id.to_string() })?;
        let previous_status: String = row.get(0);
        if previous_status != "rejected" {
            return Err(PgRecipeStoreError::Invalid {
                reason: "re_review_component requires the component to be in rejected status"
                    .into(),
            });
        }
        Self::update_validation_status_on(
            &*tx,
            scope,
            id,
            RecipeValidationStatusUpdate {
                validation_status: "pending",
            },
        )
        .await?;
        // Same ordering/deduplication as the original tag writer: keep every
        // other tag byte/order, remove old validator occurrences, append one.
        let updated = tx
            .execute(
                "UPDATE reborn_recipes
             SET consumer_tags = array_append(
                 array_remove(consumer_tags, '05:validator'), '05:validator'
             )
             WHERE id=$1 AND tenant_id=$2 AND user_id=$3 AND agent_id=$4 AND project_id=$5",
                &[
                    &id,
                    &scope.tenant_id,
                    &scope.user_id,
                    &scope.agent_id,
                    &scope.project_id,
                ],
            )
            .await
            .map_err(map_pg)?;
        if updated != 1 {
            return Err(PgRecipeStoreError::NotFound { id: id.to_string() });
        }
        tx.commit().await.map_err(map_pg)?;
        Ok(previous_status)
    }

    /// Increment outcome counters and recompute Wilson lower bound + tier label.
    ///
    /// To avoid a SELECT-then-UPDATE race while keeping all Wilson arithmetic in
    /// Rust (the Postgres functions do not exist), this method uses a single
    /// atomic `UPDATE … RETURNING` to increment the counters and read back the
    /// new values, then immediately applies a second UPDATE to write the
    /// computed `wilson_lower` and `tier`.  Both statements run in a
    /// transaction so no concurrent reader sees partially-updated rows.
    pub(crate) async fn record_outcome(
        &self,
        tenant_id: &str,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
        id: Uuid,
        success: bool,
    ) -> Result<(), PgRecipeStoreError> {
        let mut client = self.pool.get().await.map_err(map_pool)?;
        let tx = client.transaction().await.map_err(map_pg)?;

        // Step 1: atomically increment counters, read back new values.
        // Uses query_opt so a missing recipe (wrong id or scope) returns
        // NotFound rather than a confusing RowCount DB error.
        let sql_increment = if success {
            "UPDATE reborn_recipes
             SET usage_count   = usage_count + 1,
                 success_count = success_count + 1
             WHERE id = $1
               AND tenant_id = $2 AND user_id = $3
               AND agent_id  = $4 AND project_id = $5
             RETURNING success_count, failure_count"
        } else {
            "UPDATE reborn_recipes
             SET usage_count   = usage_count + 1,
                 failure_count = failure_count + 1
             WHERE id = $1
               AND tenant_id = $2 AND user_id = $3
               AND agent_id  = $4 AND project_id = $5
             RETURNING success_count, failure_count"
        };
        let maybe_row = tx
            .query_opt(
                sql_increment,
                &[&id, &tenant_id, &user_id, &agent_id, &project_id],
            )
            .await
            .map_err(map_pg)?;
        let row = match maybe_row {
            Some(r) => r,
            None => {
                // Row not found under this scope — rollback and surface as NotFound.
                tx.rollback().await.map_err(map_pg)?;
                return Err(PgRecipeStoreError::NotFound { id: id.to_string() });
            }
        };
        let new_success: i32 = row.get(0);
        let new_failure: i32 = row.get(1);

        // Step 2: compute Wilson lower bound + tier in Rust, write back.
        // Use saturating casts: counters are NON-NULL ≥ 0 by schema, but
        // cast defensively to avoid wrap-around on any hypothetical negative value.
        let w = wilson_lower_bound(
            new_success.max(0) as u64,
            new_failure.max(0) as u64,
            crate::plan_library::DEFAULT_WILSON_Z,
        );
        let tier = classify_tier(
            (new_success.max(0) as u64).saturating_add(new_failure.max(0) as u64),
            w,
            crate::plan_library::DEFAULT_PROMOTION_THRESHOLD,
        );
        let tier_str = tier_label(tier);
        tx.execute(
            "UPDATE reborn_recipes
             SET wilson_lower = $1, tier = $2
             WHERE id = $3
               AND tenant_id = $4 AND user_id = $5
               AND agent_id  = $6 AND project_id = $7",
            &[
                &w,
                &tier_str,
                &id,
                &tenant_id,
                &user_id,
                &agent_id,
                &project_id,
            ],
        )
        .await
        .map_err(map_pg)?;

        tx.commit().await.map_err(map_pg)?;
        Ok(())
    }

    /// Upsert a recipe by name (idempotent import — used by DocPlan dissector).
    ///
    /// If a row with the same `(scope, name)` already exists AND its
    /// `content_hash` matches, the update is skipped.  Otherwise the row's
    /// trigger, steps, and metadata are replaced and the validation status is
    /// reset to `pending` (re-enters Q1 for re-validation).
    pub(crate) async fn upsert(
        &self,
        row: NewPgRecipe,
        content_hash: &str,
    ) -> Result<Uuid, PgRecipeStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let db_row = client
            .query_one(
                "INSERT INTO reborn_recipes
                    (tenant_id, user_id, agent_id, project_id,
                     name, description, trigger, steps,
                     prior_knowledge_content, override_prompt_creation,
                     consumer_tags, intent_examples, source, content_hash,
                     step_descriptions, variants, dependency_registry,
                     validates_class_code,
                     validation_status)
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,'pending')
                 ON CONFLICT ON CONSTRAINT reborn_recipes_scope_name_unique DO UPDATE
                     SET description             = EXCLUDED.description,
                         trigger                 = EXCLUDED.trigger,
                         steps                   = EXCLUDED.steps,
                         prior_knowledge_content = EXCLUDED.prior_knowledge_content,
                         override_prompt_creation = EXCLUDED.override_prompt_creation,
                         consumer_tags           = CASE
                             WHEN reborn_recipes.content_hash = $14 THEN reborn_recipes.consumer_tags
                             ELSE EXCLUDED.consumer_tags
                         END,
                         intent_examples         = EXCLUDED.intent_examples,
                         source                  = EXCLUDED.source,
                         content_hash            = EXCLUDED.content_hash,
                         step_descriptions       = EXCLUDED.step_descriptions,
                         variants                = EXCLUDED.variants,
                         dependency_registry     = EXCLUDED.dependency_registry,
                         validates_class_code    = EXCLUDED.validates_class_code,
                         validation_status       = CASE
                             WHEN reborn_recipes.content_hash = $14 THEN reborn_recipes.validation_status
                             ELSE 'pending'
                         END
                 RETURNING id",
                &[
                    &row.tenant_id,
                    &row.user_id,
                    &row.agent_id,
                    &row.project_id,
                    &row.name,
                    &row.description,
                    &row.trigger,
                    &row.steps,
                    &row.prior_knowledge_content,
                    &row.override_prompt_creation,
                    &row.consumer_tags,
                    &row.intent_examples,
                    &row.source,
                    &content_hash,
                    &row.step_descriptions,
                    &row.variants,
                    &row.dependency_registry,
                    &row.validates_class_code,
                ],
            )
            .await
            .map_err(map_pg)?;
        Ok(db_row.get(0))
    }
}

// ---------------------------------------------------------------------------
// PgRecipeLibrary — RecipeLookup implementation
// ---------------------------------------------------------------------------

/// Postgres-backed [`RecipeLookup`] adapter reading from `reborn_recipes`
/// (class 21).  Replaces the MemoryDoc-backed `RecipeLibrary` for Phase 4+.
#[derive(Clone)]
pub(crate) struct PgRecipeLibrary {
    store: PgRecipeStore,
    tenant_id: String,
    user_id: String,
    agent_id: String,
    project_id: String,
}

impl std::fmt::Debug for PgRecipeLibrary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PgRecipeLibrary")
            .field("tenant_id", &self.tenant_id)
            .field("project_id", &self.project_id)
            .finish_non_exhaustive()
    }
}

impl PgRecipeLibrary {
    /// Construct with explicit scope.
    pub(crate) fn new(
        pool: Arc<PgPool>,
        tenant_id: impl Into<String>,
        user_id: impl Into<String>,
        agent_id: impl Into<String>,
        project_id: impl Into<String>,
    ) -> Self {
        Self {
            store: PgRecipeStore::new(pool),
            tenant_id: tenant_id.into(),
            user_id: user_id.into(),
            agent_id: agent_id.into(),
            project_id: project_id.into(),
        }
    }

    /// Construct with the default local-dev scope used by the existing
    /// `RecipeLibrary` adapter.
    pub(crate) fn local_dev(pool: Arc<PgPool>) -> Self {
        Self::new(pool, "local", "default", "default", "default")
    }
}

/// Minimum match score before a Recipe is surfaced (matches `RECIPE_MIN_MATCH`).
const PG_RECIPE_MIN_MATCH: f64 = 0.5;

/// Score a recipe against user input using trigger semantics.
///
/// Returns a score in [0.0, 1.0]:
/// - `Exact`: 1.0 on case-insensitive full match, 0.0 otherwise.
/// - `Keyword`: Jaccard coefficient between tokenized user input and trigger
///   keywords.
/// - `Pattern`: 1.0 on regex match, 0.0 otherwise.
fn score_recipe(recipe: &PgRecipe, user_input: &str) -> f64 {
    let Some(trigger) = &recipe.trigger else {
        return 0.0;
    };
    let trigger_type = trigger.get("type").and_then(|v| v.as_str()).unwrap_or("");
    match trigger_type {
        "exact" => {
            let payload = trigger
                .get("payload")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if payload.to_lowercase() == user_input.to_lowercase() {
                1.0
            } else {
                0.0
            }
        }
        "keyword" => {
            let keywords: Vec<String> = trigger
                .get("payload")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str())
                        .map(|s| s.to_lowercase())
                        .collect()
                })
                .unwrap_or_default();
            if keywords.is_empty() {
                return 0.0;
            }
            let input_tokens: std::collections::HashSet<String> = user_input
                .split_whitespace()
                .map(|t| t.to_lowercase())
                .collect();
            let kw_set: std::collections::HashSet<String> = keywords.into_iter().collect();
            let intersection = input_tokens.intersection(&kw_set).count();
            let union = input_tokens.union(&kw_set).count();
            if union == 0 {
                0.0
            } else {
                intersection as f64 / union as f64
            }
        }
        "pattern" => {
            let pattern = trigger
                .get("payload")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            // Safety: limit regex size to prevent ReDoS.
            match regex::RegexBuilder::new(pattern)
                .size_limit(PATTERN_SCORER_REGEX_SIZE_LIMIT)
                .build()
            {
                Ok(re) if re.is_match(user_input) => 1.0,
                _ => 0.0,
            }
        }
        _ => 0.0,
    }
}

/// Extract recipe steps into [`RecipeStepDto`] list.
fn steps_to_dtos(steps: &Value) -> Vec<RecipeStepDto> {
    let Some(arr) = steps.as_array() else {
        return vec![];
    };
    arr.iter()
        .filter_map(|step| {
            let skill_name = step.get("skill").and_then(|v| v.as_str())?;
            let tool = step.get("tool").and_then(|v| v.as_str()).unwrap_or("");
            let params = step
                .get("params")
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            let description = step
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            Some(RecipeStepDto {
                skill_name: skill_name.to_string(),
                tool: tool.to_string(),
                params,
                description,
            })
        })
        .collect()
}

#[async_trait]
impl RecipeLookup for PgRecipeLibrary {
    async fn find_recipe(
        &self,
        user_input: &str,
    ) -> Result<Option<RecipeMatchDto>, RecipeLookupError> {
        let recipes = self
            .store
            .fetch_validated(
                &self.tenant_id,
                &self.user_id,
                &self.agent_id,
                &self.project_id,
            )
            .await
            .map_err(|e| RecipeLookupError::Backend(e.to_string()))?;

        let mut best: Option<(f64, &PgRecipe)> = None;
        for recipe in &recipes {
            let score = score_recipe(recipe, user_input);
            if score >= PG_RECIPE_MIN_MATCH
                && best
                    .as_ref()
                    .is_none_or(|(best_score, _)| score > *best_score)
            {
                best = Some((score, recipe));
            }
        }

        match best {
            None => Ok(None),
            Some((score, recipe)) => {
                debug!(
                    recipe_name = %recipe.name,
                    score,
                    "pg_recipe_library: matched recipe from reborn_recipes"
                );
                Ok(Some(RecipeMatchDto {
                    id: recipe.id.to_string(),
                    name: recipe.name.clone(),
                    tier: recipe.tier.clone(),
                    wilson_lower: recipe.wilson_lower,
                    tier0_eligible: recipe.is_tier0_eligible(),
                    validation_kind: "validated".to_string(),
                    steps: steps_to_dtos(&recipe.steps),
                    match_score: score,
                }))
            }
        }
    }

    async fn find_skills(
        &self,
        _user_input: &str,
    ) -> Result<Vec<ToolSkillMatchDto>, RecipeLookupError> {
        // Phase 4: ToolSkills have their own table (class 13, V037 in Phase 5).
        // Until that migration runs, skills are surfaced through the existing
        // MemoryDoc-backed path.  Return empty here so callers can compose both
        // adapters if needed.
        Ok(vec![])
    }

    async fn record_recipe_outcome(
        &self,
        recipe_id: &str,
        success: bool,
    ) -> Result<(), RecipeLookupError> {
        let id: Uuid = recipe_id
            .parse()
            .map_err(|e| RecipeLookupError::Decode(format!("invalid recipe_id UUID: {e}")))?;
        self.store
            .record_outcome(
                &self.tenant_id,
                &self.user_id,
                &self.agent_id,
                &self.project_id,
                id,
                success,
            )
            .await
            .map_err(|e| RecipeLookupError::Backend(e.to_string()))?;
        debug!(
            recipe_id,
            success, "pg_recipe_library: recipe outcome recorded"
        );
        Ok(())
    }

    async fn record_skill_outcome(
        &self,
        _skill_id: &str,
        _success: bool,
    ) -> Result<(), RecipeLookupError> {
        // ToolSkill outcomes recorded by the Phase-5 PgToolSkillStore.
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// PgRecipeStoreFacade — implements brassclaw_product_workflow::RecipeStore
// ---------------------------------------------------------------------------
//
// The trait methods use `(user_id, project_id)` as scope.  Production wiring
// pins `tenant_id = "default"` and `agent_id = "default"` to match the
// existing local-dev scope used by RecipeLibrary / PgRecipeLibrary.  Custom
// scopes construct PgRecipeStore directly.

/// Scoped facade over [`PgRecipeStore`] that implements the
/// `brassclaw_product_workflow::RecipeStore` trait.
///
/// All trait methods use `(user_id, project_id)` from the call site;
/// `tenant_id` and `agent_id` are fixed at construction time.
#[cfg(feature = "postgres")]
pub(crate) struct PgRecipeStoreFacade {
    #[cfg(all(test, feature = "skills-db"))]
    submission_io_for_tests: Option<brassclaw_resources::PgResourceStoreSettings>,
    #[cfg(feature = "skills-db")]
    catalogue: Option<Arc<crate::installed_monty_catalogue::InstalledMontyCatalogue>>,
    inner: PgRecipeStore,
    tool_skills: crate::pg_tool_skill_store::PgToolSkillStore,
    tenant_id: String,
    agent_id: String,
    /// Used by `update_recipe_validation_status` to call `approve()` when the
    /// operator approves from the WebUI (Q2 human graduation — Phase P.0).
    queue_store: ValidationQueueStore,
}

#[cfg(feature = "postgres")]
impl PgRecipeStoreFacade {
    /// Create a facade with explicit tenant + agent.
    pub(crate) fn new(
        pool: Arc<PgPool>,
        tenant_id: impl Into<String>,
        agent_id: impl Into<String>,
    ) -> Self {
        let queue_store = ValidationQueueStore::new(Arc::clone(&pool));
        Self {
            #[cfg(all(test, feature = "skills-db"))]
            submission_io_for_tests: None,
            #[cfg(feature = "skills-db")]
            catalogue: None,
            tool_skills: crate::pg_tool_skill_store::PgToolSkillStore::new(Arc::clone(&pool)),
            inner: PgRecipeStore::new(pool),
            tenant_id: tenant_id.into(),
            agent_id: agent_id.into(),
            queue_store,
        }
    }

    #[cfg(feature = "skills-db")]
    pub(crate) fn with_catalogue(
        mut self,
        catalogue: Arc<crate::installed_monty_catalogue::InstalledMontyCatalogue>,
    ) -> Self {
        self.catalogue = Some(catalogue);
        self
    }

    /// Configure only the explicit non-global storage fixture with an actual
    /// acknowledged policy. This adds no Source workflow or production override.
    #[cfg(all(test, feature = "skills-db"))]
    pub(crate) fn with_submission_io_for_tests(
        mut self,
        settings: brassclaw_resources::PgResourceStoreSettings,
    ) -> Self {
        assert!(self.catalogue.is_none());
        self.submission_io_for_tests = Some(settings.validate().unwrap());
        self
    }

    /// Attach a [`PgBasicPromptStore`] so that `approve()` calls `mark_stale`
    /// after each Q2 graduation (§12 of prefix_V3.md — side-effect 4).
    pub(crate) fn with_basic_prompt_store(
        mut self,
        store: Arc<crate::pg_basic_prompt_store::PgBasicPromptStore>,
    ) -> Self {
        self.queue_store = self.queue_store.with_basic_prompt_store(store);
        self
    }

    /// Convenience constructor matching the local-dev defaults used by
    /// `PgRecipeLibrary::local_dev`.
    pub(crate) fn local_dev(pool: Arc<PgPool>) -> Self {
        Self::new(pool, "local", "default")
    }
}

#[cfg(feature = "postgres")]
fn map_pg_recipe_error(e: PgRecipeStoreError) -> brassclaw_product_workflow::RecipeStoreError {
    match e {
        PgRecipeStoreError::OriginalReview(error) => {
            crate::validation_queue::original_review_error(error)
        }
        PgRecipeStoreError::NotFound { id } => {
            brassclaw_product_workflow::RecipeStoreError::NotFound(id)
        }
        PgRecipeStoreError::Invalid { reason } => {
            brassclaw_product_workflow::RecipeStoreError::Invalid(reason)
        }
        PgRecipeStoreError::Pool { reason }
        | PgRecipeStoreError::Db { reason }
        | PgRecipeStoreError::Queue { reason } => {
            brassclaw_product_workflow::RecipeStoreError::Unavailable(reason)
        }
        PgRecipeStoreError::Serialize { reason } => {
            brassclaw_product_workflow::RecipeStoreError::Internal(reason)
        }
    }
}

#[cfg(feature = "postgres")]
fn map_pg_tool_skill_error(
    error: crate::pg_tool_skill_store::PgToolSkillStoreError,
) -> brassclaw_product_workflow::RecipeStoreError {
    use crate::pg_tool_skill_store::PgToolSkillStoreError;
    match error {
        PgToolSkillStoreError::Pool { reason } | PgToolSkillStoreError::Db { reason } => {
            brassclaw_product_workflow::RecipeStoreError::Unavailable(reason)
        }
    }
}

#[cfg(feature = "postgres")]
fn recipe_to_summary(r: &PgRecipe) -> brassclaw_product_workflow::RecipeSummary {
    let step_count = r.steps.as_array().map(|a| a.len() as u32).unwrap_or(0);
    brassclaw_product_workflow::RecipeSummary {
        id: r.id.to_string(),
        name: r.name.clone(),
        description: r.description.clone(),
        category: "recipe".to_string(),
        trigger: r.trigger.clone().unwrap_or(serde_json::Value::Null),
        step_count,
        usage_count: r.usage_count.max(0) as u64,
        success_count: r.success_count.max(0) as u64,
        failure_count: r.failure_count.max(0) as u64,
        wilson_lower: r.wilson_lower,
        tier: r.tier.clone(),
        tier0_eligible: r.is_tier0_eligible(),
        validation_status: r.validation_status.clone(),
        source: r.source.clone(),
        created_at: r.created_at.to_rfc3339(),
        updated_at: r.updated_at.to_rfc3339(),
    }
}

#[cfg(feature = "postgres")]
fn recipe_to_detail(r: &PgRecipe) -> brassclaw_product_workflow::RecipeDetail {
    let recipe_json = serde_json::json!({
        "id": r.id.to_string(),
        "name": r.name,
        "description": r.description,
        "trigger": r.trigger,
        "steps": r.steps,
        "status": r.status,
        "prior_knowledge_content": r.prior_knowledge_content,
        "override_prompt_creation": r.override_prompt_creation,
        "class_code": r.class_code,
        "prompt_uid": r.prompt_uid,
        "consumer_tags": r.consumer_tags,
        "intent_examples": r.intent_examples,
        "tier": r.tier,
        "usage_count": r.usage_count,
        "success_count": r.success_count,
        "failure_count": r.failure_count,
        "wilson_lower": r.wilson_lower,
        "validation_status": r.validation_status,
        "source": r.source,
        "content_hash": r.content_hash,
        "created_at": r.created_at.to_rfc3339(),
        "updated_at": r.updated_at.to_rfc3339(),
    });
    brassclaw_product_workflow::RecipeDetail {
        id: r.id.to_string(),
        recipe: recipe_json,
    }
}

#[cfg(feature = "postgres")]
#[async_trait]
impl brassclaw_product_workflow::RecipeStore for PgRecipeStoreFacade {
    #[cfg(feature = "skills-db")]
    async fn list_post_turn_reviews(
        &self,
        after: Option<&str>,
    ) -> Result<
        brassclaw_product_workflow::PostTurnReviewList,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        crate::pg_review_inspection::list(&self.inner.pool, after).await
    }
    #[cfg(feature = "skills-db")]
    async fn inspect_post_turn_review(
        &self,
        attempt: &str,
    ) -> Result<
        brassclaw_product_workflow::PostTurnReviewInspection,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        crate::pg_review_inspection::inspect(&self.inner.pool, attempt).await
    }
    #[cfg(all(feature = "skills-db", feature = "root-llm-provider"))]
    async fn reconcile_post_turn_review(
        &self,
        attempt: &str,
        request: brassclaw_product_workflow::ReviewReconciliationRequest,
    ) -> Result<
        brassclaw_product_workflow::ReviewReconciliationReceipt,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        crate::pg_review_inspection::reconcile(&self.inner.pool, attempt, request).await
    }

    #[cfg(feature = "skills-db")]
    async fn record_review_disposition(
        &self,
        actor: &str,
        attempt: &str,
        request: brassclaw_product_workflow::ReviewDispositionRequest,
    ) -> Result<
        brassclaw_product_workflow::ReviewDispositionReceipt,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        crate::pg_review_inspection::record(&self.inner.pool, actor, attempt, request).await
    }

    #[cfg(feature = "skills-db")]
    async fn prepare_component_deployment(
        &self,
        request: brassclaw_product_workflow::PrepareComponentDeploymentRequest,
        preparation: Option<brassclaw_host_api::task_preparation::RetainedPreparation>,
    ) -> Result<
        brassclaw_product_workflow::ComponentDeploymentPlan,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        let owner = self.catalogue.as_ref().ok_or_else(|| {
            brassclaw_product_workflow::RecipeStoreError::Unavailable(
                "catalogue owner unavailable".into(),
            )
        })?;
        crate::component_deployment::prepare_with_preparation(owner, request, preparation).await
    }

    #[cfg(feature = "skills-db")]
    async fn export_catalogue_sources(
        &self,
        generation: &str,
    ) -> Result<
        brassclaw_product_workflow::CatalogueSourceExport,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        self.catalogue
            .as_ref()
            .ok_or_else(|| {
                brassclaw_product_workflow::RecipeStoreError::Unavailable(
                    "catalogue owner unavailable".into(),
                )
            })?
            .export_sources(generation)
            .await
    }

    #[cfg(feature = "skills-db")]
    async fn catalogue_status(
        &self,
    ) -> Result<
        brassclaw_product_workflow::CatalogueActivationStatus,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        let owner = self.catalogue.as_ref().ok_or_else(|| {
            brassclaw_product_workflow::RecipeStoreError::Unavailable(
                "catalogue owner unavailable".into(),
            )
        })?;
        owner.activation_status().await
    }
    #[cfg(feature = "skills-db")]
    async fn reconcile_catalogue(
        &self,
        activation_id: &str,
    ) -> Result<
        brassclaw_product_workflow::CatalogueActivationReceipt,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        self.catalogue
            .as_ref()
            .ok_or_else(|| {
                brassclaw_product_workflow::RecipeStoreError::Unavailable(
                    "catalogue owner unavailable".into(),
                )
            })?
            .reconcile_activation(activation_id)
            .await
    }

    #[cfg(feature = "skills-db")]
    async fn capture_component_preparation(
        &self,
    ) -> Result<
        Option<brassclaw_host_api::task_preparation::RetainedPreparation>,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        tracing::debug!(target: "brassclaw::component_preparation", phase = "capture", "acknowledged component preparation requested");
        let Some(owner) = self.catalogue.as_ref() else {
            // Explicit non-global legacy store profile, not an ACK fallback.
            return Ok(None);
        };
        Ok(Some(
            owner
                .capture_task_preparation()
                .await
                .map_err(|_| {
                    brassclaw_product_workflow::RecipeStoreError::Unavailable(
                        "acknowledged preparation unavailable".into(),
                    )
                })?
                .original()
                .clone(),
        ))
    }

    #[cfg(feature = "skills-db")]
    async fn activate_catalogue(
        &self,
        actor: &str,
        request: brassclaw_product_workflow::ActivateCatalogueRequest,
        preparation: Option<brassclaw_host_api::task_preparation::RetainedPreparation>,
    ) -> Result<
        brassclaw_product_workflow::CatalogueActivationReceipt,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        self.catalogue
            .as_ref()
            .ok_or_else(|| {
                brassclaw_product_workflow::RecipeStoreError::Unavailable(
                    "catalogue owner unavailable".into(),
                )
            })?
            .activate_authored_prepared(actor, request, preparation)
            .await
    }

    #[cfg(feature = "skills-db")]
    async fn submit_component_review(
        &self,
        actor: &str,
        request: brassclaw_product_workflow::SubmitComponentReviewRequest,
        preparation: Option<brassclaw_host_api::task_preparation::RetainedPreparation>,
    ) -> Result<
        brassclaw_product_workflow::ComponentReviewSubmissionReceipt,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        #[cfg(feature = "skills-db")]
        if let Some(catalogue) = &self.catalogue {
            return crate::pg_review_submission::submit_with_catalogue_prepared(
                &self.inner.pool,
                actor,
                &self.tenant_id,
                &self.agent_id,
                request,
                catalogue,
                preparation,
            )
            .await;
        }
        #[cfg(test)]
        if let Some(settings) = self.submission_io_for_tests {
            return crate::pg_review_submission::submit_with_io_for_tests(
                &self.inner.pool,
                actor,
                &self.tenant_id,
                &self.agent_id,
                request,
                settings,
            )
            .await;
        }
        crate::pg_review_submission::submit(
            &self.inner.pool,
            actor,
            &self.tenant_id,
            &self.agent_id,
            request,
        )
        .await
    }

    #[cfg(feature = "skills-db")]
    async fn prepare_pure_behavior_plan(
        &self,
        caller: &brassclaw_product_workflow::WebUiAuthenticatedCaller,
        submission: &str,
    ) -> Result<
        brassclaw_product_workflow::PureBehaviorSourceView,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        if caller.tenant_id.as_str() != self.tenant_id
            || caller
                .agent_id
                .as_ref()
                .is_some_and(|agent| agent.as_str() != self.agent_id)
        {
            return Err(brassclaw_product_workflow::RecipeStoreError::Invalid(
                "original Pure review scope differs".into(),
            ));
        }
        self.catalogue
            .as_ref()
            .ok_or_else(|| {
                brassclaw_product_workflow::RecipeStoreError::Unavailable(
                    "original Pure behavior owner unavailable".into(),
                )
            })?
            .prepare_pure_behavior_plan(submission)
            .await
    }

    #[cfg(feature = "skills-db")]
    async fn submit_pure_behavior_plan(
        &self,
        caller: &brassclaw_product_workflow::WebUiAuthenticatedCaller,
        request: brassclaw_product_workflow::SubmitPureBehaviorPlanRequest,
        preparation: Option<brassclaw_host_api::task_preparation::RetainedPreparation>,
    ) -> Result<
        brassclaw_product_workflow::PureBehaviorPlanView,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        if caller.tenant_id.as_str() != self.tenant_id
            || caller
                .agent_id
                .as_ref()
                .is_some_and(|agent| agent.as_str() != self.agent_id)
        {
            return Err(brassclaw_product_workflow::RecipeStoreError::Invalid(
                "original Pure review scope differs".into(),
            ));
        }
        self.catalogue
            .as_ref()
            .ok_or_else(|| {
                brassclaw_product_workflow::RecipeStoreError::Unavailable(
                    "original Pure behavior owner unavailable".into(),
                )
            })?
            .submit_pure_behavior_plan(caller.user_id.as_str(), request, preparation)
            .await
    }

    #[cfg(feature = "skills-db")]
    async fn get_pure_behavior_plan(
        &self,
        caller: &brassclaw_product_workflow::WebUiAuthenticatedCaller,
        plan_id: &str,
    ) -> Result<
        brassclaw_product_workflow::PureBehaviorPlanView,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        if caller.tenant_id.as_str() != self.tenant_id
            || caller
                .agent_id
                .as_ref()
                .is_some_and(|agent| agent.as_str() != self.agent_id)
        {
            return Err(brassclaw_product_workflow::RecipeStoreError::Invalid(
                "original Pure review scope differs".into(),
            ));
        }
        self.catalogue
            .as_ref()
            .ok_or_else(|| {
                brassclaw_product_workflow::RecipeStoreError::Unavailable(
                    "original Pure behavior owner unavailable".into(),
                )
            })?
            .get_pure_behavior_plan(plan_id)
            .await
    }

    #[cfg(feature = "skills-db")]
    async fn admit_pure_behavior_plan_cases(
        &self,
        caller: &brassclaw_product_workflow::WebUiAuthenticatedCaller,
        plan_id: &str,
    ) -> Result<
        brassclaw_product_workflow::PureBehaviorPlanView,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        if caller.tenant_id.as_str() != self.tenant_id
            || caller
                .agent_id
                .as_ref()
                .is_some_and(|agent| agent.as_str() != self.agent_id)
        {
            return Err(brassclaw_product_workflow::RecipeStoreError::Invalid(
                "original Pure review scope differs".into(),
            ));
        }
        self.catalogue
            .as_ref()
            .ok_or_else(|| {
                brassclaw_product_workflow::RecipeStoreError::Unavailable(
                    "original Pure behavior owner unavailable".into(),
                )
            })?
            .admit_pure_behavior_plan_cases(plan_id)
            .await
    }

    #[cfg(feature = "skills-db")]
    async fn submit_original_pure_case(
        &self,
        request: brassclaw_product_workflow::SubmitOriginalPureCaseRequest,
        preparation: Option<brassclaw_host_api::task_preparation::RetainedPreparation>,
    ) -> Result<
        brassclaw_product_workflow::OriginalPureCaseView,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        self.catalogue
            .as_ref()
            .ok_or_else(|| {
                brassclaw_product_workflow::RecipeStoreError::Unavailable(
                    "original Pure case owner unavailable".into(),
                )
            })?
            .submit_original_pure_case(request, preparation)
            .await
    }

    #[cfg(feature = "skills-db")]
    async fn get_original_pure_case(
        &self,
        case_id: &str,
    ) -> Result<
        brassclaw_product_workflow::OriginalPureCaseView,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        self.catalogue
            .as_ref()
            .ok_or_else(|| {
                brassclaw_product_workflow::RecipeStoreError::Unavailable(
                    "original Pure case owner unavailable".into(),
                )
            })?
            .get_original_pure_case(case_id)
            .await
    }

    #[cfg(feature = "skills-db")]
    async fn get_component_revision_head(
        &self,
        component_id: &str,
    ) -> Result<
        brassclaw_product_workflow::ComponentRevisionHeadView,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        crate::pg_review_submission::head(&self.inner.pool, component_id).await
    }

    #[cfg(feature = "skills-db")]
    async fn get_component_review_submission(
        &self,
        submission_id: &str,
    ) -> Result<
        brassclaw_product_workflow::ComponentReviewSubmissionView,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        #[cfg(feature = "skills-db")]
        if let Some(catalogue) = &self.catalogue {
            return crate::pg_review_submission::get_with_catalogue(
                &self.inner.pool,
                submission_id,
                catalogue,
            )
            .await;
        }
        crate::pg_review_submission::get(&self.inner.pool, submission_id).await
    }

    #[cfg(feature = "skills-db")]
    async fn decide_component_review(
        &self,
        reviewer: brassclaw_product_workflow::ComponentHumanReviewer,
        submission_id: &str,
        request: brassclaw_product_workflow::ComponentReviewDecisionRequest,
        preparation: Option<brassclaw_host_api::task_preparation::RetainedPreparation>,
    ) -> Result<
        brassclaw_product_workflow::ComponentReviewDecisionReceipt,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        let owner = self.catalogue.as_deref().ok_or_else(|| {
            brassclaw_product_workflow::RecipeStoreError::Unavailable(
                "original Pure review owner unavailable".into(),
            )
        })?;
        if reviewer.caller().tenant_id.as_str() != self.tenant_id
            || reviewer.caller().agent_id.as_ref().map(|id| id.as_str())
                != Some(self.agent_id.as_str())
        {
            return Err(brassclaw_product_workflow::RecipeStoreError::Conflict(
                "original Pure review caller scope differs".into(),
            ));
        }
        crate::pg_pure_component_approval::decide_original_pure(
            &self.inner.pool,
            &self.queue_store,
            owner,
            reviewer,
            submission_id,
            request,
            preparation,
        )
        .await
    }

    #[cfg(feature = "skills-db")]
    async fn prepare_association_review(
        &self,
        skill_id: &str,
        selection: brassclaw_product_workflow::AssociationReviewSelection,
    ) -> Result<
        brassclaw_product_workflow::AssociationReviewView,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        crate::pg_association_review::prepare(&self.inner.pool, skill_id, selection).await
    }

    #[cfg(feature = "skills-db")]
    async fn approve_association(
        &self,
        actor: &str,
        skill_id: &str,
        request: brassclaw_product_workflow::ApproveAssociationRequest,
    ) -> Result<
        brassclaw_product_workflow::AssociationApprovalResponse,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        crate::pg_association_review::approve(&self.inner.pool, actor, skill_id, request).await
    }

    async fn list_recipes(
        &self,
        user_id: &str,
        project_id: &str,
    ) -> Result<
        Vec<brassclaw_product_workflow::RecipeSummary>,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        let rows = self
            .inner
            .list_all(&self.tenant_id, user_id, &self.agent_id, project_id)
            .await
            .map_err(map_pg_recipe_error)?;
        Ok(rows.iter().map(recipe_to_summary).collect())
    }

    async fn list_tool_skills(
        &self,
        user_id: &str,
        project_id: &str,
    ) -> Result<
        Vec<brassclaw_product_workflow::ToolSkillSummary>,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        self.tool_skills
            .list_summaries(&self.tenant_id, user_id, &self.agent_id, project_id)
            .await
            .map_err(map_pg_tool_skill_error)
    }

    async fn get_recipe(
        &self,
        user_id: &str,
        project_id: &str,
        recipe_id: &str,
    ) -> Result<
        Option<brassclaw_product_workflow::RecipeDetail>,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        let uuid: uuid::Uuid = recipe_id.parse().map_err(|e| {
            brassclaw_product_workflow::RecipeStoreError::Invalid(format!(
                "invalid recipe_id UUID: {e}"
            ))
        })?;
        let row = self
            .inner
            .get(&self.tenant_id, user_id, &self.agent_id, project_id, uuid)
            .await
            .map_err(map_pg_recipe_error)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let mut detail = recipe_to_detail(&row);
        detail.recipe["retained_catalogue"] = serde_json::Value::Null;
        #[cfg(feature = "skills-db")]
        if let Some(catalogue) = &self.catalogue {
            detail.recipe["retained_catalogue"] = catalogue.retained_recipe_detail(uuid).await?;
        }
        Ok(Some(detail))
    }

    async fn get_tool_skill(
        &self,
        user_id: &str,
        project_id: &str,
        skill_id: &str,
    ) -> Result<
        Option<brassclaw_product_workflow::ToolSkillDetail>,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        let id: Uuid = skill_id.parse().map_err(|e| {
            brassclaw_product_workflow::RecipeStoreError::Invalid(format!(
                "invalid skill_id UUID: {e}"
            ))
        })?;
        self.tool_skills
            .get_detail(&self.tenant_id, user_id, &self.agent_id, project_id, id)
            .await
            .map_err(map_pg_tool_skill_error)
    }

    async fn list_validation_queue(
        &self,
        user_id: &str,
        project_id: &str,
        filter: brassclaw_product_workflow::ValidationQueueFilter,
        after: Option<&str>,
    ) -> Result<
        brassclaw_product_workflow::ValidationQueueListResponse,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        let client = self.inner.pool.get().await.map_err(|_| {
            brassclaw_product_workflow::RecipeStoreError::Unavailable(
                "queue projection connection unavailable".into(),
            )
        })?;
        crate::queue_original_projection::list_page(
            &client,
            &ComponentScope {
                tenant_id: self.tenant_id.clone(),
                user_id: user_id.into(),
                agent_id: self.agent_id.clone(),
                project_id: project_id.into(),
            },
            filter,
            after,
            MAX_RECIPE_LIST_ROWS,
            self.queue_store.reject_threshold(),
        )
        .await
    }

    async fn count_by_status(
        &self,
        user_id: &str,
        project_id: &str,
        status: &str,
    ) -> Result<u32, brassclaw_product_workflow::RecipeStoreError> {
        let client = self.inner.pool.get().await.map_err(|_| {
            brassclaw_product_workflow::RecipeStoreError::Unavailable(
                "queue count connection unavailable".into(),
            )
        })?;
        crate::queue_original_projection::count_by_status(
            &client,
            &ComponentScope {
                tenant_id: self.tenant_id.clone(),
                user_id: user_id.into(),
                agent_id: self.agent_id.clone(),
                project_id: project_id.into(),
            },
            status,
        )
        .await
    }

    async fn update_recipe_validation_status(
        &self,
        user_id: &str,
        project_id: &str,
        recipe_id: &str,
        new_status: &str,
        feedback: Option<&str>,
    ) -> Result<
        brassclaw_product_workflow::UpdateValidationStatusResponse,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        let uuid: uuid::Uuid = recipe_id.parse().map_err(|e| {
            brassclaw_product_workflow::RecipeStoreError::Invalid(format!(
                "invalid recipe_id UUID: {e}"
            ))
        })?;
        if new_status == "rejected" {
            let scope = ComponentScope {
                tenant_id: self.tenant_id.clone(),
                user_id: user_id.to_string(),
                agent_id: self.agent_id.clone(),
                project_id: project_id.to_string(),
            };
            let (previous_status, new_status) = self
                .inner
                .reject_review(
                    &self.queue_store,
                    &scope,
                    uuid,
                    feedback.unwrap_or_default(),
                )
                .await
                .map_err(map_pg_recipe_error)?;
            return Ok(brassclaw_product_workflow::UpdateValidationStatusResponse {
                id: recipe_id.to_string(),
                item_type: brassclaw_product_workflow::RecipeKind::Recipe,
                previous_status,
                new_status,
                review_attempts: 0,
            });
        }
        // Fetch current status for the response.
        let current = self
            .inner
            .get(&self.tenant_id, user_id, &self.agent_id, project_id, uuid)
            .await
            .map_err(map_pg_recipe_error)?
            .ok_or_else(|| {
                brassclaw_product_workflow::RecipeStoreError::NotFound(recipe_id.to_string())
            })?;
        let previous_status = current.validation_status.clone();

        if new_status == "validated" {
            // Graduation requires an unchanged Q1-reviewed candidate. A
            // missing queue, failed Q1, stale review or DB error never permits
            // a direct status update. Tag cleanup, receipt and prefix
            // invalidation belong to the same approval transaction.
            let scope = ComponentScope {
                tenant_id: self.tenant_id.clone(),
                user_id: user_id.to_string(),
                agent_id: self.agent_id.clone(),
                project_id: project_id.to_string(),
            };
            self.queue_store
                .approve(&scope, uuid, Some("human"))
                .await
                .map_err(|error| match error {
                    ValidationQueueError::Pool { reason } | ValidationQueueError::Db { reason } => {
                        brassclaw_product_workflow::RecipeStoreError::Unavailable(reason)
                    }
                    other => {
                        brassclaw_product_workflow::RecipeStoreError::Invalid(other.to_string())
                    }
                })?;
        } else {
            // Other legacy non-approval transitions use the existing status writer.
            self.inner
                .update_validation_status(
                    &self.tenant_id,
                    user_id,
                    &self.agent_id,
                    project_id,
                    uuid,
                    RecipeValidationStatusUpdate {
                        validation_status: new_status,
                    },
                )
                .await
                .map_err(map_pg_recipe_error)?;
        }

        Ok(brassclaw_product_workflow::UpdateValidationStatusResponse {
            id: recipe_id.to_string(),
            item_type: brassclaw_product_workflow::RecipeKind::Recipe,
            previous_status,
            new_status: new_status.to_string(),
            // review_attempts is now owned by reborn_validation_queue.
            review_attempts: 0,
        })
    }

    async fn update_skill_validation_status(
        &self,
        user_id: &str,
        project_id: &str,
        skill_id: &str,
        new_status: &str,
        _feedback: Option<&str>,
    ) -> Result<
        brassclaw_product_workflow::UpdateValidationStatusResponse,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        let id: Uuid = skill_id.parse().map_err(|e| {
            brassclaw_product_workflow::RecipeStoreError::Invalid(format!(
                "invalid skill_id UUID: {e}"
            ))
        })?;
        if !matches!(new_status, "validated" | "rejected" | "review_requested") {
            return Err(brassclaw_product_workflow::RecipeStoreError::Invalid(
                "unsupported ToolSkill review transition".into(),
            ));
        }
        self.tool_skills
            .get_detail(&self.tenant_id, user_id, &self.agent_id, project_id, id)
            .await
            .map_err(map_pg_tool_skill_error)?
            .ok_or_else(|| {
                brassclaw_product_workflow::RecipeStoreError::NotFound(skill_id.to_string())
            })?;
        // The old queue can graduate mutable class-13 projections, but it is
        // not the connected own-functional-review/immutable approval writer.
        // Do not acknowledge a no-op or substitute a legacy status flip for
        // that missing owner. All existing service actions share this error.
        Err(brassclaw_product_workflow::RecipeStoreError::Unavailable(
            "ToolSkill functional review transitions are not connected".into(),
        ))
    }

    async fn update_component_validation_status(
        &self,
        user_id: &str,
        project_id: &str,
        class_code: u16,
        component_id: &str,
        new_status: &str,
        feedback: Option<&str>,
    ) -> Result<
        brassclaw_product_workflow::UpdateValidationStatusResponse,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        match class_code {
            21 => {
                self.update_recipe_validation_status(
                    user_id,
                    project_id,
                    component_id,
                    new_status,
                    feedback,
                )
                .await
            }
            13 => {
                self.update_skill_validation_status(
                    user_id,
                    project_id,
                    component_id,
                    new_status,
                    feedback,
                )
                .await
            }
            _ => {
                // B3-09: class-22 (PythonCode) Q2 approval requires the
                // immutable pure-approval writer from B1-06: submission-linked,
                // Q1/behaviour/Q2 bound, with transactional comparison against
                // the displayed submission_id + subject_checksum. That writer
                // is not yet wired here. This facade returns Err(Invalid) for
                // class 22 until B1-06 connects the approval path and this
                // match arm is updated under that contract.
                tracing::debug!(
                    class_code,
                    component_id,
                    "update_component_validation_status: unsupported class_code"
                );
                Err(brassclaw_product_workflow::RecipeStoreError::Invalid(
                    format!("class_code {class_code} is not handled by PgRecipeStoreFacade"),
                ))
            }
        }
    }

    async fn re_review_component(
        &self,
        user_id: &str,
        project_id: &str,
        class_code: u16,
        component_id: &str,
        _feedback: Option<&str>,
    ) -> Result<
        brassclaw_product_workflow::UpdateValidationStatusResponse,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        if class_code != 21 {
            return Err(brassclaw_product_workflow::RecipeStoreError::Invalid(
                format!("re_review_component: class_code {class_code} not handled"),
            ));
        }
        let uuid: uuid::Uuid = component_id.parse().map_err(|e| {
            brassclaw_product_workflow::RecipeStoreError::Invalid(format!(
                "invalid component_id UUID: {e}"
            ))
        })?;
        let scope = ComponentScope {
            tenant_id: self.tenant_id.clone(),
            user_id: user_id.to_string(),
            agent_id: self.agent_id.clone(),
            project_id: project_id.to_string(),
        };
        let previous_status = self
            .inner
            .re_review_metadata(&scope, uuid)
            .await
            .map_err(map_pg_recipe_error)?;
        Ok(brassclaw_product_workflow::UpdateValidationStatusResponse {
            id: component_id.to_string(),
            item_type: brassclaw_product_workflow::RecipeKind::Recipe,
            previous_status,
            new_status: "pending".to_string(),
            // review_attempts is now owned by reborn_validation_queue.
            review_attempts: 0,
        })
    }

    async fn delete_component(
        &self,
        user_id: &str,
        project_id: &str,
        class_code: u16,
        component_id: &str,
    ) -> Result<(), brassclaw_product_workflow::RecipeStoreError> {
        if class_code != 21 {
            return Err(brassclaw_product_workflow::RecipeStoreError::Invalid(
                format!("delete_component: class_code {class_code} not handled"),
            ));
        }
        let uuid: uuid::Uuid = component_id.parse().map_err(|e| {
            brassclaw_product_workflow::RecipeStoreError::Invalid(format!(
                "invalid component_id UUID: {e}"
            ))
        })?;
        let client = self.inner.pool.get().await.map_err(|e| {
            brassclaw_product_workflow::RecipeStoreError::Unavailable(e.to_string())
        })?;
        // Mark as garbage — terminal state; sweep task handles physical removal.
        let affected = client
            .execute(
                "UPDATE reborn_recipes
                 SET validation_status = 'garbage', updated_at = NOW()
                 WHERE id = $1 AND tenant_id = $2 AND user_id = $3
                   AND agent_id = $4 AND project_id = $5",
                &[
                    &uuid,
                    &self.tenant_id.as_str(),
                    &user_id,
                    &self.agent_id.as_str(),
                    &project_id,
                ],
            )
            .await
            .map_err(|e| {
                brassclaw_product_workflow::RecipeStoreError::Unavailable(e.to_string())
            })?;
        if affected == 0 {
            return Err(brassclaw_product_workflow::RecipeStoreError::NotFound(
                component_id.to_string(),
            ));
        }
        Ok(())
    }

    async fn get_component_audit_status(
        &self,
        _user_id: &str,
        _project_id: &str,
        _class_code: u16,
        _component_id: &str,
    ) -> Result<
        brassclaw_product_workflow::ComponentAuditStatus,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        // reborn_recipes has no llm_audit_status column — always not_applicable.
        Ok(brassclaw_product_workflow::ComponentAuditStatus::not_applicable())
    }

    async fn record_outcome(
        &self,
        user_id: &str,
        project_id: &str,
        request: brassclaw_product_workflow::RecordOutcomeRequest,
    ) -> Result<
        brassclaw_product_workflow::RecordOutcomeResponse,
        brassclaw_product_workflow::RecipeStoreError,
    > {
        match request.kind {
            brassclaw_product_workflow::OutcomeKind::Recipe => {
                let uuid: uuid::Uuid = request.id.parse().map_err(|e| {
                    brassclaw_product_workflow::RecipeStoreError::Invalid(format!(
                        "invalid recipe_id UUID: {e}"
                    ))
                })?;
                self.inner
                    .record_outcome(
                        &self.tenant_id,
                        user_id,
                        &self.agent_id,
                        project_id,
                        uuid,
                        request.success,
                    )
                    .await
                    .map_err(map_pg_recipe_error)?;
                Ok(brassclaw_product_workflow::RecordOutcomeResponse {
                    id: request.id,
                    kind: request.kind,
                    recorded: true,
                })
            }
            brassclaw_product_workflow::OutcomeKind::ToolSkill => {
                // V037 not yet applied.
                tracing::debug!(
                    "PgRecipeStoreFacade::record_outcome(ToolSkill): V037 not yet applied"
                );
                Ok(brassclaw_product_workflow::RecordOutcomeResponse {
                    id: request.id,
                    kind: request.kind,
                    recorded: false,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn pending_recipe(pool: &PgPool, scope: &ComponentScope) -> Uuid {
        pool.get()
            .await
            .unwrap()
            .query_one(
                "INSERT INTO reborn_recipes
             (tenant_id,user_id,agent_id,project_id,name,description,consumer_tags)
             VALUES ($1,$2,$3,$4,$5,'review candidate',ARRAY['02:orchestrator','05:validator'])
             RETURNING id",
                &[
                    &scope.tenant_id,
                    &scope.user_id,
                    &scope.agent_id,
                    &scope.project_id,
                    &format!("review-{}", Uuid::new_v4()),
                ],
            )
            .await
            .unwrap()
            .get(0)
    }

    fn review_scope() -> ComponentScope {
        ComponentScope {
            tenant_id: "review-tenant".into(),
            user_id: "review-user".into(),
            agent_id: "review-agent".into(),
            project_id: "review-project".into(),
        }
    }

    #[tokio::test]
    async fn native_facade_never_validates_missing_pending_or_changed_q1_reviews() {
        use brassclaw_product_workflow::RecipeStore;
        let rig = crate::runtime::test_pg::native_pg::NativePostgres::start().await;
        let scope = review_scope();
        let facade = PgRecipeStoreFacade::new(rig.pool.clone(), &scope.tenant_id, &scope.agent_id);
        for stage in 0..3 {
            let id = pending_recipe(&rig.pool, &scope).await;
            if stage > 0 {
                facade
                    .queue_store
                    .submit(&scope, id, 21, None)
                    .await
                    .unwrap();
            }
            if stage == 2 {
                // Queue lifecycle fixture only: this is not executable Q1 or
                // v3 behavioral approval evidence.
                facade
                    .queue_store
                    .gate1_pass(&scope, id, &[])
                    .await
                    .unwrap();
                rig.pool
                    .get()
                    .await
                    .unwrap()
                    .execute(
                        "UPDATE reborn_recipes SET description='changed after Q1' WHERE id=$1",
                        &[&id],
                    )
                    .await
                    .unwrap();
            }
            assert!(matches!(
                facade
                    .update_recipe_validation_status(
                        &scope.user_id,
                        &scope.project_id,
                        &id.to_string(),
                        "validated",
                        None
                    )
                    .await,
                Err(brassclaw_product_workflow::RecipeStoreError::Invalid(_))
            ));
            let row = facade
                .inner
                .get(
                    &scope.tenant_id,
                    &scope.user_id,
                    &scope.agent_id,
                    &scope.project_id,
                    id,
                )
                .await
                .unwrap()
                .unwrap();
            assert_eq!(row.validation_status, "pending");
            assert!(row.has_validator_tag());
            let receipts: i64 = rig.pool.get().await.unwrap().query_one(
                "SELECT count(*) FROM reborn_component_graduation_receipts WHERE component_id=$1", &[&id]
            ).await.unwrap().get(0);
            assert_eq!(receipts, 0);
        }
    }

    #[tokio::test]
    async fn native_facade_graduation_and_prefix_invalidation_commit_or_rollback_together() {
        use brassclaw_product_workflow::RecipeStore;
        let rig = crate::runtime::test_pg::native_pg::NativePostgres::start().await;
        let scope = review_scope();
        let prefix = Arc::new(crate::pg_basic_prompt_store::PgBasicPromptStore::new(
            rig.pool.clone(),
            &scope.tenant_id,
            &scope.agent_id,
        ));
        prefix
            .store(
                &scope.user_id,
                &scope.project_id,
                "actual cached bundle",
                false,
                None,
                Uuid::new_v4(),
            )
            .await
            .unwrap();
        let facade = PgRecipeStoreFacade::new(rig.pool.clone(), &scope.tenant_id, &scope.agent_id)
            .with_basic_prompt_store(prefix.clone());
        let id = pending_recipe(&rig.pool, &scope).await;
        facade
            .queue_store
            .submit(&scope, id, 21, None)
            .await
            .unwrap();
        // Explicit lifecycle fixture; no behavioral/Q1 execution claim.
        facade
            .queue_store
            .gate1_pass(&scope, id, &[])
            .await
            .unwrap();
        // The review owner must be able to include legacy graduation in its
        // complete decision transaction. An outer refusal/SQL failure cannot
        // leave a graduated row, receipt, prefix invalidation or cursor update.
        // This is a real PostgreSQL lifecycle fixture, not a v3 Q1/Q2 grant.
        let snapshot_sql = "SELECT jsonb_build_object(
            'component',(SELECT to_jsonb(c) FROM reborn_recipes c WHERE id=$1),
            'queue',(SELECT to_jsonb(q) FROM reborn_validation_queue q WHERE component_id=$1),
            'receipts',(SELECT count(*) FROM reborn_component_graduation_receipts WHERE component_id=$1),
            'prefix',(SELECT to_jsonb(p) FROM reborn_basic_prompt_store p
                WHERE tenant_id=$2 AND user_id=$3 AND agent_id=$4 AND project_id=$5),
            'cursor',(SELECT to_jsonb(s) FROM reborn_monty_vm_settings s
                WHERE tenant_id=$2 AND user_id=$3 AND agent_id=$4 AND project_id=$5))::text";
        let mut client = rig.pool.get().await.unwrap();
        let params: &[&(dyn tokio_postgres::types::ToSql + Sync)] = &[
            &id,
            &scope.tenant_id,
            &scope.user_id,
            &scope.agent_id,
            &scope.project_id,
        ];
        let original: String = client.query_one(snapshot_sql, params).await.unwrap().get(0);
        for fail_after_graduation in [false, true] {
            let tx = client
                .build_transaction()
                .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
                .start()
                .await
                .unwrap();
            assert!(matches!(
                facade
                    .queue_store
                    .graduate_reviewed_in_transaction(&tx, &scope, id, None)
                    .await,
                Err(ValidationQueueError::InvalidQ2Actor { .. })
            ));
            assert_eq!(
                facade
                    .queue_store
                    .graduate_reviewed_in_transaction(&tx, &scope, id, Some("human"))
                    .await
                    .unwrap(),
                id
            );
            let tentative: String = tx.query_one(snapshot_sql, params).await.unwrap().get(0);
            let tentative: Value = serde_json::from_str(&tentative).unwrap();
            assert!(tentative["queue"].is_null());
            assert_eq!(tentative["component"]["validation_status"], "validated");
            assert_eq!(tentative["receipts"], 1);
            assert_eq!(tentative["prefix"]["is_stale"], true);
            assert!(tentative["cursor"]["last_graduation_at"].is_string());
            if fail_after_graduation {
                let error = tx.batch_execute("SELECT 1 / 0").await.unwrap_err();
                assert_eq!(
                    error.code(),
                    Some(&tokio_postgres::error::SqlState::DIVISION_BY_ZERO)
                );
            }
            tx.rollback().await.unwrap();
            let restored: String = client.query_one(snapshot_sql, params).await.unwrap().get(0);
            assert_eq!(
                restored, original,
                "outer rollback restores every graduation effect"
            );
        }
        drop(client);
        // A real SQL constraint makes the invalidation fail inside graduation.
        // It must also roll back the component, receipt, tag and queue deletion.
        rig.pool.get().await.unwrap().batch_execute(
            "ALTER TABLE reborn_basic_prompt_store ADD CONSTRAINT test_reject_stale CHECK (NOT is_stale)"
        ).await.unwrap();
        assert!(matches!(
            facade
                .update_recipe_validation_status(
                    &scope.user_id,
                    &scope.project_id,
                    &id.to_string(),
                    "validated",
                    None
                )
                .await,
            Err(brassclaw_product_workflow::RecipeStoreError::Unavailable(_))
        ));
        let row = facade
            .inner
            .get(
                &scope.tenant_id,
                &scope.user_id,
                &scope.agent_id,
                &scope.project_id,
                id,
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(row.validation_status, "pending");
        assert!(row.has_validator_tag());
        assert_eq!(
            facade.queue_store.list(&scope, None).await.unwrap().len(),
            1
        );
        let count: i64 = rig
            .pool
            .get()
            .await
            .unwrap()
            .query_one(
                "SELECT count(*) FROM reborn_component_graduation_receipts WHERE component_id=$1",
                &[&id],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(count, 0);
        rig.pool
            .get()
            .await
            .unwrap()
            .batch_execute(
                "ALTER TABLE reborn_basic_prompt_store DROP CONSTRAINT test_reject_stale",
            )
            .await
            .unwrap();
        facade
            .update_recipe_validation_status(
                &scope.user_id,
                &scope.project_id,
                &id.to_string(),
                "validated",
                None,
            )
            .await
            .unwrap();
        let row = facade
            .inner
            .get(
                &scope.tenant_id,
                &scope.user_id,
                &scope.agent_id,
                &scope.project_id,
                id,
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(row.validation_status, "validated");
        assert!(!row.has_validator_tag());
        assert!(
            facade
                .queue_store
                .list(&scope, None)
                .await
                .unwrap()
                .is_empty()
        );
        assert!(
            prefix
                .get_for_scope(&scope.user_id, &scope.project_id)
                .await
                .unwrap()
                .unwrap()
                .is_stale
        );
        let bytes: String = rig.pool.get().await.unwrap().query_one(
            "SELECT component_bytes FROM reborn_component_graduation_receipts WHERE component_id=$1", &[&id]
        ).await.unwrap().get(0);
        let receipt: Value = serde_json::from_str(&bytes).unwrap();
        assert_eq!(
            receipt["consumer_tags"],
            serde_json::json!(["02:orchestrator"])
        );
        assert_eq!(receipt["validation_status"], "validated");
    }

    #[tokio::test]
    async fn native_validator_graduation_retains_q1_routing_tag() {
        use brassclaw_product_workflow::RecipeStore;
        let rig = crate::runtime::test_pg::native_pg::NativePostgres::start().await;
        let scope = review_scope();
        let facade = PgRecipeStoreFacade::new(rig.pool.clone(), &scope.tenant_id, &scope.agent_id);
        let id = pending_recipe(&rig.pool, &scope).await;
        rig.pool
            .get()
            .await
            .unwrap()
            .execute(
                "UPDATE reborn_recipes SET validates_class_code=22 WHERE id=$1",
                &[&id],
            )
            .await
            .unwrap();
        facade
            .queue_store
            .submit(&scope, id, 21, None)
            .await
            .unwrap();
        // Queue lifecycle fixture, not behavioral validation.
        facade
            .queue_store
            .gate1_pass(&scope, id, &[])
            .await
            .unwrap();
        facade
            .update_recipe_validation_status(
                &scope.user_id,
                &scope.project_id,
                &id.to_string(),
                "validated",
                None,
            )
            .await
            .unwrap();
        let row = facade
            .inner
            .get(
                &scope.tenant_id,
                &scope.user_id,
                &scope.agent_id,
                &scope.project_id,
                id,
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(row.validation_status, "validated");
        assert!(row.has_validator_tag());
        assert_eq!(row.validates_class_code, Some(22));
    }

    /// Phase A p7: `RECIPE_SELECT` must end with the three v3 authoring
    /// columns at indices 26/27/28, matching `decode_recipe_row`'s
    /// `row.get(26..=28)`. This catches the most error-prone p7 hazard — a
    /// column inserted in the middle of the SELECT would silently shift every
    /// downstream `row.get(N)` index, and a missing new column would orphan
    /// the round-trip. tokio-postgres checks these at runtime (not compile
    /// time), so this static assertion is the narrowest regression guard.
    ///
    /// Phase N.4: dropped 5 legacy columns (validation_errors, review_feedback,
    /// review_attempts, rejected_at, queue_code) → 34 - 5 = 29 columns.
    #[test]
    fn recipe_select_round_trips_v3_authoring_columns() {
        let cols: Vec<&str> = RECIPE_SELECT.trim().split(',').map(|c| c.trim()).collect();
        // 29 original + 1 (validates_class_code, V079) = 30.
        assert_eq!(
            cols.len(),
            30,
            "RECIPE_SELECT must select 30 columns (29 + validates_class_code V079)"
        );
        assert_eq!(cols[0], "id");
        assert_eq!(cols[25], "updated_at");
        assert_eq!(cols[26], "step_descriptions");
        assert_eq!(cols[27], "variants");
        assert_eq!(cols[28], "dependency_registry");
        assert_eq!(cols[29], "validates_class_code");
    }

    /// Build a `PgRecipe` that is Tier-0 eligible by default: validated, no
    /// `05:validator` tag, `tier = "mature"`, `wilson_lower = 0.80`. Each test
    /// mutates one field to confirm that single guard blocks eligibility.
    fn base_recipe() -> PgRecipe {
        PgRecipe {
            id: Uuid::nil(),
            tenant_id: "local".to_string(),
            user_id: "default".to_string(),
            agent_id: "default".to_string(),
            project_id: "default".to_string(),
            name: "test-recipe".to_string(),
            description: "test".to_string(),
            trigger: None,
            steps: serde_json::json!([]),
            status: "active".to_string(),
            prior_knowledge_content: None,
            override_prompt_creation: false,
            class_code: 21,
            prompt_uid: 0,
            consumer_tags: vec![],
            intent_examples: None,
            tier: "mature".to_string(),
            usage_count: 0,
            success_count: 0,
            failure_count: 0,
            wilson_lower: 0.80,
            validation_status: "validated".to_string(),
            source: "test".to_string(),
            content_hash: None,
            created_at: crate::clock::observe().unwrap(),
            updated_at: crate::clock::observe().unwrap(),
            step_descriptions: None,
            variants: None,
            dependency_registry: None,
            validates_class_code: None,
        }
    }

    #[test]
    fn tier0_eligible_when_all_guards_hold() {
        assert!(base_recipe().is_tier0_eligible());
        // candidate tier is also eligible with a high enough wilson score.
        let mut r = base_recipe();
        r.tier = "candidate".to_string();
        assert!(r.is_tier0_eligible());
    }

    #[test]
    fn tier0_blocked_when_wilson_below_threshold() {
        // FIND-P7-11 / FIND-05: a mature row that was never used (wilson 0.0)
        // must NOT be silently escalated to Tier 0.
        let mut r = base_recipe();
        r.wilson_lower = 0.0;
        assert!(!r.is_tier0_eligible(), "wilson 0.0 must block Tier 0");

        // Just under the threshold still blocks.
        r.wilson_lower = 0.69;
        assert!(!r.is_tier0_eligible(), "wilson 0.69 must block Tier 0");

        // Exactly 0.70 passes (>= comparison).
        r.wilson_lower = 0.70;
        assert!(r.is_tier0_eligible(), "wilson 0.70 must pass Tier 0");
    }

    #[test]
    fn tier0_blocked_when_tier_is_immature() {
        for tier in ["seedling", "growing", "rejected", ""] {
            let mut r = base_recipe();
            r.tier = tier.to_string();
            assert!(!r.is_tier0_eligible(), "tier={tier:?} must block Tier 0");
        }
    }

    #[test]
    fn tier0_blocked_when_not_validated() {
        for status in [
            "pending",
            "rejected",
            "auto_failed",
            "garbage",
            "upgrade_queued",
        ] {
            let mut r = base_recipe();
            r.validation_status = status.to_string();
            assert!(
                !r.is_tier0_eligible(),
                "validation_status={status:?} must block Tier 0"
            );
        }
    }

    #[test]
    fn tier0_not_blocked_when_validator_tag_present() {
        // The workflow marker does not override validated status.
        let mut r = base_recipe();
        r.consumer_tags = vec!["05:validator".to_string()];
        assert!(r.is_tier0_eligible());
        // Consumer tags are metadata here; validation status and Wilson score
        // determine Tier-0 eligibility.
        let mut r = base_recipe();
        r.consumer_tags = vec!["misc".to_string()];
        assert!(r.is_tier0_eligible());
    }

    #[test]
    fn has_validator_tag_detects_tag_in_any_position() {
        let mut r = base_recipe();
        r.consumer_tags = vec!["a".to_string(), "05:validator".to_string(), "b".to_string()];
        assert!(r.has_validator_tag());
        r.consumer_tags = vec!["a".to_string(), "b".to_string()];
        assert!(!r.has_validator_tag());
    }

    #[test]
    fn is_deliverable_requires_validated_status_only() {
        let r = base_recipe();
        assert!(r.is_deliverable());

        let mut r = base_recipe();
        r.validation_status = "pending".to_string();
        assert!(!r.is_deliverable());

        let mut r = base_recipe();
        r.consumer_tags = vec!["05:validator".to_string()];
        assert!(r.is_deliverable());
    }
    #[tokio::test]
    async fn native_queue_projection_uses_the_reject_writer_threshold_for_every_class() {
        use brassclaw_product_workflow::{RecipeStore, ValidationQueueFilter};
        let rig = crate::runtime::test_pg::native_pg::NativePostgres::start().await;
        let scope = review_scope();
        let writer = ValidationQueueStore::with_reject_threshold(rig.pool.clone(), 5);
        let recipe = pending_recipe(&rig.pool, &scope).await;
        let code = Uuid::new_v4();
        rig.pool.get().await.unwrap().execute("INSERT INTO reborn_python_code(id,tenant_id,user_id,agent_id,project_id,name,description) VALUES($1,$2,$3,$4,$5,'threshold-code','Legacy rejection fixture')",
            &[&code,&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id]).await.unwrap();
        for (component, class) in [(recipe, 21), (code, 22)] {
            writer.submit(&scope, component, class, None).await.unwrap();
            // Seed the count before the lifecycle fixture owner captures actual
            // candidate/queue seals. This is no executable Q1 evidence.
            rig.pool
                .get()
                .await
                .unwrap()
                .execute(
                    "UPDATE reborn_validation_queue SET counter=3 WHERE component_id=$1 AND state=1",
                    &[&component],
                )
                .await
                .unwrap();
            writer.gate1_pass(&scope, component, &[]).await.unwrap();
            writer
                .reject(&scope, component, "Revision needed")
                .await
                .unwrap();
        }
        let mut facade =
            PgRecipeStoreFacade::new(rig.pool.clone(), &scope.tenant_id, &scope.agent_id);
        facade.queue_store = writer;
        let revision = facade
            .list_validation_queue(
                &scope.user_id,
                &scope.project_id,
                ValidationQueueFilter::Revision,
                None,
            )
            .await
            .unwrap();
        assert_eq!(revision.items.len(), 2);
        assert!(
            revision
                .items
                .iter()
                .all(|row| row.review_attempts == 4 && row.queue_code == "q3_revision")
        );
        assert!(
            facade
                .list_validation_queue(
                    &scope.user_id,
                    &scope.project_id,
                    ValidationQueueFilter::Rejection,
                    None
                )
                .await
                .unwrap()
                .items
                .is_empty()
        );
        // Existing per-store configuration changed: both class projections now
        // use that exact owner value, never another fixed counter threshold.
        facade.queue_store = ValidationQueueStore::with_reject_threshold(rig.pool.clone(), 2);
        assert!(
            facade
                .list_validation_queue(
                    &scope.user_id,
                    &scope.project_id,
                    ValidationQueueFilter::Revision,
                    None
                )
                .await
                .unwrap()
                .items
                .is_empty()
        );
        let rejection = facade
            .list_validation_queue(
                &scope.user_id,
                &scope.project_id,
                ValidationQueueFilter::Rejection,
                None,
            )
            .await
            .unwrap();
        assert_eq!(rejection.items.len(), 2);
        assert!(
            rejection
                .items
                .iter()
                .all(|row| row.queue_code == "q4_rejection")
        );
        // A separate scope supplies fresh terminal candidates. Reopening the
        // rejected originals above would reuse stale seals and original bindings.
        let terminal_scope = ComponentScope {
            project_id: format!("{}-terminal", scope.project_id),
            ..scope.clone()
        };
        let terminal_recipe = pending_recipe(&rig.pool, &terminal_scope).await;
        let terminal_code = Uuid::new_v4();
        rig.pool.get().await.unwrap().execute("INSERT INTO reborn_python_code(id,tenant_id,user_id,agent_id,project_id,name,description) VALUES($1,$2,$3,$4,$5,'threshold-terminal-code','Rejection lifecycle fixture')",
            &[&terminal_code,&terminal_scope.tenant_id,&terminal_scope.user_id,&terminal_scope.agent_id,&terminal_scope.project_id]).await.unwrap();
        for (component, class) in [(terminal_recipe, 21), (terminal_code, 22)] {
            facade
                .queue_store
                .submit(&terminal_scope, component, class, None)
                .await
                .unwrap();
            rig.pool
                .get()
                .await
                .unwrap()
                .execute(
                    "UPDATE reborn_validation_queue SET counter=1 WHERE component_id=$1 AND state=1",
                    &[&component],
                )
                .await
                .unwrap();
            facade
                .queue_store
                .gate1_pass(&terminal_scope, component, &[])
                .await
                .unwrap();
            facade
                .queue_store
                .reject(&terminal_scope, component, "Deletion candidate")
                .await
                .unwrap();
        }
        let terminal = facade
            .queue_store
            .list(&terminal_scope, None)
            .await
            .unwrap();
        assert!(terminal.iter().all(|row| row.state == 4));
        let higher =
            u8::try_from(terminal.iter().map(|row| row.counter).max().unwrap() + 1).unwrap();
        facade.queue_store = ValidationQueueStore::with_reject_threshold(rig.pool.clone(), higher);
        let still_terminal = facade
            .list_validation_queue(
                &scope.user_id,
                &terminal_scope.project_id,
                ValidationQueueFilter::Rejection,
                None,
            )
            .await
            .unwrap();
        assert_eq!(still_terminal.items.len(), 2);
        assert!(
            still_terminal
                .items
                .iter()
                .all(|row| row.queue_code == "garbage"
                    && row.validation_status == "garbage"
                    && row.review_attempts < u32::from(higher))
        );
        assert!(
            facade
                .list_validation_queue(
                    &scope.user_id,
                    &terminal_scope.project_id,
                    ValidationQueueFilter::Revision,
                    None
                )
                .await
                .unwrap()
                .items
                .is_empty()
        );
        assert_eq!(
            facade
                .count_by_status(&scope.user_id, &terminal_scope.project_id, "garbage")
                .await
                .unwrap(),
            2
        );
        assert_eq!(
            facade
                .count_by_status(&scope.user_id, &terminal_scope.project_id, "rejected")
                .await
                .unwrap(),
            0
        );
    }
}
