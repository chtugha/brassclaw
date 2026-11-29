//!
//! Documentation-container that organises a capability domain (§0.2). This is
//! the save/CRUD-side store (parallel to [`crate::pg_recipe_store::PgRecipeStore`]
//! and [`crate::pg_python_code_store::PgPythonCodeStore`]); retrieval-side
//! projection lives in
//! [`brassclaw_engine::memory::retrieval_source::PostgresSource`].
//!
//! Unlike `reborn_python_code`, this table has **no plain `content` column** —
//! `overview_doc` is the primary text field (maps to `effective_content` in
//! the `fetch_for_consumer` UNION ALL via
//! `COALESCE(NULLIF(prior_knowledge_content,''), overview_doc)`). The
//! structured extras `task_groups` (JSONB), `child_component_ids` (UUID[]),
//! and `intent_index` (JSONB, audit-only) are the catalogue-specific columns.
//!
//! # Delivery filter
//!
//! [`PgExtensionCatalogueStore::fetch_validated`] only returns rows with
//! `validation_status = 'validated'`. Consumer tags route rows independently.
//!
//! # Scope
//!
//! All queries are scoped by `(tenant_id, user_id, agent_id, project_id)`.
//!
//! # Queue surface (§0.23.5)
//!
//! [`PgExtensionCatalogueStore::create_and_submit`] inserts a new row then
//! submits it to `reborn_validation_queue` (state 1) via
//! [`crate::validation_queue::ValidationQueueStore::submit`] with
//! `proposed_payload = None` (new-component submission). This is the canonical
//! non-builtin save path — all non-builtin components must go through the queue.
//! `create_and_submit` is already wired in `sempai_proposal_sink.rs` (Phase K
//! gap resolved). WebUI manual authoring routes land in Phase K (§0.23.6).
//!
//! # Feature gate
//!
//! The CRUD surface compiles unconditionally (mirrors `pg_recipe_store`).
//! [`PgExtensionCatalogueStore::create_and_submit`] requires the `postgres`
//! feature because it references
//! [`crate::validation_queue::ValidationQueueStore`].

// Phase-C store — CRUD surface unused until the Phase-K save-path wiring
// lands (§0.23.6). Mirrors the `pg_recipe_store` / `pg_python_code_store`
// allow(dead_code) pattern.
#![allow(dead_code)]
#![forbid(unsafe_code)]

use std::sync::Arc;

use brassclaw_engine::memory::retrieval_source::ComponentScope;
use brassclaw_pg::PgPool;
use serde_json::Value;
use thiserror::Error;
use uuid::Uuid;

use crate::validation_queue::ValidationQueueStore;

/// Consumer tag that marks a component as being evaluated by the validator;
/// delivery filter excludes rows carrying this tag (SEC-01, §3.9).
const VALIDATOR_CONSUMER_TAG: &str = "05:validator";

// ---------------------------------------------------------------------------
// Error
// ---------------------------------------------------------------------------

/// Errors raised by `reborn_extension_catalogues` store operations.
#[derive(Debug, Error)]
pub(crate) enum PgExtensionCatalogueStoreError {
    #[error(transparent)]
    OriginalReview(#[from] crate::validation_queue::ValidationQueueError),

    #[error("pool error: {reason}")]
    Pool { reason: String },
    #[error("database error: {reason}")]
    Db { reason: String },
    #[error("extension_catalogue not found: {id}")]
    NotFound { id: String },
    #[error("validation-queue submit failed: {reason}")]
    Queue { reason: String },
}

fn map_pool(e: deadpool_postgres::PoolError) -> PgExtensionCatalogueStoreError {
    PgExtensionCatalogueStoreError::Pool {
        reason: e.to_string(),
    }
}

fn map_pg(e: tokio_postgres::Error) -> PgExtensionCatalogueStoreError {
    PgExtensionCatalogueStoreError::Db {
        reason: e.to_string(),
    }
}

// ---------------------------------------------------------------------------
// Row types
// ---------------------------------------------------------------------------

/// A fully-decoded `reborn_extension_catalogues` row.
///
/// Column order matches [`EXTENSION_CATALOGUE_SELECT`] /
/// [`decode_extension_catalogue_row`]. `reborn_extension_catalogues` has 29
/// columns: the 5 scope fields, `name`/`description`/`version`, the primary
/// text `overview_doc`, the structured extras `task_groups`/`child_component_ids`/
/// `intent_index`, the 2 solution-override columns, class/uid/tags/intent, the
/// post-validation `validation_status`, source + similarity/replaces/audit
/// columns, the dependency registry, and created/updated timestamps. The five
/// queue-tracking columns (`queue_code`, `review_attempts`, `review_feedback`,
/// `rejected_at`, `validation_errors`) are NOT here — they are centralised on
/// `reborn_validation_queue` (§0.18 / V051).
#[derive(Debug, Clone)]
pub(crate) struct PgExtensionCatalogue {
    pub(crate) id: Uuid,
    pub(crate) tenant_id: String,
    pub(crate) user_id: String,
    pub(crate) agent_id: String,
    pub(crate) project_id: String,

    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) version: String,

    pub(crate) overview_doc: String,
    pub(crate) task_groups: Value,
    pub(crate) child_component_ids: Vec<Uuid>,
    pub(crate) intent_index: Option<Value>,

    pub(crate) prior_knowledge_content: Option<String>,
    pub(crate) override_prompt_creation: bool,

    pub(crate) class_code: i16,
    pub(crate) prompt_uid: i64,
    pub(crate) consumer_tags: Vec<String>,
    pub(crate) intent_examples: Option<Value>,

    pub(crate) validation_status: String,
    pub(crate) source: String,
    pub(crate) content_hash: Option<String>,
    pub(crate) similarity_parent_id: Option<Uuid>,
    pub(crate) replaces_id: Option<Uuid>,
    pub(crate) parent_version: Option<String>,
    pub(crate) last_audit_at: Option<chrono::DateTime<chrono::Utc>>,
    pub(crate) audit_failure_count: i16,

    pub(crate) dependency_registry: Option<Value>,
    pub(crate) created_at: chrono::DateTime<chrono::Utc>,
    pub(crate) updated_at: chrono::DateTime<chrono::Utc>,
}

/// Minimal data required to insert a new `reborn_extension_catalogues` row.
///
/// `class_code` (23), `prompt_uid` (sequence default), `validation_status`
/// (`'pending'`), `content_hash` (NULL), and the similarity/replaces/audit
/// columns (NULL/0) are set by DDL defaults — the caller does not supply them.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct NewPgExtensionCatalogue {
    pub(crate) tenant_id: String,
    pub(crate) user_id: String,
    pub(crate) agent_id: String,
    pub(crate) project_id: String,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) version: String,
    pub(crate) overview_doc: String,
    pub(crate) task_groups: Value,
    pub(crate) child_component_ids: Vec<Uuid>,
    pub(crate) intent_index: Option<Value>,
    pub(crate) prior_knowledge_content: Option<String>,
    pub(crate) override_prompt_creation: bool,
    /// Consumer tags — caller must include `05:validator` for new rows so the
    /// Validation status prevents delivery until the row graduates (§3.9).
    pub(crate) consumer_tags: Vec<String>,
    pub(crate) intent_examples: Option<Value>,
    pub(crate) source: String,
    pub(crate) dependency_registry: Option<Value>,
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

/// Canonical SELECT column list — order must match
/// [`decode_extension_catalogue_row`].
const EXTENSION_CATALOGUE_SELECT: &str = "
    id, tenant_id, user_id, agent_id, project_id,
    name, description, version,
    overview_doc, task_groups, child_component_ids, intent_index,
    prior_knowledge_content, override_prompt_creation,
    class_code, prompt_uid, consumer_tags, intent_examples,
    validation_status, source, content_hash,
    similarity_parent_id, replaces_id, parent_version,
    last_audit_at, audit_failure_count,
    dependency_registry, created_at, updated_at
";

fn decode_extension_catalogue_row(
    row: &tokio_postgres::Row,
) -> Result<PgExtensionCatalogue, PgExtensionCatalogueStoreError> {
    Ok(PgExtensionCatalogue {
        id: row.get(0),
        tenant_id: row.get(1),
        user_id: row.get(2),
        agent_id: row.get(3),
        project_id: row.get(4),
        name: row.get(5),
        description: row.get(6),
        version: row.get(7),
        overview_doc: row.get(8),
        task_groups: row.get(9),
        child_component_ids: row.get(10),
        intent_index: row.get(11),
        prior_knowledge_content: row.get(12),
        override_prompt_creation: row.get(13),
        class_code: row.get(14),
        prompt_uid: row.get(15),
        consumer_tags: row.get(16),
        intent_examples: row.get(17),
        validation_status: row.get(18),
        source: row.get(19),
        content_hash: row.get(20),
        similarity_parent_id: row.get(21),
        replaces_id: row.get(22),
        parent_version: row.get(23),
        last_audit_at: row.get(24),
        audit_failure_count: row.get(25),
        dependency_registry: row.get(26),
        created_at: row.get(27),
        updated_at: row.get(28),
    })
}

// ---------------------------------------------------------------------------
// PgExtensionCatalogueStore
// ---------------------------------------------------------------------------

/// Postgres-backed store for `reborn_extension_catalogues` (class 23).
#[derive(Clone)]
pub(crate) struct PgExtensionCatalogueStore {
    pool: Arc<PgPool>,
}

impl PgExtensionCatalogueStore {
    pub(crate) fn new(pool: Arc<PgPool>) -> Self {
        Self { pool }
    }
}

impl PgExtensionCatalogueStore {
    /// Insert a new extension_catalogue row. Returns the assigned UUID.
    ///
    /// `validation_status` defaults to `'pending'` (DDL); `class_code` defaults
    /// to 23; `prompt_uid` defaults to the sequence. The caller-controlled
    /// `consumer_tags` should include `05:validator` for new rows.
    pub(crate) async fn insert(
        &self,
        row: NewPgExtensionCatalogue,
    ) -> Result<Uuid, PgExtensionCatalogueStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        Self::insert_on(&**client, row, false, Uuid::new_v4()).await
    }

    /// Installation-owned legacy projection, separate from actual v3 approval.
    pub(crate) async fn insert_installation_projection(
        &self,
        row: NewPgExtensionCatalogue,
    ) -> Result<Uuid, PgExtensionCatalogueStoreError> {
        if row.source != "system" {
            return Err(PgExtensionCatalogueStoreError::Db {
                reason: "installation projection requires system metadata".into(),
            });
        }
        let client = self.pool.get().await.map_err(map_pool)?;
        Self::insert_on(&**client, row, true, Uuid::new_v4()).await
    }

    async fn insert_on(
        client: &(impl tokio_postgres::GenericClient + Sync),
        row: NewPgExtensionCatalogue,
        installation_projection: bool,
        id: Uuid,
    ) -> Result<Uuid, PgExtensionCatalogueStoreError> {
        let validation_status = if installation_projection {
            "validated"
        } else {
            "pending"
        };
        let db_row = client
            .query_one(
                "INSERT INTO reborn_extension_catalogues
                    (id, tenant_id, user_id, agent_id, project_id,
                     name, description, version,
                     overview_doc, task_groups, child_component_ids, intent_index,
                     prior_knowledge_content, override_prompt_creation,
                     consumer_tags, intent_examples, source, dependency_registry,
                     validation_status)
                 VALUES ($19,$1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,
                         $18)
                 RETURNING id",
                &[
                    &row.tenant_id,
                    &row.user_id,
                    &row.agent_id,
                    &row.project_id,
                    &row.name,
                    &row.description,
                    &row.version,
                    &row.overview_doc,
                    &row.task_groups,
                    &row.child_component_ids,
                    &row.intent_index,
                    &row.prior_knowledge_content,
                    &row.override_prompt_creation,
                    &row.consumer_tags,
                    &row.intent_examples,
                    &row.source,
                    &row.dependency_registry,
                    &validation_status,
                    &id,
                ],
            )
            .await
            .map_err(map_pg)?;
        Ok(db_row.get(0))
    }

    /// Fetch a single extension_catalogue row by id + scope.
    pub(crate) async fn get(
        &self,
        tenant_id: &str,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
        id: Uuid,
    ) -> Result<Option<PgExtensionCatalogue>, PgExtensionCatalogueStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let q = format!(
            "SELECT {EXTENSION_CATALOGUE_SELECT} FROM reborn_extension_catalogues
             WHERE id = $1
               AND tenant_id = $2 AND user_id = $3
               AND agent_id  = $4 AND project_id = $5"
        );
        let row = client
            .query_opt(&q, &[&id, &tenant_id, &user_id, &agent_id, &project_id])
            .await
            .map_err(map_pg)?;
        row.as_ref().map(decode_extension_catalogue_row).transpose()
    }

    /// Fetch a single extension_catalogue row by name + scope.
    pub(crate) async fn get_by_name(
        &self,
        tenant_id: &str,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
        name: &str,
    ) -> Result<Option<PgExtensionCatalogue>, PgExtensionCatalogueStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let q = format!(
            "SELECT {EXTENSION_CATALOGUE_SELECT} FROM reborn_extension_catalogues
             WHERE name = $1
               AND tenant_id = $2 AND user_id = $3
               AND agent_id  = $4 AND project_id = $5
             LIMIT 1"
        );
        let row = client
            .query_opt(&q, &[&name, &tenant_id, &user_id, &agent_id, &project_id])
            .await
            .map_err(map_pg)?;
        row.as_ref().map(decode_extension_catalogue_row).transpose()
    }

    /// List all extension_catalogue rows for the scope (admin / validation-queue
    /// path).
    pub(crate) async fn list_all(
        &self,
        tenant_id: &str,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
    ) -> Result<Vec<PgExtensionCatalogue>, PgExtensionCatalogueStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let q = format!(
            "SELECT {EXTENSION_CATALOGUE_SELECT} FROM reborn_extension_catalogues
             WHERE tenant_id = $1 AND user_id = $2
               AND agent_id  = $3 AND project_id = $4
             ORDER BY prompt_uid ASC, id ASC"
        );
        let rows = client
            .query(&q, &[&tenant_id, &user_id, &agent_id, &project_id])
            .await
            .map_err(map_pg)?;
        rows.iter().map(decode_extension_catalogue_row).collect()
    }

    /// List deliverable extension_catalogue rows for a consumer (§3.9 SEC-01
    /// filter).
    pub(crate) async fn fetch_validated(
        &self,
        tenant_id: &str,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
    ) -> Result<Vec<PgExtensionCatalogue>, PgExtensionCatalogueStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let q = format!(
            "SELECT {EXTENSION_CATALOGUE_SELECT} FROM reborn_extension_catalogues
             WHERE tenant_id = $1 AND user_id = $2
               AND agent_id  = $3 AND project_id = $4
               AND validation_status = 'validated'
               AND NOT ($5 = ANY(consumer_tags))
             ORDER BY prompt_uid ASC, id ASC"
        );
        let rows = client
            .query(
                &q,
                &[
                    &tenant_id,
                    &user_id,
                    &agent_id,
                    &project_id,
                    &VALIDATOR_CONSUMER_TAG,
                ],
            )
            .await
            .map_err(map_pg)?;
        rows.iter().map(decode_extension_catalogue_row).collect()
    }

    /// Update the post-validation `validation_status` gate on an
    /// extension_catalogue row (the gate that STAYS on the component table —
    /// §0.18). The queue-tracking columns live on `reborn_validation_queue`,
    /// not here.
    pub(crate) async fn update_validation_status(
        &self,
        tenant_id: &str,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
        id: Uuid,
        validation_status: &str,
    ) -> Result<(), PgExtensionCatalogueStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        client
            .query_opt(
                "UPDATE reborn_extension_catalogues
                 SET validation_status = $1
                 WHERE id = $2
                   AND tenant_id = $3 AND user_id = $4
                   AND agent_id  = $5 AND project_id = $6",
                &[
                    &validation_status,
                    &id,
                    &tenant_id,
                    &user_id,
                    &agent_id,
                    &project_id,
                ],
            )
            .await
            .map_err(map_pg)?;
        Ok(())
    }

    /// Remove the `05:validator` consumer tag from an extension_catalogue row.
    ///
    /// Called at graduation (Phase N) once a component passes Q2 review: the
    /// row transitions from "hidden while under validation" to "deliverable to
    /// consumers" (SEC-01 delivery filter — §3.9).
    pub(crate) async fn pop_validator_tag(
        &self,
        tenant_id: &str,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
        id: Uuid,
    ) -> Result<(), PgExtensionCatalogueStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        client
            .query_opt(
                "UPDATE reborn_extension_catalogues
                 SET consumer_tags = array_remove(consumer_tags, $1)
                 WHERE id = $2
                   AND tenant_id = $3 AND user_id = $4
                   AND agent_id  = $5 AND project_id = $6",
                &[
                    &VALIDATOR_CONSUMER_TAG,
                    &id,
                    &tenant_id,
                    &user_id,
                    &agent_id,
                    &project_id,
                ],
            )
            .await
            .map_err(map_pg)?;
        Ok(())
    }

    /// Append `child_ids` to the catalogue row's `child_component_ids`
    /// (idempotent — concatenated then de-duplicated with a stable order).
    /// Used by the Phase C.2 builtin-host seed to register the minted
    /// `host.*` component ids on the `builtin-host` catalogue row as slices
    /// 2–12 insert them.
    pub(crate) async fn append_child_component_ids(
        &self,
        tenant_id: &str,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
        id: Uuid,
        child_ids: &[Uuid],
    ) -> Result<(), PgExtensionCatalogueStoreError> {
        if child_ids.is_empty() {
            return Ok(());
        }
        let client = self.pool.get().await.map_err(map_pool)?;
        client
            .query_opt(
                "UPDATE reborn_extension_catalogues
                 SET child_component_ids = COALESCE(
                     (SELECT array_agg(DISTINCT x ORDER BY x)
                      FROM unnest(
                          COALESCE(child_component_ids, ARRAY[]::uuid[]) || $1::uuid[]
                      ) AS t(x)),
                     ARRAY[]::uuid[])
                 WHERE id = $2
                   AND tenant_id = $3 AND user_id = $4
                   AND agent_id  = $5 AND project_id = $6",
                &[
                    &child_ids,
                    &id,
                    &tenant_id,
                    &user_id,
                    &agent_id,
                    &project_id,
                ],
            )
            .await
            .map_err(map_pg)?;
        Ok(())
    }
}

/// Phase-K-ready queue surface (§0.23.5). The whole module is gated to the
/// `postgres` feature, so [`ValidationQueueStore`] is in scope here.
impl PgExtensionCatalogueStore {
    /// Complete immutable authoring path. Caller retains the original request ID
    /// and full revision bytes; constructor fields are independently compared by
    /// the DB binding verifier before either row or subject may commit.
    pub(crate) async fn create_and_submit_review(
        &self,
        row: NewPgExtensionCatalogue,
        draft: &brassclaw_skills::review_submission_store::ReviewSubmissionDraft,
        queue_store: &ValidationQueueStore,
        io: &crate::pg_review_submission_io::SubmissionIo,
    ) -> Result<
        brassclaw_skills::review_submission_store::RetainedReviewSubmission,
        PgExtensionCatalogueStoreError,
    > {
        let scope = ComponentScope {
            tenant_id: row.tenant_id.clone(),
            user_id: row.user_id.clone(),
            agent_id: row.agent_id.clone(),
            project_id: row.project_id.clone(),
        };
        let id = draft.candidate().uuid;
        if draft.candidate().class_code != 23 || draft.candidate().version != 1 {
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
        Self::insert_on(&*tx, row, false, id).await?;
        queue_store
            .submit_in_transaction(&tx, &scope, id, 23, None)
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
            Ok::<_, PgExtensionCatalogueStoreError>(None)
        } else {
            client.recycle_after_commit();
            Ok(Some((subject, true)))
        }
        }).await.map_err(|_| PgExtensionCatalogueStoreError::Db { reason: "original queue authoring deadline; outcome unresolved".into() })??;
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
                                PgExtensionCatalogueStoreError::Db {
                        reason:
                            "original queue COMMIT unresolved; retain original request for readback"
                                .into(),
                    }
                            })?;
                    original.commit().await.map_err(map_pg)?;
                    readback.recycle_after_commit();
                    Ok::<_, PgExtensionCatalogueStoreError>(saved)
                })
                .await
                .map_err(|_| PgExtensionCatalogueStoreError::Db {
                    reason: "original queue readback deadline; outcome unresolved".into(),
                })??,
                true,
            ),
        };
        if created {
            #[cfg(feature = "skills-db")]
            queue_store.fire_q1_kick_if_wired(&scope, id, 23);
        }
        Ok(subject)
    }
    /// Insert a new extension_catalogue row and submit it to the Q1 validation
    /// queue (state 1) in one transaction. This is the legacy constructor-only
    /// save surface for WebUI manual authoring and Sempai auto-creation (§0.23.6).
    /// Returns the new component UUID.
    ///
    /// `proposed_payload` is `None` (new-component submission per §0.23.5).
    /// The upgrade-copy path for a validated row is separate Phase K/N work.
    /// This queue entry remains visibly unresolved and cannot acknowledge an
    /// immutable v3 review submission or approval. Complete review callers use
    /// [`Self::create_and_submit_review`] with original bytes.
    pub(crate) async fn create_and_submit(
        &self,
        row: NewPgExtensionCatalogue,
        queue_store: &ValidationQueueStore,
    ) -> Result<Uuid, PgExtensionCatalogueStoreError> {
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
            .map_err(|e| PgExtensionCatalogueStoreError::Queue {
                reason: e.to_string(),
            })?;
        let id = Self::insert_on(&*transaction, row, false, id).await?;
        queue_store
            .submit_in_transaction(&transaction, &scope, id, 23, None)
            .await
            .map_err(|e| PgExtensionCatalogueStoreError::Queue {
                reason: e.to_string(),
            })?;
        transaction.commit().await.map_err(map_pg)?;
        Ok(id)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// `EXTENSION_CATALOGUE_SELECT` must list exactly the 29
    /// `reborn_extension_catalogues` columns in the order
    /// [`decode_extension_catalogue_row`] reads them. A mismatch
    /// (missing/extra/reordered column) would silently mis-decode every row —
    /// this test pins the contract without needing a live Postgres pool.
    #[test]
    fn extension_catalogue_select_round_trips_columns() {
        let cols: Vec<&str> = EXTENSION_CATALOGUE_SELECT
            .split(',')
            .map(|c| c.trim())
            .filter(|c| !c.is_empty())
            .collect();
        assert_eq!(
            cols.len(),
            29,
            "EXTENSION_CATALOGUE_SELECT must list 29 columns"
        );
        assert_eq!(cols[0], "id");
        assert_eq!(cols[8], "overview_doc");
        assert_eq!(cols[18], "validation_status");
        assert_eq!(cols[26], "dependency_registry");
        assert_eq!(cols[28], "updated_at");
    }

    /// Pin the stable validation-workflow tag literal.
    #[test]
    fn validator_consumer_tag_is_stable() {
        assert_eq!(VALIDATOR_CONSUMER_TAG, "05:validator");
    }

    // Native PostgreSQL tests apply the complete schema and fail on setup errors.

    mod pg {
        use super::*;
        use crate::validation_queue::{STATE_Q1_PENDING, ValidationQueueStore};
        use brassclaw_engine::memory::retrieval_source::ComponentScope;

        async fn pg_rig() -> crate::runtime::test_pg::native_pg::NativePostgres {
            crate::runtime::test_pg::native_pg::NativePostgres::start().await
        }

        fn test_scope() -> ComponentScope {
            ComponentScope {
                tenant_id: "t".into(),
                user_id: "u".into(),
                agent_id: "a".into(),
                project_id: "p".into(),
            }
        }

        /// Build a `NewPgExtensionCatalogue` for `scope` with a UUID-derived
        /// `name` (so parallel tests never hit `UNIQUE(scope, name)`) and the
        /// canonical new-row consumer tags `{02:orchestrator, 05:validator}`.
        /// Includes one task group + one child component id, the catalogue
        /// shape required for Q1 validation (Phase C / COMP-04).
        fn new_row(scope: &ComponentScope) -> NewPgExtensionCatalogue {
            let task_groups = serde_json::json!([
                {
                    "group_name": "file-management",
                    "summary": "Local file management recipes",
                    "recipe_ids": ["recipe-read-file", "recipe-write-file"]
                }
            ]);
            let child = Uuid::new_v4();
            NewPgExtensionCatalogue {
                tenant_id: scope.tenant_id.clone(),
                user_id: scope.user_id.clone(),
                agent_id: scope.agent_id.clone(),
                project_id: scope.project_id.clone(),
                name: format!("cat-{}", Uuid::new_v4()),
                description: "Catalogue covering local file management".into(),
                version: "1.0".into(),
                overview_doc:
                    "This catalogue covers local file management. Its Recipes handle these task groups..."
                        .into(),
                task_groups,
                child_component_ids: vec![child],
                intent_index: None,
                prior_knowledge_content: None,
                override_prompt_creation: false,
                consumer_tags: vec!["02:orchestrator".into(), "05:validator".into()],
                intent_examples: None,
                source: "authored".into(),
                dependency_registry: None,
            }
        }

        #[tokio::test]
        async fn extension_catalogue_lists_are_complete_scoped_and_keep_private_rows_out_of_delivery()
         {
            let rig = pg_rig().await;
            let scope = test_scope();
            let store = PgExtensionCatalogueStore::new(rig.pool.clone());
            // Cross the previous implementation's exact 1,000-row boundary.
            // Status labels here are retrieval fixtures, never Q1/approval evidence.
            let beyond_former_limit = 1_001_i32;
            let overview = "Übersicht\nresult = host.forbidden() is documentation";
            let groups =
                serde_json::json!([{"group_name":"reader", "description":"metadata only"}]);
            let client = rig.pool.get().await.unwrap();
            let rows = client.query("INSERT INTO reborn_extension_catalogues
                (tenant_id,user_id,agent_id,project_id,name,overview_doc,task_groups,consumer_tags,validation_status)
                SELECT $1,$2,$3,$4,'catalogue-'||n,$6,$7,ARRAY['02:orchestrator'],'validated'
                FROM generate_series(1,$5::integer) n ORDER BY n RETURNING id,prompt_uid",
                &[&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id,&beyond_former_limit,&overview,&groups])
                .await.unwrap();
            let mut deliverable: Vec<(i64, Uuid)> =
                rows.iter().map(|row| (row.get(1), row.get(0))).collect();
            // prompt_uid is a sequence default, not a UNIQUE constraint. An
            // imported row can tie it; stable UUID ordering must resolve that.
            let tied_uid = deliverable[0].0;
            let tied = client.query_one("INSERT INTO reborn_extension_catalogues
                (tenant_id,user_id,agent_id,project_id,name,overview_doc,task_groups,consumer_tags,validation_status,prompt_uid)
                VALUES($1,$2,$3,$4,'catalogue-tied',$5,$6,ARRAY['02:orchestrator'],'validated',$7)
                RETURNING id,prompt_uid",
                &[&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id,&overview,&groups,&tied_uid])
                .await.unwrap();
            deliverable.push((tied.get(1), tied.get(0)));
            deliverable.sort_unstable();
            drop(client);

            let mut pending_row = new_row(&scope);
            pending_row.consumer_tags = vec!["02:orchestrator".into()];
            let pending = store.insert(pending_row).await.unwrap();
            let private = store.insert(new_row(&scope)).await.unwrap();
            store
                .update_validation_status(
                    &scope.tenant_id,
                    &scope.user_id,
                    &scope.agent_id,
                    &scope.project_id,
                    private,
                    "validated",
                )
                .await
                .unwrap();
            // Each scope dimension is independently significant. A broader query
            // would leak one of these real persisted rows into the result.
            for field in ["tenant", "user", "agent", "project"] {
                let mut foreign = new_row(&scope);
                match field {
                    "tenant" => foreign.tenant_id.push_str("-other"),
                    "user" => foreign.user_id.push_str("-other"),
                    "agent" => foreign.agent_id.push_str("-other"),
                    "project" => foreign.project_id.push_str("-other"),
                    _ => unreachable!(),
                }
                foreign.consumer_tags = vec!["02:orchestrator".into()];
                let foreign_scope = ComponentScope {
                    tenant_id: foreign.tenant_id.clone(),
                    user_id: foreign.user_id.clone(),
                    agent_id: foreign.agent_id.clone(),
                    project_id: foreign.project_id.clone(),
                };
                let foreign_id = store.insert(foreign).await.unwrap();
                store
                    .update_validation_status(
                        &foreign_scope.tenant_id,
                        &foreign_scope.user_id,
                        &foreign_scope.agent_id,
                        &foreign_scope.project_id,
                        foreign_id,
                        "validated",
                    )
                    .await
                    .unwrap();
            }
            let all = store
                .list_all(
                    &scope.tenant_id,
                    &scope.user_id,
                    &scope.agent_id,
                    &scope.project_id,
                )
                .await
                .unwrap();
            let mut expected: Vec<Uuid> = deliverable.iter().map(|(_, id)| *id).collect();
            expected.extend([pending, private]);
            assert_eq!(all.iter().map(|row| row.id).collect::<Vec<_>>(), expected);
            assert!(
                all.windows(2)
                    .all(|pair| (pair[0].prompt_uid,pair[0].id) < (pair[1].prompt_uid,pair[1].id))
            );

            let public = store
                .fetch_validated(
                    &scope.tenant_id,
                    &scope.user_id,
                    &scope.agent_id,
                    &scope.project_id,
                )
                .await
                .unwrap();
            assert_eq!(
                public.iter().map(|row| row.id).collect::<Vec<_>>(),
                deliverable.iter().map(|(_, id)| *id).collect::<Vec<_>>()
            );
            assert_eq!(
                public.len(),
                usize::try_from(beyond_former_limit).unwrap() + 1
            );
            for row in public {
                assert_eq!(row.overview_doc, overview);
                assert_eq!(row.task_groups, groups);
                assert_eq!(row.validation_status, "validated");
                assert_eq!(row.consumer_tags, vec!["02:orchestrator".to_owned()]);
                assert_eq!(
                    (row.tenant_id, row.user_id, row.agent_id, row.project_id),
                    (
                        scope.tenant_id.clone(),
                        scope.user_id.clone(),
                        scope.agent_id.clone(),
                        scope.project_id.clone()
                    )
                );
            }
        }

        #[tokio::test]
        async fn extension_catalogue_store_round_trip() {
            let rig = pg_rig().await;
            let scope = test_scope();
            let store = PgExtensionCatalogueStore::new(rig.pool.clone());
            let row = new_row(&scope);
            let expected_name = row.name.clone();
            let expected_overview = row.overview_doc.clone();
            let expected_child = row.child_component_ids[0];

            let id = store.insert(row).await.expect("insert");
            let fetched = store
                .get(
                    &scope.tenant_id,
                    &scope.user_id,
                    &scope.agent_id,
                    &scope.project_id,
                    id,
                )
                .await
                .expect("get")
                .expect("row present after insert");

            assert_eq!(fetched.id, id);
            assert_eq!(fetched.name, expected_name);
            assert_eq!(fetched.overview_doc, expected_overview);
            assert_eq!(fetched.class_code, 23);
            assert_eq!(fetched.version, "1.0");
            assert_eq!(fetched.validation_status, "pending");
            assert_eq!(fetched.source, "authored");
            assert!(!fetched.override_prompt_creation);
            assert_eq!(fetched.audit_failure_count, 0);
            assert!(fetched.prompt_uid > 0);
            assert!(
                fetched
                    .consumer_tags
                    .contains(&"02:orchestrator".to_string())
            );
            assert!(fetched.consumer_tags.contains(&"05:validator".to_string()));
            // Structured extras round-trip through JSONB / UUID[].
            assert_eq!(
                fetched.task_groups,
                serde_json::json!([
                    {
                        "group_name": "file-management",
                        "summary": "Local file management recipes",
                        "recipe_ids": ["recipe-read-file", "recipe-write-file"]
                    }
                ])
            );
            assert_eq!(fetched.child_component_ids, vec![expected_child]);
            assert!(fetched.intent_index.is_none());
        }

        #[tokio::test]
        async fn extension_catalogue_create_and_submit_enqueues() {
            let rig = pg_rig().await;
            let scope = test_scope();
            let store = PgExtensionCatalogueStore::new(rig.pool.clone());
            let queue = ValidationQueueStore::new(rig.pool.clone());

            // `create_and_submit` inserts the component AND enqueues a Q1 row.
            let id = store
                .create_and_submit(new_row(&scope), &queue)
                .await
                .expect("create_and_submit");

            // The component row exists at 'pending'.
            let fetched = store
                .get(
                    &scope.tenant_id,
                    &scope.user_id,
                    &scope.agent_id,
                    &scope.project_id,
                    id,
                )
                .await
                .expect("get")
                .expect("row present");
            assert_eq!(fetched.validation_status, "pending");

            // A reborn_validation_queue row exists for this component at
            // state 1 (Q1_pending) with component_class 23 (§0.23.5).
            let client = rig.pool.get().await.expect("pool client");
            let qrow = client
                .query_one(
                    "SELECT state, component_class FROM reborn_validation_queue
                     WHERE component_id = $1
                       AND tenant_id = $2 AND user_id = $3
                       AND agent_id  = $4 AND project_id = $5",
                    &[
                        &id,
                        &scope.tenant_id,
                        &scope.user_id,
                        &scope.agent_id,
                        &scope.project_id,
                    ],
                )
                .await
                .expect("queue row exists for the new extension_catalogue");
            let state: i16 = qrow.get(0);
            let class: i16 = qrow.get(1);
            assert_eq!(state, STATE_Q1_PENDING);
            assert_eq!(class, 23);
        }
    }
}
