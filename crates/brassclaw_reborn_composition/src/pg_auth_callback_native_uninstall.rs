//! Close an applied callback's private bytes only after exact Owned cleanup.
//! Publication metadata remains readable; unknown issuer effects are not closed.
use super::*;
use brassclaw_extensions::ExtensionRemoval;
use brassclaw_secrets::{SecretCustodyMetadata, SecretIdentityClosure};

fn output_was_closed(
    target: &crate::credential_cleanup_custody::CredentialCleanupTarget,
    source: &SecretCustodySource,
) -> bool {
    target.scope == source.scope
        && target.handle == source.handle
        && match &target.expected {
            SecretIdentityClosure::Original { reference, .. }
            | SecretIdentityClosure::Ordinary { reference, .. }
            | SecretIdentityClosure::Retained { reference, .. } => reference == &source.reference,
            SecretIdentityClosure::Absent { .. } => false,
        }
}

fn retired_original(actual: &SecretCustodyMetadata) -> bool {
    matches!(actual.state, SecretCustodyState::RetiredOriginal { .. })
}

type CallbackPrivateClosure = (
    brassclaw_host_api::ResourceScope,
    SecretHandle,
    SecretIdentityClosure,
);

impl PgAuthProductServices {
    /// Read exact authenticated private identities without consulting today's
    /// account projection. Reads acquire no secret lock before the account.
    async fn native_callback_private_closures(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        custody: &NativeOAuthCallbackCustody,
        reference: &OAuthCallbackReference,
    ) -> Result<(Vec<CallbackPrivateClosure>, bool), AuthProductError> {
        let preparation = custody
            .preparation
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let transport = custody
            .transport
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let response = custody
            .response
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let publication = &custody
            .projection
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?
            .publication;
        let actual = self
            .secret_store
            .custody_in_transaction(tx, &publication.scope, &publication.handle)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        let publication_context =
            super::super::super::http_original::original_context(actual, publication)?;
        let mut closures = Vec::new();
        let mut already_retired = true;
        for (source, context) in [
            (
                &custody.input,
                input_context(&custody.dispatched, &custody.origin),
            ),
            (preparation, preparation_context(custody)),
            (
                &transport.request,
                request_context(custody, transport.request_started_at),
            ),
            (response, response_context(custody)),
            (publication, publication_context),
        ] {
            let actual = self
                .secret_store
                .custody_in_transaction(tx, &source.scope, &source.handle)
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
                .ok_or(AuthProductError::BackendConflict)?;
            already_retired &= retired_original(&actual);
            if super::super::super::http_original::original_context(actual, source)? != context {
                return Err(AuthProductError::BackendConflict);
            }
            closures.push((
                source.scope.clone(),
                source.handle.clone(),
                SecretIdentityClosure::Original {
                    reference: source.reference.clone(),
                    context,
                },
            ));
        }
        for (slot, source) in [
            ("preparation-read", preparation),
            ("response-read", response),
        ] {
            let target = handle(reference.flow_id, slot)?;
            let Some(actual) = self
                .secret_store
                .custody_in_transaction(tx, &source.scope, &target)
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
            else {
                continue;
            };
            if actual.scope != source.scope || actual.handle != target {
                return Err(AuthProductError::BackendConflict);
            }
            let child_reference = match actual.state {
                SecretCustodyState::Retained { source: parent } if parent == *source => {
                    already_retired = false;
                    actual.reference
                }
                SecretCustodyState::RetiredRetained {
                    retained_reference,
                    source: parent,
                } if parent == *source => retained_reference,
                _ => return Err(AuthProductError::BackendConflict),
            };
            closures.push((
                source.scope.clone(),
                target,
                SecretIdentityClosure::Retained {
                    reference: child_reference,
                    source: source.clone(),
                },
            ));
        }
        Ok((closures, already_retired))
    }

    pub(crate) async fn retire_native_callback_for_uninstall(
        &self,
        removal: &ExtensionRemoval,
        scope: &AuthProductScope,
        reference: &OAuthCallbackReference,
    ) -> Result<(), AuthProductError> {
        if removal.tenant_id() != &scope.resource.tenant_id {
            return Err(AuthProductError::CrossScopeDenied);
        }
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(pool_err)?,
        );
        let tx = client.transaction().await.map_err(db_err)?;
        let tenant = scope.resource.tenant_id.as_str();
        let extension = removal.installation().extension_id();
        let row = tx
            .query_opt(
                "SELECT generation,installation_id,extension_id,initiated_by,phase,
                accounts_complete,auth_originals_complete FROM brassclaw_extension_removals
                WHERE tenant_id=$1 AND removal_id=$2 FOR UPDATE",
                &[&tenant, &removal.removal_id()],
            )
            .await
            .map_err(db_err)?
            .ok_or(AuthProductError::BackendConflict)?;
        let initiator: brassclaw_host_api::ResourceScope =
            serde_json::from_value(row.get("initiated_by"))
                .map_err(|_| AuthProductError::BackendUnavailable)?;
        if &initiator != removal.initiated_by()
            || initiator.tenant_id != scope.resource.tenant_id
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
        {
            return Err(AuthProductError::BackendConflict);
        }
        let closing_allowed = row.get::<_, &str>("phase") == "removing"
            && !row.get::<_, bool>("auth_originals_complete");
        // Same removal -> flow -> account -> secret ordering as native writers.
        let (document, _) = locked_flow(&tx, scope, reference.flow_id).await?;
        let custody = native(&document)?;
        custody.dispatched.original.verify_reference(reference)?;
        let (access, refresh, refresh_client) = {
            let projection = custody
                .projection
                .as_ref()
                .ok_or(AuthProductError::BackendConflict)?;
            let outputs = projection
                .outputs
                .as_ref()
                .ok_or(AuthProductError::BackendConflict)?;
            (
                &outputs.access,
                outputs.refresh.as_ref(),
                outputs.refresh_client.as_ref(),
            )
        };
        let action = document
            .auth_custody
            .original_state(&document.flow, reference)?
            .ok_or(AuthProductError::BackendConflict)?
            .action;
        if action.publication != brassclaw_auth::OAuthCallbackPublication::Applied
            || !matches!(action.outcome, OAuthCallbackOutcome::Returned(_))
        {
            return Err(AuthProductError::BackendConflict);
        }
        let published = action
            .published_account
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        if published.ownership != CredentialOwnership::ExtensionOwned
            || published.owner_extension.as_ref() != Some(extension)
            || published.scope != *scope
        {
            return Err(AuthProductError::CrossScopeDenied);
        }
        let sealed = self
            .read_native_callback_publication_in_transaction(&tx, &document)
            .await?;
        if sealed.action != action {
            return Err(AuthProductError::BackendConflict);
        }
        let ordinary_client = if custody.origin.oauth_setup.is_none()
            && (custody.origin.dcr_registration.is_some() || custody.origin.dcr_legacy.is_some())
        {
            match (refresh, refresh_client) {
                (Some(token), Some(client)) => Some(
                    crate::pg_auth_product_services::native_client_retirement::NativeClientRetirement::new(
                        custody.projection.as_ref().ok_or(AuthProductError::BackendConflict)?.publication.clone(),
                        token.clone(), client.clone(), serde_json::json!(custody.dispatched.original),
                        handle(reference.flow_id, "client-retirement")?,
                    )?,
                ),
                (None, None) => None,
                _ => return Err(AuthProductError::BackendConflict),
            }
        } else {
            None
        };
        // An already authenticated closed original is the historical result.
        // Do not require today's mutable account/receipt to reconstruct it.
        // This path reads metadata only and never closes another generation.
        let (_, already_retired) = self
            .native_callback_private_closures(&tx, custody, reference)
            .await?;
        let client_complete = match &ordinary_client {
            Some(selected) => {
                self.native_client_retirement_complete(&tx, selected)
                    .await?
            }
            None => true,
        };
        if client_complete && ordinary_client.is_some() && !already_retired {
            return Err(AuthProductError::BackendConflict);
        }
        if already_retired && client_complete {
            tx.commit().await.map_err(db_err)?;
            client.recycle_after_commit();
            return Ok(());
        }
        let row = tx
            .query_opt(
                "SELECT data,user_id FROM brassclaw_product_auth_accounts
                WHERE tenant_id=$1 AND id=$2 FOR UPDATE",
                &[&tenant, &published.id.to_string()],
            )
            .await
            .map_err(db_err)?
            .ok_or(AuthProductError::BackendConflict)?;
        let account: super::super::super::account_installation::StoredAccount =
            serde_json::from_value(row.get(0)).map_err(|_| AuthProductError::BackendUnavailable)?;
        account.validate(scope, published.id)?;
        if account.account.scope != published.scope
            || account.account.scope.resource.user_id.as_str() != row.get::<_, String>(1)
            || account.account.ownership != CredentialOwnership::ExtensionOwned
            || account.account.owner_extension.as_ref() != Some(extension)
            || account.account.status != CredentialAccountStatus::Revoked
            || account.account.access_secret.is_some()
            || account.account.refresh_secret.is_some()
        {
            return Err(AuthProductError::BackendConflict);
        }
        let receipt = account
            .auth_lifecycle_cleanup
            .iter()
            .find(|receipt| {
                receipt.confirmed()
                    && &receipt.extension_id == extension
                    && receipt.scope == published.scope
                    && receipt.account_id == published.id
                    && receipt.provider == published.provider
                    && receipt.captured_account_at == published.updated_at
                    && receipt.original_access == published.access_secret
                    && receipt.original_refresh == published.refresh_secret
                    && std::iter::once(access)
                        .chain(refresh)
                        .chain(refresh_client.filter(|_| ordinary_client.is_none()))
                        .all(|source| {
                            receipt
                                .targets
                                .iter()
                                .any(|target| output_was_closed(target, source))
                        })
            })
            .ok_or(AuthProductError::BackendConflict)?;
        let mut additional: Vec<_> = receipt
            .targets
            .iter()
            .map(|t| (t.scope.clone(), t.handle.clone()))
            .collect();
        if let Some(selected) = &ordinary_client {
            additional.push(selected.identity());
        }
        self.lock_native_callback_slots(&tx, custody, &additional)
            .await?;
        // This verifies the actual encrypted publication, exact original and
        // output generations; plaintext flow/account/index metadata is not proof.
        let sealed = self
            .read_native_callback_publication_in_transaction(&tx, &document)
            .await?;
        if sealed.action != action {
            return Err(AuthProductError::BackendConflict);
        }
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
        let (closures, _) = self
            .native_callback_private_closures(&tx, custody, reference)
            .await?;
        if !closing_allowed {
            return Err(AuthProductError::BackendConflict);
        }
        for (scope, handle, expected) in closures {
            let actual = self
                .secret_store
                .close_identity_in_transaction(&tx, scope.clone(), handle.clone(), expected.clone())
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
                .ok_or(AuthProductError::BackendConflict)?;
            if actual.handle != handle || !expected.accepts(&scope, &actual) {
                return Err(AuthProductError::BackendConflict);
            }
        }
        if let Some(selected) = &ordinary_client {
            // Its durable disposition closes atomically after the private
            // Originals; a later suppressed write rolls the entire batch back.
            self.retire_native_client_copy(&tx, selected).await?;
        }
        // Failed acknowledgement stays unknown. Retry authenticates the same
        // original/capsule/closures; it never submits another issuer request.
        tx.commit().await.map_err(db_err)?;
        client.recycle_after_commit();
        Ok(())
    }
}
