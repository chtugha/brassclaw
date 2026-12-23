//! In-memory product workflow idempotency ledger.
//!
//! This implementation is suitable for local-dev composition and deterministic
//! integration tests. Durable production deployments should wire a database
//! ledger with the same lease semantics.

use std::{
    collections::HashMap,
    num::NonZeroUsize,
    sync::{Arc, Mutex},
};

use async_trait::async_trait;
use brassclaw_host_api::Timestamp;
use time::SignedDuration;

use crate::{
    ActionFingerprintKey, IdempotencyDecision, IdempotencyLedger, ProductInboundAction,
    ProductWorkflowError,
};

const DEFAULT_IN_FLIGHT_LEASE: SignedDuration = SignedDuration::seconds(60);

/// Local in-memory implementation of [`IdempotencyLedger`].
#[derive(Clone)]
pub struct InMemoryIdempotencyLedger {
    state: Arc<Mutex<InMemoryIdempotencyState>>,
    in_flight_lease: SignedDuration,
    max_settled_entries: Option<NonZeroUsize>,
}

#[derive(Default)]
struct InMemoryIdempotencyState {
    in_flight: HashMap<ActionFingerprintKey, ProductInboundAction>,
    settled: HashMap<ActionFingerprintKey, ProductInboundAction>,
}

impl InMemoryIdempotencyLedger {
    pub fn new() -> Self {
        Self::with_in_flight_lease(DEFAULT_IN_FLIGHT_LEASE)
    }

    pub fn with_in_flight_lease(in_flight_lease: SignedDuration) -> Self {
        Self {
            state: Arc::new(Mutex::new(InMemoryIdempotencyState::default())),
            in_flight_lease,
            max_settled_entries: None,
        }
    }

    pub fn with_settled_entry_limit(max_settled_entries: NonZeroUsize) -> Self {
        Self {
            state: Arc::new(Mutex::new(InMemoryIdempotencyState::default())),
            in_flight_lease: DEFAULT_IN_FLIGHT_LEASE,
            max_settled_entries: Some(max_settled_entries),
        }
    }

    /// Reclaim expired non-terminal reservations. Exposed so local-dev hosts
    /// and tests can model the same recovery contract a durable ledger needs.
    pub fn expire_in_flight_before(
        &self,
        cutoff: Timestamp,
    ) -> Result<usize, ProductWorkflowError> {
        let mut state = self.lock_state()?;
        let before = state.in_flight.len();
        state
            .in_flight
            .retain(|_, action| action.received_at >= cutoff);
        Ok(before - state.in_flight.len())
    }

    fn lock_state(
        &self,
    ) -> Result<std::sync::MutexGuard<'_, InMemoryIdempotencyState>, ProductWorkflowError> {
        self.state
            .lock()
            .map_err(|_| ProductWorkflowError::Transient {
                reason: "idempotency ledger state lock poisoned".into(),
            })
    }
}

impl Default for InMemoryIdempotencyLedger {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl IdempotencyLedger for InMemoryIdempotencyLedger {
    async fn begin_or_replay(
        &self,
        fingerprint: ActionFingerprintKey,
        received_at: Timestamp,
    ) -> Result<IdempotencyDecision, ProductWorkflowError> {
        let mut state = self.lock_state()?;
        if let Some(prior) = state.settled.get(&fingerprint) {
            return Ok(IdempotencyDecision::Replay(prior.clone()));
        }
        // Validate the new reservation's finite recovery deadline before any
        // map mutation. A range error is not an expired old reservation.
        received_at
            .checked_add(self.in_flight_lease)
            .ok_or_else(|| ProductWorkflowError::Transient {
                reason: "idempotency recovery deadline is out of range".into(),
            })?;
        if let Some(in_flight) = state.in_flight.get(&fingerprint) {
            let expires_at = in_flight
                .received_at
                .checked_add(self.in_flight_lease)
                .ok_or_else(|| ProductWorkflowError::Transient {
                    reason: "idempotency recovery deadline is out of range".into(),
                })?;
            if expires_at > received_at {
                return Err(ProductWorkflowError::Transient {
                    reason: "idempotency fingerprint already in flight; retry after recovery lease"
                        .into(),
                });
            }
            state.in_flight.remove(&fingerprint);
        }

        let action = ProductInboundAction::begin(fingerprint.clone(), received_at);
        state.in_flight.insert(fingerprint, action.clone());
        Ok(IdempotencyDecision::New(action))
    }

    async fn settle(&self, action: ProductInboundAction) -> Result<(), ProductWorkflowError> {
        let mut state = self.lock_state()?;
        if let Some(prior) = state.settled.get(&action.fingerprint) {
            if prior.action_id == action.action_id {
                return Ok(());
            }
            return Err(ProductWorkflowError::Transient {
                reason: "idempotency reservation was superseded before terminal settle".into(),
            });
        }
        let Some(current) = state.in_flight.get(&action.fingerprint) else {
            return Err(ProductWorkflowError::Transient {
                reason: "idempotency reservation missing before terminal settle".into(),
            });
        };
        if current.action_id != action.action_id {
            return Err(ProductWorkflowError::Transient {
                reason: "idempotency reservation was superseded before terminal settle".into(),
            });
        }
        state.in_flight.remove(&action.fingerprint);
        state.settled.insert(action.fingerprint.clone(), action);
        trim_settled_entries(&mut state, self.max_settled_entries);
        Ok(())
    }

    async fn release(&self, action: ProductInboundAction) -> Result<(), ProductWorkflowError> {
        let mut state = self.lock_state()?;
        if matches!(
            state.in_flight.get(&action.fingerprint),
            Some(current) if current.action_id == action.action_id
        ) {
            state.in_flight.remove(&action.fingerprint);
        }
        Ok(())
    }
}

fn trim_settled_entries(
    state: &mut InMemoryIdempotencyState,
    max_settled_entries: Option<NonZeroUsize>,
) {
    let Some(max_settled_entries) = max_settled_entries else {
        return;
    };
    while state.settled.len() > max_settled_entries.get() {
        let Some(oldest) = state
            .settled
            .iter()
            .min_by_key(|(_, action)| action.settled_at.unwrap_or(action.received_at))
            .map(|(fingerprint, _)| fingerprint.clone())
        else {
            return;
        };
        state.settled.remove(&oldest);
    }
}

#[cfg(test)]
mod temporal_tests {
    use super::*;
    use crate::SourceBindingKey;
    use brassclaw_product_adapters::{
        AdapterInstallationId, ExternalActorRef, ExternalEventId, ProductAdapterId,
        ProductInboundAck,
    };

    #[tokio::test]
    async fn deadline_range_failure_keeps_reservation_and_terminal_replay() {
        let ledger = InMemoryIdempotencyLedger::with_in_flight_lease(SignedDuration::seconds(10));
        let fingerprint = ActionFingerprintKey::new(
            ProductAdapterId::new("clock_adapter").unwrap(),
            AdapterInstallationId::new("clock_installation").unwrap(),
            ExternalActorRef::new("clock", "actor", Option::<String>::None).unwrap(),
            SourceBindingKey::new("space:0:;conversation:5:clock;topic:0:;").unwrap(),
            ExternalEventId::new("clock-event").unwrap(),
        );
        let IdempotencyDecision::New(mut action) = ledger
            .begin_or_replay(fingerprint.clone(), Timestamp::UNIX_EPOCH)
            .await
            .unwrap()
        else {
            panic!("first reservation missing");
        };
        let maximum: Timestamp = "+262142-12-31T23:59:59Z".parse().unwrap();
        assert!(matches!(
            ledger.begin_or_replay(fingerprint.clone(), maximum).await,
            Err(ProductWorkflowError::Transient { .. })
        ));
        assert_eq!(
            ledger
                .lock_state()
                .unwrap()
                .in_flight
                .get(&fingerprint)
                .unwrap()
                .action_id,
            action.action_id
        );
        action.settle(ProductInboundAck::NoOp);
        ledger.settle(action.clone()).await.unwrap();
        let IdempotencyDecision::Replay(replayed) =
            ledger.begin_or_replay(fingerprint, maximum).await.unwrap()
        else {
            panic!("terminal outcome was not replayed");
        };
        assert_eq!(replayed, action);
    }
}
