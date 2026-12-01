//! Physical custody of the review owner's original metadata exchanges. This
//! tracks no task, queue, native execution or approval; it reuses PG retirement.
use brassclaw_pg::{PgPool, transaction_client::retirement::TransactionRetirement};
use brassclaw_resources::{PgResourceStoreSettings, PgResourceStoreSettingsSource};
use brassclaw_turns::run_profile::AgentLoopDriverError;
use std::sync::{Arc, Mutex, Weak};

#[derive(Default)]
pub(crate) struct ConfirmationIo {
    state: Mutex<State>,
}
#[derive(Default)]
struct State {
    closed: bool,
    exchanges: Vec<Entry>,
}
#[derive(Clone)]
struct Entry {
    retirement: Arc<TransactionRetirement>,
    caller: Weak<()>,
}
/// Non-clone caller scope. Keeping the lease alive is its sole purpose: a
/// registered but not-yet-acquired connection is not a finished logical call.
pub(crate) struct ExchangeScope {
    pub(crate) retirement: Arc<TransactionRetirement>,
    _liveness: Arc<()>,
}

impl ConfirmationIo {
    pub(crate) fn register(
        &self,
        pool: &PgPool,
        policy: PgResourceStoreSettings,
    ) -> Result<ExchangeScope, AgentLoopDriverError> {
        let policy = policy
            .validate()
            .map_err(|_| super::database_unavailable())?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| super::database_unavailable())?;
        if state.closed {
            return Err(super::database_unavailable());
        }
        let retirement = TransactionRetirement::new(pool.clone(), policy.timeout);
        let liveness = Arc::new(());
        state.exchanges.push(Entry {
            retirement: retirement.clone(),
            caller: Arc::downgrade(&liveness),
        });
        Ok(ExchangeScope {
            retirement,
            _liveness: liveness,
        })
    }

    pub(crate) async fn joined(
        &self,
        retirement: &Arc<TransactionRetirement>,
    ) -> Result<(), AgentLoopDriverError> {
        retirement
            .join()
            .await
            .map_err(|_| super::database_unavailable())?;
        self.remove_confirmed(retirement)
    }

    fn remove_confirmed(
        &self,
        retirement: &Arc<TransactionRetirement>,
    ) -> Result<(), AgentLoopDriverError> {
        if !retirement.is_confirmed() {
            return Err(super::database_unavailable());
        }
        self.state
            .lock()
            .map_err(|_| super::database_unavailable())?
            .exchanges
            .retain(|original| !Arc::ptr_eq(&original.retirement, retirement));
        Ok(())
    }

    pub(crate) async fn recover(
        &self,
        storage: &dyn PgResourceStoreSettingsSource,
    ) -> Result<(), AgentLoopDriverError> {
        self.recover_originals(storage, true).await
    }

    /// Normal reconciliation does not misclassify another live caller as an
    /// abandoned original. Strict shutdown still requires every caller to end.
    pub(crate) async fn recover_abandoned(
        &self,
        storage: &dyn PgResourceStoreSettingsSource,
    ) -> Result<(), AgentLoopDriverError> {
        self.recover_originals(storage, false).await
    }

    async fn recover_originals(
        &self,
        storage: &dyn PgResourceStoreSettingsSource,
        strict: bool,
    ) -> Result<(), AgentLoopDriverError> {
        let originals = self
            .state
            .lock()
            .map_err(|_| super::database_unavailable())?
            .exchanges
            .clone();
        let mut failed = false;
        let mut later_policy: Option<PgResourceStoreSettings> = None;
        for original in originals {
            if original.caller.strong_count() != 0 {
                // In particular, PG retirement starts confirmed before checkout.
                // That flag cannot acknowledge a still-running caller/SQL body.
                failed |= strict;
                continue;
            }
            // Failed originals remain retained; sending cancellation or closing
            // a socket is insufficient evidence of physical server retirement.
            if self.joined(&original.retirement).await.is_err() {
                let policy = match later_policy {
                    Some(policy) => policy,
                    None => {
                        let policy = storage
                            .snapshot()
                            .and_then(PgResourceStoreSettings::validate)
                            .map_err(|_| super::database_unavailable())?;
                        later_policy = Some(policy);
                        policy
                    }
                };
                if original
                    .retirement
                    .acknowledge_ended_backend(policy.timeout)
                    .await
                    .is_ok()
                {
                    self.remove_confirmed(&original.retirement)?;
                } else {
                    failed = true;
                }
            }
        }
        if failed {
            Err(super::database_unavailable())
        } else {
            Ok(())
        }
    }

    pub(crate) async fn close(
        &self,
        storage: &dyn PgResourceStoreSettingsSource,
    ) -> Result<(), AgentLoopDriverError> {
        self.state
            .lock()
            .map_err(|_| super::database_unavailable())?
            .closed = true;
        self.recover(storage).await
    }

    #[cfg(test)]
    pub(crate) fn retained_exchanges(&self) -> usize {
        self.state
            .lock()
            .expect("test metadata custody observation")
            .exchanges
            .len()
    }
}
