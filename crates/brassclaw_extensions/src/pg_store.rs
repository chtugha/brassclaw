//! Postgres-backed [`ExtensionInstallationStore`] implementation.
//!
//! Stores manifests in `brassclaw_extension_manifests` (V010) as raw TOML
//! (since `ExtensionManifestRecord` is not directly serializable) and
//! installations in `brassclaw_extensions` as JSONB.
//! Exact packaged bytes may reuse constructor-supplied validated records;
//! all other persisted TOML retains InstalledLocal validation.
//!
//! Activation state: `installed`, `disabled`, `enabled`.
//! `delete_installation` soft-deletes (sets `removed_at = now()`).

use std::sync::Arc;

use async_trait::async_trait;
use brassclaw_host_api::HostPortCatalog;
use brassclaw_pg::PgPool;
use serde_json::Value;
use tokio_postgres::{GenericClient, Row};

use crate::installations::{
    ExtensionActivationState, ExtensionHealthSnapshot, ExtensionInstallation,
    ExtensionInstallationError, ExtensionInstallationId, ExtensionInstallationStore,
    ExtensionManifestRecord, validate_installation_against_one_manifest,
};
use crate::{ExtensionId, ManifestSource};

#[path = "pg_removals.rs"]
mod removals;

#[path = "pg_generation_guard.rs"]
mod generation_guard;

pub use generation_guard::SelectedInstallationUnavailable;

fn map_pool(e: deadpool_postgres::PoolError) -> ExtensionInstallationError {
    ExtensionInstallationError::InvalidInstallation {
        reason: e.to_string(),
    }
}

fn map_pg(e: tokio_postgres::Error) -> ExtensionInstallationError {
    ExtensionInstallationError::InvalidInstallation {
        reason: e.to_string(),
    }
}

fn map_json(e: serde_json::Error) -> ExtensionInstallationError {
    ExtensionInstallationError::InvalidInstallation {
        reason: e.to_string(),
    }
}

fn activation_str(state: ExtensionActivationState) -> &'static str {
    match state {
        ExtensionActivationState::Installed => "installed",
        ExtensionActivationState::Disabled => "disabled",
        ExtensionActivationState::Enabled => "enabled",
    }
}

fn installation_from_row(row: Row) -> Result<ExtensionInstallation, ExtensionInstallationError> {
    let mut payload: Value = row.get("config");
    // Activation writes and enabled filtering use the dedicated column. Older
    // payloads still contain the state captured at installation, so reading
    // that copy would silently lose an activation/disable across restart.
    let fields =
        payload
            .as_object_mut()
            .ok_or_else(|| ExtensionInstallationError::InvalidInstallation {
                reason: "installation payload is not an object".into(),
            })?;
    fields.insert(
        "activation_state".into(),
        Value::String(row.get("activation_state")),
    );
    let generation: uuid::Uuid = row.get("generation");
    if let Some(value) = fields.get("generation").filter(|value| !value.is_null()) {
        let captured: super::ExtensionInstallationGeneration =
            serde_json::from_value(value.clone()).map_err(map_json)?;
        if captured.as_uuid() != generation {
            return Err(ExtensionInstallationError::InvalidInstallation {
                reason: "installation payload differs from its retained generation".into(),
            });
        }
    }
    fields.insert("generation".into(), Value::String(generation.to_string()));
    let installation: ExtensionInstallation = serde_json::from_value(payload).map_err(map_json)?;
    if installation.installation_id().as_str() != row.get::<_, String>("id")
        || installation.extension_id().as_str() != row.get::<_, String>("name")
    {
        return Err(ExtensionInstallationError::InvalidInstallation {
            reason: "installation payload differs from its persisted identity".into(),
        });
    }
    Ok(installation)
}

async fn write_manifest(
    client: &(impl GenericClient + Sync),
    tenant_id: &str,
    manifest: &ExtensionManifestRecord,
) -> Result<(), ExtensionInstallationError> {
    client
        .execute(
            "INSERT INTO brassclaw_extension_manifests \
         (tenant_id, name, version, manifest) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (tenant_id, name, version) DO UPDATE \
         SET manifest = excluded.manifest, updated_at = now()",
            &[
                &tenant_id,
                &manifest.extension_id().as_str(),
                &manifest.manifest().version,
                &manifest.raw_toml(),
            ],
        )
        .await
        .map_err(map_pg)?;
    Ok(())
}

async fn write_installation(
    client: &tokio_postgres::Transaction<'_>,
    tenant_id: &str,
    installation: &ExtensionInstallation,
    restore_removed: bool,
) -> Result<(), ExtensionInstallationError> {
    let generation = installation
        .generation()
        .ok_or_else(|| ExtensionInstallationError::InvalidInstallation {
            reason: "installation generation has not been retained".into(),
        })?
        .as_uuid();
    let mut payload = serde_json::to_value(installation).map_err(map_json)?;
    // Keep the existing config wire readable by retained consumers. The
    // persistence-owned column binds legacy and current payloads alike.
    payload
        .as_object_mut()
        .ok_or_else(|| ExtensionInstallationError::InvalidInstallation {
            reason: "installation payload is not an object".into(),
        })?
        .remove("generation");
    let activation = activation_str(installation.activation_state());
    let version = installation
        .manifest_ref()
        .manifest_hash()
        .map(|hash| hash.as_str())
        .unwrap_or_default();
    let affected = client
        .execute(
            "INSERT INTO brassclaw_extensions \
         (id, tenant_id, user_id, name, version, activation_state, config, generation) \
         VALUES ($1, $2, $2, $3, $4, $5, $6, $8) \
         ON CONFLICT (id) DO UPDATE \
         SET activation_state = excluded.activation_state, \
             version = excluded.version, config = excluded.config, \
             removed_at = NULL, updated_at = now(), generation = excluded.generation \
         WHERE brassclaw_extensions.tenant_id = excluded.tenant_id \
           AND brassclaw_extensions.name = excluded.name \
           AND (brassclaw_extensions.removed_at IS NULL OR $7) \
           AND (brassclaw_extensions.generation = excluded.generation \
                OR ($7 AND brassclaw_extensions.removed_at IS NOT NULL))",
            &[
                &installation.installation_id().as_str(),
                &tenant_id,
                &installation.extension_id().as_str(),
                &version,
                &activation,
                &payload,
                &restore_removed,
                &generation,
            ],
        )
        .await
        .map_err(map_pg)?;
    if affected != 1 {
        return Err(ExtensionInstallationError::InvalidInstallation {
            reason: "installation write rejected for removed or conflicting identity".into(),
        });
    }
    ensure_generation_mutable(
        client,
        tenant_id,
        installation.installation_id(),
        generation,
    )
    .await
}

/// The write above already owns this incarnation's row lock. Read removal
/// custody in a separate post-wait statement before committing: a predicate in
/// the UPDATE/UPSERT statement can retain a snapshot from before its row wait.
/// The transaction rolls every provisional row/manifest mutation back on refusal.
async fn ensure_generation_mutable(
    transaction: &tokio_postgres::Transaction<'_>,
    tenant_id: &str,
    installation_id: &ExtensionInstallationId,
    generation: uuid::Uuid,
) -> Result<(), ExtensionInstallationError> {
    let removed = transaction
        .query_one(
            "SELECT EXISTS(SELECT 1 FROM brassclaw_extension_removals
         WHERE tenant_id=$1 AND installation_id=$2 AND generation=$3)",
            &[&tenant_id, &installation_id.as_str(), &generation],
        )
        .await
        .map_err(map_pg)?
        .try_get::<_, bool>(0)
        .map_err(map_pg)?;
    if removed {
        return Err(ExtensionInstallationError::InvalidInstallation {
            reason: "installation generation belongs to a retained removal original".into(),
        });
    }
    Ok(())
}

/// Postgres-backed [`ExtensionInstallationStore`].
pub struct PgExtensionInstallationStore {
    pool: Arc<PgPool>,
    tenant_id: String,
    canonical_manifests: Vec<ExtensionManifestRecord>,
}

impl PgExtensionInstallationStore {
    pub fn new(pool: Arc<PgPool>, tenant_id: impl Into<String>) -> Self {
        Self {
            pool,
            tenant_id: tenant_id.into(),
            canonical_manifests: Vec::new(),
        }
    }

    /// Supply records from the host's canonical packaged constructors. Only
    /// exact original TOML bytes can reuse that validation and manifest hash.
    /// Database labels and writes never add records to this trusted context.
    pub fn with_canonical_manifests(mut self, manifests: Vec<ExtensionManifestRecord>) -> Self {
        self.canonical_manifests = manifests;
        self
    }

    fn manifest_from_raw_toml(
        &self,
        raw: String,
    ) -> Result<ExtensionManifestRecord, ExtensionInstallationError> {
        if let Some(original) = self
            .canonical_manifests
            .iter()
            .find(|record| record.raw_toml() == raw)
        {
            return Ok(original.clone());
        }
        let catalog = HostPortCatalog::empty();
        ExtensionManifestRecord::from_toml(raw, ManifestSource::InstalledLocal, &catalog, None)
    }
}

#[async_trait]
impl ExtensionInstallationStore for PgExtensionInstallationStore {
    async fn removal_for_installation(
        &self,
        installation: &ExtensionInstallation,
    ) -> Result<Option<crate::ExtensionRemoval>, ExtensionInstallationError> {
        self.read_installation_removal(installation).await
    }

    async fn claim_removal(
        &self,
        request: crate::ExtensionRemovalRequest,
    ) -> Result<crate::ExtensionRemoval, ExtensionInstallationError> {
        self.claim_removal_original(request).await
    }

    async fn advance_removal(
        &self,
        scope: brassclaw_host_api::ResourceScope,
        removal_id: uuid::Uuid,
        expected_revision: u64,
        progress: crate::ExtensionRemovalProgress,
    ) -> Result<crate::ExtensionRemoval, ExtensionInstallationError> {
        self.advance_removal_original(scope, removal_id, expected_revision, progress)
            .await
    }

    async fn checkpoint_removal_auth(
        &self,
        scope: brassclaw_host_api::ResourceScope,
        removal_id: uuid::Uuid,
        expected_revision: u64,
        checkpoint: crate::ExtensionRemovalAuthCheckpoint,
    ) -> Result<crate::ExtensionRemoval, ExtensionInstallationError> {
        self.checkpoint_removal_auth_original(scope, removal_id, expected_revision, checkpoint)
            .await
    }

    async fn list_manifests(
        &self,
    ) -> Result<Vec<ExtensionManifestRecord>, ExtensionInstallationError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let rows = client
            .query(
                "SELECT manifest, name, version FROM brassclaw_extension_manifests \
                 WHERE tenant_id = $1 ORDER BY name, version",
                &[&self.tenant_id],
            )
            .await
            .map_err(map_pg)?;
        let mut records = Vec::new();
        for row in rows {
            let raw_toml: String = row.get(0);
            if let Ok(r) = self.manifest_from_raw_toml(raw_toml) {
                let name: String = row.get(1);
                let version: String = row.get(2);
                if r.extension_id().as_str() != name || r.manifest().version != version {
                    return Err(ExtensionInstallationError::InvalidInstallation {
                        reason: "stored extension manifest identity does not match its key".into(),
                    });
                }
                records.push(r);
            }
        }
        Ok(records)
    }

    async fn get_manifest(
        &self,
        extension_id: &ExtensionId,
    ) -> Result<Option<ExtensionManifestRecord>, ExtensionInstallationError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let row = client
            .query_opt(
                "SELECT manifest, version FROM brassclaw_extension_manifests \
                 WHERE tenant_id = $1 AND name = $2 \
                 ORDER BY version DESC LIMIT 1",
                &[&self.tenant_id, &extension_id.as_str()],
            )
            .await
            .map_err(map_pg)?;
        match row {
            None => Ok(None),
            Some(r) => {
                let raw_toml: String = r.get(0);
                let record = self.manifest_from_raw_toml(raw_toml)?;
                let version: String = r.get(1);
                if record.extension_id() != extension_id || record.manifest().version != version {
                    return Err(ExtensionInstallationError::InvalidInstallation {
                        reason: "stored extension manifest identity does not match its key".into(),
                    });
                }
                Ok(Some(record))
            }
        }
    }

    async fn upsert_manifest(
        &self,
        manifest: ExtensionManifestRecord,
    ) -> Result<(), ExtensionInstallationError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        write_manifest(&**client, &self.tenant_id, &manifest).await
    }

    async fn upsert_manifest_and_installation(
        &self,
        manifest: ExtensionManifestRecord,
        installation: ExtensionInstallation,
    ) -> Result<(), ExtensionInstallationError> {
        validate_installation_against_one_manifest(&manifest, &installation)?;
        // A cancelled or unacknowledged explicit transaction must not return
        // its connection to the pool. Reuse the shared native custody owner.
        let mut client = brassclaw_pg::transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(map_pool)?,
        );
        let transaction = client.transaction().await.map_err(map_pg)?;
        write_manifest(&*transaction, &self.tenant_id, &manifest).await?;
        // Explicit install/restore may revive this same tenant/extension only.
        // Failure rolls back the manifest as well, including identity conflicts.
        write_installation(&transaction, &self.tenant_id, &installation, true).await?;
        transaction.commit().await.map_err(map_pg)?;
        client.recycle_after_commit();
        Ok(())
    }

    async fn list_installations(
        &self,
    ) -> Result<Vec<ExtensionInstallation>, ExtensionInstallationError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let rows = client
            .query(
                "SELECT id, name, config, activation_state, generation FROM brassclaw_extensions \
                 WHERE tenant_id = $1 AND removed_at IS NULL \
                 ORDER BY updated_at DESC, id",
                &[&self.tenant_id],
            )
            .await
            .map_err(map_pg)?;
        rows.into_iter().map(installation_from_row).collect()
    }

    async fn list_enabled_installations(
        &self,
    ) -> Result<Vec<ExtensionInstallation>, ExtensionInstallationError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let rows = client
            .query(
                "SELECT id, name, config, activation_state, generation FROM brassclaw_extensions \
                 WHERE tenant_id = $1 AND activation_state = 'enabled' \
                   AND removed_at IS NULL \
                 ORDER BY updated_at DESC, id",
                &[&self.tenant_id],
            )
            .await
            .map_err(map_pg)?;
        rows.into_iter().map(installation_from_row).collect()
    }

    async fn get_installation(
        &self,
        installation_id: &ExtensionInstallationId,
    ) -> Result<Option<ExtensionInstallation>, ExtensionInstallationError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let row = client
            .query_opt(
                "SELECT id, name, config, activation_state, generation FROM brassclaw_extensions \
                 WHERE id = $1 AND tenant_id = $2 AND removed_at IS NULL",
                &[&installation_id.as_str(), &self.tenant_id],
            )
            .await
            .map_err(map_pg)?;
        match row {
            None => Ok(None),
            Some(r) => Ok(Some(installation_from_row(r)?)),
        }
    }

    async fn upsert_installation(
        &self,
        installation: ExtensionInstallation,
    ) -> Result<(), ExtensionInstallationError> {
        let mut client = brassclaw_pg::transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(map_pool)?,
        );
        let transaction = client.transaction().await.map_err(map_pg)?;
        write_installation(&transaction, &self.tenant_id, &installation, false).await?;
        transaction.commit().await.map_err(map_pg)?;
        client.recycle_after_commit();
        Ok(())
    }

    async fn set_activation_state(
        &self,
        installation_id: &ExtensionInstallationId,
        state: ExtensionActivationState,
    ) -> Result<(), ExtensionInstallationError> {
        let state_str = activation_str(state);
        let mut client = brassclaw_pg::transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(map_pool)?,
        );
        let transaction = client.transaction().await.map_err(map_pg)?;
        let row = transaction
            .query_opt(
                "UPDATE brassclaw_extensions SET activation_state=$1,updated_at=now()
             WHERE id=$2 AND tenant_id=$3 AND removed_at IS NULL RETURNING generation",
                &[&state_str, &installation_id.as_str(), &self.tenant_id],
            )
            .await
            .map_err(map_pg)?
            .ok_or_else(|| ExtensionInstallationError::InstallationNotFound {
                installation_id: installation_id.clone(),
            })?;
        ensure_generation_mutable(&transaction, &self.tenant_id, installation_id, row.get(0))
            .await?;
        transaction.commit().await.map_err(map_pg)?;
        client.recycle_after_commit();
        Ok(())
    }

    async fn delete_installation(
        &self,
        installation_id: &ExtensionInstallationId,
    ) -> Result<(), ExtensionInstallationError> {
        // The conventional soft-delete cannot bypass a retained removal's
        // confirmed owning-service phases. Only advance_removal(Finish) may
        // tombstone an incarnation already claimed by that owner.
        let mut client = brassclaw_pg::transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(map_pool)?,
        );
        let transaction = client.transaction().await.map_err(map_pg)?;
        if let Some(row) = transaction
            .query_opt(
                "UPDATE brassclaw_extensions SET removed_at=now(),updated_at=now()
             WHERE id=$1 AND tenant_id=$2 AND removed_at IS NULL RETURNING generation",
                &[&installation_id.as_str(), &self.tenant_id],
            )
            .await
            .map_err(map_pg)?
        {
            ensure_generation_mutable(&transaction, &self.tenant_id, installation_id, row.get(0))
                .await?;
        }
        transaction.commit().await.map_err(map_pg)?;
        client.recycle_after_commit();
        Ok(())
    }

    async fn delete_manifest(
        &self,
        extension_id: &ExtensionId,
    ) -> Result<(), ExtensionInstallationError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        client
            .execute(
                "DELETE FROM brassclaw_extension_manifests \
                 WHERE tenant_id = $1 AND name = $2",
                &[&self.tenant_id, &extension_id.as_str()],
            )
            .await
            .map_err(map_pg)?;
        Ok(())
    }

    async fn update_health(
        &self,
        installation_id: &ExtensionInstallationId,
        health: ExtensionHealthSnapshot,
    ) -> Result<(), ExtensionInstallationError> {
        let health_val = serde_json::to_value(&health).map_err(map_json)?;
        let client = self.pool.get().await.map_err(map_pool)?;
        client
            .execute(
                "UPDATE brassclaw_extensions \
                 SET config = jsonb_set(config, '{health}', $1), updated_at = now() \
                 WHERE id = $2 AND tenant_id = $3 AND removed_at IS NULL",
                &[&health_val, &installation_id.as_str(), &self.tenant_id],
            )
            .await
            .map_err(map_pg)?;
        Ok(())
    }
}
