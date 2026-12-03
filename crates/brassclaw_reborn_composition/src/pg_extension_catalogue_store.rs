//! Canonical installation projections and complete original Catalogue authoring.
//!
//! Product authoring uses `queued_review_submission::create` and the bound
//! `create_and_submit_review` transaction. Constructor-only/unbound submissions
//! and raw status/tag approval mutation are intentionally retired.
//!
//! Full operator metadata belongs to `PgSettingsListingService` (`to_jsonb(t)`),
//! which preserves pending/private inspection. Public delivery belongs to Engine
//! `PostgresSource` and the existing Prefix sweep. Neither consumes a duplicate
//! 29-column typed projection here. All original SQL columns/revisions remain.
//!
//! Canonical seed callers retain their complete constructor, scoped UUID lookup
//! and incremental legacy child projection. Projection labels are not component
//! approval or task-time selection; actual immutable approval and shipped transfer
//! remain with their existing owners. The module uses `postgres`; the complete
//! immutable authoring interface additionally uses `skills-db`.
#![forbid(unsafe_code)]

use std::sync::Arc;

#[cfg(feature = "skills-db")]
use brassclaw_engine::memory::retrieval_source::ComponentScope;
use brassclaw_pg::PgPool;
use serde_json::Value;
use thiserror::Error;
use uuid::Uuid;

#[cfg(feature = "skills-db")]
use crate::validation_queue::ValidationQueueStore;

// ---------------------------------------------------------------------------
// Error
// ---------------------------------------------------------------------------

/// Errors raised by `reborn_extension_catalogues` store operations.
#[derive(Debug, Error)]
pub(crate) enum PgExtensionCatalogueStoreError {
    #[cfg(feature = "skills-db")]
    #[error(transparent)]
    OriginalReview(#[from] crate::validation_queue::ValidationQueueError),

    #[error("pool error: {reason}")]
    Pool { reason: String },
    #[error("database error: {reason}")]
    Db { reason: String },
    #[error("extension_catalogue not found: {id}")]
    NotFound { id: String },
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
    /// New authored rows remain pending/private until the existing qualified
    /// review and publication owners make them eligible for public delivery.
    pub(crate) consumer_tags: Vec<String>,
    pub(crate) intent_examples: Option<Value>,
    pub(crate) source: String,
    pub(crate) dependency_registry: Option<Value>,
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

    /// Existing exact-scope installation identity, without a second row DTO.
    /// Administrative full detail and private originals use their own readers.
    pub(crate) async fn find_id_by_name(
        &self,
        tenant_id: &str,
        user_id: &str,
        agent_id: &str,
        project_id: &str,
        name: &str,
    ) -> Result<Option<Uuid>, PgExtensionCatalogueStoreError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let row = client
            .query_opt(
                "SELECT id FROM reborn_extension_catalogues
             WHERE name=$1 AND tenant_id=$2 AND user_id=$3 AND agent_id=$4 AND project_id=$5",
                &[&name, &tenant_id, &user_id, &agent_id, &project_id],
            )
            .await
            .map_err(map_pg)?;
        row.map(|row| {
            let id: Uuid = row.try_get(0).map_err(map_pg)?;
            if id.is_nil() {
                return Err(PgExtensionCatalogueStoreError::Db {
                    reason: "catalogue identity is invalid".into(),
                });
            }
            Ok(id)
        })
        .transpose()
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
        let changed = client
            .execute(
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
        if changed != 1 {
            return Err(PgExtensionCatalogueStoreError::NotFound { id: id.to_string() });
        }
        Ok(())
    }
}

/// Original revision/submission/queue writer used by the existing authoring owner.
#[cfg(feature = "skills-db")]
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
        let write = io
            .run("queue_authoring_transaction", async {
                let mut client = crate::pg_transaction_client::TransactionClient::from_client(
                    self.pool.get().await.map_err(map_pool)?,
                );
                let tx = client
                    .build_transaction()
                    .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
                    .start()
                    .await
                    .map_err(map_pg)?;
                let (subject, created) = self
                    .create_and_submit_review_in_transaction(&tx, row, draft, queue_store)
                    .await?;
                if !created {
                    tx.commit().await.map_err(map_pg)?;
                    client.recycle_after_commit();
                    return Ok(Some((subject, false)));
                }
                io.note("queue_author_commit", "started");
                if tx.commit().await.is_err() {
                    io.note("queue_author_commit", "commit_acknowledgement_lost");
                    drop(client);
                    Ok::<_, PgExtensionCatalogueStoreError>(None)
                } else {
                    client.recycle_after_commit();
                    Ok(Some((subject, true)))
                }
            })
            .await
            .map_err(|_| PgExtensionCatalogueStoreError::Db {
                reason: "original queue authoring deadline; outcome unresolved".into(),
            })??;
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

    /// The production pending-authoring transaction body. The caller owns its
    /// transaction acknowledgement/custody and any post-commit wake. This never
    /// commits or starts work. The closed development qualifier may observe the
    /// same SQL guards in a rollback-only transaction without leaving ordinary
    /// review requests for the live reconciler.
    pub(crate) async fn create_and_submit_review_in_transaction(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        row: NewPgExtensionCatalogue,
        draft: &brassclaw_skills::review_submission_store::ReviewSubmissionDraft,
        queue_store: &ValidationQueueStore,
    ) -> Result<
        (
            brassclaw_skills::review_submission_store::RetainedReviewSubmission,
            bool,
        ),
        PgExtensionCatalogueStoreError,
    > {
        let id = draft.candidate().uuid;
        if draft.candidate().class_code != 23 || draft.candidate().version != 1 {
            return Err(
                crate::validation_queue::ValidationQueueError::InvalidPayload { component_id: id }
                    .into(),
            );
        }
        let scope = ComponentScope {
            tenant_id: row.tenant_id.clone(),
            user_id: row.user_id.clone(),
            agent_id: row.agent_id.clone(),
            project_id: row.project_id.clone(),
        };
        ValidationQueueStore::lock_queue_key(tx, &scope, id).await?;
        if let Some(original) =
            ValidationQueueStore::read_original_create(tx, draft, &scope).await?
        {
            return Ok((original, false));
        }
        Self::insert_on(tx, row, false, id).await?;
        queue_store
            .submit_in_transaction(tx, &scope, id, 23, None)
            .await?;
        let queue_id: Uuid = tx.query_one(
            "SELECT id FROM reborn_validation_queue WHERE tenant_id=$1 AND user_id=$2 AND agent_id=$3 AND project_id=$4 AND component_id=$5",
            &[&scope.tenant_id, &scope.user_id, &scope.agent_id, &scope.project_id, &id],
        ).await.map_err(map_pg)?.get(0);
        let subject = ValidationQueueStore::submit_original_in_transaction(
            tx,
            draft,
            &[(scope, id, queue_id)],
            &[queue_id],
            "create_queue",
        )
        .await?;
        Ok((subject, true))
    }
}

#[cfg(all(test, feature = "skills-db"))]
#[path = "catalogue_store_tests.rs"]
mod tests;
