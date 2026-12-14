//! One runtime-owned subscription set. No ambient PostgreSQL endpoint or
//! detached WebUI-owned writers survive an acknowledged runtime shutdown.
use std::{path::PathBuf, sync::Arc};

use brassclaw_host_api::TenantId;
use brassclaw_pg::PgPool;
use brassclaw_secrets::SecretMaterial;
use tokio::{sync::Mutex, task::JoinHandle};
use tokio_util::sync::CancellationToken;

use super::{DocSyncWatcher, spawn_doc_sync_file_watcher, spawn_doc_sync_pg_listener};

struct Running {
    tenant: TenantId,
    cancel: CancellationToken,
    tasks: Vec<JoinHandle<()>>,
}

enum State {
    Idle,
    Running(Running),
    Closed { failed: bool },
}

pub(crate) struct DocSyncOwner {
    endpoint: Option<(SecretMaterial, Arc<PgPool>)>,
    state: Mutex<State>,
}

impl DocSyncOwner {
    pub(crate) fn unconfigured() -> Self {
        Self {
            endpoint: None,
            state: Mutex::new(State::Idle),
        }
    }

    pub(crate) fn configured(url: SecretMaterial, pool: Arc<PgPool>) -> Self {
        Self {
            endpoint: Some((url, pool)),
            state: Mutex::new(State::Idle),
        }
    }

    pub(crate) async fn start(
        &self,
        tenant: TenantId,
        docs_dir: PathBuf,
    ) -> Result<(), &'static str> {
        let mut state = self.state.lock().await;
        match &*state {
            State::Running(running) if running.tenant == tenant => return Ok(()),
            State::Running(_) => return Err("doc-sync runtime tenant changed"),
            State::Closed { .. } => return Err("doc-sync runtime is closed"),
            State::Idle => {}
        }
        let Some((url, pool)) = &self.endpoint else {
            return Ok(());
        };
        let repository = Arc::new(brassclaw_triggers::PostgresTriggerRepository::new(
            (**pool).clone(),
        ));
        let watcher = Arc::new(DocSyncWatcher::new(repository, tenant.clone()));
        let cancel = CancellationToken::new();
        let mut tasks = Vec::new();
        if docs_dir.is_dir() {
            tasks.push(spawn_doc_sync_file_watcher(
                docs_dir,
                watcher.clone(),
                cancel.clone(),
            ));
        }
        tasks.push(spawn_doc_sync_pg_listener(
            url.clone(),
            watcher,
            cancel.clone(),
        ));
        *state = State::Running(Running {
            tenant,
            cancel,
            tasks,
        });
        Ok(())
    }

    pub(crate) async fn shutdown(&self) -> Result<(), &'static str> {
        // Keep the lock until the joins finish. A second close must not
        // acknowledge settlement while the first caller still drains tasks.
        let mut state = self.state.lock().await;
        let prior = std::mem::replace(&mut *state, State::Closed { failed: true });
        let failed = match prior {
            State::Running(running) => {
                running.cancel.cancel();
                let mut failed = false;
                for task in running.tasks {
                    failed |= task.await.is_err();
                }
                failed
            }
            State::Closed { failed } => failed,
            State::Idle => false,
        };
        *state = State::Closed { failed };
        if failed {
            Err("doc-sync worker join failed")
        } else {
            Ok(())
        }
    }
}

impl Drop for DocSyncOwner {
    fn drop(&mut self) {
        // Abandoned callers close admission, but only shutdown() acknowledges
        // actual task settlement. No replacement runtime or join is spawned.
        if let State::Running(running) = self.state.get_mut() {
            running.cancel.cancel();
        }
    }
}

#[cfg(test)]
#[path = "doc_sync_owner_tests.rs"]
mod tests;
