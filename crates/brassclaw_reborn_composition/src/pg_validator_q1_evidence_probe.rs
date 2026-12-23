#![cfg(test)]

//! Test-only observation of the actual production writer's immutable original.
//! No JSON/observation constructor, native replay or production API is exposed.
use super::*;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex, OnceLock, Weak},
};

#[derive(Default)]
struct Cell {
    original: OnceLock<Arc<ObservationOriginal>>,
    native_read: Mutex<Option<Arc<ReadGateState>>>,
}
#[derive(Default)]
struct ReadGateState {
    reached: tokio_util::sync::CancellationToken,
    release: tokio_util::sync::CancellationToken,
    policy: OnceLock<brassclaw_resources::PgResourceStoreSettings>,
}
pub(crate) struct NativeReadGate(Arc<ReadGateState>);
impl NativeReadGate {
    pub(crate) async fn reached(&self) -> brassclaw_resources::PgResourceStoreSettings {
        self.0.reached.cancelled().await;
        *self
            .0
            .policy
            .get()
            .expect("actual native read captured its policy")
    }
    pub(crate) fn release(&self) {
        self.0.release.cancel();
    }
}
impl Drop for NativeReadGate {
    fn drop(&mut self) {
        self.release();
    }
}
static PROBES: OnceLock<Mutex<BTreeMap<Uuid, Weak<Cell>>>> = OnceLock::new();

pub(crate) struct Probe {
    id: Uuid,
    original: Arc<Cell>,
}
pub(crate) fn observe(id: Uuid) -> Probe {
    let original = Arc::new(Cell::default());
    let previous = PROBES
        .get_or_init(Default::default)
        .lock()
        .unwrap()
        .insert(id, Arc::downgrade(&original));
    assert!(
        previous.is_none(),
        "each native observation probe owns one original"
    );
    Probe { id, original }
}
pub(super) fn created(original: &Arc<ObservationOriginal>) {
    let probe = PROBES.get().and_then(|probes| {
        probes
            .lock()
            .unwrap()
            .get(&original.submission_id)
            .and_then(Weak::upgrade)
    });
    if let Some(probe) = probe {
        assert!(
            probe.original.set(original.clone()).is_ok(),
            "native observation must be constructed once"
        );
    }
}
impl Probe {
    fn original(&self) -> &ObservationOriginal {
        self.original
            .original
            .get()
            .expect("actual native writer produced the original")
    }
    pub(crate) fn pause_native_read(&self) -> NativeReadGate {
        let state = Arc::new(ReadGateState::default());
        let previous = self
            .original
            .native_read
            .lock()
            .unwrap()
            .replace(state.clone());
        assert!(previous.is_none(), "one gate for the actual original read");
        NativeReadGate(state)
    }
    pub(crate) fn bytes(&self) -> &str {
        &self.original().bytes
    }
    pub(crate) fn checksum(&self) -> &str {
        &self.original().checksum
    }
    pub(crate) fn id(&self) -> Uuid {
        self.original().evidence_id
    }
    pub(crate) fn preparation(&self) -> &PreparationCapture {
        &self.original().preparation
    }
    pub(crate) async fn persist_original(
        &self,
        pool: &PgPool,
        storage: &dyn brassclaw_resources::PgResourceStoreSettingsSource,
    ) -> Result<(), ValidatorQ1EvidenceError> {
        let deadline = storage
            .snapshot()
            .and_then(|p| p.validate())
            .map_err(|_| ValidatorQ1EvidenceError::Unresolved)?
            .timeout;
        self.original().persist(pool, deadline).await
    }
}
impl Drop for Probe {
    fn drop(&mut self) {
        if let Some(gate) = self.original.native_read.lock().unwrap().as_ref() {
            gate.release.cancel();
        }
        PROBES.get().unwrap().lock().unwrap().remove(&self.id);
    }
}

/// Pause only after the actual parser/journal answer exists. Neither native
/// return nor verification is replaced. Policy was captured before this gate.
pub(crate) async fn before_native_original_read(
    run: Uuid,
    policy: brassclaw_resources::PgResourceStoreSettings,
) {
    let gate = PROBES.get().and_then(|probes| {
        let probe = probes.lock().unwrap().get(&run).and_then(Weak::upgrade)?;
        probe.native_read.lock().unwrap().take()
    });
    if let Some(gate) = gate {
        assert!(
            gate.policy.set(policy).is_ok(),
            "original native read occurs once"
        );
        gate.reached.cancel();
        gate.release.cancelled().await;
    }
}
