//! Phase P Step 9 — Doc-sync event wiring.
//!
//! Bridges two change-event sources to the `doc-sync` Action:
//!
//! (a) **File-watcher** — a [`notify`] watcher on `docs/agents-v3/*.md`.
//!     On any `.md` file event, upserts a one-shot `TriggerRecord` named
//!     `doc-sync::file-change` so the trigger poller fires the prompt
//!     `"run doc-sync"` and the orchestrator routes it to the `doc-sync`
//!     Action (intent examples match).
//!
//! (b) **Postgres NOTIFY listener** — a dedicated, non-pooled
//!     `tokio_postgres` connection that issues `LISTEN reborn_docus_changed`
//!     (installed by V081). On each notification, upserts a one-shot
//!     TriggerRecord named `doc-sync::docus-change`.
//!
//! # Deduplication
//!
//! Each event type uses a **fixed, well-known ULID** as the `trigger_id`.
//! Since `PostgresTriggerRepository::upsert_trigger` conflicts on
//! `(tenant_id, trigger_id) DO UPDATE`, a second rapid fire resets
//! `next_run_at` to now but does not create a second row.  The trigger
//! poller fires it once (due to `CompleteAfterFirstFire`) and removes it.
//!
//! # Design rationale
//!
//! The simplest viable dispatch path avoids building a new Action executor.
//! The watcher writes a synthetic trigger; the existing trigger poller picks
//! it up within its poll interval (≤ 60 s); the prompt `"run doc-sync"`
//! matches the doc-sync Action's intent examples; the orchestrator routes it
//! without an LLM call.
#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use brassclaw_host_api::UserId;
use brassclaw_host_runtime::TriggerCreateHook;
use brassclaw_threads::ThreadScope;
use brassclaw_triggers::{
    TriggerCompletionPolicy, TriggerId, TriggerRecord, TriggerRepository, TriggerSchedule,
    TriggerSourceKind, TriggerState,
};
use notify::{Event, RecursiveMode, Watcher};
use secrecy::ExposeSecret;

#[path = "doc_sync_owner.rs"]
mod owner;
pub(crate) use owner::DocSyncOwner;

/// Stable event identity includes the complete creator scope. Two runtimes in
/// the same tenant must not overwrite each other's creator, agent or project.
fn trigger_id_for(scope: &ThreadScope, name: &str) -> Result<TriggerId, &'static str> {
    use sha2::{Digest, Sha256};
    let material = serde_json::to_vec(&(
        "brassclaw-doc-sync-trigger/1",
        scope.tenant_id.as_str(),
        scope.owner_user_id.as_ref().map(|user| user.as_str()),
        scope.agent_id.as_str(),
        scope.project_id.as_ref().map(|project| project.as_str()),
        name,
    ))
    .map_err(|_| "doc-sync trigger identity unavailable")?;
    let digest = Sha256::digest(material);
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&digest[..16]);
    let id = ulid::Ulid::from(u128::from_be_bytes(bytes));
    TriggerId::parse(&id.to_string()).map_err(|_| "doc-sync trigger identity invalid")
}

// ---------------------------------------------------------------------------
// DocSyncWatcher
// ---------------------------------------------------------------------------

/// Shared watcher context. Holds the trigger repository and the seeded scope
/// used to construct one-shot TriggerRecords.
pub(crate) struct DocSyncWatcher {
    trigger_repo: Arc<dyn TriggerRepository>,
    scope: ThreadScope,
    creator: UserId,
    create_hook: Arc<dyn TriggerCreateHook>,
}

impl DocSyncWatcher {
    pub(crate) fn new(
        trigger_repo: Arc<dyn TriggerRepository>,
        scope: ThreadScope,
        create_hook: Arc<dyn TriggerCreateHook>,
    ) -> Result<Self, &'static str> {
        let creator = UserId::new(
            scope
                .owner_user_id
                .as_ref()
                .ok_or("doc-sync creator unavailable")?
                .as_str(),
        )
        .map_err(|_| "doc-sync creator invalid")?;
        Ok(Self {
            trigger_repo,
            scope,
            creator,
            create_hook,
        })
    }

    /// Upsert a one-shot TriggerRecord for `doc-sync`.
    ///
    /// Uses a deterministic scope-and-event identity so rapid repeated calls
    /// in this exact creator scope coalesce to one row via
    /// `ON CONFLICT (tenant_id, trigger_id) DO UPDATE`.
    ///
    /// The trigger fires within at most one poll interval (≤ 60 s).
    async fn fire_doc_sync(&self, trigger_name: &str) {
        let Some(now) = crate::clock::observe() else {
            tracing::debug!("doc-sync observation unavailable; trigger not written");
            return;
        };
        let schedule = match TriggerSchedule::cron("* * * * *") {
            Ok(s) => s,
            Err(e) => {
                tracing::debug!(
                    trigger_name,
                    error = %e,
                    "doc-sync watcher: failed to build cron schedule (non-fatal)"
                );
                return;
            }
        };
        let trigger_id = match trigger_id_for(&self.scope, trigger_name) {
            Ok(id) => id,
            Err(reason) => {
                tracing::debug!(trigger_name, reason, "doc-sync trigger identity refused");
                return;
            }
        };
        let record = TriggerRecord {
            trigger_id,
            tenant_id: self.scope.tenant_id.clone(),
            creator_user_id: self.creator.clone(),
            agent_id: Some(self.scope.agent_id.clone()),
            project_id: self.scope.project_id.clone(),
            name: trigger_name.to_string(),
            source: TriggerSourceKind::Schedule,
            schedule,
            completion_policy: TriggerCompletionPolicy::CompleteAfterFirstFire,
            prompt: "run doc-sync".to_string(),
            state: TriggerState::Scheduled,
            next_run_at: now,
            last_run_at: None,
            last_fired_slot: None,
            last_status: None,
            active_fire_slot: None,
            active_run_ref: None,
            created_at: now,
        };
        // Reuse ordinary trigger creator pairing before persistence. A missing
        // or rejected creator must not leave an unexecutable due record.
        if self
            .create_hook
            .after_trigger_persisted(&record)
            .await
            .is_err()
        {
            tracing::debug!(trigger_name, "doc-sync watcher: creator pairing refused");
            return;
        }
        if let Err(e) = self.trigger_repo.upsert_trigger(record).await {
            tracing::debug!(
                trigger_name,
                error = %e,
                "doc-sync watcher: upsert_trigger failed (non-fatal)"
            );
        } else {
            tracing::debug!(trigger_name, "doc-sync watcher: one-shot trigger upserted");
        }
    }
}

// ---------------------------------------------------------------------------
// (a) File-watcher task
// ---------------------------------------------------------------------------

/// Spawn a background task that watches `docs_dir` for `.md` file changes and
/// upserts a one-shot `doc-sync::file-change` trigger on each event.
///
/// Registers the actual OS watcher before returning its owned task handle.
/// Debounces events with a 500 ms quiet window. The task resolves when shutdown
/// is cancelled or the watcher channel closes.
pub(crate) fn spawn_doc_sync_file_watcher(
    docs_dir: PathBuf,
    watcher_ctx: Arc<DocSyncWatcher>,
    shutdown: tokio_util::sync::CancellationToken,
) -> Result<tokio::task::JoinHandle<()>, &'static str> {
    let docs_dir = docs_dir
        .canonicalize()
        .map_err(|_| "doc-sync watch directory unavailable")?;
    // Installation is part of start acknowledgement. Creating the watcher only
    // inside the spawned future can lose events emitted just after start().
    let (tx, mut rx) = tokio::sync::mpsc::channel::<Result<Event, notify::Error>>(32);

    let mut fs_watcher = notify::RecommendedWatcher::new(
        move |event| {
            let _ = tx.try_send(event);
        },
        notify::Config::default(),
    )
    .map_err(|_| "doc-sync OS watcher unavailable")?;
    fs_watcher
        .watch(&docs_dir, RecursiveMode::NonRecursive)
        .map_err(|_| "doc-sync watch registration failed")?;
    tracing::debug!(
        dir = %docs_dir.display(),
        "doc-sync file-watcher: watching for .md changes"
    );

    Ok(tokio::spawn(async move {
        // Debounce: 500 ms quiet window after the last event before firing.
        let debounce = Duration::from_millis(500);
        let mut pending = false;
        let mut deadline = tokio::time::Instant::now() + debounce;

        loop {
            tokio::select! {
                _ = shutdown.cancelled() => break,

                maybe_event = rx.recv() => {
                    let Some(event) = maybe_event else { break };
                    let event = match event {
                        Ok(e) => e,
                        Err(e) => {
                            tracing::debug!(error = %e, "doc-sync file-watcher: event error");
                            continue;
                        }
                    };
                    if is_md_change_event(&event, &docs_dir) {
                        pending = true;
                        deadline = tokio::time::Instant::now() + debounce;
                    }
                }

                _ = tokio::time::sleep_until(deadline), if pending => {
                    pending = false;
                    watcher_ctx.fire_doc_sync("doc-sync::file-change").await;
                }
            }
        }

        drop(fs_watcher);
    }))
}

/// Returns `true` if `event` is a write/create/remove of a `.md` file
/// directly inside `docs_dir` (not a sub-directory).
fn is_md_change_event(event: &Event, docs_dir: &Path) -> bool {
    use notify::EventKind::*;
    match &event.kind {
        Modify(_) | Create(_) | Remove(_) => {}
        _ => return false,
    }
    event.paths.iter().any(|p| {
        p.parent() == Some(docs_dir) && p.extension().and_then(|e| e.to_str()) == Some("md")
    })
}

// ---------------------------------------------------------------------------
// (b) Postgres NOTIFY listener task
// ---------------------------------------------------------------------------

/// Spawn a background task that `LISTEN`s on `reborn_docus_changed`
/// (installed by V081) and upserts a one-shot `doc-sync::docus-change`
/// trigger on each notification.
///
/// Opens a dedicated non-pooled `tokio_postgres` connection (LISTEN requires
/// a persistent connection — pooled connections lose their LISTEN state on
/// recycling).  Reconnects with exponential backoff on disconnection.
pub(crate) fn spawn_doc_sync_pg_listener(
    pg_url: brassclaw_secrets::SecretMaterial,
    watcher_ctx: Arc<DocSyncWatcher>,
    shutdown: tokio_util::sync::CancellationToken,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut backoff = Duration::from_secs(1);
        const MAX_BACKOFF: Duration = Duration::from_secs(60);

        loop {
            if shutdown.is_cancelled() {
                break;
            }

            match pg_listener_session(
                pg_url.expose_secret(),
                watcher_ctx.clone(),
                shutdown.clone(),
            )
            .await
            {
                ListenerExit::Shutdown => break,
                ListenerExit::ConnectionError(e) => {
                    tracing::debug!(
                        error = %e,
                        backoff_secs = backoff.as_secs(),
                        "doc-sync pg-listener: disconnected, reconnecting"
                    );
                    tokio::select! {
                        _ = shutdown.cancelled() => break,
                        _ = tokio::time::sleep(backoff) => {}
                    }
                    backoff = (backoff * 2).min(MAX_BACKOFF);
                }
            }
        }
    })
}

enum ListenerExit {
    Shutdown,
    ConnectionError(String),
}

async fn pg_listener_session(
    pg_url: &str,
    watcher_ctx: Arc<DocSyncWatcher>,
    shutdown: tokio_util::sync::CancellationToken,
) -> ListenerExit {
    let connected = tokio::select! {
        _ = shutdown.cancelled() => return ListenerExit::Shutdown,
        connected = brassclaw_pg::connection::connect(pg_url) => connected,
    };
    let (client, mut connection) = match connected {
        Ok(pair) => pair,
        Err(e) => return ListenerExit::ConnectionError(e.to_string()),
    };

    // Forward `AsyncMessage::Notification` events from the connection task to
    // the listener loop via a channel.
    let (notify_tx, mut notify_rx) = tokio::sync::mpsc::channel::<()>(16);

    let conn_task = tokio::spawn(async move {
        use std::future::poll_fn;
        use std::task::Poll;
        poll_fn(|cx| {
            loop {
                match connection.poll_message(cx) {
                    Poll::Ready(Some(Ok(tokio_postgres::AsyncMessage::Notification(_)))) => {
                        // Best-effort: if the channel is full, the event is still
                        // coalesced (we care only about "something changed", not count).
                        let _ = notify_tx.try_send(());
                    }
                    Poll::Ready(Some(Ok(_))) => {} // notice or other; keep going
                    Poll::Ready(Some(Err(e))) => {
                        tracing::debug!(error = %e, "doc-sync pg-listener: conn msg error");
                        return Poll::Ready(());
                    }
                    Poll::Ready(None) => return Poll::Ready(()),
                    Poll::Pending => return Poll::Pending,
                }
            }
        })
        .await
    });

    let subscribed = tokio::select! {
        _ = shutdown.cancelled() => {
            conn_task.abort();
            let _ = conn_task.await;
            return ListenerExit::Shutdown;
        }
        result = client.batch_execute(
            "SET application_name TO 'brassclaw-doc-sync'; LISTEN reborn_docus_changed"
        ) => result,
    };
    if let Err(e) = subscribed {
        conn_task.abort();
        let _ = conn_task.await;
        return ListenerExit::ConnectionError(e.to_string());
    }

    tracing::debug!("doc-sync pg-listener: LISTEN reborn_docus_changed registered");

    loop {
        tokio::select! {
            _ = shutdown.cancelled() => {
                conn_task.abort();
                let _ = conn_task.await;
                return ListenerExit::Shutdown;
            }
            maybe = notify_rx.recv() => {
                match maybe {
                    Some(()) => {
                        tracing::debug!("doc-sync pg-listener: reborn_docus_changed");
                        watcher_ctx.fire_doc_sync("doc-sync::docus-change").await;
                    }
                    None => {
                        // Join the actual dedicated connection before reconnecting.
                        let _ = conn_task.await;
                        return ListenerExit::ConnectionError(
                            "pg-listener connection task ended".to_string(),
                        );
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use brassclaw_host_api::{AgentId, TenantId, UserId};
    use brassclaw_host_runtime::TriggerCreateHook;
    use brassclaw_threads::ThreadScope;
    use brassclaw_triggers::{
        InMemoryTriggerRepository, TriggerCompletionPolicy, TriggerRepository, TriggerState,
    };

    use super::DocSyncWatcher;

    pub(super) struct CreatorPairing(pub brassclaw_conversations::InMemoryConversationServices);

    #[async_trait::async_trait]
    impl TriggerCreateHook for CreatorPairing {
        async fn after_trigger_persisted(
            &self,
            record: &brassclaw_triggers::TriggerRecord,
        ) -> Result<(), brassclaw_triggers::TriggerError> {
            crate::factory::pair_trigger_creator(&self.0, record).await
        }
    }

    fn make_watcher() -> (Arc<InMemoryTriggerRepository>, Arc<DocSyncWatcher>) {
        let repo = Arc::new(InMemoryTriggerRepository::default());
        let watcher = Arc::new(
            DocSyncWatcher::new(
                repo.clone(),
                ThreadScope {
                    tenant_id: TenantId::new("test-tenant").expect("tenant"),
                    agent_id: AgentId::new("doc-sync-agent").unwrap(),
                    project_id: None,
                    owner_user_id: Some(UserId::new("doc-sync-creator").unwrap()),
                },
                Arc::new(CreatorPairing(Default::default())),
            )
            .unwrap(),
        );
        (repo, watcher)
    }

    #[tokio::test]
    async fn fire_doc_sync_inserts_scheduled_one_shot_trigger() {
        let (repo, watcher) = make_watcher();
        watcher.fire_doc_sync("doc-sync::file-change").await;

        let tenant = TenantId::new("test-tenant").expect("tenant");
        let triggers = repo.list_triggers(tenant).await.expect("list");
        assert_eq!(triggers.len(), 1, "expected exactly one trigger");
        let t = &triggers[0];
        assert_eq!(t.name, "doc-sync::file-change");
        assert_eq!(t.prompt, "run doc-sync");
        assert_eq!(t.creator_user_id.as_str(), "doc-sync-creator");
        assert_eq!(t.agent_id.as_ref().unwrap().as_str(), "doc-sync-agent");
        assert_eq!(t.state, TriggerState::Scheduled);
        assert_eq!(
            t.completion_policy,
            TriggerCompletionPolicy::CompleteAfterFirstFire
        );
    }

    #[tokio::test]
    async fn fire_doc_sync_second_call_coalesces_to_one_row() {
        // The second call uses the same deterministic trigger_id → `upsert_trigger`
        // on InMemoryTriggerRepository replaces the existing record
        // (HashMap insert overwrites). Only one row must exist after two calls.
        let (repo, watcher) = make_watcher();
        watcher.fire_doc_sync("doc-sync::file-change").await;
        watcher.fire_doc_sync("doc-sync::file-change").await;

        let tenant = TenantId::new("test-tenant").expect("tenant");
        let triggers = repo.list_triggers(tenant).await.expect("list");
        let file_change_count = triggers
            .iter()
            .filter(|t| t.name == "doc-sync::file-change")
            .count();
        assert_eq!(
            file_change_count, 1,
            "deterministic trigger_id must coalesce duplicate events to one row"
        );
    }

    #[tokio::test]
    async fn fire_doc_sync_different_names_produce_separate_rows() {
        let (repo, watcher) = make_watcher();
        watcher.fire_doc_sync("doc-sync::file-change").await;
        watcher.fire_doc_sync("doc-sync::docus-change").await;

        let tenant = TenantId::new("test-tenant").expect("tenant");
        let triggers = repo.list_triggers(tenant).await.expect("list");
        assert_eq!(triggers.len(), 2, "two distinct names → two rows");
    }

    #[tokio::test]
    async fn creator_pairing_refusal_prevents_a_due_record() {
        struct Refused;
        #[async_trait::async_trait]
        impl TriggerCreateHook for Refused {
            async fn after_trigger_persisted(
                &self,
                _: &brassclaw_triggers::TriggerRecord,
            ) -> Result<(), brassclaw_triggers::TriggerError> {
                Err(brassclaw_triggers::TriggerError::Backend {
                    reason: "controlled creator refusal".into(),
                })
            }
        }
        let (repository, watcher) = make_watcher();
        let mut watcher = Arc::try_unwrap(watcher).ok().unwrap();
        watcher.create_hook = Arc::new(Refused);
        watcher.fire_doc_sync("doc-sync::file-change").await;
        assert!(
            repository
                .list_triggers(watcher.scope.tenant_id.clone())
                .await
                .unwrap()
                .is_empty()
        );
    }
}
