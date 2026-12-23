use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use async_trait::async_trait;
use brassclaw_host_api::Timestamp;
use brassclaw_host_api::{ExtensionId, HostPortCatalog, SecretHandle};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use thiserror::Error;
use tokio::sync::RwLock;
use uuid::Uuid;

use crate::{ExtensionManifestV2, HostApiContractRegistry, ManifestSource, ManifestV2Error};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct ManifestHash(String);

impl ManifestHash {
    pub fn new(value: impl Into<String>) -> Result<Self, ExtensionInstallationError> {
        let value = value.into();
        validate_nonempty_noncontrol("manifest_hash", &value)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for ManifestHash {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::new(value).map_err(serde::de::Error::custom)
    }
}

/// Product-agnostic extension manifest record.
///
/// Domain crates can project their own host-api sections from `raw_toml` and
/// `manifest`; installation state itself stays in `brassclaw_extensions`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionManifestRecord {
    raw_toml: String,
    manifest: ExtensionManifestV2,
    manifest_hash: Option<ManifestHash>,
}

impl ExtensionManifestRecord {
    pub fn from_toml(
        raw_toml: impl Into<String>,
        source: ManifestSource,
        host_port_catalog: &HostPortCatalog,
        manifest_hash: Option<ManifestHash>,
    ) -> Result<Self, ExtensionInstallationError> {
        let contracts = HostApiContractRegistry::new();
        Self::from_toml_with_contracts(
            raw_toml,
            source,
            host_port_catalog,
            manifest_hash,
            &contracts,
        )
    }

    pub fn from_toml_with_contracts(
        raw_toml: impl Into<String>,
        source: ManifestSource,
        host_port_catalog: &HostPortCatalog,
        manifest_hash: Option<ManifestHash>,
        contracts: &HostApiContractRegistry,
    ) -> Result<Self, ExtensionInstallationError> {
        let raw_toml = raw_toml.into();
        let manifest = ExtensionManifestV2::parse_with_optional_host_api_contracts(
            &raw_toml,
            source,
            host_port_catalog,
            contracts,
        )?;
        Ok(Self {
            raw_toml,
            manifest,
            manifest_hash,
        })
    }

    pub fn manifest(&self) -> &ExtensionManifestV2 {
        &self.manifest
    }

    pub fn raw_toml(&self) -> &str {
        &self.raw_toml
    }

    pub fn extension_id(&self) -> &ExtensionId {
        &self.manifest.id
    }

    pub fn manifest_hash(&self) -> Option<&ManifestHash> {
        self.manifest_hash.as_ref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct ExtensionInstallationId(String);

impl ExtensionInstallationId {
    pub fn new(value: impl Into<String>) -> Result<Self, ExtensionInstallationError> {
        let value = value.into();
        validate_nonempty_noncontrol("installation_id", &value)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ExtensionInstallationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for ExtensionInstallationId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::new(value).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct ExtensionCredentialHandle(String);

impl ExtensionCredentialHandle {
    pub fn new(value: impl Into<String>) -> Result<Self, ExtensionInstallationError> {
        let value = value.into();
        validate_nonempty_noncontrol("credential_handle", &value)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ExtensionCredentialHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for ExtensionCredentialHandle {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = String::deserialize(deserializer)?;
        Self::new(value).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtensionActivationState {
    Installed,
    Disabled,
    Enabled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionCredentialBinding {
    credential_handle: ExtensionCredentialHandle,
    secret_handle: SecretHandle,
}

impl ExtensionCredentialBinding {
    pub fn new(credential_handle: ExtensionCredentialHandle, secret_handle: SecretHandle) -> Self {
        Self {
            credential_handle,
            secret_handle,
        }
    }

    pub fn credential_handle(&self) -> &ExtensionCredentialHandle {
        &self.credential_handle
    }

    pub fn secret_handle(&self) -> &SecretHandle {
        &self.secret_handle
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionManifestRef {
    extension_id: ExtensionId,
    manifest_hash: Option<ManifestHash>,
}

impl ExtensionManifestRef {
    pub fn new(extension_id: ExtensionId, manifest_hash: Option<ManifestHash>) -> Self {
        Self {
            extension_id,
            manifest_hash,
        }
    }

    pub fn extension_id(&self) -> &ExtensionId {
        &self.extension_id
    }

    pub fn manifest_hash(&self) -> Option<&ManifestHash> {
        self.manifest_hash.as_ref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtensionHealthSnapshot {
    status: ExtensionHealthStatus,
    message: Option<ExtensionHealthMessage>,
    checked_at: Timestamp,
}

fn checked_installation_time(
    observation: std::time::SystemTime,
) -> Result<Timestamp, ExtensionInstallationError> {
    brassclaw_host_api::checked_timestamp_from_system_time(observation)
        .ok_or(ExtensionInstallationError::ClockUnavailable)
}

fn installation_now() -> Result<Timestamp, ExtensionInstallationError> {
    checked_installation_time(std::time::SystemTime::now())
}

const REDACTED_PLACEHOLDER: &str = "<redacted>";

#[derive(Clone, PartialEq, Eq)]
pub struct ExtensionHealthMessage(String);

impl ExtensionHealthMessage {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn placeholder() -> &'static str {
        REDACTED_PLACEHOLDER
    }
}

impl fmt::Debug for ExtensionHealthMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED_PLACEHOLDER)
    }
}

impl fmt::Display for ExtensionHealthMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED_PLACEHOLDER)
    }
}

impl Serialize for ExtensionHealthMessage {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(REDACTED_PLACEHOLDER)
    }
}

impl<'de> Deserialize<'de> for ExtensionHealthMessage {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        String::deserialize(deserializer).map(|_| Self(REDACTED_PLACEHOLDER.to_string()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtensionHealthStatus {
    Healthy,
    Degraded,
    Unhealthy,
}

impl ExtensionHealthSnapshot {
    pub fn healthy() -> Result<Self, ExtensionInstallationError> {
        Ok(Self {
            status: ExtensionHealthStatus::Healthy,
            message: None,
            checked_at: installation_now()?,
        })
    }

    pub fn new(
        status: ExtensionHealthStatus,
        message: Option<ExtensionHealthMessage>,
        checked_at: Timestamp,
    ) -> Self {
        Self {
            status,
            message,
            checked_at,
        }
    }

    pub fn status(&self) -> ExtensionHealthStatus {
        self.status
    }

    pub fn message(&self) -> Option<&ExtensionHealthMessage> {
        self.message.as_ref()
    }

    pub fn checked_at(&self) -> Timestamp {
        self.checked_at
    }
}

/// A durable installation incarnation, distinct from its reusable package id.
/// A presented generation is a selector; the persistence owner must still
/// verify its tenant, installation and lifecycle state before allowing effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct ExtensionInstallationGeneration(Uuid);

impl ExtensionInstallationGeneration {
    pub fn from_uuid(value: Uuid) -> Result<Self, ExtensionInstallationError> {
        if value.is_nil() {
            return Err(ExtensionInstallationError::InvalidInstallation {
                reason: "installation generation must not be nil".into(),
            });
        }
        Ok(Self(value))
    }

    pub fn as_uuid(self) -> Uuid {
        self.0
    }
}

impl<'de> Deserialize<'de> for ExtensionInstallationGeneration {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Self::from_uuid(Uuid::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExtensionInstallation {
    installation_id: ExtensionInstallationId,
    extension_id: ExtensionId,
    // Historical wire records remain readable. A durable store must bind a
    // legacy record once before returning a generation for removal selection.
    #[serde(skip_serializing_if = "Option::is_none")]
    generation: Option<ExtensionInstallationGeneration>,
    activation_state: ExtensionActivationState,
    manifest_ref: ExtensionManifestRef,
    credential_bindings: Vec<ExtensionCredentialBinding>,
    health: ExtensionHealthSnapshot,
    updated_at: Timestamp,
}

impl ExtensionInstallation {
    pub fn new(
        installation_id: ExtensionInstallationId,
        extension_id: ExtensionId,
        activation_state: ExtensionActivationState,
        manifest_ref: ExtensionManifestRef,
        credential_bindings: Vec<ExtensionCredentialBinding>,
        updated_at: Timestamp,
    ) -> Result<Self, ExtensionInstallationError> {
        if manifest_ref.extension_id() != &extension_id {
            return Err(ExtensionInstallationError::ManifestExtensionMismatch {
                extension_id,
                manifest_extension_id: manifest_ref.extension_id().clone(),
            });
        }
        validate_bindings_unique(&credential_bindings)?;
        Ok(Self {
            installation_id,
            extension_id,
            generation: Some(ExtensionInstallationGeneration(Uuid::new_v4())),
            activation_state,
            manifest_ref,
            credential_bindings,
            health: ExtensionHealthSnapshot::new(ExtensionHealthStatus::Healthy, None, updated_at),
            updated_at,
        })
    }

    pub fn installation_id(&self) -> &ExtensionInstallationId {
        &self.installation_id
    }

    pub fn extension_id(&self) -> &ExtensionId {
        &self.extension_id
    }

    pub fn generation(&self) -> Option<ExtensionInstallationGeneration> {
        self.generation
    }

    /// A manifest successor is still the same installed incarnation. A real
    /// remove/reinstall uses `new` and receives a fresh generation instead.
    pub fn with_manifest_ref(
        &self,
        manifest_ref: ExtensionManifestRef,
        updated_at: Timestamp,
    ) -> Result<Self, ExtensionInstallationError> {
        let mut successor = Self::new(
            self.installation_id.clone(),
            self.extension_id.clone(),
            self.activation_state,
            manifest_ref,
            self.credential_bindings.clone(),
            updated_at,
        )?;
        successor.generation = self.generation;
        Ok(successor)
    }

    pub fn activation_state(&self) -> ExtensionActivationState {
        self.activation_state
    }

    pub fn manifest_ref(&self) -> &ExtensionManifestRef {
        &self.manifest_ref
    }

    pub fn credential_bindings(&self) -> &[ExtensionCredentialBinding] {
        &self.credential_bindings
    }

    pub fn health(&self) -> &ExtensionHealthSnapshot {
        &self.health
    }

    pub fn updated_at(&self) -> Timestamp {
        self.updated_at
    }

    fn set_activation_state(
        &mut self,
        state: ExtensionActivationState,
    ) -> Result<(), ExtensionInstallationError> {
        let now = installation_now()?;
        self.activation_state = state;
        self.updated_at = now;
        Ok(())
    }

    fn set_health(
        &mut self,
        health: ExtensionHealthSnapshot,
    ) -> Result<(), ExtensionInstallationError> {
        let now = installation_now()?;
        self.health = health;
        self.updated_at = now;
        Ok(())
    }
}

impl<'de> Deserialize<'de> for ExtensionInstallation {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Wire {
            installation_id: ExtensionInstallationId,
            extension_id: ExtensionId,
            #[serde(default)]
            generation: Option<ExtensionInstallationGeneration>,
            activation_state: ExtensionActivationState,
            manifest_ref: ExtensionManifestRef,
            credential_bindings: Vec<ExtensionCredentialBinding>,
            health: ExtensionHealthSnapshot,
            updated_at: Timestamp,
        }
        let wire = Wire::deserialize(deserializer)?;
        if wire.manifest_ref.extension_id() != &wire.extension_id {
            return Err(serde::de::Error::custom(
                ExtensionInstallationError::ManifestExtensionMismatch {
                    extension_id: wire.extension_id,
                    manifest_extension_id: wire.manifest_ref.extension_id().clone(),
                },
            ));
        }
        validate_bindings_unique(&wire.credential_bindings).map_err(serde::de::Error::custom)?;
        Ok(Self {
            installation_id: wire.installation_id,
            extension_id: wire.extension_id,
            generation: wire.generation,
            activation_state: wire.activation_state,
            manifest_ref: wire.manifest_ref,
            credential_bindings: wire.credential_bindings,
            health: wire.health,
            updated_at: wire.updated_at,
        })
    }
}

/// Generic extension installation state store.
///
/// Implementations own product-agnostic manifest records, installation
/// activation state, opaque credential bindings, health snapshots, and
/// manifest-hash consistency. Domain crates validate domain-specific binding
/// semantics when projecting their host-api sections from these records.
/// `list_enabled_installations` returns enabled installations in
/// newest-updated order with a deterministic installation-id tie-breaker.
#[async_trait]
pub trait ExtensionInstallationStore: Send + Sync {
    /// Read retained removal custody for this exact incarnation without claiming
    /// or advancing it. Absence is a store observation, not Auth permission or
    /// proof that a later effect is still admissible. Unknown backends refuse.
    async fn removal_for_installation(
        &self,
        _installation: &ExtensionInstallation,
    ) -> Result<Option<crate::ExtensionRemoval>, ExtensionInstallationError> {
        Err(ExtensionInstallationError::InvalidInstallation {
            reason: "installation removal readback is unavailable".into(),
        })
    }

    /// Retain the selected incarnation and authenticated original initiator,
    /// atomically disabling it before returning. Repeated claims read that
    /// original before inspecting a reusable current installation id.
    /// Backends without durable removal custody refuse before any effect.
    async fn claim_removal(
        &self,
        _request: crate::ExtensionRemovalRequest,
    ) -> Result<crate::ExtensionRemoval, ExtensionInstallationError> {
        Err(ExtensionInstallationError::InvalidInstallation {
            reason: "durable installation removal is unavailable".into(),
        })
    }

    /// Advance only after the actual owning service has confirmed settlement.
    /// A stale revision or unknown acknowledgement requires original readback;
    /// it is never permission to replay credential or issuer effects.
    async fn advance_removal(
        &self,
        _scope: brassclaw_host_api::ResourceScope,
        _removal_id: Uuid,
        _expected_revision: u64,
        _progress: crate::ExtensionRemovalProgress,
    ) -> Result<crate::ExtensionRemoval, ExtensionInstallationError> {
        Err(ExtensionInstallationError::InvalidInstallation {
            reason: "durable installation removal is unavailable".into(),
        })
    }

    /// Retain the owning Auth service's bounded inventory checkpoint. This is
    /// progress only, never AuthOriginalsSettled or issuer dispatch authority.
    /// Unknown acknowledgement requires the same original's readback. Backends
    /// without durable checkpoint custody refuse rather than dropping progress.
    async fn checkpoint_removal_auth(
        &self,
        _scope: brassclaw_host_api::ResourceScope,
        _removal_id: Uuid,
        _expected_revision: u64,
        _checkpoint: crate::ExtensionRemovalAuthCheckpoint,
    ) -> Result<crate::ExtensionRemoval, ExtensionInstallationError> {
        Err(ExtensionInstallationError::InvalidInstallation {
            reason: "durable installation removal Auth checkpoint is unavailable".into(),
        })
    }

    async fn list_manifests(
        &self,
    ) -> Result<Vec<ExtensionManifestRecord>, ExtensionInstallationError>;

    async fn get_manifest(
        &self,
        extension_id: &ExtensionId,
    ) -> Result<Option<ExtensionManifestRecord>, ExtensionInstallationError>;

    async fn upsert_manifest(
        &self,
        manifest: ExtensionManifestRecord,
    ) -> Result<(), ExtensionInstallationError>;

    /// Persist a coherent pair for explicit installation, upgrade or lifecycle
    /// restoration. This operation may restore a removed installation of the
    /// same identity, including in stores that retain removal tombstones.
    async fn upsert_manifest_and_installation(
        &self,
        manifest: ExtensionManifestRecord,
        installation: ExtensionInstallation,
    ) -> Result<(), ExtensionInstallationError>;

    async fn list_installations(
        &self,
    ) -> Result<Vec<ExtensionInstallation>, ExtensionInstallationError>;

    async fn list_enabled_installations(
        &self,
    ) -> Result<Vec<ExtensionInstallation>, ExtensionInstallationError>;

    async fn get_installation(
        &self,
        installation_id: &ExtensionInstallationId,
    ) -> Result<Option<ExtensionInstallation>, ExtensionInstallationError>;

    async fn upsert_installation(
        &self,
        installation: ExtensionInstallation,
    ) -> Result<(), ExtensionInstallationError>;

    async fn set_activation_state(
        &self,
        installation_id: &ExtensionInstallationId,
        state: ExtensionActivationState,
    ) -> Result<(), ExtensionInstallationError>;

    async fn delete_installation(
        &self,
        installation_id: &ExtensionInstallationId,
    ) -> Result<(), ExtensionInstallationError>;

    async fn delete_manifest(
        &self,
        extension_id: &ExtensionId,
    ) -> Result<(), ExtensionInstallationError>;

    async fn update_health(
        &self,
        installation_id: &ExtensionInstallationId,
        health: ExtensionHealthSnapshot,
    ) -> Result<(), ExtensionInstallationError>;
}

#[async_trait]
impl<T> ExtensionInstallationStore for Arc<T>
where
    T: ExtensionInstallationStore + ?Sized,
{
    async fn removal_for_installation(
        &self,
        installation: &ExtensionInstallation,
    ) -> Result<Option<crate::ExtensionRemoval>, ExtensionInstallationError> {
        (**self).removal_for_installation(installation).await
    }

    async fn claim_removal(
        &self,
        request: crate::ExtensionRemovalRequest,
    ) -> Result<crate::ExtensionRemoval, ExtensionInstallationError> {
        (**self).claim_removal(request).await
    }

    async fn advance_removal(
        &self,
        scope: brassclaw_host_api::ResourceScope,
        removal_id: Uuid,
        expected_revision: u64,
        progress: crate::ExtensionRemovalProgress,
    ) -> Result<crate::ExtensionRemoval, ExtensionInstallationError> {
        (**self)
            .advance_removal(scope, removal_id, expected_revision, progress)
            .await
    }

    async fn checkpoint_removal_auth(
        &self,
        scope: brassclaw_host_api::ResourceScope,
        removal_id: Uuid,
        expected_revision: u64,
        checkpoint: crate::ExtensionRemovalAuthCheckpoint,
    ) -> Result<crate::ExtensionRemoval, ExtensionInstallationError> {
        (**self)
            .checkpoint_removal_auth(scope, removal_id, expected_revision, checkpoint)
            .await
    }

    async fn list_manifests(
        &self,
    ) -> Result<Vec<ExtensionManifestRecord>, ExtensionInstallationError> {
        (**self).list_manifests().await
    }

    async fn get_manifest(
        &self,
        extension_id: &ExtensionId,
    ) -> Result<Option<ExtensionManifestRecord>, ExtensionInstallationError> {
        (**self).get_manifest(extension_id).await
    }

    async fn upsert_manifest(
        &self,
        manifest: ExtensionManifestRecord,
    ) -> Result<(), ExtensionInstallationError> {
        (**self).upsert_manifest(manifest).await
    }

    async fn upsert_manifest_and_installation(
        &self,
        manifest: ExtensionManifestRecord,
        installation: ExtensionInstallation,
    ) -> Result<(), ExtensionInstallationError> {
        (**self)
            .upsert_manifest_and_installation(manifest, installation)
            .await
    }

    async fn list_installations(
        &self,
    ) -> Result<Vec<ExtensionInstallation>, ExtensionInstallationError> {
        (**self).list_installations().await
    }

    async fn list_enabled_installations(
        &self,
    ) -> Result<Vec<ExtensionInstallation>, ExtensionInstallationError> {
        (**self).list_enabled_installations().await
    }

    async fn get_installation(
        &self,
        installation_id: &ExtensionInstallationId,
    ) -> Result<Option<ExtensionInstallation>, ExtensionInstallationError> {
        (**self).get_installation(installation_id).await
    }

    async fn upsert_installation(
        &self,
        installation: ExtensionInstallation,
    ) -> Result<(), ExtensionInstallationError> {
        (**self).upsert_installation(installation).await
    }

    async fn set_activation_state(
        &self,
        installation_id: &ExtensionInstallationId,
        state: ExtensionActivationState,
    ) -> Result<(), ExtensionInstallationError> {
        (**self).set_activation_state(installation_id, state).await
    }

    async fn delete_installation(
        &self,
        installation_id: &ExtensionInstallationId,
    ) -> Result<(), ExtensionInstallationError> {
        (**self).delete_installation(installation_id).await
    }

    async fn delete_manifest(
        &self,
        extension_id: &ExtensionId,
    ) -> Result<(), ExtensionInstallationError> {
        (**self).delete_manifest(extension_id).await
    }

    async fn update_health(
        &self,
        installation_id: &ExtensionInstallationId,
        health: ExtensionHealthSnapshot,
    ) -> Result<(), ExtensionInstallationError> {
        (**self).update_health(installation_id, health).await
    }
}

#[derive(Debug, Default, Clone)]
pub struct InMemoryExtensionInstallationStore {
    inner: Arc<RwLock<InMemoryState>>,
}

#[derive(Debug, Default)]
struct InMemoryState {
    manifests: HashMap<ExtensionId, ExtensionManifestRecord>,
    installations: HashMap<ExtensionInstallationId, ExtensionInstallation>,
    generations: HashMap<ExtensionInstallationGeneration, (ExtensionInstallationId, ExtensionId)>,
    last_generations: HashMap<ExtensionInstallationId, ExtensionInstallationGeneration>,
}

impl InMemoryState {
    fn retain_generation(
        &mut self,
        installation: &mut ExtensionInstallation,
    ) -> Result<(), ExtensionInstallationError> {
        // Legacy import is bound once by the store, never by deserialization
        // or a read. Durable wrappers must persist this before exposure.
        let generation = *installation
            .generation
            .get_or_insert_with(|| ExtensionInstallationGeneration(Uuid::new_v4()));
        let identity = (
            installation.installation_id.clone(),
            installation.extension_id.clone(),
        );
        if self
            .installations
            .get(&installation.installation_id)
            .is_some_and(|current| {
                current.extension_id != installation.extension_id
                    || current.generation != Some(generation)
            })
            || self.generations.get(&generation).is_some_and(|retained| {
                retained != &identity
                    || self.last_generations.get(&installation.installation_id) != Some(&generation)
            })
        {
            return Err(ExtensionInstallationError::InvalidInstallation {
                reason: "installation generation differs from its retained identity".into(),
            });
        }
        self.generations.insert(generation, identity);
        self.last_generations
            .insert(installation.installation_id.clone(), generation);
        Ok(())
    }
}

#[async_trait]
impl ExtensionInstallationStore for InMemoryExtensionInstallationStore {
    async fn removal_for_installation(
        &self,
        _installation: &ExtensionInstallation,
    ) -> Result<Option<crate::ExtensionRemoval>, ExtensionInstallationError> {
        // This backend has no removal-original writer: claim_removal refuses.
        // It must not be used to recover native PostgreSQL removal custody.
        Ok(None)
    }

    async fn list_manifests(
        &self,
    ) -> Result<Vec<ExtensionManifestRecord>, ExtensionInstallationError> {
        let inner = self.inner.read().await;
        let mut manifests: Vec<_> = inner.manifests.values().cloned().collect();
        manifests.sort_by(|a, b| a.extension_id().cmp(b.extension_id()));
        Ok(manifests)
    }

    async fn get_manifest(
        &self,
        extension_id: &ExtensionId,
    ) -> Result<Option<ExtensionManifestRecord>, ExtensionInstallationError> {
        Ok(self.inner.read().await.manifests.get(extension_id).cloned())
    }

    async fn upsert_manifest(
        &self,
        manifest: ExtensionManifestRecord,
    ) -> Result<(), ExtensionInstallationError> {
        let mut inner = self.inner.write().await;
        // The in-memory store intentionally scans existing installations to
        // preserve the manifest hash invariant. Durable stores should use a
        // targeted read path or secondary index before handling large catalogs.
        for installation in inner.installations.values() {
            if installation.extension_id() == manifest.extension_id() {
                validate_installation_against_one_manifest(&manifest, installation)?;
            }
        }
        inner
            .manifests
            .insert(manifest.extension_id().clone(), manifest);
        Ok(())
    }

    async fn upsert_manifest_and_installation(
        &self,
        manifest: ExtensionManifestRecord,
        mut installation: ExtensionInstallation,
    ) -> Result<(), ExtensionInstallationError> {
        validate_installation_against_one_manifest(&manifest, &installation)?;
        let mut inner = self.inner.write().await;
        inner.retain_generation(&mut installation)?;
        inner
            .manifests
            .insert(manifest.extension_id().clone(), manifest);
        inner
            .installations
            .insert(installation.installation_id().clone(), installation);
        Ok(())
    }

    async fn list_installations(
        &self,
    ) -> Result<Vec<ExtensionInstallation>, ExtensionInstallationError> {
        let inner = self.inner.read().await;
        let mut installations: Vec<_> = inner.installations.values().cloned().collect();
        installations.sort_by(|a, b| a.installation_id().cmp(b.installation_id()));
        Ok(installations)
    }

    async fn list_enabled_installations(
        &self,
    ) -> Result<Vec<ExtensionInstallation>, ExtensionInstallationError> {
        let inner = self.inner.read().await;
        let mut installations: Vec<_> = inner
            .installations
            .values()
            .filter(|i| i.activation_state() == ExtensionActivationState::Enabled)
            .cloned()
            .collect();
        installations.sort_by(|a, b| {
            b.updated_at()
                .cmp(&a.updated_at())
                .then_with(|| a.installation_id().cmp(b.installation_id()))
        });
        Ok(installations)
    }

    async fn get_installation(
        &self,
        installation_id: &ExtensionInstallationId,
    ) -> Result<Option<ExtensionInstallation>, ExtensionInstallationError> {
        Ok(self
            .inner
            .read()
            .await
            .installations
            .get(installation_id)
            .cloned())
    }

    async fn upsert_installation(
        &self,
        mut installation: ExtensionInstallation,
    ) -> Result<(), ExtensionInstallationError> {
        let mut inner = self.inner.write().await;
        validate_installation_against_manifest(&inner.manifests, &installation)?;
        inner.retain_generation(&mut installation)?;
        inner
            .installations
            .insert(installation.installation_id().clone(), installation);
        Ok(())
    }

    async fn set_activation_state(
        &self,
        installation_id: &ExtensionInstallationId,
        state: ExtensionActivationState,
    ) -> Result<(), ExtensionInstallationError> {
        let mut inner = self.inner.write().await;
        let InMemoryState {
            manifests,
            installations,
            ..
        } = &mut *inner;
        let installation = installations.get_mut(installation_id).ok_or_else(|| {
            ExtensionInstallationError::InstallationNotFound {
                installation_id: installation_id.clone(),
            }
        })?;
        if installation.activation_state() == state {
            return Ok(());
        }
        if state == ExtensionActivationState::Enabled {
            validate_installation_against_manifest(manifests, installation)?;
        }
        installation.set_activation_state(state)?;
        Ok(())
    }

    async fn delete_installation(
        &self,
        installation_id: &ExtensionInstallationId,
    ) -> Result<(), ExtensionInstallationError> {
        self.inner
            .write()
            .await
            .installations
            .remove(installation_id)
            .map(|_| ())
            .ok_or_else(|| ExtensionInstallationError::InstallationNotFound {
                installation_id: installation_id.clone(),
            })
    }

    async fn delete_manifest(
        &self,
        extension_id: &ExtensionId,
    ) -> Result<(), ExtensionInstallationError> {
        let mut inner = self.inner.write().await;
        if inner
            .installations
            .values()
            .any(|installation| installation.extension_id() == extension_id)
        {
            return Err(ExtensionInstallationError::InvalidInstallation {
                reason: format!("extension {extension_id} still has installations"),
            });
        }
        inner
            .manifests
            .remove(extension_id)
            .map(|_| ())
            .ok_or_else(|| ExtensionInstallationError::ManifestNotFound {
                extension_id: extension_id.clone(),
            })
    }

    async fn update_health(
        &self,
        installation_id: &ExtensionInstallationId,
        health: ExtensionHealthSnapshot,
    ) -> Result<(), ExtensionInstallationError> {
        self.inner
            .write()
            .await
            .installations
            .get_mut(installation_id)
            .ok_or_else(|| ExtensionInstallationError::InstallationNotFound {
                installation_id: installation_id.clone(),
            })?
            .set_health(health)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use brassclaw_host_api::{ExtensionId, HostPortCatalog};

    use super::*;
    use crate::ManifestSource;

    #[tokio::test]
    async fn delete_manifest_rejects_active_installations() {
        let store = InMemoryExtensionInstallationStore::default();
        let manifest = manifest_record("fixture", Some("hash-1"));
        let extension_id = manifest.extension_id().clone();
        store
            .upsert_manifest(manifest)
            .await
            .expect("upsert manifest");
        store
            .upsert_installation(installation("fixture", Some("hash-1")))
            .await
            .expect("upsert installation");

        let error = store
            .delete_manifest(&extension_id)
            .await
            .expect_err("active installation blocks manifest delete");

        assert!(matches!(
            error,
            ExtensionInstallationError::InvalidInstallation { .. }
        ));
        assert!(store.get_manifest(&extension_id).await.unwrap().is_some());
    }

    fn manifest_record(extension_id: &str, hash: Option<&str>) -> ExtensionManifestRecord {
        ExtensionManifestRecord::from_toml(
            manifest_toml(extension_id),
            ManifestSource::HostBundled,
            &HostPortCatalog::empty(),
            hash.map(|value| ManifestHash::new(value).expect("hash")),
        )
        .expect("manifest record")
    }

    #[test]
    fn unavailable_installation_observation_has_no_replacement_timestamp() {
        let outside = std::time::SystemTime::UNIX_EPOCH
            .checked_add(std::time::Duration::from_secs(9_000_000_000_000))
            .expect("supported host SystemTime range");
        assert_eq!(
            checked_installation_time(outside),
            Err(ExtensionInstallationError::ClockUnavailable)
        );
    }

    fn installation(extension_id: &str, hash: Option<&str>) -> ExtensionInstallation {
        let extension_id = ExtensionId::new(extension_id.to_string()).expect("extension id");
        ExtensionInstallation::new(
            ExtensionInstallationId::new(extension_id.as_str().to_string())
                .expect("installation id"),
            extension_id.clone(),
            ExtensionActivationState::Installed,
            ExtensionManifestRef::new(
                extension_id,
                hash.map(|value| ManifestHash::new(value).expect("hash")),
            ),
            Vec::new(),
            brassclaw_host_api::checked_timestamp_from_system_time(std::time::SystemTime::now())
                .unwrap(),
        )
        .expect("installation")
    }

    fn manifest_toml(extension_id: &str) -> String {
        format!(
            r#"
schema_version = "reborn.extension_manifest.v2"
id = "{extension_id}"
name = "{extension_id}"
version = "0.1.0"
description = "test extension"
trust = "third_party"

[runtime]
kind = "mcp"
transport = "stdio"
command = "wasm-load"

[[capabilities]]
id = "{extension_id}.read"
description = "read"
effects = ["network"]
default_permission = "ask"
visibility = "model"
input_schema_ref = "schemas/read.input.json"
output_schema_ref = "schemas/read.output.json"
"#
        )
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ExtensionInstallationError {
    #[error("installation clock is outside the supported timestamp range")]
    ClockUnavailable,
    #[error(transparent)]
    Manifest(#[from] ManifestV2Error),
    #[error("invalid {field}: {reason}")]
    InvalidValue { field: &'static str, reason: String },
    #[error("installation references unknown extension manifest {extension_id}")]
    UnknownManifest { extension_id: ExtensionId },
    #[error(
        "installation extension {extension_id} does not match manifest extension {manifest_extension_id}"
    )]
    ManifestExtensionMismatch {
        extension_id: ExtensionId,
        manifest_extension_id: ExtensionId,
    },
    #[error(
        "installation manifest hash does not match registered manifest hash for {extension_id}"
    )]
    ManifestHashMismatch { extension_id: ExtensionId },
    #[error("installation {installation_id} was not found")]
    InstallationNotFound {
        installation_id: ExtensionInstallationId,
    },
    #[error("extension manifest {extension_id} was not found")]
    ManifestNotFound { extension_id: ExtensionId },
    #[error("invalid installation: {reason}")]
    InvalidInstallation { reason: String },
    #[error("duplicate credential binding {handle}")]
    DuplicateCredentialBinding { handle: ExtensionCredentialHandle },
}

fn validate_installation_against_manifest(
    manifests: &HashMap<ExtensionId, ExtensionManifestRecord>,
    installation: &ExtensionInstallation,
) -> Result<(), ExtensionInstallationError> {
    let manifest = manifests.get(installation.extension_id()).ok_or_else(|| {
        ExtensionInstallationError::UnknownManifest {
            extension_id: installation.extension_id().clone(),
        }
    })?;
    validate_installation_against_one_manifest(manifest, installation)
}

pub(crate) fn validate_installation_against_one_manifest(
    manifest: &ExtensionManifestRecord,
    installation: &ExtensionInstallation,
) -> Result<(), ExtensionInstallationError> {
    if manifest.extension_id() != installation.manifest_ref().extension_id() {
        return Err(ExtensionInstallationError::ManifestExtensionMismatch {
            extension_id: installation.extension_id().clone(),
            manifest_extension_id: installation.manifest_ref().extension_id().clone(),
        });
    }
    match (
        manifest.manifest_hash(),
        installation.manifest_ref().manifest_hash(),
    ) {
        (Some(registered), Some(referenced)) if registered != referenced => {
            return Err(ExtensionInstallationError::ManifestHashMismatch {
                extension_id: installation.extension_id().clone(),
            });
        }
        (Some(_), None) | (None, Some(_)) => {
            return Err(ExtensionInstallationError::ManifestHashMismatch {
                extension_id: installation.extension_id().clone(),
            });
        }
        _ => {}
    }
    Ok(())
}

fn validate_bindings_unique(
    credential_bindings: &[ExtensionCredentialBinding],
) -> Result<(), ExtensionInstallationError> {
    let mut seen = std::collections::BTreeSet::new();
    for binding in credential_bindings {
        if !seen.insert(binding.credential_handle.clone()) {
            return Err(ExtensionInstallationError::DuplicateCredentialBinding {
                handle: binding.credential_handle.clone(),
            });
        }
    }
    Ok(())
}

fn validate_nonempty_noncontrol(
    field: &'static str,
    value: &str,
) -> Result<(), ExtensionInstallationError> {
    if value.is_empty() {
        return Err(ExtensionInstallationError::InvalidValue {
            field,
            reason: "must not be empty".to_string(),
        });
    }
    if value.chars().any(|c| c == '\0' || c.is_control()) {
        return Err(ExtensionInstallationError::InvalidValue {
            field,
            reason: "must not contain control characters".to_string(),
        });
    }
    Ok(())
}
