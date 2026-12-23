//! Postgres-backed turn-state store.
//!
//! [`PgTurnStateStore`] implements all five turn-state traits:
//! - [`TurnStateStore`]
//! - [`TurnSpawnTreeStateStore`]
//! - [`TurnEventProjectionSource`]
//! - [`LoopCheckpointStore`]
//! - [`TurnRunTransitionPort`]
//!
//! # Strategy
//!
//! The implementation follows the same load-snapshot → delegate-to-InMemory →
//! CAS-write-back pattern as [`FilesystemTurnStateStore`].  The entire
//! [`TurnPersistenceSnapshot`] is stored as a single JSONB `payload` column in
//! `brassclaw_turns`, keyed by `(tenant_id, thread_id)`.  Mutations load the
//! snapshot, apply the change through a transient [`InMemoryTurnStateStore`],
//! then write the new snapshot back with an optimistic `version` CAS check.
//!
//! This keeps the complex in-memory state machine as the single source of
//! truth for turn transitions while Postgres provides durability,
//! multi-process visibility, and crash recovery.

use std::sync::Arc;

use async_trait::async_trait;
use brassclaw_host_api::{ThreadId, UserId};
use brassclaw_pg::PgPool;
use serde_json::Value;

use crate::{
    AllowAllTurnAdmissionLimitProvider, CancelRunRequest, CancelRunResponse, EventCursor,
    GetLoopCheckpointRequest, GetRunStateRequest, InMemoryTurnStateStore,
    InMemoryTurnStateStoreLimits, LoopCheckpointRecord, LoopCheckpointStore,
    PutLoopCheckpointRequest, ResumeTurnRequest, ResumeTurnResponse, RunProfileResolver,
    SpawnTreeReservation, SubmitChildRunRequest, SubmitTurnRequest, SubmitTurnResponse,
    TurnAdmissionLimitProvider, TurnAdmissionPolicy, TurnError, TurnEventPage,
    TurnEventProjectionSource, TurnPersistenceSnapshot, TurnRunId, TurnRunRecord, TurnRunState,
    TurnScope, TurnSpawnTreeStateStore, TurnStateStore,
    events::project_turn_events,
    run_profile::RunProfileResolutionRequest,
    runner::{
        ApplyValidatedLoopExitRequest, BlockRunRequest, CancelRunCompletionRequest,
        ClaimRunRequest, ClaimedTurnRun, CompleteRunRequest, FailRunRequest, HeartbeatRequest,
        RecordModelRouteSnapshotRequest, RecoverExpiredLeasesRequest, RecoverExpiredLeasesResponse,
        RelinquishRunRequest, TurnRunTransitionPort,
    },
};

#[path = "pg_private_work.rs"]
mod private_work_store;
pub use private_work_store::{
    PgPrivateClaimParticipant, PgPrivateClaimReservation, PgPrivateOriginalVerifier,
};

/// Maximum number of optimistic-CAS retries before surfacing `TurnError::Unavailable`.
const PG_CAS_RETRIES: usize = 12;

/// Trusted PostgreSQL metadata participant in the same admission transaction.
/// Implementations may bind existing canonical references, but must not admit
/// work, execute Tools, commit the transaction or acquire another connection.
/// An error rolls back the run, reservations, aliases and participating writes.
#[async_trait]
pub trait PgTurnAdmissionCommitParticipant: Send + Sync {
    async fn bind_admitted_run(
        &self,
        transaction: &tokio_postgres::Transaction<'_>,
        run: &TurnRunRecord,
    ) -> Result<(), TurnError>;
}

fn map_pg_pool(e: deadpool_postgres::PoolError) -> TurnError {
    TurnError::Unavailable {
        reason: e.to_string(),
    }
}

fn map_pg(e: tokio_postgres::Error) -> TurnError {
    // SQLSTATE identifies the failure without exposing SQL, parameters or
    // server DETAIL fields (which may contain operator data).
    let reason = match e.as_db_error() {
        Some(error) => format!(
            "turn-state database error (SQLSTATE {})",
            error.code().code()
        ),
        None => e.to_string(),
    };
    TurnError::Unavailable { reason }
}

fn map_json_ser(e: serde_json::Error) -> TurnError {
    TurnError::Unavailable {
        reason: format!("turn-state snapshot serialization failed: {e}"),
    }
}

fn map_json_de(e: serde_json::Error) -> TurnError {
    TurnError::Unavailable {
        reason: format!("turn-state snapshot deserialization failed: {e}"),
    }
}

// ---------------------------------------------------------------------------
// PgTurnStateStore
// ---------------------------------------------------------------------------

/// Postgres-backed turn-state store.
///
/// Stores the entire [`TurnPersistenceSnapshot`] as JSONB in
/// `brassclaw_turns (tenant_id, user_id, payload, version)`.
/// All turn-state mutations follow the load → apply → CAS-write pattern.
pub struct PgTurnStateStore {
    pool: Arc<PgPool>,
    tenant_id: String,
    limits: InMemoryTurnStateStoreLimits,
    admission_limit_provider: Arc<dyn TurnAdmissionLimitProvider>,
    admission_commit_participant: Option<Arc<dyn PgTurnAdmissionCommitParticipant>>,
    private_work_participant: std::sync::OnceLock<Arc<dyn PgPrivateClaimParticipant>>,
}

impl PgTurnStateStore {
    pub fn new(pool: Arc<PgPool>, tenant_id: impl Into<String>) -> Self {
        Self {
            pool,
            tenant_id: tenant_id.into(),
            limits: InMemoryTurnStateStoreLimits::default(),
            admission_limit_provider: Arc::new(AllowAllTurnAdmissionLimitProvider),
            admission_commit_participant: None,
            private_work_participant: std::sync::OnceLock::new(),
        }
    }

    pub fn with_limits(mut self, limits: InMemoryTurnStateStoreLimits) -> Self {
        self.limits = limits;
        self
    }

    /// Installation wiring supplies the transcript's existing-reference binder.
    /// New admissions participate; retries, heartbeats and old tasks never
    /// rebind a message or repeat an admission side effect.
    pub fn with_admission_commit_participant(
        mut self,
        participant: Arc<dyn PgTurnAdmissionCommitParticipant>,
    ) -> Self {
        self.admission_commit_participant = Some(participant);
        self
    }

    /// Read runs in one exact scope for host-owned interaction projections.
    /// Unauthorized/missing scopes yield no records. This reads only the
    /// requested thread snapshot, never the entire tenant's run history.
    pub async fn interaction_snapshot(
        &self,
        scope: &TurnScope,
    ) -> Result<TurnPersistenceSnapshot, TurnError> {
        if scope.tenant_id.as_str() != self.tenant_id {
            return Ok(TurnPersistenceSnapshot::default());
        }
        let (mut snapshot, _) = self.read_snapshot(&scope.thread_id).await?;
        snapshot.runs.retain(|run| run.scope == *scope);
        snapshot.turns.retain(|turn| turn.scope == *scope);
        let visible: std::collections::HashSet<_> =
            snapshot.runs.iter().map(|run| run.run_id).collect();
        snapshot.checkpoints.retain(|checkpoint| {
            visible.contains(&checkpoint.run_id)
                && checkpoint
                    .scope
                    .as_ref()
                    .is_none_or(|stored| stored == scope)
        });
        Ok(TurnPersistenceSnapshot {
            turns: snapshot.turns,
            runs: snapshot.runs,
            checkpoints: snapshot.checkpoints,
            ..TurnPersistenceSnapshot::default()
        })
    }

    pub fn with_admission_limit_provider(
        mut self,
        provider: Arc<dyn TurnAdmissionLimitProvider>,
    ) -> Self {
        self.admission_limit_provider = provider;
        self
    }

    // ------------------------------------------------------------------
    // Snapshot persistence
    // ------------------------------------------------------------------

    /// Load the snapshot and its `version` counter for the given `thread_id`.
    ///
    /// The snapshot is keyed by `(tenant_id, thread_id)` — one snapshot row
    /// per thread, matching the structural isolation that
    /// `FilesystemTurnStateStore` provides via per-tenant `MountView`.
    ///
    /// Returns `(snapshot, version)`.  If no row exists, returns an empty
    /// snapshot with version 0.
    async fn read_snapshot(
        &self,
        thread_id: &ThreadId,
    ) -> Result<(TurnPersistenceSnapshot, i64), TurnError> {
        let client = self.pool.get().await.map_err(map_pg_pool)?;
        let row = client
            .query_opt(
                "SELECT payload, version FROM brassclaw_turns \
                 WHERE tenant_id = $1 AND status = 'snapshot' AND turn_id = \
                 COALESCE((SELECT snapshot_thread_id FROM brassclaw_turn_snapshot_threads \
                           WHERE tenant_id = $1 AND thread_id = $2), $2)",
                &[&self.tenant_id, &thread_id.as_str()],
            )
            .await
            .map_err(map_pg)?;
        match row {
            None => Ok((TurnPersistenceSnapshot::default(), 0)),
            Some(r) => {
                let payload: Value = r.get(0);
                let version: i64 = r.get(1);
                if version < 0 {
                    return Err(TurnError::Unavailable {
                        reason: "invalid turn-state snapshot version".into(),
                    });
                }
                let snapshot: TurnPersistenceSnapshot =
                    serde_json::from_value(payload).map_err(map_json_de)?;
                Ok((snapshot, version))
            }
        }
    }

    /// Write the snapshot back using an optimistic version check.
    ///
    /// Returns `Ok(true)` if the write landed, `Ok(false)` on version mismatch.
    async fn write_snapshot(
        &self,
        thread_id: &ThreadId,
        snapshot: &TurnPersistenceSnapshot,
        expected_version: i64,
        newly_admitted: &[&TurnRunRecord],
    ) -> Result<bool, TurnError> {
        let next_version =
            expected_version
                .checked_add(1)
                .ok_or_else(|| TurnError::Unavailable {
                    reason: "turn-state snapshot version exhausted".into(),
                })?;
        let payload = serde_json::to_value(snapshot).map_err(map_json_ser)?;
        // Snapshot rows use the thread_id as both `id` (PK) and `turn_id`.
        // `run_id` is NULL for snapshot rows; `status` uses the 'snapshot' sentinel.
        // The unique index on (tenant_id, turn_id) drives the ON CONFLICT CAS.
        // A cancelled or unacknowledged mutation cannot return an in-flight
        // transaction to the pool. Only acknowledged idle boundaries recycle.
        let mut client = brassclaw_pg::transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(map_pg_pool)?,
        );
        let transaction = client.transaction().await.map_err(map_pg)?;
        let owner = transaction.query_opt(
            "SELECT snapshot_thread_id FROM brassclaw_turn_snapshot_threads WHERE tenant_id = $1 AND thread_id = $2",
            &[&self.tenant_id, &thread_id.as_str()],
        ).await.map_err(map_pg)?;
        let snapshot_thread_id = owner
            .map(|row| row.get::<_, String>(0))
            .unwrap_or_else(|| thread_id.as_str().to_owned());
        let rows = transaction
            .execute(
                "INSERT INTO brassclaw_turns \
                 (id, tenant_id, turn_id, status, payload, version) \
                 VALUES ($1, $2, $1, 'snapshot', $3, 1) \
                 ON CONFLICT (tenant_id, turn_id) DO UPDATE \
                 SET payload = excluded.payload, version = $4, updated_at = now() \
                 WHERE brassclaw_turns.version = $5",
                &[
                    &snapshot_thread_id,
                    &self.tenant_id,
                    &payload,
                    &next_version,
                    &expected_version,
                ],
            )
            .await
            .map_err(map_pg)?;
        if rows == 0 {
            transaction.rollback().await.map_err(map_pg)?;
            client.recycle_after_commit();
            return Ok(false);
        }
        let threads: Vec<String> = snapshot
            .runs
            .iter()
            .map(|run| run.scope.thread_id.as_str().to_owned())
            .chain(std::iter::once(snapshot_thread_id.clone()))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        // Validate every member in one query; heartbeat cost must not grow in
        // database round trips with the number of descendants.
        let occupied: bool = transaction.query_one(
            "SELECT EXISTS(SELECT 1 FROM brassclaw_turns WHERE tenant_id = $1 AND turn_id = ANY($2) AND turn_id <> $3 AND status = 'snapshot')",
            &[&self.tenant_id, &threads, &snapshot_thread_id],
        ).await.map_err(map_pg)?.get(0);
        if occupied {
            transaction.rollback().await.map_err(map_pg)?;
            client.recycle_after_commit();
            return Err(TurnError::Unavailable {
                reason: "child thread already owns an independent turn snapshot".to_owned(),
            });
        }
        transaction.execute(
            "INSERT INTO brassclaw_turn_snapshot_threads (tenant_id, thread_id, snapshot_thread_id) \
             SELECT $1, member, $3 FROM unnest($2::text[]) AS member ORDER BY member \
             ON CONFLICT (tenant_id, thread_id) DO NOTHING",
            &[&self.tenant_id, &threads, &snapshot_thread_id],
        ).await.map_err(map_pg)?;
        let conflict: bool = transaction.query_one(
            "SELECT EXISTS(SELECT 1 FROM brassclaw_turn_snapshot_threads WHERE tenant_id = $1 AND thread_id = ANY($2) AND snapshot_thread_id <> $3)",
            &[&self.tenant_id, &threads, &snapshot_thread_id],
        ).await.map_err(map_pg)?.get(0);
        if conflict {
            transaction.rollback().await.map_err(map_pg)?;
            client.recycle_after_commit();
            return Err(TurnError::Unavailable {
                reason: "thread belongs to a different turn snapshot".to_owned(),
            });
        }
        if let Some(participant) = &self.admission_commit_participant {
            for run in newly_admitted {
                if let Err(error) = participant.bind_admitted_run(&transaction, run).await {
                    transaction.rollback().await.map_err(map_pg)?;
                    client.recycle_after_commit();
                    return Err(error);
                }
            }
        }
        transaction.commit().await.map_err(map_pg)?;
        client.recycle_after_commit();
        Ok(true)
    }

    fn build_in_memory_store(
        &self,
        snapshot: TurnPersistenceSnapshot,
    ) -> Result<InMemoryTurnStateStore, TurnError> {
        InMemoryTurnStateStore::from_persistence_snapshot_with_admission_limit_provider(
            snapshot,
            self.limits,
            self.admission_limit_provider.clone(),
        )
    }

    // ------------------------------------------------------------------
    // CAS apply loop
    // ------------------------------------------------------------------

    /// Load-apply-CAS the snapshot keyed by `thread_id`.
    async fn apply<T, A, Fut>(&self, thread_id: &ThreadId, apply: A) -> Result<T, TurnError>
    where
        A: FnMut(InMemoryTurnStateStore) -> Fut,
        Fut: std::future::Future<Output = (Result<T, TurnError>, InMemoryTurnStateStore)>,
    {
        self.apply_inner(thread_id, false, apply).await
    }

    async fn apply_admission<T, A, Fut>(
        &self,
        thread_id: &ThreadId,
        apply: A,
    ) -> Result<T, TurnError>
    where
        A: FnMut(InMemoryTurnStateStore) -> Fut,
        Fut: std::future::Future<Output = (Result<T, TurnError>, InMemoryTurnStateStore)>,
    {
        self.apply_inner(thread_id, true, apply).await
    }

    async fn apply_inner<T, A, Fut>(
        &self,
        thread_id: &ThreadId,
        admission: bool,
        mut apply: A,
    ) -> Result<T, TurnError>
    where
        A: FnMut(InMemoryTurnStateStore) -> Fut,
        Fut: std::future::Future<Output = (Result<T, TurnError>, InMemoryTurnStateStore)>,
    {
        for _ in 0..PG_CAS_RETRIES {
            let (snapshot, version) = self.read_snapshot(thread_id).await?;
            let old_snapshot = snapshot.clone();
            let store = self.build_in_memory_store(snapshot)?;
            let (outcome, store) = apply(store).await;
            let new_snapshot = store.persistence_snapshot();
            if new_snapshot == old_snapshot {
                return outcome;
            }
            let newly_admitted =
                if admission && outcome.is_ok() && self.admission_commit_participant.is_some() {
                    let old_runs: std::collections::HashSet<_> =
                        old_snapshot.runs.iter().map(|run| run.run_id).collect();
                    new_snapshot
                        .runs
                        .iter()
                        .filter(|run| !old_runs.contains(&run.run_id))
                        .collect::<Vec<_>>()
                } else {
                    Vec::new()
                };
            match self
                .write_snapshot(thread_id, &new_snapshot, version, &newly_admitted)
                .await?
            {
                true => return outcome,
                false => continue,
            }
        }
        Err(TurnError::Unavailable {
            reason: "turn state Postgres CAS retries exhausted".to_string(),
        })
    }

    /// Return all snapshot `thread_id`s for this tenant, ordered by `updated_at DESC`.
    ///
    /// Used by whole-tenant scans in [`claim_next_run`] and
    /// [`recover_expired_leases`] when no `scope_filter` is provided.
    async fn list_snapshot_thread_ids(&self) -> Result<Vec<ThreadId>, TurnError> {
        let client = self.pool.get().await.map_err(map_pg_pool)?;
        let rows = client
            .query(
                "SELECT turn_id FROM brassclaw_turns \
                 WHERE tenant_id = $1 AND status = 'snapshot' \
                 ORDER BY updated_at DESC",
                &[&self.tenant_id],
            )
            .await
            .map_err(map_pg)?;
        Ok(rows
            .into_iter()
            .map(|r| {
                let s: String = r.get(0);
                ThreadId::from_trusted(s)
            })
            .collect())
    }

    /// Resolve the [`ThreadId`] of the snapshot that owns `run_id`.
    ///
    /// `TurnRunTransitionPort` methods only carry a `run_id`; the snapshot is
    /// keyed by `thread_id`. This helper scans snapshot rows whose `payload`
    /// contains a run record with the given `run_id` and returns the first
    /// matching `turn_id` (= `thread_id` for snapshot rows).
    ///
    /// Returns `TurnError::ScopeNotFound` if no snapshot contains this run.
    async fn find_thread_id_for_run(&self, run_id: TurnRunId) -> Result<ThreadId, TurnError> {
        let run_id_str = run_id.to_string();
        let client = self.pool.get().await.map_err(map_pg_pool)?;
        // The payload is a TurnPersistenceSnapshot; runs is an array of
        // TurnRunRecord objects each of which has a "run_id" field.
        // Use a serde_json::Value so tokio_postgres encodes the parameter as
        // jsonb (OID 3802) rather than text, which avoids "error serializing
        // parameter N" when the prepared statement resolves the type as jsonb.
        let needle: serde_json::Value = serde_json::json!([{"run_id": run_id_str}]);
        let row = client
            .query_opt(
                "SELECT turn_id FROM brassclaw_turns \
                 WHERE tenant_id = $1 AND status = 'snapshot' \
                   AND payload->'runs' @> $2",
                &[&self.tenant_id, &needle],
            )
            .await
            .map_err(map_pg)?;
        match row {
            Some(r) => {
                let thread_id_str: String = r.get(0);
                Ok(ThreadId::from_trusted(thread_id_str))
            }
            None => Err(TurnError::ScopeNotFound),
        }
    }

    /// Return a synthetic [`TurnPersistenceSnapshot`] containing ALL run
    /// records across every thread for this tenant.
    ///
    /// Used by the trigger poller's active-run lookup to determine which
    /// run IDs are currently non-terminal without iterating per thread.
    /// The query uses the existing JSONB `payload->'runs'` column and
    /// concatenates all run-record arrays in one pass.
    pub async fn all_active_runs_snapshot(&self) -> Result<TurnPersistenceSnapshot, TurnError> {
        let client = self.pool.get().await.map_err(map_pg_pool)?;
        let rows = client
            .query(
                "SELECT payload->'runs' FROM brassclaw_turns \
                 WHERE tenant_id = $1 AND status = 'snapshot' \
                   AND payload->'runs' IS NOT NULL",
                &[&self.tenant_id],
            )
            .await
            .map_err(map_pg)?;

        let mut runs: Vec<TurnRunRecord> = Vec::new();
        for row in rows {
            let runs_value: Value = row.get(0);
            // Corruption must remain visible. Omitting a run here could make
            // a trigger treat unfinished work as absent and submit it again.
            let thread_runs =
                serde_json::from_value::<Vec<TurnRunRecord>>(runs_value).map_err(map_json_de)?;
            runs.extend(thread_runs);
        }
        Ok(TurnPersistenceSnapshot {
            runs,
            ..TurnPersistenceSnapshot::default()
        })
    }
}

// ---------------------------------------------------------------------------
// TurnStateStore
// ---------------------------------------------------------------------------

#[async_trait]
impl TurnStateStore for PgTurnStateStore {
    async fn submit_turn(
        &self,
        request: SubmitTurnRequest,
        admission_policy: &dyn TurnAdmissionPolicy,
        run_profile_resolver: &dyn RunProfileResolver,
    ) -> Result<SubmitTurnResponse, TurnError> {
        // Resolve profile outside the CAS loop so we don't hold the
        // lock-equivalent across potentially-slow resolver I/O.
        let profile_resolution = run_profile_resolver
            .resolve_run_profile(RunProfileResolutionRequest {
                requested_run_profile: request.requested_run_profile.clone(),
                ..RunProfileResolutionRequest::interactive_default()
            })
            .await;
        let pre_resolved = PreResolvedRunProfileResolver::new(profile_resolution);
        let thread_id = request.scope.thread_id.clone();
        self.apply_admission(&thread_id, |store| {
            let request = request.clone();
            let pre_resolved = pre_resolved.clone();
            async move {
                let outcome = store
                    .submit_turn(request, admission_policy, &pre_resolved)
                    .await;
                (outcome, store)
            }
        })
        .await
    }

    async fn resume_turn(
        &self,
        request: ResumeTurnRequest,
    ) -> Result<ResumeTurnResponse, TurnError> {
        let thread_id = request.scope.thread_id.clone();
        self.apply(&thread_id, |store| {
            let request = request.clone();
            async move {
                let outcome = store.resume_turn(request).await;
                (outcome, store)
            }
        })
        .await
    }

    async fn request_cancel(
        &self,
        request: CancelRunRequest,
    ) -> Result<CancelRunResponse, TurnError> {
        let thread_id = request.scope.thread_id.clone();
        self.apply(&thread_id, |store| {
            let request = request.clone();
            async move {
                let outcome = store.request_cancel(request).await;
                (outcome, store)
            }
        })
        .await
    }

    async fn request_cancel_tree(
        &self,
        request: CancelRunRequest,
    ) -> Result<Vec<(CancelRunRequest, CancelRunResponse)>, TurnError> {
        if request.scope.tenant_id.as_str() != self.tenant_id {
            return Err(TurnError::ScopeNotFound);
        }
        let thread_id = request.scope.thread_id.clone();
        self.apply(&thread_id, |store| {
            let request = request.clone();
            async move {
                let outcome = store.request_cancel_tree(request).await;
                (outcome, store)
            }
        })
        .await
    }

    async fn get_run_state(&self, request: GetRunStateRequest) -> Result<TurnRunState, TurnError> {
        let thread_id = request.scope.thread_id.clone();
        let (snapshot, _) = self.read_snapshot(&thread_id).await?;
        self.build_in_memory_store(snapshot)?
            .get_run_state(request)
            .await
    }
}

// ---------------------------------------------------------------------------
// TurnSpawnTreeStateStore
// ---------------------------------------------------------------------------

#[async_trait]
impl TurnSpawnTreeStateStore for PgTurnStateStore {
    async fn submit_child_turn(
        &self,
        request: SubmitChildRunRequest,
        admission_policy: &dyn TurnAdmissionPolicy,
        run_profile_resolver: &dyn RunProfileResolver,
    ) -> Result<SubmitTurnResponse, TurnError> {
        let profile_resolution = run_profile_resolver
            .resolve_run_profile(RunProfileResolutionRequest {
                requested_run_profile: request.requested_run_profile.clone(),
                ..RunProfileResolutionRequest::interactive_default()
            })
            .await;
        let pre_resolved = PreResolvedRunProfileResolver::new(profile_resolution);
        // The parent, descendant reservation and child commit in one aggregate.
        // Child thread lookups resolve its link after the same transaction commits.
        let thread_id = request.parent_scope.thread_id.clone();
        self.apply_admission(&thread_id, |store| {
            let request = request.clone();
            let pre_resolved = pre_resolved.clone();
            async move {
                let outcome = store
                    .submit_child_turn(request, admission_policy, &pre_resolved)
                    .await;
                (outcome, store)
            }
        })
        .await
    }

    async fn submit_claimed_child_turn(
        &self,
        request: SubmitChildRunRequest,
        parent: &crate::runner::ClaimedTurnRun,
        admission_policy: &dyn TurnAdmissionPolicy,
        run_profile_resolver: &dyn RunProfileResolver,
    ) -> Result<SubmitTurnResponse, TurnError> {
        let profile_resolution = run_profile_resolver
            .resolve_run_profile(RunProfileResolutionRequest {
                requested_run_profile: request.requested_run_profile.clone(),
                ..RunProfileResolutionRequest::interactive_default()
            })
            .await;
        let pre_resolved = PreResolvedRunProfileResolver::new(profile_resolution);
        // The parent, descendant reservation and child commit in one aggregate.
        // Child thread lookups resolve its link after the same transaction commits.
        let thread_id = request.parent_scope.thread_id.clone();
        self.apply_admission(&thread_id, |store| {
            let request = request.clone();
            let parent = parent.clone();
            let pre_resolved = pre_resolved.clone();
            async move {
                let outcome = store
                    .submit_claimed_child_turn(request, &parent, admission_policy, &pre_resolved)
                    .await;
                (outcome, store)
            }
        })
        .await
    }

    async fn children_of(
        &self,
        scope: &TurnScope,
        run_id: TurnRunId,
    ) -> Result<Vec<TurnRunRecord>, TurnError> {
        let (snapshot, _) = self.read_snapshot(&scope.thread_id).await?;
        Ok(project_children_of(&snapshot, scope, run_id))
    }

    async fn get_run_record(
        &self,
        scope: &TurnScope,
        run_id: TurnRunId,
    ) -> Result<Option<TurnRunRecord>, TurnError> {
        if scope.tenant_id.as_str() != self.tenant_id {
            return Ok(None);
        }
        let client = self.pool.get().await.map_err(map_pg_pool)?;
        read_run_record_from(&**client, scope, run_id).await
    }

    async fn reserve_tree_descendants(
        &self,
        scope: &TurnScope,
        root_run_id: TurnRunId,
        delta: u32,
        cap: u32,
    ) -> Result<SpawnTreeReservation, TurnError> {
        let thread_id = scope.thread_id.clone();
        let scope = scope.clone();
        self.apply(&thread_id, |store| {
            let scope = scope.clone();
            async move {
                let outcome = store
                    .reserve_tree_descendants(&scope, root_run_id, delta, cap)
                    .await;
                (outcome, store)
            }
        })
        .await
    }

    async fn release_tree_descendants(
        &self,
        scope: &TurnScope,
        root_run_id: TurnRunId,
        delta: u32,
    ) -> Result<(), TurnError> {
        let thread_id = scope.thread_id.clone();
        let scope = scope.clone();
        self.apply(&thread_id, |store| {
            let scope = scope.clone();
            async move {
                let outcome = store
                    .release_tree_descendants(&scope, root_run_id, delta)
                    .await;
                (outcome, store)
            }
        })
        .await
    }

    async fn release_claimed_child_reservation(
        &self,
        scope: &TurnScope,
        child: TurnRunId,
    ) -> Result<(), TurnError> {
        let thread = scope.thread_id.clone();
        let scope = scope.clone();
        self.apply(&thread, |store| {
            let scope = scope.clone();
            async move {
                let outcome = store.release_claimed_child_reservation(&scope, child).await;
                (outcome, store)
            }
        })
        .await
    }
}

// ---------------------------------------------------------------------------
// TurnEventProjectionSource
// ---------------------------------------------------------------------------

#[async_trait]
impl TurnEventProjectionSource for PgTurnStateStore {
    async fn read_turn_events_after(
        &self,
        scope: &TurnScope,
        owner_user_id: Option<&UserId>,
        after: Option<EventCursor>,
        limit: usize,
    ) -> Result<TurnEventPage, TurnError> {
        let (snapshot, _) = self.read_snapshot(&scope.thread_id).await?;
        Ok(project_turn_events(
            &snapshot.events,
            scope,
            owner_user_id,
            after,
            limit,
            snapshot.event_retention_floor,
        ))
    }
}

// ---------------------------------------------------------------------------
// LoopCheckpointStore (snapshot-based)
// ---------------------------------------------------------------------------

#[async_trait]
impl LoopCheckpointStore for PgTurnStateStore {
    async fn put_loop_checkpoint(
        &self,
        request: PutLoopCheckpointRequest,
    ) -> Result<LoopCheckpointRecord, TurnError> {
        let thread_id = request.scope.thread_id.clone();
        self.apply(&thread_id, |store| {
            let request = request.clone();
            async move {
                let outcome = store.put_loop_checkpoint(request).await;
                (outcome, store)
            }
        })
        .await
    }

    async fn get_loop_checkpoint(
        &self,
        request: GetLoopCheckpointRequest,
    ) -> Result<Option<LoopCheckpointRecord>, TurnError> {
        let thread_id = request.scope.thread_id.clone();
        let (snapshot, _) = self.read_snapshot(&thread_id).await?;
        self.build_in_memory_store(snapshot)?
            .get_loop_checkpoint(request)
            .await
    }
}

// ---------------------------------------------------------------------------
// TurnRunTransitionPort
// ---------------------------------------------------------------------------

#[async_trait]
impl TurnRunTransitionPort for PgTurnStateStore {
    fn bind_private_work_participant(
        &self,
        participant: Arc<dyn PgPrivateClaimParticipant>,
    ) -> Result<(), TurnError> {
        self.private_work_participant
            .set(participant)
            .map_err(|_| TurnError::Unavailable {
                reason: "private Work claim participant is already bound".into(),
            })
    }
    async fn claim_next_work(
        &self,
        request: ClaimRunRequest,
    ) -> Result<Option<crate::private_work::ClaimedWork>, TurnError> {
        if request.scope_filter.is_some() {
            return self.claim_next_run(request).await.map(|claim| {
                claim.map(|claim| crate::private_work::ClaimedWork::Chat(Box::new(claim)))
            });
        }
        let candidates = {
            let client = self.pool.get().await.map_err(map_pg_pool)?;
            client.query("SELECT kind,snapshot_thread,scope FROM (
                SELECT 1 AS kind,NULL::text AS snapshot_thread,NULL::jsonb AS scope,
                    ready_at AS queued_at,execution_run_id AS execution_id
                FROM brassclaw_turns WHERE tenant_id=$1 AND record_kind='private_work' AND status='ready'
                UNION ALL
                SELECT 0,s.turn_id,r->'scope',(r->>'received_at')::timestamptz,(r->>'run_id')::uuid
                FROM brassclaw_turns s CROSS JOIN LATERAL jsonb_array_elements(s.payload->'runs')r
                WHERE s.tenant_id=$1 AND s.record_kind='legacy' AND s.status='snapshot'
                    AND r->>'status'='Queued'
            )c ORDER BY queued_at,execution_id",&[&self.tenant_id]).await.map_err(map_pg)?
        };
        for candidate in candidates {
            if candidate.get::<_, i32>(0) == 1 {
                let participant =
                    self.private_work_participant
                        .get()
                        .ok_or_else(|| TurnError::Unavailable {
                            reason: "private Work claim participant is not bound".into(),
                        })?;
                if let Some(claimed) = self
                    .claim_next_private_work(&request, participant.as_ref())
                    .await?
                {
                    return Ok(Some(crate::private_work::ClaimedWork::Private(Arc::new(
                        claimed,
                    ))));
                }
            } else {
                let thread = ThreadId::from_trusted(candidate.get::<_, String>(1));
                let scope: TurnScope =
                    serde_json::from_value(candidate.get(2)).map_err(map_json_de)?;
                let mut exact = request.clone();
                exact.scope_filter = Some(scope);
                let claimed = self
                    .apply(&thread, |store| {
                        let exact = exact.clone();
                        async move {
                            let result = store.claim_next_run(exact).await;
                            (result, store)
                        }
                    })
                    .await?;
                if let Some(claimed) = claimed {
                    return Ok(Some(crate::private_work::ClaimedWork::Chat(Box::new(
                        claimed,
                    ))));
                }
            }
        }
        Ok(None)
    }
    async fn heartbeat_work(
        &self,
        request: crate::private_work::WorkHeartbeatRequest,
    ) -> Result<crate::private_work::WorkHeartbeat, TurnError> {
        match request {
            crate::private_work::WorkHeartbeatRequest::Chat(request) => self
                .heartbeat(request)
                .await
                .map(|_| crate::private_work::WorkHeartbeat::Current),
            crate::private_work::WorkHeartbeatRequest::Private(claimed) => {
                self.heartbeat_private_work(&claimed).await
            }
        }
    }
    async fn fence_private_work(
        &self,
        claimed: &crate::private_work::ClaimedPrivateWork,
    ) -> Result<(), TurnError> {
        self.mark_private_work_unresolved(claimed).await
    }

    async fn claim_next_run(
        &self,
        request: ClaimRunRequest,
    ) -> Result<Option<ClaimedTurnRun>, TurnError> {
        // When a scope_filter is present, use its thread_id directly — the
        // caller knows which thread to look in.  When absent (whole-tenant
        // claim), iterate all snapshot rows for this tenant: load each one
        // into a transient InMemoryTurnStateStore and attempt claim_next_run;
        // stop at the first snapshot that yields a run.
        if let Some(scope) = &request.scope_filter {
            let thread_id = scope.thread_id.clone();
            return self
                .apply(&thread_id, |store| {
                    let request = request.clone();
                    async move {
                        let outcome = store.claim_next_run(request).await;
                        (outcome, store)
                    }
                })
                .await;
        }
        // Whole-tenant scan: load all snapshot thread_ids, try each.
        let thread_ids = self.list_snapshot_thread_ids().await?;
        for thread_id in thread_ids {
            let result = self
                .apply(&thread_id, |store| {
                    let request = request.clone();
                    async move {
                        let outcome = store.claim_next_run(request).await;
                        (outcome, store)
                    }
                })
                .await?;
            if result.is_some() {
                return Ok(result);
            }
        }
        Ok(None)
    }

    async fn heartbeat(&self, request: HeartbeatRequest) -> Result<EventCursor, TurnError> {
        let thread_id = self.find_thread_id_for_run(request.run_id).await?;
        self.apply(&thread_id, |store| {
            let request = request.clone();
            async move {
                let outcome = store.heartbeat(request).await;
                (outcome, store)
            }
        })
        .await
    }

    async fn recover_expired_leases(
        &self,
        request: RecoverExpiredLeasesRequest,
    ) -> Result<RecoverExpiredLeasesResponse, TurnError> {
        if request.scope_filter.is_none() {
            self.fence_expired_private_work().await?;
        }
        if let Some(scope) = &request.scope_filter {
            let thread_id = scope.thread_id.clone();
            return self
                .apply(&thread_id, |store| {
                    let request = request.clone();
                    async move {
                        let outcome = store.recover_expired_leases(request).await;
                        (outcome, store)
                    }
                })
                .await;
        }
        // Whole-tenant expiry sweep: apply to every snapshot.
        let thread_ids = self.list_snapshot_thread_ids().await?;
        let mut all_recovered = Vec::new();
        for thread_id in thread_ids {
            let response = self
                .apply(&thread_id, |store| {
                    let request = request.clone();
                    async move {
                        let outcome = store.recover_expired_leases(request).await;
                        (outcome, store)
                    }
                })
                .await?;
            all_recovered.extend(response.recovered);
        }
        Ok(RecoverExpiredLeasesResponse {
            recovered: all_recovered,
        })
    }

    async fn record_model_route_snapshot(
        &self,
        request: RecordModelRouteSnapshotRequest,
    ) -> Result<TurnRunState, TurnError> {
        let thread_id = self.find_thread_id_for_run(request.run_id).await?;
        self.apply(&thread_id, |store| {
            let request = request.clone();
            async move {
                let outcome = store.record_model_route_snapshot(request).await;
                (outcome, store)
            }
        })
        .await
    }

    async fn block_native_auth(
        &self,
        request: crate::runner::native_auth::BlockNativeAuthRequest,
    ) -> Result<TurnRunState, TurnError> {
        if request.scope.tenant_id.as_str() != self.tenant_id {
            return Err(TurnError::ScopeNotFound);
        }
        let thread_id = request.scope.thread_id.clone();
        self.apply(&thread_id, |store| {
            let request = request.clone();
            async move {
                let outcome = store.block_native_auth(request).await;
                (outcome, store)
            }
        })
        .await
    }

    async fn block_run(&self, request: BlockRunRequest) -> Result<TurnRunState, TurnError> {
        let thread_id = self.find_thread_id_for_run(request.run_id).await?;
        self.apply(&thread_id, |store| {
            let request = request.clone();
            async move {
                let outcome = store.block_run(request).await;
                (outcome, store)
            }
        })
        .await
    }

    async fn complete_run(&self, request: CompleteRunRequest) -> Result<TurnRunState, TurnError> {
        let thread_id = self.find_thread_id_for_run(request.run_id).await?;
        self.apply(&thread_id, |store| {
            let request = request.clone();
            async move {
                let outcome = store.complete_run(request).await;
                (outcome, store)
            }
        })
        .await
    }

    async fn cancel_run(
        &self,
        request: CancelRunCompletionRequest,
    ) -> Result<TurnRunState, TurnError> {
        let thread_id = self.find_thread_id_for_run(request.run_id).await?;
        self.apply(&thread_id, |store| {
            let request = request.clone();
            async move {
                let outcome = store.cancel_run(request).await;
                (outcome, store)
            }
        })
        .await
    }

    async fn fail_run(&self, request: FailRunRequest) -> Result<TurnRunState, TurnError> {
        let thread_id = self.find_thread_id_for_run(request.run_id).await?;
        self.apply(&thread_id, |store| {
            let request = request.clone();
            async move {
                let outcome = store.fail_run(request).await;
                (outcome, store)
            }
        })
        .await
    }

    async fn relinquish_run(
        &self,
        request: RelinquishRunRequest,
    ) -> Result<TurnRunState, TurnError> {
        let thread_id = self.find_thread_id_for_run(request.run_id).await?;
        self.apply(&thread_id, |store| {
            let request = request.clone();
            async move {
                let outcome = store.relinquish_run(request).await;
                (outcome, store)
            }
        })
        .await
    }

    async fn apply_validated_loop_exit(
        &self,
        request: ApplyValidatedLoopExitRequest,
    ) -> Result<TurnRunState, TurnError> {
        let thread_id = self.find_thread_id_for_run(request.run_id).await?;
        self.apply(&thread_id, |store| {
            let request = request.clone();
            async move {
                let outcome = store.apply_validated_loop_exit(request).await;
                (outcome, store)
            }
        })
        .await
    }
}

impl crate::store::TurnStateDriver for PgTurnStateStore {}

// ---------------------------------------------------------------------------
// Snapshot projection helpers (mirrors filesystem_store.rs)
// ---------------------------------------------------------------------------

fn project_children_of(
    snapshot: &TurnPersistenceSnapshot,
    scope: &TurnScope,
    run_id: TurnRunId,
) -> Vec<TurnRunRecord> {
    let Some(parent) = snapshot.runs.iter().find(|r| r.run_id == run_id) else {
        return Vec::new();
    };
    if parent.scope != *scope {
        return Vec::new();
    }
    let mut children: Vec<TurnRunRecord> = snapshot
        .runs
        .iter()
        .filter(|r| {
            r.parent_run_id == Some(run_id)
                && r.scope.tenant_id == scope.tenant_id
                && r.scope.agent_id == scope.agent_id
                && r.scope.project_id == scope.project_id
        })
        .cloned()
        .collect();
    children.sort_by_key(|r| r.received_at);
    children
}

// ---------------------------------------------------------------------------
// Pre-resolved run-profile resolver (mirrors filesystem_store.rs)
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct PreResolvedRunProfileResolver {
    result: Result<crate::ResolvedRunProfile, crate::RunProfileResolutionError>,
}

impl PreResolvedRunProfileResolver {
    fn new(result: Result<crate::ResolvedRunProfile, crate::RunProfileResolutionError>) -> Self {
        Self { result }
    }
}

#[async_trait]
impl RunProfileResolver for PreResolvedRunProfileResolver {
    async fn resolve_run_profile(
        &self,
        _request: crate::RunProfileResolutionRequest,
    ) -> Result<crate::ResolvedRunProfile, crate::RunProfileResolutionError> {
        self.result.clone()
    }
}

async fn read_run_record_from<C: tokio_postgres::GenericClient + Sync>(
    client: &C,
    scope: &TurnScope,
    run_id: TurnRunId,
) -> Result<Option<TurnRunRecord>, TurnError> {
    let rows = client
            .query(
                "SELECT run FROM brassclaw_turns AS snapshot \
                 CROSS JOIN LATERAL jsonb_array_elements(snapshot.payload->'runs') AS selected(run) \
                 WHERE snapshot.tenant_id = $1 AND snapshot.status = 'snapshot' \
                   AND snapshot.turn_id = \
                     COALESCE((SELECT snapshot_thread_id FROM brassclaw_turn_snapshot_threads \
                               WHERE tenant_id = $1 AND thread_id = $2), $2) \
                   AND run->>'run_id' = $3 LIMIT 2",
                &[&scope.tenant_id.as_str(), &scope.thread_id.as_str(), &run_id.to_string()],
            )
            .await
            .map_err(map_pg)?;
    if rows.len() > 1 {
        return Err(TurnError::Unavailable {
            reason: "turn-state snapshot contains duplicate run identities".to_string(),
        });
    }
    let Some(row) = rows.first() else {
        return Ok(None);
    };
    let record: TurnRunRecord =
        serde_json::from_value(row.get::<_, Value>(0)).map_err(map_json_de)?;
    Ok((record.run_id == run_id && record.scope == *scope).then_some(record))
}
impl PgTurnStateStore {
    /// Read the actual original Turn in a caller-owned coherent transaction.
    /// This grants no run/claim authority and cannot synthesize a closed Turn.
    pub async fn read_run_record_in_transaction(
        tx: &tokio_postgres::Transaction<'_>,
        scope: &TurnScope,
        run_id: TurnRunId,
    ) -> Result<Option<TurnRunRecord>, TurnError> {
        read_run_record_from(tx, scope, run_id).await
    }
}
