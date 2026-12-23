//! Completed DCR cleanup requires the actual account owner's confirmed removal
//! receipts. The existing flow owns this disposition; no issuer I/O occurs here.
use super::*;
use crate::auth_flow_custody::StoredAuthFlow;
use brassclaw_auth::{DcrRegistrationOriginal, DcrRegistrationState, DcrUninstallCleanup};
use sha2::{Digest, Sha256};

fn retained(
    document: &StoredAuthFlow,
    original: &DcrRegistrationOriginal,
) -> Result<DcrRegistrationState, AuthProductError> {
    document
        .auth_custody
        .dcr_original_state(&document.flow, original)?
        .ok_or(AuthProductError::BackendConflict)
}

fn same_removal(
    state: DcrRegistrationState,
    removal_id: uuid::Uuid,
) -> Result<DcrRegistrationState, AuthProductError> {
    if state
        .action
        .uninstall_cleanup
        .as_ref()
        .is_none_or(|selected| selected.removal_id != removal_id)
    {
        return Err(AuthProductError::BackendConflict);
    }
    Ok(state)
}

impl PgAuthProductServices {
    pub(super) async fn require_dcr_uninstall_cleanup_owned(
        &self,
        original: &DcrRegistrationOriginal,
        removal_id: uuid::Uuid,
    ) -> Result<DcrRegistrationState, AuthProductError> {
        if removal_id.is_nil() {
            return Err(AuthProductError::BackendConflict);
        }
        // Existing exact disposition wins before mutable account/phase reads.
        // This is preparation readback only, never DELETE dispatch authority.
        let before = self
            .read_dcr_original(&original.scope, original.flow_id)
            .await?
            .ok_or(AuthProductError::BackendConflict)?;
        before.action.original.verify(original)?;
        if before.action.uninstall_cleanup.is_some() {
            return same_removal(before, removal_id);
        }

        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(pool_err)?,
        );
        let tx = client.transaction().await.map_err(db_err)?;
        let tenant = original.scope.resource.tenant_id.as_str();
        // Lifecycle custody precedes flow -> account -> secret observation.
        // No installation is freshly selected and no transaction spans egress.
        let removal = tx.query_opt("SELECT generation,extension_id,initiated_by,phase,accounts_complete,auth_originals_complete
            FROM brassclaw_extension_removals WHERE tenant_id=$1 AND removal_id=$2 FOR SHARE",
            &[&tenant,&removal_id]).await.map_err(db_err)?.ok_or(AuthProductError::BackendConflict)?;
        let initiator: brassclaw_host_api::ResourceScope =
            serde_json::from_value(removal.get("initiated_by"))
                .map_err(|_| AuthProductError::BackendUnavailable)?;
        if initiator.tenant_id != original.scope.resource.tenant_id
            || removal.get::<_, String>("phase") != "removing"
            || !removal.get::<_, bool>("accounts_complete")
            || removal.get::<_, bool>("auth_originals_complete")
        {
            return Err(AuthProductError::BackendConflict);
        }
        let extension =
            brassclaw_host_api::ExtensionId::new(removal.get::<_, String>("extension_id"))
                .map_err(|_| AuthProductError::BackendUnavailable)?;
        let row = tx
            .query_opt(
                "SELECT data,revision,user_id FROM brassclaw_product_auth_flows
            WHERE tenant_id=$1 AND id=$2 FOR UPDATE",
                &[&tenant, &original.flow_id.to_string()],
            )
            .await
            .map_err(db_err)?
            .ok_or(AuthProductError::BackendConflict)?;
        let mut document: StoredAuthFlow =
            serde_json::from_value(row.get(0)).map_err(|_| AuthProductError::BackendUnavailable)?;
        let revision: i64 = row.get(1);
        if document.flow.scope != original.scope
            || document.flow.scope.resource.user_id.as_str() != row.get::<_, String>(2)
        {
            return Err(AuthProductError::CrossScopeDenied);
        }
        let before = retained(&document, original)?;
        if before.action.uninstall_cleanup.is_some() {
            let result = same_removal(before, removal_id)?;
            tx.commit().await.map_err(db_err)?;
            client.recycle_after_commit();
            return Ok(result);
        }
        let account_id = document
            .flow
            .credential_account_id
            .ok_or(AuthProductError::BackendConflict)?;
        let row = tx
            .query_opt(
                "SELECT data,revision,user_id FROM brassclaw_product_auth_accounts
            WHERE tenant_id=$1 AND id=$2 FOR UPDATE",
                &[&tenant, &account_id.to_string()],
            )
            .await
            .map_err(db_err)?
            .ok_or(AuthProductError::CredentialMissing)?;
        let account: account_installation::StoredAccount =
            serde_json::from_value(row.get(0)).map_err(|_| AuthProductError::BackendUnavailable)?;
        account.validate(&original.scope, account_id)?;
        if account.account.scope.resource.user_id.as_str() != row.get::<_, String>(2)
            || account.account.provider != original.provider
            || account.account.status != CredentialAccountStatus::Revoked
            || account.account.ownership != CredentialOwnership::ExtensionOwned
            || account.account.owner_extension.as_ref() != Some(&extension)
            || account.account.access_secret.is_some()
            || account.account.refresh_secret.is_some()
        {
            return Err(AuthProductError::CrossScopeDenied);
        }
        let receipt = account
            .auth_lifecycle_cleanup
            .iter()
            .rev()
            .find(|receipt| {
                receipt.extension_id == extension
                    && receipt.confirmed()
                    && !receipt.handles().is_empty()
            })
            .ok_or(AuthProductError::BackendConflict)?;
        // A JSON confirmation alone cannot stand in for the actual encrypted
        // closures. Authenticate every exact selected identity, without reading
        // raw values or manufacturing a new closure for a missing record.
        for target in &receipt.targets {
            let metadata = self
                .secret_store
                .custody_in_transaction(&tx, &target.scope, &target.handle)
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
                .ok_or(AuthProductError::BackendConflict)?;
            if metadata.handle != target.handle
                || target.confirmed.as_ref() != Some(&metadata.reference)
                || !target.expected.accepts(&target.scope, &metadata)
            {
                return Err(AuthProductError::BackendConflict);
            }
        }
        let selected = DcrUninstallCleanup {
            format: "dcr-uninstall-cleanup/1".into(),
            tenant_id: original.scope.resource.tenant_id.clone(),
            removal_id,
            removal_generation: removal.get("generation"),
            extension_id: extension,
            account_id,
            account_revision: u64::try_from(row.get::<_, i64>(1))
                .map_err(|_| AuthProductError::BackendUnavailable)?,
            account_cleanup_sha256: format!(
                "{:x}",
                Sha256::digest(
                    serde_json::to_vec(receipt)
                        .map_err(|_| AuthProductError::BackendUnavailable)?
                )
            ),
        };
        let after = document.auth_custody.require_dcr_uninstall_cleanup(
            &document.flow,
            original,
            selected,
            crate::clock::auth_now()?,
        )?;
        let data =
            serde_json::to_value(&document).map_err(|_| AuthProductError::BackendUnavailable)?;
        let changed=tx.execute("UPDATE brassclaw_product_auth_flows SET data=$3,revision=revision+1,updated_at=now()
            WHERE tenant_id=$1 AND id=$2 AND revision=$4",&[&tenant,&original.flow_id.to_string(),&data,&revision])
            .await.map_err(db_err)?;
        if changed != 1 {
            return Err(AuthProductError::BackendConflict);
        }
        // An unknown reply is an error. A later call reads this exact disposition
        // before any new mutation; it cannot create a provider dispatch claim.
        tx.commit().await.map_err(db_err)?;
        client.recycle_after_commit();
        Ok(after)
    }
}
