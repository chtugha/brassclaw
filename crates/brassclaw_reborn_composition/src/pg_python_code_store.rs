//! Postgres-backed store for `reborn_python_code` (class 22 — Phase B / V052).
//!
//! Executable Python bodies for Tier-0 recipe orchestration. This is the
//! save/CRUD-side store (parallel to [`crate::pg_recipe_store::PgRecipeStore`]);
//! retrieval-side projection lives in
//! [`brassclaw_engine::memory::retrieval_source::PostgresSource`].
//!
//! # Delivery filter
//!
//! [`PgPythonCodeStore::fetch_validated`] only returns rows with
//! `validation_status = 'validated'`. Consumer tags remain routing metadata.
//!
//! # Scope
//!
//! All queries are scoped by `(tenant_id, user_id, agent_id, project_id)`.
//!
//! # Queue surface (§0.23.5)
//!
//! [`PgPythonCodeStore::create_and_submit`] inserts a new row then submits it
//! to `reborn_validation_queue` (state 1) via
//! [`crate::validation_queue::ValidationQueueStore::submit`] with
//! `proposed_payload = None` (new-component submission). This is the canonical
//! non-builtin save path — all non-builtin components must go through the queue.
//! `create_and_submit` is already wired in `sempai_proposal_sink.rs` (Phase K
//! gap resolved). WebUI manual authoring routes land in Phase K (§0.23.6).
//!
//! # Feature gate
//!
//! The CRUD surface compiles unconditionally (mirrors `pg_recipe_store`).
//! [`PgPythonCodeStore::create_and_submit`] requires the `postgres` feature
//! because it references [`crate::validation_queue::ValidationQueueStore`].

// Phase-B store — CRUD surface unused until the Phase-K save-path wiring
// lands (§0.23.6). Mirrors the `pg_recipe_store` allow(dead_code) pattern.
#![allow(dead_code)]
#![forbid(unsafe_code)]

use std::sync::Arc;

use brassclaw_engine::memory::retrieval_source::ComponentScope;
use brassclaw_pg::PgPool;
use serde_json::Value;
use thiserror::Error;
use uuid::Uuid;

use crate::validation_queue::ValidationQueueStore;

/// Hard cap on how many rows `list_all` / `fetch_validated` may return in a
/// single call. Guards against accidental full-table scans on large tenants.
const MAX_PYTHON_CODE_LIST_ROWS: i64 = 1_000;
/// Consumer tag that marks a component as being evaluated by the validator;
/// delivery filter excludes rows carrying this tag (SEC-01, §3.9).
const VALIDATOR_CONSUMER_TAG: &str = "05:validator";

// ---------------------------------------------------------------------------
// Error
// ---------------------------------------------------------------------------

/// Errors raised by `reborn_python_code` store operations.
#[derive(Debug, Error)]
pub(crate) enum PgPythonCodeStoreError {
    #[error(transparent)]
    OriginalReview(#[from] crate::validation_queue::ValidationQueueError),

    #[error("pool error: {reason}")]
    Pool { reason: String },
    #[error("database error: {reason}")]
    Db { reason: String },
    #[error("python_code not found: {id}")]
    NotFound { id: String },
    #[error("validation-queue submit failed: {reason}")]
    Queue { reason: String },
}

fn map_pool(e: deadpool_postgres::PoolError) -> PgPythonCodeStoreError {
    PgPythonCodeStoreError::Pool {
        reason: e.to_string(),
    }
}

fn map_pg(e: tokio_postgres::Error) -> PgPythonCodeStoreError {
    PgPythonCodeStoreError::Db {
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

/// A fully-decoded `reborn_python_code` row.
///
/// Column order matches [`PYTHON_CODE_SELECT`] / [`decode_python_code_row`].
/// `reborn_python_code` has 26 columns: the 5 scope fields, the 3 content
/// fields, the 2 solution-override columns, class/uid/tags/intent, the
/// post-validation `validation_status`, source + similarity/replaces/audit
/// columns, the dependency registry, the `includes` component-UUID list
/// (C.4.5.2 — machine form of `{{component_name}}` structural includes), and
/// created/updated timestamps. The five queue-tracking columns (`queue_code`,
/// `review_attempts`, `review_feedback`, `rejected_at`, `validation_errors`)
/// are NOT here — they are centralised on `reborn_validation_queue` (§0.18 /
/// V051).
#[derive(Debug, Clone)]
pub(crate) struct PgPythonCode {
    pub(crate) id: Uuid,
    pub(crate) tenant_id: String,
    pub(crate) user_id: String,
    pub(crate) agent_id: String,
    pub(crate) project_id: String,

    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) content: String,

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
    pub(crate) last_audit_at: Option<brassclaw_host_api::Timestamp>,
    pub(crate) audit_failure_count: i16,

    pub(crate) dependency_registry: Option<Value>,
    pub(crate) created_at: brassclaw_host_api::Timestamp,
    pub(crate) updated_at: brassclaw_host_api::Timestamp,
    /// C.4.5.2 — component UUIDs the composer inlines for `{{component_name}}`
    /// structural-include placeholders (machine form; mirrors recipe
    /// `StepEntry.include`). Stored as JSONB; decoded to `Vec<Uuid>`.
    pub(crate) includes: Vec<Uuid>,
}

/// Minimal data required to insert a new `reborn_python_code` row.
///
/// `class_code` (22), `prompt_uid` (sequence default), `validation_status`
/// (`'pending'`), `content_hash` (NULL), and the similarity/replaces/audit
/// columns (NULL/0) are set by DDL defaults — the caller does not supply them.
#[derive(Debug, Clone, serde::Serialize)]
pub(crate) struct NewPgPythonCode {
    pub(crate) tenant_id: String,
    pub(crate) user_id: String,
    pub(crate) agent_id: String,
    pub(crate) project_id: String,
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) content: String,
    pub(crate) prior_knowledge_content: Option<String>,
    pub(crate) override_prompt_creation: bool,
    /// Consumer tags — caller must include `05:validator` for new rows so the
    /// `validation_status` prevents delivery until the row graduates (§3.9).
    pub(crate) consumer_tags: Vec<String>,
    pub(crate) intent_examples: Option<Value>,
    pub(crate) source: String,
    pub(crate) dependency_registry: Option<Value>,
    /// C.4.5.2 — component UUIDs the composer inlines for `{{component_name}}`
    /// structural-include placeholders. Empty for leaf bodies (no includes).
    pub(crate) includes: Vec<Uuid>,
    /// SHA-256 hex digest of `content`. Set to `Some(checksum)` for
    /// `source='system'` rows that participate in the boot integrity check.
    /// `None` for user-authored rows and rows not covered by the check.
    /// Distinct from `content_hash` (which is used for similarity deduplication).
    pub(crate) content_checksum: Option<String>,
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

/// Canonical SELECT column list — order must match [`decode_python_code_row`].
const PYTHON_CODE_SELECT: &str = "
    id, tenant_id, user_id, agent_id, project_id,
    name, description, content,
    prior_knowledge_content, override_prompt_creation,
    class_code, prompt_uid, consumer_tags, intent_examples,
    validation_status, source, content_hash,
    similarity_parent_id, replaces_id, parent_version,
    last_audit_at, audit_failure_count,
    dependency_registry, created_at, updated_at, includes
";

fn decode_python_code_row(
    row: &tokio_postgres::Row,
) -> Result<PgPythonCode, PgPythonCodeStoreError> {
    Ok(PgPythonCode {
        id: row.get(0),
        tenant_id: row.get(1),
        user_id: row.get(2),
        agent_id: row.get(3),
        project_id: row.get(4),
        name: row.get(5),
        description: row.get(6),
        content: row.get(7),
        prior_knowledge_content: row.get(8),
        override_prompt_creation: row.get(9),
        class_code: row.get(10),
        prompt_uid: row.get(11),
        consumer_tags: row.get(12),
        intent_examples: row.get(13),
        validation_status: row.get(14),
        source: row.get(15),
        content_hash: row.get(16),
        similarity_parent_id: row.get(17),
        replaces_id: row.get(18),
        parent_version: row.get(19),
        last_audit_at: row
            .try_get::<_, Option<brassclaw_pg::timestamp::PgTimestamp>>(20)
            .map_err(map_pg)?
            .map(|at| at.0),
        audit_failure_count: row.get(21),
        dependency_registry: row.get(22),
        created_at: row
            .try_get::<_, brassclaw_pg::timestamp::PgTimestamp>(23)
            .map_err(map_pg)?
            .0,
        updated_at: row
            .try_get::<_, brassclaw_pg::timestamp::PgTimestamp>(24)
            .map_err(map_pg)?
            .0,
        includes: serde_json::from_value(row.get::<_, Value>(25)).map_err(|e| {
            PgPythonCodeStoreError::Db {
                reason: format!("includes JSONB malformed: {e}"),
            }
        })?,
    })
}

// ---------------------------------------------------------------------------
// PgPythonCodeStore
// ---------------------------------------------------------------------------

/// Postgres-backed store for `reborn_python_code` (class 22).
#[derive(Clone)]
pub(crate) struct PgPythonCodeStore {
    pool: Arc<PgPool>,
}

impl PgPythonCodeStore {
    pub(crate) fn new(pool: Arc<PgPool>) -> Self {
        Self { pool }
    }
}

impl PgPythonCodeStore {
    /// Insert a new python_code row. Returns the assigned UUID.
    ///
    /// `validation_status` defaults to `'pending'` (DDL); `class_code` defaults
    /// to 22; `prompt_uid` defaults to the sequence. The caller-controlled
    /// `consumer_tags` should include `05:validator` for new rows.
    pub(crate) async fn insert(
        &self,
        row: NewPgPythonCode,
    ) -> Result<Uuid, PgPythonCodeStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        Self::insert_on(&**client, row, false, Uuid::new_v4()).await
    }

    /// Installation-owned legacy projection only. This method does not issue
    /// v3 approval, register code or accept a request-carried bootstrap grant.
    pub(crate) async fn insert_installation_projection(
        &self,
        row: NewPgPythonCode,
    ) -> Result<Uuid, PgPythonCodeStoreError> {
        if row.source != "system" {
            return Err(PgPythonCodeStoreError::Db {
                reason: "installation projection requires system metadata".into(),
            });
        }
        let client = self.pool.get().await.map_err(map_pool)?;
        Self::insert_on(&**client, row, true, Uuid::new_v4()).await
    }

    async fn insert_on(
        client: &(impl tokio_postgres::GenericClient + Sync),
        row: NewPgPythonCode,
        installation_projection: bool,
        id: Uuid,
    ) -> Result<Uuid, PgPythonCodeStoreError> {
        let validation_status = if installation_projection {
            "validated"
        } else {
            "pending"
        };
        let includes_json =
            serde_json::to_value(&row.includes).map_err(|e| PgPythonCodeStoreError::Db {
                reason: format!("includes encode failed: {e}"),
            })?;
        let db_row = client
            .query_one(
                "INSERT INTO reborn_python_code
                    (id, tenant_id, user_id, agent_id, project_id,
                     name, description, content,
                     prior_knowledge_content, override_prompt_creation,
                     consumer_tags, intent_examples, source, dependency_registry,
                     validation_status,
                     includes, content_checksum)
                 VALUES ($17,$1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,
                         $16,
                         $14,$15)
                 RETURNING id",
                &[
                    &row.tenant_id,
                    &row.user_id,
                    &row.agent_id,
                    &row.project_id,
                    &row.name,
                    &row.description,
                    &row.content,
                    &row.prior_knowledge_content,
                    &row.override_prompt_creation,
                    &row.consumer_tags,
                    &row.intent_examples,
                    &row.source,
                    &row.dependency_registry,
                    &includes_json,
                    &row.content_checksum,
                    &validation_status,
                    &id,
                ],
            )
            .await
            .map_err(map_pg)?;
        Ok(db_row.get(0))
    }

    /// Fetch a single python_code row by id + scope.
    pub(crate) async fn get(
        &self,
        tenant_id: &str,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
        id: Uuid,
    ) -> Result<Option<PgPythonCode>, PgPythonCodeStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let q = format!(
            "SELECT {PYTHON_CODE_SELECT} FROM reborn_python_code
             WHERE id = $1
               AND tenant_id = $2 AND user_id = $3
               AND agent_id  = $4 AND project_id = $5"
        );
        let row = client
            .query_opt(&q, &[&id, &tenant_id, &user_id, &agent_id, &project_id])
            .await
            .map_err(map_pg)?;
        row.as_ref().map(decode_python_code_row).transpose()
    }

    /// Fetch a single python_code row by name + scope.
    pub(crate) async fn get_by_name(
        &self,
        tenant_id: &str,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
        name: &str,
    ) -> Result<Option<PgPythonCode>, PgPythonCodeStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let q = format!(
            "SELECT {PYTHON_CODE_SELECT} FROM reborn_python_code
             WHERE name = $1
               AND tenant_id = $2 AND user_id = $3
               AND agent_id  = $4 AND project_id = $5
             LIMIT 1"
        );
        let row = client
            .query_opt(&q, &[&name, &tenant_id, &user_id, &agent_id, &project_id])
            .await
            .map_err(map_pg)?;
        row.as_ref().map(decode_python_code_row).transpose()
    }

    /// List all python_code rows for the scope (admin / validation-queue path).
    pub(crate) async fn list_all(
        &self,
        tenant_id: &str,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
    ) -> Result<Vec<PgPythonCode>, PgPythonCodeStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let q = format!(
            "SELECT {PYTHON_CODE_SELECT} FROM reborn_python_code
             WHERE tenant_id = $1 AND user_id = $2
               AND agent_id  = $3 AND project_id = $4
             ORDER BY prompt_uid ASC
             LIMIT {MAX_PYTHON_CODE_LIST_ROWS}"
        );
        let rows = client
            .query(&q, &[&tenant_id, &user_id, &agent_id, &project_id])
            .await
            .map_err(map_pg)?;
        rows.iter().map(decode_python_code_row).collect()
    }

    /// List deliverable python_code rows for a consumer (§3.9 SEC-01 filter).
    pub(crate) async fn fetch_validated(
        &self,
        tenant_id: &str,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
    ) -> Result<Vec<PgPythonCode>, PgPythonCodeStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let q = format!(
            "SELECT {PYTHON_CODE_SELECT} FROM reborn_python_code
             WHERE tenant_id = $1 AND user_id = $2
               AND agent_id  = $3 AND project_id = $4
               AND validation_status = 'validated'
             ORDER BY prompt_uid ASC
             LIMIT {MAX_PYTHON_CODE_LIST_ROWS}"
        );
        let rows = client
            .query(&q, &[&tenant_id, &user_id, &agent_id, &project_id])
            .await
            .map_err(map_pg)?;
        rows.iter().map(decode_python_code_row).collect()
    }

    /// Update the post-validation `validation_status` gate on a python_code
    /// row (the gate that STAYS on the component table — §0.18). The
    /// queue-tracking columns live on `reborn_validation_queue`, not here.
    pub(crate) async fn update_validation_status(
        &self,
        tenant_id: &str,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
        id: Uuid,
        validation_status: &str,
    ) -> Result<(), PgPythonCodeStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        client
            .query_opt(
                "UPDATE reborn_python_code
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

    /// Remove the `05:validator` consumer tag from a python_code row.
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
    ) -> Result<(), PgPythonCodeStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        client
            .query_opt(
                "UPDATE reborn_python_code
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
}

/// Phase-K-ready queue surface (§0.23.5). The whole module is gated to the
/// `postgres` feature, so [`ValidationQueueStore`] is in scope here.
impl PgPythonCodeStore {
    /// Complete immutable queued authoring. An unbased first revision creates
    /// its row; an explicitly based standalone successor of an authored row
    /// queues the supported upgrade payload while preserving the validated live
    /// row. Shipped projections retain their installation/override owner. The original
    /// binding owner checks complete candidate/base projections before commit.
    /// Caller retains the original request ID and full revision bytes.
    pub(crate) async fn create_and_submit_review(
        &self,
        row: NewPgPythonCode,
        draft: &brassclaw_skills::review_submission_store::ReviewSubmissionDraft,
        queue_store: &ValidationQueueStore,
        io: &crate::pg_review_submission_io::SubmissionIo,
        #[cfg(feature = "skills-db")] source: Option<
            &crate::validator_inventory_review::SourceReviewPreparation,
        >,
    ) -> Result<
        brassclaw_skills::review_submission_store::RetainedReviewSubmission,
        PgPythonCodeStoreError,
    > {
        let scope = ComponentScope {
            tenant_id: row.tenant_id.clone(),
            user_id: row.user_id.clone(),
            agent_id: row.agent_id.clone(),
            project_id: row.project_id.clone(),
        };
        let id = draft.candidate().uuid;
        let upgrade = draft.base().is_some();
        if draft.candidate().class_code != 22
            || if upgrade {
                draft.is_function_review() || draft.candidate().version <= 1
            } else {
                draft.candidate().version != 1
            }
        {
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
        let payload = if upgrade {
            // These are the existing upgrade owner's writable fields. Every
            // other projected field and the exact immutable base are checked
            // by the original binding verifier, rather than silently ignored.
            Some(serde_json::json!({"name":row.name,"description":row.description,"content":row.content}))
        } else {
            Self::insert_on(&*tx, row, false, id).await?;
            None
        };
        queue_store
            .submit_in_transaction(&tx, &scope, id, 22, payload)
            .await?;
        if upgrade {
            // Queue before component before immutable revision-head locks,
            // matching the existing capture and graduation owners. Identical
            // original retries return above without testing today's live row.
            let live = tx.query_opt("SELECT validation_status FROM reborn_python_code WHERE id=$1 AND tenant_id=$2 AND user_id=$3 AND agent_id=$4 AND project_id=$5 AND class_code=22 AND source='authored' AND content_checksum IS NULL FOR UPDATE",
                &[&id,&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id]).await.map_err(map_pg)?;
            if live.map(|row| row.get::<_, String>(0)).as_deref() != Some("validated") {
                return Err(crate::validation_queue::ValidationQueueError::InvalidPayload { component_id: id }.into());
            }
        }
        let queue_id:Uuid=tx.query_one("SELECT id FROM reborn_validation_queue WHERE tenant_id=$1 AND user_id=$2 AND agent_id=$3 AND project_id=$4 AND component_id=$5",&[&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id,&id]).await.map_err(map_pg)?.get(0);
        let subject = ValidationQueueStore::submit_original_in_transaction(
            &tx,
            draft,
            &[(scope.clone(), id, queue_id)],
            &[queue_id],
            "create_queue",
        )
        .await?;
        #[cfg(feature = "skills-db")]
        if let Some(source) = source {
            source.retain(&tx, subject.id).await.map_err(|_| {
                PgPythonCodeStoreError::OriginalReview(
                    crate::validation_queue::ValidationQueueError::ReviewChanged {
                        component_id: id,
                    },
                )
            })?;
        }
        io.note("queue_author_commit", "started");
        if tx.commit().await.is_err() {
            io.note("queue_author_commit", "commit_acknowledgement_lost");
            drop(client);
            Ok::<_, PgPythonCodeStoreError>(None)
        } else {
            client.recycle_after_commit();
            Ok(Some((subject, true)))
        }
        }).await.map_err(|_| PgPythonCodeStoreError::Db { reason: "original queue authoring deadline; outcome unresolved".into() })??;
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
                                PgPythonCodeStoreError::Db {
                        reason:
                            "original queue COMMIT unresolved; retain original request for readback"
                                .into(),
                    }
                            })?;
                    #[cfg(feature = "skills-db")]
                    if let Some(source) = source {
                        source
                            .verify_original(&original, saved.id)
                            .await
                            .map_err(|_| {
                                PgPythonCodeStoreError::OriginalReview(
                                    crate::validation_queue::ValidationQueueError::ReviewChanged {
                                        component_id: id,
                                    },
                                )
                            })?;
                    }
                    original.commit().await.map_err(map_pg)?;
                    readback.recycle_after_commit();
                    Ok::<_, PgPythonCodeStoreError>(saved)
                })
                .await
                .map_err(|_| PgPythonCodeStoreError::Db {
                    reason: "original queue readback deadline; outcome unresolved".into(),
                })??,
                true,
            ),
        };
        #[cfg(feature = "skills-db")]
        if let Some(source) = source {
            source
                .complete(subject.id)
                .await
                .map_err(|_| PgPythonCodeStoreError::Db {
                    reason: "original queue committed; Source preparation remains unresolved"
                        .into(),
                })?;
        }
        if created {
            #[cfg(feature = "skills-db")]
            queue_store.fire_q1_kick_if_wired(&scope, id, 22);
        }
        Ok(subject)
    }
    /// Insert a new python_code row and submit it to the Q1 validation queue
    /// (state 1) in one transaction. This is the legacy constructor-only save
    /// surface for WebUI manual authoring and Sempai auto-creation (§0.23.6).
    /// Returns the new component UUID.
    ///
    /// `proposed_payload` is `None` (new-component submission per §0.23.5).
    /// This constructor does not capture original-bound upgrades. Its queue
    /// entry remains visibly unresolved and cannot acknowledge an
    /// immutable v3 review submission or approval. Complete review callers use
    /// [`Self::create_and_submit_review`] with original bytes and, for a
    /// supported standalone successor, an exact base and observed head.
    pub(crate) async fn create_and_submit(
        &self,
        row: NewPgPythonCode,
        queue_store: &ValidationQueueStore,
    ) -> Result<Uuid, PgPythonCodeStoreError> {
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
            .map_err(|e| PgPythonCodeStoreError::Queue {
                reason: e.to_string(),
            })?;
        let id = Self::insert_on(&*transaction, row, false, id).await?;
        queue_store
            .submit_in_transaction(&transaction, &scope, id, 22, None)
            .await
            .map_err(|e| PgPythonCodeStoreError::Queue {
                reason: e.to_string(),
            })?;
        transaction.commit().await.map_err(map_pg)?;
        // Wake original review discovery after commit — same path as
        // ValidationQueueStore::submit(). No-op when no bridge is wired.
        #[cfg(feature = "skills-db")]
        queue_store.fire_q1_kick_if_wired(&scope, id, 22);
        Ok(id)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// `PYTHON_CODE_SELECT` must list exactly the 26 `reborn_python_code`
    /// columns in the order [`decode_python_code_row`] reads them. A mismatch
    /// (missing/extra/reordered column) would silently mis-decode every row —
    /// this test pins the contract without needing a live Postgres pool.
    #[test]
    fn python_code_select_round_trips_columns() {
        let cols: Vec<&str> = PYTHON_CODE_SELECT
            .split(',')
            .map(|c| c.trim())
            .filter(|c| !c.is_empty())
            .collect();
        assert_eq!(cols.len(), 26, "PYTHON_CODE_SELECT must list 26 columns");
        assert_eq!(cols[0], "id");
        assert_eq!(cols[7], "content");
        assert_eq!(cols[14], "validation_status");
        assert_eq!(cols[22], "dependency_registry");
        assert_eq!(cols[24], "updated_at");
        assert_eq!(cols[25], "includes");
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

        /// Build a `NewPgPythonCode` for `scope` with a UUID-derived `name`
        /// (so parallel tests never hit `UNIQUE(scope, name)`) and the
        /// canonical new-row consumer tags `{02:orchestrator, 05:validator}`.
        fn new_row(scope: &ComponentScope) -> NewPgPythonCode {
            NewPgPythonCode {
                tenant_id: scope.tenant_id.clone(),
                user_id: scope.user_id.clone(),
                agent_id: scope.agent_id.clone(),
                project_id: scope.project_id.clone(),
                name: format!("py-leaf-{}", Uuid::new_v4()),
                description: "Reads a file via the host read_file action".into(),
                content:
                    "result = __execute_action__(\"read_file\", {\"path\": path})\nreturn result"
                        .into(),
                prior_knowledge_content: None,
                override_prompt_creation: false,
                consumer_tags: vec!["02:orchestrator".into(), "05:validator".into()],
                intent_examples: None,
                source: "authored".into(),
                dependency_registry: None,
                includes: vec![],
                content_checksum: None,
            }
        }

        #[tokio::test]
        async fn python_code_store_round_trip() {
            let rig = pg_rig().await;
            let scope = test_scope();
            let store = PgPythonCodeStore::new(rig.pool.clone());
            let mut row = new_row(&scope);
            // C.4.5.2 — `includes` (the machine form of `{{component_name}}`
            // structural includes) round-trips through the JSONB column.
            let expected_includes = vec![Uuid::new_v4(), Uuid::new_v4()];
            row.includes = expected_includes.clone();
            let expected_name = row.name.clone();
            let expected_content = row.content.clone();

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
            assert_eq!(fetched.content, expected_content);
            assert_eq!(fetched.includes, expected_includes);
            assert_eq!(fetched.class_code, 22);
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
        }

        #[tokio::test]
        async fn python_code_create_and_submit_enqueues() {
            let rig = pg_rig().await;
            let scope = test_scope();
            let store = PgPythonCodeStore::new(rig.pool.clone());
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
            // state 1 (Q1_pending) with component_class 22 (§0.23.5).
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
                .expect("queue row exists for the new python_code");
            let state: i16 = qrow.get(0);
            let class: i16 = qrow.get(1);
            assert_eq!(state, STATE_Q1_PENDING);
            assert_eq!(class, 22);
        }
    }
}
