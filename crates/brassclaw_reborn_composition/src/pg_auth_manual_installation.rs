//! Managed manual setup custody within the existing native Auth owner.
use super::*;
pub(super) use crate::auth_flow_custody::SelectedManualInstallation;
use brassclaw_extensions::{ExtensionInstallation, PgExtensionInstallationStore};

const KIND: &str = "manual-installation-generation/1";

impl SelectedManualInstallation {
    pub(super) fn from_selection(
        request: &ManualTokenSetupRequest,
        installation: &ExtensionInstallation,
    ) -> Result<Self, AuthProductError> {
        let selected = Self {
            kind: KIND.into(),
            tenant_id: request.scope.resource.tenant_id.clone(),
            installation_id: installation.installation_id().clone(),
            generation: installation
                .generation()
                .ok_or(AuthProductError::BackendConflict)?,
            extension_id: installation.extension_id().clone(),
        };
        selected.verify(&request.scope, request.requirement_setup.as_deref())?;
        Ok(selected)
    }

    pub(super) fn verify(
        &self,
        scope: &AuthProductScope,
        setup: Option<&brassclaw_auth::CredentialRequirementSetup>,
    ) -> Result<(), AuthProductError> {
        if self.kind != KIND || self.tenant_id != scope.resource.tenant_id {
            return Err(AuthProductError::BackendConflict);
        }
        let setup = setup.ok_or(AuthProductError::BackendConflict)?;
        if setup.requirement().requester_extension() != &self.extension_id {
            return Err(AuthProductError::BackendConflict);
        }
        Ok(())
    }

    pub(super) async fn lock(
        &self,
        owner: &PgAuthProductServices,
        transaction: &tokio_postgres::Transaction<'_>,
        scope: &AuthProductScope,
    ) -> Result<(), AuthProductError> {
        // The actual Auth pool supplies this same transaction. No new store
        // authority, mutable selector or connection is acquired across HTTP.
        PgExtensionInstallationStore::new(owner.pool.clone(), self.tenant_id.as_str())
            .lock_selected_installation(
                transaction,
                &scope.resource,
                &self.installation_id,
                self.generation,
                &self.extension_id,
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)
    }
}

impl PgAuthProductServices {
    /// Read the original selection before taking flow/account/secret locks.
    /// The caller compares it to the later locked interaction before writing.
    pub(super) async fn selected_manual_installation(
        &self,
        transaction: &tokio_postgres::Transaction<'_>,
        scope: &AuthProductScope,
        interaction: AuthInteractionId,
    ) -> Result<Option<SelectedManualInstallation>, AuthProductError> {
        let Some(row) = transaction
            .query_opt(
                "SELECT data FROM brassclaw_product_auth_interactions
                 WHERE tenant_id=$1 AND id=$2",
                &[&scope.resource.tenant_id.as_str(), &interaction.to_string()],
            )
            .await
            .map_err(db_err)?
        else {
            return Ok(None);
        };
        let pending: StoredManualTokenInteraction =
            serde_json::from_value(row.get(0)).map_err(|_| AuthProductError::BackendUnavailable)?;
        if pending.id != interaction || !scope_matches(scope, &pending.scope) {
            return Err(AuthProductError::CrossScopeDenied);
        }
        if let Some(selected) = &pending.selected_installation {
            selected.verify(scope, pending.requirement_setup.as_deref())?;
        }
        Ok(pending.selected_installation)
    }
}

#[cfg(test)]
#[path = "pg_auth_manual_installation_tests.rs"]
mod tests;
