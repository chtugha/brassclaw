//! Private account custody in the existing native Auth owner. Installation IDs
//! come from an already captured setup original; this is neither a selector for
//! today's installation nor an account/secret/Tool permission.
use crate::auth_flow_custody::{SelectedManualInstallation, StoredAuthFlow};
use crate::credential_cleanup_custody::CredentialCleanupReceipt;
use brassclaw_auth::{
    AuthProductError, AuthProductScope, CredentialAccount, CredentialAccountId,
    CredentialAccountOwnerScope, CredentialOwnership, OAuthSetupInstallation,
};
use brassclaw_extensions::{ExtensionInstallationGeneration, ExtensionInstallationId};
use brassclaw_host_api::{ExtensionId, TenantId};
use serde::{Deserialize, Serialize};

const KIND: &str = "credential-account-installation/1";

/// A retained setup incarnation. A missing historical field remains unknown;
/// neither absence nor a current installation lookup establishes this original.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AccountInstallation {
    kind: String,
    tenant_id: TenantId,
    installation_id: ExtensionInstallationId,
    generation: ExtensionInstallationGeneration,
    extension_id: ExtensionId,
}

impl AccountInstallation {
    pub(super) fn from_manual(
        account: &CredentialAccount,
        selected: Option<&SelectedManualInstallation>,
    ) -> Result<Option<Self>, AuthProductError> {
        if account.ownership != CredentialOwnership::ExtensionOwned {
            return Ok(None);
        }
        // Existing historical/unmanaged setup operations retain their original
        // meaning outside the managed operation. Absence stays unknown; it is
        // neither an inferred unmanaged grant nor a new installation original.
        let Some(selected) = selected else {
            return Ok(None);
        };
        if selected.kind != "manual-installation-generation/1" {
            return Err(AuthProductError::BackendConflict);
        }
        let original = Self {
            kind: KIND.into(),
            tenant_id: selected.tenant_id.clone(),
            installation_id: selected.installation_id.clone(),
            generation: selected.generation,
            extension_id: selected.extension_id.clone(),
        };
        original.verify_account(account)?;
        Ok(Some(original))
    }

    pub(super) fn from_flow(
        account: &CredentialAccount,
        document: &StoredAuthFlow,
    ) -> Result<Option<Self>, AuthProductError> {
        if account.ownership != CredentialOwnership::ExtensionOwned {
            return Ok(None);
        }
        let selected = if let Some(original) = document.auth_custody.oauth_setup.as_deref() {
            original.validate()?;
            original.definition.verify_flow(&document.flow)?;
            original.definition.selected_installation.as_ref()
        } else if let Some(action) = &document.auth_custody.dcr_registration {
            document
                .auth_custody
                .dcr_original_state(&document.flow, &action.original)?
                .ok_or(AuthProductError::BackendConflict)?;
            action.original.selected_installation.as_ref()
        } else {
            None
        };
        selected
            .map(|selected| Self::from_oauth(account, selected))
            .transpose()
    }

    fn from_oauth(
        account: &CredentialAccount,
        selected: &OAuthSetupInstallation,
    ) -> Result<Self, AuthProductError> {
        let original = Self {
            kind: KIND.into(),
            tenant_id: selected.tenant_id.clone(),
            installation_id: ExtensionInstallationId::new(selected.installation_id.clone())
                .map_err(|_| AuthProductError::BackendConflict)?,
            generation: ExtensionInstallationGeneration::from_uuid(selected.generation)
                .map_err(|_| AuthProductError::BackendConflict)?,
            extension_id: selected.extension_id.clone(),
        };
        original.verify_account(account)?;
        Ok(original)
    }

    pub(super) fn verify_account(
        &self,
        account: &CredentialAccount,
    ) -> Result<(), AuthProductError> {
        if self.kind != KIND {
            return Err(AuthProductError::BackendUnavailable);
        }
        if self.tenant_id != account.scope.resource.tenant_id
            || account.ownership != CredentialOwnership::ExtensionOwned
            || account.owner_extension.as_ref() != Some(&self.extension_id)
        {
            return Err(AuthProductError::CrossScopeDenied);
        }
        Ok(())
    }

    /// Keep this already captured account incarnation live through a fresh
    /// admission/publication. Call before account, journal or secret locks;
    /// returned issuer outcomes are recorded independently of this fence.
    pub(super) async fn lock_for_account(
        &self,
        owner: &super::PgAuthProductServices,
        transaction: &tokio_postgres::Transaction<'_>,
        account: &CredentialAccount,
    ) -> Result<(), AuthProductError> {
        self.verify_account(account)?;
        brassclaw_extensions::PgExtensionInstallationStore::new(
            owner.pool.clone(),
            self.tenant_id.as_str(),
        )
        .lock_selected_installation(
            transaction,
            &account.scope.resource,
            &self.installation_id,
            self.generation,
            &self.extension_id,
        )
        .await
        .map_err(|_| AuthProductError::BackendUnavailable)
    }
}

/// Storage only. Public account projections continue to serialize the existing
/// redacted Auth DTOs, never this envelope or its cleanup/origin metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct StoredAccount {
    #[serde(flatten)]
    pub(super) account: CredentialAccount,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) auth_lifecycle_cleanup: Vec<CredentialCleanupReceipt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) auth_installation_origin: Option<AccountInstallation>,
}

impl StoredAccount {
    pub(super) fn validate(
        &self,
        scope: &AuthProductScope,
        id: CredentialAccountId,
    ) -> Result<(), AuthProductError> {
        if self.account.id != id
            || !CredentialAccountOwnerScope::from_scope(scope).matches(&self.account)
        {
            return Err(AuthProductError::CrossScopeDenied);
        }
        if let Some(original) = &self.auth_installation_origin {
            original.verify_account(&self.account)?;
        }
        for receipt in &self.auth_lifecycle_cleanup {
            receipt.validate(&self.account)?;
        }
        Ok(())
    }
}

/// Replace ordinary account fields, retaining only the two named custody
/// fields. A captured publication may provide its new installation original;
/// ordinary writers cannot erase it by serializing the public account alone.
/// Do not merge the old whole document: that would retain stale secret fields.
pub(super) const UPDATE_ACCOUNT_DATA: &str = "jsonb_set(
    CASE
        WHEN $3::jsonb ? 'auth_installation_origin' THEN $3::jsonb
        WHEN data ? 'auth_installation_origin' THEN jsonb_set(
            $3::jsonb, '{auth_installation_origin}', data->'auth_installation_origin', true)
        ELSE $3::jsonb
    END,
    '{auth_lifecycle_cleanup}',
    COALESCE(data->'auth_lifecycle_cleanup', '[]'::jsonb), true)";

// Generic existing-account mutations reuse the captured account origin. This
// does not select an installation for absent historical metadata or close the
// separate fresh generic-account admission contract.
impl super::PgAuthProductServices {
    pub(super) async fn write_existing_account(
        &self,
        account: &CredentialAccount,
        expected_revision: i64,
    ) -> Result<(), AuthProductError> {
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(super::pool_err)?,
        );
        let transaction = client.transaction().await.map_err(super::db_err)?;
        let row = transaction
            .query_opt(
                "SELECT data,revision FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2",
                &[&account.scope.resource.tenant_id.as_str(), &account.id.to_string()],
            )
            .await
            .map_err(super::db_err)?
            .ok_or(AuthProductError::CredentialMissing)?;
        let mut document: StoredAccount =
            serde_json::from_value(row.get(0)).map_err(|_| AuthProductError::BackendUnavailable)?;
        document.validate(&account.scope, account.id)?;
        if !brassclaw_auth::scope_matches(&account.scope, &document.account.scope) {
            return Err(AuthProductError::CrossScopeDenied);
        }
        if row.get::<_, i64>(1) != expected_revision {
            return Err(AuthProductError::BackendConflict);
        }
        let mut revocation_comparison = account.clone();
        revocation_comparison.status = document.account.status;
        revocation_comparison.updated_at = document.account.updated_at;
        let pure_revocation = account.status == brassclaw_auth::CredentialAccountStatus::Revoked
            && revocation_comparison == document.account;
        if !pure_revocation {
            if let Some(origin) = &document.auth_installation_origin {
                origin
                    .lock_for_account(self, &transaction, &document.account)
                    .await?;
            } else {
                self.lock_unselected_owned_account(&transaction, &document.account)
                    .await?;
            }
        }
        document.account = account.clone();
        document.validate(&account.scope, account.id)?;
        let value =
            serde_json::to_value(account).map_err(|_| AuthProductError::BackendUnavailable)?;
        let query = format!(
            "UPDATE brassclaw_product_auth_accounts SET data={UPDATE_ACCOUNT_DATA},user_id=$4,revision=revision+1,updated_at=NOW() WHERE tenant_id=$1 AND id=$2 AND revision=$5"
        );
        let changed = transaction
            .execute(
                &query,
                &[
                    &account.scope.resource.tenant_id.as_str(),
                    &account.id.to_string(),
                    &value,
                    &account.scope.resource.user_id.as_str(),
                    &expected_revision,
                ],
            )
            .await
            .map_err(super::db_err)?;
        if changed != 1 {
            return Err(AuthProductError::BackendConflict);
        }
        // A missing commit acknowledgement remains unavailable. The shared
        // transaction owner retires that connection; never repeat with a
        // newly read revision or infer that the mutation rolled back.
        transaction.commit().await.map_err(super::db_err)?;
        client.recycle_after_commit();
        Ok(())
    }
}

impl super::PgAuthProductServices {
    pub(super) async fn lock_unselected_owned_account(
        &self,
        transaction: &tokio_postgres::Transaction<'_>,
        account: &CredentialAccount,
    ) -> Result<(), AuthProductError> {
        if account.ownership != CredentialOwnership::ExtensionOwned {
            return Ok(());
        }
        let extension = account
            .owner_extension
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        brassclaw_extensions::PgExtensionInstallationStore::new(
            self.pool.clone(),
            account.scope.resource.tenant_id.as_str(),
        )
        .lock_unselected_extension_mutation(transaction, &account.scope.resource, extension)
        .await
        .map_err(|_| AuthProductError::BackendUnavailable)
    }

    pub(super) async fn write_new_owned_account(
        &self,
        account: &CredentialAccount,
    ) -> Result<(), AuthProductError> {
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(super::pool_err)?,
        );
        let transaction = client.transaction().await.map_err(super::db_err)?;
        self.lock_unselected_owned_account(&transaction, account)
            .await?;
        let data =
            serde_json::to_value(account).map_err(|_| AuthProductError::BackendUnavailable)?;
        let changed = transaction.execute(
            "INSERT INTO brassclaw_product_auth_accounts (tenant_id,id,data,user_id) VALUES ($1,$2,$3,$4) ON CONFLICT (tenant_id,id) DO NOTHING",
            &[&account.scope.resource.tenant_id.as_str(), &account.id.to_string(), &data, &account.scope.resource.user_id.as_str()],
        ).await.map_err(super::db_err)?;
        if changed != 1 {
            return Err(AuthProductError::BackendConflict);
        }
        // An unknown acknowledgement is not proof of rollback or permission to
        // generate a replacement identity. The shared client owner retires it.
        transaction.commit().await.map_err(super::db_err)?;
        client.recycle_after_commit();
        Ok(())
    }
}
