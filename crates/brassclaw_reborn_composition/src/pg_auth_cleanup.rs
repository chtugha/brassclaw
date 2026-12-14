//! Native credential lifecycle custody. One actual database transaction contains
//! account revocation, selected secret closures and their retained receipts.
use super::*;
use crate::credential_cleanup_custody::{self as custody, CredentialCleanupReceipt};
use brassclaw_auth::SecretCleanupQuarantineReason as Reason;
use brassclaw_auth::{
    SecretCleanupAction, TenantSecretCleanupPage, TenantSecretCleanupPageRequest,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LifecycleAccount {
    #[serde(flatten)]
    account: CredentialAccount,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    auth_lifecycle_cleanup: Vec<CredentialCleanupReceipt>,
}
impl LifecycleAccount {
    fn validate(
        &self,
        scope: &AuthProductScope,
        id: CredentialAccountId,
    ) -> Result<(), AuthProductError> {
        if self.account.id != id
            || !CredentialAccountOwnerScope::from_scope(scope).matches(&self.account)
        {
            return Err(AuthProductError::CrossScopeDenied);
        }
        for receipt in &self.auth_lifecycle_cleanup {
            receipt.validate(&self.account)?;
        }
        Ok(())
    }
}
async fn save(
    transaction: &tokio_postgres::Transaction<'_>,
    document: &LifecycleAccount,
    revision: i64,
) -> Result<(), AuthProductError> {
    let data = serde_json::to_value(document).map_err(|_| AuthProductError::BackendUnavailable)?;
    let changed=transaction.execute("UPDATE brassclaw_product_auth_accounts SET data=$3,revision=revision+1,updated_at=NOW() WHERE tenant_id=$1 AND id=$2 AND revision=$4",
        &[&document.account.scope.resource.tenant_id.as_str(),&document.account.id.to_string(),&data,&revision]).await.map_err(db_err)?;
    if changed != 1 {
        return Err(AuthProductError::BackendConflict);
    }
    Ok(())
}
impl PgAuthProductServices {
    async fn cleanup_account(
        &self,
        request: &SecretCleanupRequest,
        id: CredentialAccountId,
    ) -> Result<SecretCleanupReport, AuthProductError> {
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(pool_err)?,
        );
        let transaction = client.transaction().await.map_err(db_err)?;
        // Same account-before-secret ordering as callback/manual publication.
        let row=transaction.query_opt("SELECT data,revision FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2 FOR UPDATE",
            &[&request.scope.resource.tenant_id.as_str(),&id.to_string()]).await.map_err(db_err)?.ok_or(AuthProductError::CredentialMissing)?;
        let mut document: LifecycleAccount =
            serde_json::from_value(row.get(0)).map_err(|_| AuthProductError::BackendUnavailable)?;
        document.validate(&request.scope, id)?;
        let revision: i64 = row.get(1);
        let original_account = document.account.clone();
        let mut report = SecretCleanupReport::default();
        let purge = custody::apply_lifecycle(&mut document.account, request, &mut report);
        let existing = document.auth_lifecycle_cleanup.iter().rposition(|receipt| {
            receipt.extension_id == request.extension_id
                && (!receipt.confirmed()
                    || (original_account.status == CredentialAccountStatus::Revoked
                        && original_account.access_secret == receipt.original_access
                        && original_account.refresh_secret == receipt.original_refresh))
        });
        let already_complete = document.account.status == CredentialAccountStatus::Revoked
            && document.account.access_secret.is_none()
            && document.account.refresh_secret.is_none()
            && document
                .auth_lifecycle_cleanup
                .iter()
                .any(|receipt| receipt.extension_id == request.extension_id && receipt.confirmed());
        let selected = if purge && !already_complete {
            if let Some(index) = existing {
                Some(index)
            } else {
                if original_account.status == CredentialAccountStatus::Revoked
                    && original_account.access_secret.is_none()
                    && original_account.refresh_secret.is_none()
                {
                    return Err(AuthProductError::BackendConflict);
                }
                let mut receipt =
                    CredentialCleanupReceipt::new(&original_account, request.extension_id.clone())?;
                // These reads take no secret row locks before its writer advisory
                // lock. A racing generation change fails the exact close below.
                for handle in receipt.handles() {
                    let metadata = self
                        .secret_store
                        .custody_in_transaction(&transaction, &receipt.scope.resource, &handle)
                        .await
                        .map_err(|_| AuthProductError::BackendUnavailable)?;
                    let reference = if metadata.is_none() {
                        self.secret_store
                            .inspect_record_reference_in_transaction(
                                &transaction,
                                &receipt.scope.resource,
                                &handle,
                            )
                            .await
                            .map_err(|_| AuthProductError::BackendUnavailable)?
                    } else {
                        None
                    };
                    let target = custody::selected_target(&receipt, handle, metadata, reference)?;
                    receipt.targets.push(target);
                }
                document.auth_lifecycle_cleanup.push(receipt);
                Some(document.auth_lifecycle_cleanup.len() - 1)
            }
        } else {
            None
        };
        if selected.is_some() || document.account != original_account {
            document.account.updated_at = Utc::now();
            document.validate(&request.scope, id)?;
            // This original intent precedes every material mutation inside the
            // same transaction. No intermediate state commits independently.
            save(&transaction, &document, revision).await?;
        }
        let original = selected.map(|index| document.auth_lifecycle_cleanup[index].clone());
        if let Some(index) = selected {
            for target in &mut document.auth_lifecycle_cleanup[index].targets {
                if target.confirmed.is_some() {
                    continue;
                }
                let actual = self
                    .secret_store
                    .close_identity_in_transaction(
                        &transaction,
                        target.scope.clone(),
                        target.handle.clone(),
                        target.expected.clone(),
                    )
                    .await
                    .map_err(|_| AuthProductError::BackendUnavailable)?
                    .ok_or(AuthProductError::BackendConflict)?;
                if actual.handle != target.handle
                    || !target.expected.accepts(&target.scope, &actual)
                {
                    return Err(AuthProductError::BackendConflict);
                }
                target.confirmed = Some(actual.reference);
                target.error = None;
            }
            if !document.auth_lifecycle_cleanup[index].confirmed() {
                return Err(AuthProductError::BackendConflict);
            }
            document.account.access_secret = None;
            document.account.access_expires_at = None;
            document.account.refresh_secret = None;
            document.validate(&request.scope, id)?;
            save(
                &transaction,
                &document,
                revision
                    .checked_add(1)
                    .ok_or(AuthProductError::BackendUnavailable)?,
            )
            .await?;
        }
        if transaction.commit().await.is_err() {
            // Retire the uncertain connection before obtaining original readback,
            // including when this is a one-connection pool. Never recycle it.
            drop(client);
            let actual: Option<(LifecycleAccount, i64)> = self
                .get_record(
                    "brassclaw_product_auth_accounts",
                    request.scope.resource.tenant_id.as_str(),
                    &id.to_string(),
                )
                .await?;
            let (actual, _) = actual.ok_or(AuthProductError::BackendUnavailable)?;
            actual.validate(&request.scope, id)?;
            // A confirmed historical receipt does not prove that the current
            // account is still the one this transaction revoked. Publication
            // may have replaced its material before this unknown-ACK readback.
            // Preserve that newer generation and leave cleanup unresolved.
            if actual.account != document.account {
                return Err(AuthProductError::BackendUnavailable);
            }
            let confirmed = match original {
                Some(original) => actual
                    .auth_lifecycle_cleanup
                    .iter()
                    .any(|receipt| receipt.same_original(&original) && receipt.confirmed()),
                None => {
                    actual.account == document.account
                        && actual.auth_lifecycle_cleanup == document.auth_lifecycle_cleanup
                }
            };
            if !confirmed {
                return Err(AuthProductError::BackendUnavailable);
            }
        } else {
            client.recycle_after_commit();
        }
        Ok(report)
    }
}
#[async_trait]
impl SecretCleanupService for PgAuthProductServices {
    async fn cleanup_tenant_uninstall_page(
        &self,
        request: TenantSecretCleanupPageRequest,
    ) -> Result<TenantSecretCleanupPage, AuthProductError> {
        // Enumerate the actual tenant partition rather than widening a user's
        // stable-owner scope. Scan every row so malformed metadata cannot hide
        // a credential from uninstall. The cursor is the existing UUID key and
        // the page bound is the existing credential-list transport bound.
        let client = self.pool.get().await.map_err(pool_err)?;
        let after = request.after_account.map(|id| id.to_string());
        let limit = i64::try_from(CredentialAccountListRequest::MAX_LIMIT)
            .map_err(|_| AuthProductError::BackendUnavailable)?;
        let rows = client
            .query(
                "SELECT id,user_id,data FROM brassclaw_product_auth_accounts
            WHERE tenant_id=$1 AND ($2::text IS NULL OR id COLLATE \"C\">$2 COLLATE \"C\")
            ORDER BY id COLLATE \"C\" LIMIT $3",
                &[&request.tenant_id.as_str(), &after, &limit],
            )
            .await
            .map_err(db_err)?;
        // Return this connection before per-account transactions, including
        // when the configured pool has only one available connection.
        drop(client);
        let mut accounts = Vec::with_capacity(rows.len());
        for row in rows {
            let account: CredentialAccount = serde_json::from_value(row.get(2))
                .map_err(|_| AuthProductError::BackendUnavailable)?;
            if account.scope.resource.tenant_id != request.tenant_id
                || account.id.to_string() != row.get::<_, String>(0)
                || account.scope.resource.user_id.as_str() != row.get::<_, String>(1)
            {
                return Err(AuthProductError::CrossScopeDenied);
            }
            accounts.push(account);
        }
        let next_account = if accounts.len() == CredentialAccountListRequest::MAX_LIMIT {
            accounts.last().map(|account| account.id)
        } else {
            None
        };
        let mut report = SecretCleanupReport::default();
        for account in accounts {
            if !(account.granted_extensions.contains(&request.extension_id)
                || account.ownership == CredentialOwnership::ExtensionOwned
                    && account.owner_extension.as_ref() == Some(&request.extension_id))
            {
                continue;
            }
            // Per-account custody captures its original owner and exact secret
            // identities under the existing account-before-secret locks. The
            // tenant selector never substitutes the operator's secret scope.
            let cleanup = SecretCleanupRequest {
                scope: account.scope,
                extension_id: request.extension_id.clone(),
                action: SecretCleanupAction::Uninstall,
            };
            match self.cleanup_account(&cleanup, account.id).await {
                Ok(mut local) => {
                    report.revoked_accounts.append(&mut local.revoked_accounts);
                    report
                        .retained_accounts
                        .append(&mut local.retained_accounts);
                    report.removed_grants.append(&mut local.removed_grants);
                    report
                        .quarantined_accounts
                        .append(&mut local.quarantined_accounts);
                }
                Err(error) => custody::quarantine(
                    &mut report,
                    account.id,
                    if error == AuthProductError::BackendConflict {
                        Reason::TombstoneFailed
                    } else {
                        Reason::BackendUnavailable
                    },
                ),
            }
        }
        Ok(TenantSecretCleanupPage {
            report,
            next_account,
        })
    }

    async fn cleanup_for_lifecycle(
        &self,
        request: SecretCleanupRequest,
    ) -> Result<SecretCleanupReport, AuthProductError> {
        let mut report = SecretCleanupReport::default();
        for account in self
            .accounts_for_owner(&CredentialAccountOwnerScope::from_scope(&request.scope))
            .await?
        {
            if !(account.granted_extensions.contains(&request.extension_id)
                || account.ownership == CredentialOwnership::ExtensionOwned
                    && account.owner_extension.as_ref() == Some(&request.extension_id))
            {
                continue;
            }
            match self.cleanup_account(&request, account.id).await {
                Ok(mut local) => {
                    report.revoked_accounts.append(&mut local.revoked_accounts);
                    report
                        .retained_accounts
                        .append(&mut local.retained_accounts);
                    report.removed_grants.append(&mut local.removed_grants);
                }
                Err(error) => custody::quarantine(
                    &mut report,
                    account.id,
                    if error == AuthProductError::BackendConflict {
                        Reason::TombstoneFailed
                    } else {
                        Reason::BackendUnavailable
                    },
                ),
            }
        }
        Ok(report)
    }
}
