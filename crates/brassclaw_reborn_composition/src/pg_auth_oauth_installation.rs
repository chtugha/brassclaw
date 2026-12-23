//! Installed Google originals inside the existing native Auth/Secret owner.
//! The first private input and its actual flow share one installation-fenced
//! transaction. No database connection spans provider I/O.
use super::*;
use crate::auth_flow_custody::StoredAuthFlow;
use crate::oauth_gate::{GoogleOAuthGateProvider, GoogleSetupRequest};
use brassclaw_auth::{
    OAuthSetupInstallation, OAuthSetupMaterialReference, OAuthSetupOriginal, OAuthSetupState,
};
use brassclaw_extensions::{
    ExtensionInstallation, ExtensionInstallationGeneration, ExtensionInstallationId,
    PgExtensionInstallationStore,
};
use brassclaw_secrets::SecretCustodyState;

pub(crate) fn selection(
    scope: &AuthProductScope,
    installation: &ExtensionInstallation,
) -> Result<OAuthSetupInstallation, AuthProductError> {
    Ok(OAuthSetupInstallation {
        tenant_id: scope.resource.tenant_id.clone(),
        installation_id: installation.installation_id().as_str().to_owned(),
        generation: installation
            .generation()
            .ok_or(AuthProductError::BackendConflict)?
            .as_uuid(),
        extension_id: installation.extension_id().clone(),
        manifest_hash: installation
            .manifest_ref()
            .manifest_hash()
            .ok_or(AuthProductError::BackendConflict)?
            .as_str()
            .to_owned(),
    })
}

pub(super) async fn lock_original_installation(
    owner: &PgAuthProductServices,
    transaction: &tokio_postgres::Transaction<'_>,
    document: &StoredAuthFlow,
) -> Result<(), AuthProductError> {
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
    let Some(selected) = selected else {
        // Historical usage and Owned bindings identify only negative removal
        // keys. They never select an installation or grant account authority.
        let mut extensions = Vec::new();
        if let Some(setup) = &document.auth_custody.requirement_setup {
            setup.verify_flow(&document.flow)?;
            extensions.push(setup.requirement().requester_extension().clone());
        }
        if let Some(binding) = &document.flow.update_binding
            && binding.ownership == CredentialOwnership::ExtensionOwned
        {
            extensions.push(
                binding
                    .owner_extension
                    .clone()
                    .ok_or(AuthProductError::BackendConflict)?,
            );
        }
        extensions.sort_by(|a, b| a.as_str().cmp(b.as_str()));
        extensions.dedup();
        let store = PgExtensionInstallationStore::new(
            owner.pool.clone(),
            document.flow.scope.resource.tenant_id.as_str(),
        );
        for extension in extensions {
            store
                .lock_unselected_extension_mutation(
                    transaction,
                    &document.flow.scope.resource,
                    &extension,
                )
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?;
        }
        return Ok(());
    };
    PgExtensionInstallationStore::new(owner.pool.clone(), selected.tenant_id.as_str())
        .lock_selected_installation(
            transaction,
            &document.flow.scope.resource,
            &ExtensionInstallationId::new(selected.installation_id.clone())
                .map_err(|_| AuthProductError::BackendConflict)?,
            ExtensionInstallationGeneration::from_uuid(selected.generation)
                .map_err(|_| AuthProductError::BackendConflict)?,
            &selected.extension_id,
        )
        .await
        .map_err(|_| AuthProductError::BackendUnavailable)
}

impl PgAuthProductServices {
    /// Recheck an already captured task incarnation without selecting a new
    /// manifest or holding a database transaction across credential use.
    pub(crate) async fn check_selected_installation_live(
        &self,
        scope: &AuthProductScope,
        installation: &ExtensionInstallation,
    ) -> Result<(), AuthProductError> {
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(pool_err)?,
        );
        let transaction = client.transaction().await.map_err(db_err)?;
        PgExtensionInstallationStore::new(self.pool.clone(), scope.resource.tenant_id.as_str())
            .lock_selected_installation(
                &transaction,
                &scope.resource,
                installation.installation_id(),
                installation
                    .generation()
                    .ok_or(AuthProductError::BackendConflict)?,
                installation.extension_id(),
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?;
        transaction.commit().await.map_err(db_err)?;
        client.recycle_after_commit();
        Ok(())
    }

    pub(crate) async fn prepare_installed_google_original(
        &self,
        provider: &GoogleOAuthGateProvider,
        request: GoogleSetupRequest,
        installation: &ExtensionInstallation,
    ) -> Result<OAuthSetupState, AuthProductError> {
        self.prepare_native_google_original(provider, request, Some(installation))
            .await
    }

    /// Native setup without known installation provenance. Only the captured
    /// usage/Owned binding supplies a negative removal key; it grants no origin.
    pub(crate) async fn prepare_unselected_google_original(
        &self,
        provider: &GoogleOAuthGateProvider,
        request: GoogleSetupRequest,
    ) -> Result<OAuthSetupState, AuthProductError> {
        self.prepare_native_google_original(provider, request, None)
            .await
    }

    async fn prepare_native_google_original(
        &self,
        provider: &GoogleOAuthGateProvider,
        request: GoogleSetupRequest,
        installation: Option<&ExtensionInstallation>,
    ) -> Result<OAuthSetupState, AuthProductError> {
        let selected = installation
            .map(|i| selection(&request.scope, i))
            .transpose()?;
        if request.selected_installation != selected {
            return Err(AuthProductError::BackendConflict);
        }
        if let Some(original) = provider
            .retained_setup_original(&request.scope, request.flow_id)
            .await?
        {
            request.verify(&original)?;
            return self.prepare_oauth_setup_owned(original, None).await;
        }
        if self
            .read_flow_document(&request.scope, request.flow_id)
            .await?
            .is_some()
        {
            return Err(AuthProductError::BackendConflict);
        }
        let prepared = provider.prepare_setup_candidate(&request).await?;
        let definition = prepared.definition;
        definition.validate()?;
        let handle = crate::oauth_gate::preparation_handle(request.flow_id)?;
        let write: Result<(), AuthProductError> = async {
            let mut client = crate::pg_transaction_client::TransactionClient::from_client(self.pool.get().await.map_err(pool_err)?);
            let transaction = client.transaction().await.map_err(db_err)?;
            // Take the actual flow row before account/secret locks. This exact
            // definition is transaction-local until its authenticated private
            // original and complete custody envelope have also been written.
            let flow = definition.awaiting_flow(crate::clock::auth_now()?)?;
            let pending = StoredAuthFlow::new(flow, definition.update_account_snapshot.clone())?
                .with_requirement_setup(definition.requirement_setup.clone())?;
            match installation {
                Some(installation) => PgExtensionInstallationStore::new(self.pool.clone(), request.scope.resource.tenant_id.as_str())
                    .lock_selected_installation_manifest(&transaction, &request.scope.resource, installation)
                    .await.map_err(|_| AuthProductError::BackendUnavailable)?,
                None => lock_original_installation(self, &transaction, &pending).await?,
            }
            let pending_bytes = serde_json::to_value(&pending).map_err(|_| AuthProductError::BackendUnavailable)?;
            let inserted = transaction.execute(
                "INSERT INTO brassclaw_product_auth_flows (tenant_id,id,user_id,data) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING",
                &[&request.scope.resource.tenant_id.as_str(), &request.flow_id.to_string(), &request.scope.resource.user_id.as_str(), &pending_bytes],
            ).await.map_err(db_err)?;
            if inserted != 1 { return Err(AuthProductError::BackendConflict); }
            if let Some(expected) = &definition.update_account_snapshot {
                let current = callback::locked_account(&transaction, &request.scope, expected.id).await?
                    .ok_or(AuthProductError::CredentialMissing)?.0;
                if &current != expected { return Err(AuthProductError::BackendConflict); }
            }
            if self.secret_store.inspect_record_reference_in_transaction(&transaction, &request.scope.resource, &definition.exchange_use_handle()?)
                .await.map_err(|_| AuthProductError::BackendUnavailable)?.is_some() {
                return Err(AuthProductError::BackendConflict);
            }
            if definition.expires_at <= crate::clock::auth_now()? {
                return Err(AuthProductError::UnknownOrExpiredFlow);
            }
            let context = definition.preparation_context();
            let metadata = self.secret_store.put_original_in_transaction(
                &transaction, request.scope.resource.clone(), handle.clone(), prepared.material, context.clone(),
            ).await.map_err(|_| AuthProductError::BackendUnavailable)?.ok_or(AuthProductError::BackendConflict)?;
            if metadata.scope != request.scope.resource || metadata.handle != handle
                || metadata.state != (SecretCustodyState::Original { context }) {
                return Err(AuthProductError::BackendConflict);
            }
            let original = OAuthSetupOriginal {
                definition: definition.clone(),
                preparation: OAuthSetupMaterialReference { handle: metadata.handle, reference: metadata.reference },
            };
            let (flow, auth_custody) = brassclaw_auth::AuthFlowCustody::prepared_oauth_setup(original, None, crate::clock::auth_now()?)?;
            let document = StoredAuthFlow { flow, auth_custody, manual_installation: None, fs_callback_publication: None, native_callback: None };
            callback::save_flow(&transaction, &document, 0).await?;
            transaction.commit().await.map_err(db_err)?;
            client.recycle_after_commit();
            Ok(())
        }.await;
        // A competing first writer or unknown COMMIT reply is resolved against
        // the original. Never replace its random client/PKCE state or delete it.
        let original = provider
            .retained_setup_original(&request.scope, request.flow_id)
            .await?
            .ok_or_else(|| write.err().unwrap_or(AuthProductError::BackendUnavailable))?;
        request.verify(&original)?;
        let state = self
            .read_oauth_setup_owned(&request.scope, request.flow_id)
            .await?
            .ok_or(AuthProductError::BackendUnavailable)?;
        state.original.verify(&original)?;
        Ok(state)
    }
}

#[cfg(test)]
#[path = "pg_auth_oauth_installation_tests.rs"]
mod tests;
