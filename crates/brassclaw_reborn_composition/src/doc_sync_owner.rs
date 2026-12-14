//! One runtime-owned subscription set. No ambient PostgreSQL endpoint or
//! detached WebUI-owned writers survive an acknowledged runtime shutdown.
use std::{path::PathBuf, sync::Arc};

use brassclaw_host_runtime::TriggerCreateHook;
use brassclaw_pg::PgPool;
use brassclaw_secrets::SecretMaterial;
use brassclaw_threads::ThreadScope;
use tokio::{sync::Mutex, task::JoinHandle};
use tokio_util::sync::CancellationToken;

use super::{DocSyncWatcher, spawn_doc_sync_file_watcher, spawn_doc_sync_pg_listener};

struct Running {
    scope: ThreadScope,
    cancel: CancellationToken,
    tasks: Vec<JoinHandle<()>>,
}

enum State {
    Idle,
    Running(Running),
    Closed { failed: bool },
}

pub(crate) struct DocSyncOwner {
    endpoint: Option<(SecretMaterial, Arc<PgPool>, Arc<dyn TriggerCreateHook>)>,
    state: Mutex<State>,
}

impl DocSyncOwner {
    pub(crate) fn unconfigured() -> Self {
        Self {
            endpoint: None,
            state: Mutex::new(State::Idle),
        }
    }

    pub(crate) fn configured(
        url: SecretMaterial,
        pool: Arc<PgPool>,
        create_hook: Arc<dyn TriggerCreateHook>,
    ) -> Self {
        Self {
            endpoint: Some((url, pool, create_hook)),
            state: Mutex::new(State::Idle),
        }
    }

    pub(crate) async fn start(
        &self,
        scope: ThreadScope,
        docs_dir: PathBuf,
    ) -> Result<(), &'static str> {
        let mut state = self.state.lock().await;
        match &*state {
            State::Running(running) if running.scope == scope => return Ok(()),
            State::Running(_) => return Err("doc-sync runtime scope changed"),
            State::Closed { .. } => return Err("doc-sync runtime is closed"),
            State::Idle => {}
        }
        let Some((url, pool, create_hook)) = &self.endpoint else {
            return Ok(());
        };
        let repository = Arc::new(brassclaw_triggers::PostgresTriggerRepository::new(
            (**pool).clone(),
        ));
        let watcher = Arc::new(DocSyncWatcher::new(
            repository,
            scope.clone(),
            create_hook.clone(),
        )?);
        let cancel = CancellationToken::new();
        let mut tasks = Vec::new();
        if docs_dir.is_dir() {
            tasks.push(spawn_doc_sync_file_watcher(
                docs_dir,
                watcher.clone(),
                cancel.clone(),
            )?);
        }
        tasks.push(spawn_doc_sync_pg_listener(
            url.clone(),
            watcher,
            cancel.clone(),
        ));
        *state = State::Running(Running {
            scope,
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
