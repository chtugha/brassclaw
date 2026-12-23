//! Local Manual source retirement through its existing native publication owner.
//! An authenticated closed child/source edge supplies the exact provenance.
use super::*;
use brassclaw_extensions::ExtensionRemoval;
use brassclaw_secrets::SecretIdentityClosure;

impl PgAuthProductServices {
    pub(crate) async fn retire_manual_original_for_uninstall(
        &self,
        removal: &ExtensionRemoval,
        scope: &AuthProductScope,
        identity: ManualTokenSetupIdentity,
    ) -> Result<(), AuthProductError> {
        if removal.tenant_id() != &scope.resource.tenant_id {
            return Err(AuthProductError::CrossScopeDenied);
        }
        let handle = original_handle(identity.interaction_id)?;
        // Inspect metadata without holding a secret lock before flow/account
        // locks. The exact close below rechecks this original generation.
        let metadata = self
            .secret_store
            .custody(&scope.resource, &handle)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        if metadata.scope != scope.resource || metadata.handle != handle {
            return Err(AuthProductError::CrossScopeDenied);
        }
        let (reference, context, retired) = match metadata.state {
            SecretCustodyState::Original { context } => (metadata.reference, context, false),
            SecretCustodyState::RetiredOriginal {
                original_reference,
                context,
            } => (original_reference, context, true),
            _ => return Err(AuthProductError::BackendConflict),
        };
        let publication: ManualPublication = serde_json::from_value(context.clone())
            .map_err(|_| AuthProductError::BackendConflict)?;
        publication.verify(scope, identity.interaction_id)?;
        let original_flow = publication
            .flow
            .as_ref()
            .filter(|flow| flow.id == identity.flow_id)
            .ok_or(AuthProductError::BackendConflict)?;
        let extension = removal.installation().extension_id();
        if publication.account.ownership != CredentialOwnership::ExtensionOwned
            || publication.account.owner_extension.as_ref() != Some(extension)
        {
            return Err(AuthProductError::CrossScopeDenied);
        }

        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(pool_err)?,
        );
        let tx = client.transaction().await.map_err(db_err)?;
        let tenant = scope.resource.tenant_id.as_str();
        let row = tx
            .query_opt(
                "SELECT generation,installation_id,extension_id,initiated_by,
            phase,accounts_complete,auth_originals_complete FROM brassclaw_extension_removals
            WHERE tenant_id=$1 AND removal_id=$2 FOR SHARE",
                &[&tenant, &removal.removal_id()],
            )
            .await
            .map_err(db_err)?
            .ok_or(AuthProductError::BackendConflict)?;
        let initiator: brassclaw_host_api::ResourceScope =
            serde_json::from_value(row.get("initiated_by"))
                .map_err(|_| AuthProductError::BackendUnavailable)?;
        if initiator.tenant_id != scope.resource.tenant_id
            || row.get::<_, uuid::Uuid>("generation")
                != removal
                    .installation()
                    .generation()
                    .ok_or(AuthProductError::BackendConflict)?
                    .as_uuid()
            || row.get::<_, String>("installation_id")
                != removal.installation().installation_id().as_str()
            || row.get::<_, String>("extension_id") != extension.as_str()
            || !row.get::<_, bool>("accounts_complete")
            || !matches!(row.get::<_, &str>("phase"), "removing" | "removed")
            || (!retired
                && (row.get::<_, String>("phase") != "removing"
                    || row.get::<_, bool>("auth_originals_complete")))
        {
            return Err(AuthProductError::BackendConflict);
        }
        // Match native submission ordering: flow, interaction, account, secrets.
        let (document, _) = manual_flow(&tx, scope, identity.interaction_id)
            .await?
            .ok_or(AuthProductError::BackendConflict)?;
        publication.verify_flow_custody(&document)?;
        let mut comparable = document.flow;
        comparable.continuation_emitted_at = original_flow.continuation_emitted_at;
        comparable.updated_at = original_flow.updated_at;
        if &comparable != original_flow {
            return Err(AuthProductError::BackendConflict);
        }
        let row = tx
            .query_opt(
                "SELECT data,user_id FROM brassclaw_product_auth_interactions
            WHERE tenant_id=$1 AND id=$2 FOR UPDATE",
                &[&tenant, &identity.interaction_id.to_string()],
            )
            .await
            .map_err(db_err)?
            .ok_or(AuthProductError::BackendConflict)?;
        let mut interaction: StoredManualTokenInteraction =
            serde_json::from_value(row.get(0)).map_err(|_| AuthProductError::BackendUnavailable)?;
        if interaction.scope.resource.user_id.as_str() != row.get::<_, String>(1)
            || interaction.consumed_at != Some(publication.account.updated_at)
        {
            return Err(AuthProductError::BackendConflict);
        }
        interaction.consumed_at = None;
        if interaction != publication.interaction {
            return Err(AuthProductError::BackendConflict);
        }
        let row = tx
            .query_opt(
                "SELECT data,user_id FROM brassclaw_product_auth_accounts
            WHERE tenant_id=$1 AND id=$2 FOR UPDATE",
                &[&tenant, &publication.account.id.to_string()],
            )
            .await
            .map_err(db_err)?
            .ok_or(AuthProductError::BackendConflict)?;
        let account: super::super::account_installation::StoredAccount =
            serde_json::from_value(row.get(0)).map_err(|_| AuthProductError::BackendUnavailable)?;
        account.validate(scope, publication.account.id)?;
        if account.account.scope.resource.user_id.as_str() != row.get::<_, String>(1)
            || (!retired
                && (account.account.status != CredentialAccountStatus::Revoked
                    || account.account.ownership != CredentialOwnership::ExtensionOwned
                    || account.account.owner_extension.as_ref() != Some(extension)
                    || account.account.access_secret.is_some()
                    || account.account.refresh_secret.is_some()))
        {
            return Err(AuthProductError::BackendConflict);
        }
        let receipt = account
            .auth_lifecycle_cleanup
            .iter()
            .find(|receipt| {
                receipt.confirmed() && &receipt.extension_id == extension
                && receipt.scope == publication.account.scope
                && receipt.account_id == publication.account.id
                && receipt.provider == publication.account.provider
                && receipt.original_access == publication.account.access_secret
                && receipt.original_refresh == publication.account.refresh_secret
                && receipt.targets.iter().any(|target| {
                    Some(&target.handle) == publication.account.access_secret.as_ref()
                        && matches!(&target.expected, SecretIdentityClosure::Retained { source, .. }
                            if source.scope == scope.resource && source.handle == handle
                                && source.reference == reference)
                })
            })
            .ok_or(AuthProductError::BackendConflict)?;
        for target in &receipt.targets {
            let actual = self
                .secret_store
                .custody_in_transaction(&tx, &target.scope, &target.handle)
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
                .ok_or(AuthProductError::BackendConflict)?;
            if actual.handle != target.handle
                || target.confirmed.as_ref() != Some(&actual.reference)
                || !target.expected.accepts(&target.scope, &actual)
            {
                return Err(AuthProductError::BackendConflict);
            }
        }
        let expected = SecretIdentityClosure::Original { reference, context };
        let actual = self
            .secret_store
            .close_identity_in_transaction(
                &tx,
                scope.resource.clone(),
                handle.clone(),
                expected.clone(),
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        if actual.handle != handle || !expected.accepts(&scope.resource, &actual) {
            return Err(AuthProductError::BackendConflict);
        }
        // The authenticated retired original and closed child retain the local
        // result. Unknown commit replies stay errors; a retry verifies those
        // originals, never raw input, current setup or another issuer dispatch.
        tx.commit().await.map_err(db_err)?;
        client.recycle_after_commit();
        Ok(())
    }
}
