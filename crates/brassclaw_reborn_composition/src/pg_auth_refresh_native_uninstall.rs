//! Known applied Owned refresh retirement through the existing native owner.
//! No issuer I/O, general inventory or AuthOriginalsSettled acknowledgement.
use super::*;
use brassclaw_extensions::ExtensionRemoval;
use brassclaw_secrets::SecretIdentityClosure;

type PrivateClosure = (ResourceScope, SecretHandle, SecretIdentityClosure);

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

impl PgAuthProductServices {
    async fn native_refresh_private_closures(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        document: &StoredRefreshAction,
    ) -> Result<(Vec<PrivateClosure>, bool), AuthProductError> {
        let c = native(document)?;
        let preparation = c
            .preparation
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let transport = c
            .transport
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let response = c
            .response
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let projection = c
            .projection
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let mut closures = Vec::new();
        let mut retired = true;
        for (source, context) in [
            (&c.input, context(c)),
            (preparation, preparation_context(c)),
            (
                &transport.request,
                request_context(c, transport.request_started_at),
            ),
            (response, response_context(c)),
            (
                &projection.source,
                publication_context(document, &projection.outputs)?,
            ),
        ] {
            let actual = self
                .secret_store
                .custody_in_transaction(tx, &source.scope, &source.handle)
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
                .ok_or(AuthProductError::BackendConflict)?;
            retired &= matches!(&actual.state, SecretCustodyState::RetiredOriginal { .. });
            if crate::pg_auth_product_services::http_original::original_context(actual, source)?
                != context
            {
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
        let id = c.dispatched.original.id;
        let scope = &c.dispatched.original.scope.resource;
        let mut children = vec![
            (scope.clone(), handle(id, "input-read")?, c.input.clone()),
            (
                scope.clone(),
                handle(id, "preparation-read")?,
                preparation.clone(),
            ),
            (
                scope.clone(),
                handle(id, "response-read")?,
                response.clone(),
            ),
        ];
        let client_scope = &c.dispatched.expected_account.scope.resource;
        let client_read = handle(id, "client-read")?;
        match &c.client_binding {
            Some(binding @ NativeRefreshClientBinding::Original { .. }) => {
                children.push((client_scope.clone(), client_read, binding.source()));
            }
            _ => {
                // Static/ordinary client preparation creates no retained read
                // child. A foreign record under that name is not ours to close.
                if self
                    .secret_store
                    .custody_in_transaction(tx, client_scope, &client_read)
                    .await
                    .map_err(|_| AuthProductError::BackendUnavailable)?
                    .is_some()
                {
                    return Err(AuthProductError::BackendConflict);
                }
            }
        }
        for (scope, handle, parent) in children {
            let Some(actual) = self
                .secret_store
                .custody_in_transaction(tx, &scope, &handle)
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
            else {
                continue;
            };
            if actual.scope != scope || actual.handle != handle {
                return Err(AuthProductError::BackendConflict);
            }
            let reference = match actual.state {
                SecretCustodyState::Retained { source } if source == parent => {
                    retired = false;
                    actual.reference
                }
                SecretCustodyState::RetiredRetained {
                    retained_reference,
                    source,
                } if source == parent => retained_reference,
                _ => return Err(AuthProductError::BackendConflict),
            };
            closures.push((
                scope,
                handle,
                SecretIdentityClosure::Retained {
                    reference,
                    source: parent,
                },
            ));
        }
        Ok((closures, retired))
    }

    pub(crate) async fn retire_native_refresh_for_uninstall(
        &self,
        removal: &ExtensionRemoval,
        original: &CredentialRefreshOriginal,
    ) -> Result<(), AuthProductError> {
        if removal.tenant_id() != &original.scope.resource.tenant_id {
            return Err(AuthProductError::CrossScopeDenied);
        }
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(pool_err)?,
        );
        let tx = client.transaction().await.map_err(db_err)?;
        let (tenant, scope_ref, id) = key(original)?;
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
        let initiator: ResourceScope = serde_json::from_value(row.get("initiated_by"))
            .map_err(|_| AuthProductError::BackendUnavailable)?;
        if &initiator != removal.initiated_by()
            || initiator.tenant_id != original.scope.resource.tenant_id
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
        // Metadata reads take no account/journal/secret lock. Fresh effects
        // retain the established removal -> account -> journal -> secret order.
        let row = tx
            .query_opt(
                "SELECT data FROM brassclaw_product_auth_refreshes
                WHERE tenant_id=$1 AND scope_ref=$2 AND id=$3",
                &[&tenant, &scope_ref, &id],
            )
            .await
            .map_err(db_err)?
            .ok_or(AuthProductError::BackendConflict)?;
        let initial = decode_document(&row)?;
        if initial.action.original != *original
            || initial.action.publication != CredentialRefreshPublication::Applied
            || !matches!(
                initial.action.outcome,
                CredentialRefreshOutcome::Returned(_)
            )
        {
            return Err(AuthProductError::BackendConflict);
        }
        let published = initial
            .action
            .published_account
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        if published.id != original.account_id
            || published.provider != original.provider
            || published.scope != initial.action.expected_account.scope
            || published.scope.resource.tenant_id != original.scope.resource.tenant_id
            || published.ownership != CredentialOwnership::ExtensionOwned
            || published.owner_extension.as_ref() != Some(extension)
        {
            return Err(AuthProductError::CrossScopeDenied);
        }
        let authenticated = self
            .read_native_refresh_publication_in_transaction(&tx, &initial)
            .await?;
        if authenticated != initial.action {
            return Err(AuthProductError::BackendConflict);
        }
        let initial_custody = native(&initial)?;
        let initial_projection = initial_custody
            .projection
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let initial_outputs = initial_projection
            .outputs
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let ordinary_client = match (&initial_custody.client_binding, &initial_outputs.refresh, &initial_outputs.refresh_client) {
            (Some(NativeRefreshClientBinding::Ordinary { .. }), Some(token), Some(client)) => Some(
                crate::pg_auth_product_services::native_client_retirement::NativeClientRetirement::new(
                    initial_projection.source.clone(), token.clone(), client.clone(),
                    serde_json::json!(original), handle(original.id, "client-retirement")?,
                )?,
            ),
            _ => None,
        };
        let (_, retired) = self.native_refresh_private_closures(&tx, &initial).await?;
        let client_complete = match &ordinary_client {
            Some(selected) => {
                self.native_client_retirement_complete(&tx, selected)
                    .await?
            }
            None => true,
        };
        if client_complete && ordinary_client.is_some() && !retired {
            return Err(AuthProductError::BackendConflict);
        }
        if retired && client_complete {
            tx.commit().await.map_err(db_err)?;
            client.recycle_after_commit();
            return Ok(());
        }
        if !closing_allowed {
            return Err(AuthProductError::BackendConflict);
        }
        let (account, _) = account_document(&tx, original, true).await?;
        if account.account.scope != published.scope
            || account.account.ownership != CredentialOwnership::ExtensionOwned
            || account.account.owner_extension.as_ref() != Some(extension)
            || account.account.status != CredentialAccountStatus::Revoked
            || account.account.access_secret.is_some()
            || account.account.refresh_secret.is_some()
        {
            return Err(AuthProductError::BackendConflict);
        }
        let (document, _) = self.locked_native_refresh(&tx, original).await?;
        if document != initial {
            return Err(AuthProductError::BackendConflict);
        }
        let custody = native(&document)?;
        let outputs = custody
            .projection
            .as_ref()
            .and_then(|p| p.outputs.as_ref())
            .ok_or(AuthProductError::BackendConflict)?;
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
                    && std::iter::once(&outputs.access)
                        .chain(outputs.refresh.as_ref())
                        .chain(
                            outputs
                                .refresh_client
                                .as_ref()
                                .filter(|_| ordinary_client.is_none()),
                        )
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
        self.lock_native_refresh_slots_with_additional(&tx, custody, &additional)
            .await?;
        if self
            .read_native_refresh_publication_in_transaction(&tx, &document)
            .await?
            != document.action
        {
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
        let (closures, _) = self.native_refresh_private_closures(&tx, &document).await?;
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
            self.retire_native_client_copy(&tx, selected).await?;
        }
        // Unknown commit replies remain errors. The exact retired metadata is
        // the retry result; neither branch can repeat an issuer operation.
        tx.commit().await.map_err(db_err)?;
        client.recycle_after_commit();
        Ok(())
    }
}
