//! A lifecycle fence within the caller's existing native transaction.
use super::{PgExtensionInstallationStore, installation_from_row};
use crate::{
    ExtensionId, ExtensionInstallation, ExtensionInstallationGeneration, ExtensionInstallationId,
};
use brassclaw_host_api::ResourceScope;
use tokio_postgres::Transaction;

/// A technical lifecycle refusal, not missing credentials or an Auth request.
/// No backend diagnostics or selected identity are exposed through this error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("selected installation generation is unavailable or removing")]
pub struct SelectedInstallationUnavailable;

impl PgExtensionInstallationStore {
    /// Keep a previously selected incarnation live through this transaction.
    /// This does not select an installation, establish unmanaged provenance or
    /// grant Auth/Tool permission. The caller retains its own authority checks.
    ///
    /// Use the same database/transaction as the publication, before acquiring
    /// flow, account or secret locks. The row lock lasts until transaction end;
    /// never hold the transaction over provider/network I/O or reuse a success
    /// as permission for a later transaction.
    pub async fn lock_selected_installation(
        &self,
        transaction: &Transaction<'_>,
        scope: &ResourceScope,
        installation_id: &ExtensionInstallationId,
        generation: ExtensionInstallationGeneration,
        extension_id: &ExtensionId,
    ) -> Result<(), SelectedInstallationUnavailable> {
        self.lock_selected_installation_original(
            transaction,
            scope,
            installation_id,
            generation,
            extension_id,
        )
        .await
        .map(|_| ())
    }

    /// Fence a new admission against the exact initially selected manifest.
    /// A same-generation package upgrade is distinct from removal/reinstall.
    /// Already accepted originals use their retained contracts and the generation
    /// fence above; this check does not reselect or invalidate those originals.
    pub async fn lock_selected_installation_manifest(
        &self,
        transaction: &Transaction<'_>,
        scope: &ResourceScope,
        selected: &ExtensionInstallation,
    ) -> Result<(), SelectedInstallationUnavailable> {
        if selected.manifest_ref().manifest_hash().is_none() {
            return Err(SelectedInstallationUnavailable);
        }
        let actual = self
            .lock_selected_installation_original(
                transaction,
                scope,
                selected.installation_id(),
                selected
                    .generation()
                    .ok_or(SelectedInstallationUnavailable)?,
                selected.extension_id(),
            )
            .await?;
        if actual.manifest_ref() != selected.manifest_ref() {
            return Err(SelectedInstallationUnavailable);
        }
        Ok(())
    }

    async fn lock_selected_installation_original(
        &self,
        transaction: &Transaction<'_>,
        scope: &ResourceScope,
        installation_id: &ExtensionInstallationId,
        generation: ExtensionInstallationGeneration,
        extension_id: &ExtensionId,
    ) -> Result<ExtensionInstallation, SelectedInstallationUnavailable> {
        if scope.tenant_id.as_str() != self.tenant_id {
            return Err(SelectedInstallationUnavailable);
        }
        let row = transaction
            .query_opt(
                "SELECT id,name,config,activation_state,generation FROM brassclaw_extensions
                 WHERE tenant_id=$1 AND id=$2 AND generation=$3 AND name=$4
                 AND removed_at IS NULL FOR SHARE",
                &[
                    &self.tenant_id,
                    &installation_id.as_str(),
                    &generation.as_uuid(),
                    &extension_id.as_str(),
                ],
            )
            .await
            .map_err(|_| SelectedInstallationUnavailable)?
            .ok_or(SelectedInstallationUnavailable)?;
        let installation =
            installation_from_row(row).map_err(|_| SelectedInstallationUnavailable)?;
        if installation.installation_id() != installation_id
            || installation.extension_id() != extension_id
            || installation.generation() != Some(generation)
        {
            return Err(SelectedInstallationUnavailable);
        }
        // A combined NOT EXISTS can retain its pre-wait statement snapshot.
        // Read after acquiring the row lock. Higher-isolation stale snapshots
        // refuse the changed row lock instead of admitting publication.
        let row = transaction
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM brassclaw_extension_removals
                 WHERE tenant_id=$1 AND installation_id=$2 AND generation=$3)",
                &[
                    &self.tenant_id,
                    &installation_id.as_str(),
                    &generation.as_uuid(),
                ],
            )
            .await
            .map_err(|_| SelectedInstallationUnavailable)?;
        if row
            .try_get::<_, bool>(0)
            .map_err(|_| SelectedInstallationUnavailable)?
        {
            return Err(SelectedInstallationUnavailable);
        }
        Ok(installation)
    }
}
