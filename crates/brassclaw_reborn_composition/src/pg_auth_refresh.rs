//! Refresh records extend the selected AuthProduct backend; they are not another
//! provider registry, credential store or token executor. No transaction crosses HTTP.
use super::account_installation::{AccountInstallation, StoredAccount};
use super::*;
use brassclaw_auth::{
    CredentialRefreshAction, CredentialRefreshAdmission, CredentialRefreshCompletion,
    CredentialRefreshOriginal, CredentialRefreshPrepared,
};

#[path = "pg_auth_refresh_native.rs"]
pub(crate) mod native;

type RefreshAdmission = fn(
    &mut CredentialAccount,
    &[CredentialRefreshAction],
    CredentialRefreshPrepared,
    brassclaw_auth::Timestamp,
) -> Result<CredentialRefreshAdmission, AuthProductError>;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
struct StoredRefreshAction {
    #[serde(flatten)]
    action: CredentialRefreshAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    auth_installation_origin: Option<AccountInstallation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    native_refresh: Option<native::NativeRefreshCustody>,
}

fn decode_document(row: &tokio_postgres::Row) -> Result<StoredRefreshAction, AuthProductError> {
    decode_stored_document(row.get::<_, serde_json::Value>(0))
}
fn decode_stored_document(
    data: serde_json::Value,
) -> Result<StoredRefreshAction, AuthProductError> {
    let document: StoredRefreshAction =
        serde_json::from_value(data).map_err(|_| AuthProductError::BackendUnavailable)?;
    if let Some(origin) = &document.auth_installation_origin {
        origin.verify_account(&document.action.expected_account)?;
    }
    native::validate_document(&document)?;
    Ok(document)
}

/// A bounded inventory selector only. The native retirement owner must still
/// authenticate the canonical publication and all exact closure generations.
pub(super) fn known_native_uninstall_candidate(
    data: serde_json::Value,
    tenant: &str,
    scope_ref: &str,
    id: &str,
    account_id: &str,
    extension: &brassclaw_host_api::ExtensionId,
) -> Result<Option<CredentialRefreshOriginal>, AuthProductError> {
    let document = decode_stored_document(data)?;
    let action = &document.action;
    if action.original.scope.resource.tenant_id.as_str() != tenant
        || action.original.scope_ref()? != scope_ref
        || action.original.id.to_string() != id
        || action.original.account_id.to_string() != account_id
        || action.expected_account.id != action.original.account_id
    {
        return Err(AuthProductError::BackendConflict);
    }
    let selected = document.native_refresh.is_some()
        && action.published_account.as_ref().is_some_and(|account| {
            account.ownership == CredentialOwnership::ExtensionOwned
                && account.owner_extension.as_ref() == Some(extension)
        });
    Ok(selected.then_some(document.action.original))
}

fn decode_action(row: &tokio_postgres::Row) -> Result<CredentialRefreshAction, AuthProductError> {
    decode_document(row).map(|document| document.action)
}
fn key(original: &CredentialRefreshOriginal) -> Result<(String, String, String), AuthProductError> {
    Ok((
        original.scope.resource.tenant_id.as_str().to_owned(),
        original.scope_ref()?,
        original.id.to_string(),
    ))
}
fn blocks(action: &CredentialRefreshAction) -> bool {
    action
        .expected_account
        .refresh_secret
        .as_ref()
        .is_some_and(|handle| action.blocks_credential(handle))
}
fn changes_account(action: &CredentialRefreshAction) -> bool {
    action.needs_publication()
        && matches!(
            action.outcome,
            brassclaw_auth::CredentialRefreshOutcome::Returned(_)
                | brassclaw_auth::CredentialRefreshOutcome::Unknown(_)
                | brassclaw_auth::CredentialRefreshOutcome::UnusableReturn(_)
        )
}
async fn account_document(
    transaction: &tokio_postgres::Transaction<'_>,
    original: &CredentialRefreshOriginal,
    for_update: bool,
) -> Result<(StoredAccount, i64), AuthProductError> {
    let query = if for_update {
        "SELECT data,revision FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2 FOR UPDATE"
    } else {
        "SELECT data,revision FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2"
    };
    let row = transaction
        .query_opt(
            query,
            &[
                &original.scope.resource.tenant_id.as_str(),
                &original.account_id.to_string(),
            ],
        )
        .await
        .map_err(db_err)?
        .ok_or(AuthProductError::CredentialMissing)?;
    let document: StoredAccount =
        serde_json::from_value(row.get(0)).map_err(|_| AuthProductError::BackendUnavailable)?;
    document.validate(&original.scope, original.account_id)?;
    if !document.account.matches_refresh_scope(&original.scope) {
        return Err(AuthProductError::CrossScopeDenied);
    }
    Ok((document, row.get(1)))
}
async fn update_account(
    transaction: &tokio_postgres::Transaction<'_>,
    account: &CredentialAccount,
    revision: i64,
) -> Result<(), AuthProductError> {
    let json = serde_json::to_value(account).map_err(|_| AuthProductError::BackendUnavailable)?;
    let update = format!(
        "UPDATE brassclaw_product_auth_accounts SET data={},revision=revision+1,updated_at=NOW() WHERE tenant_id=$1 AND id=$2 AND revision=$4",
        super::account_installation::UPDATE_ACCOUNT_DATA,
    );
    let rows = transaction
        .execute(
            &update,
            &[
                &account.scope.resource.tenant_id.as_str(),
                &account.id.to_string(),
                &json,
                &revision,
            ],
        )
        .await
        .map_err(db_err)?;
    if rows != 1 {
        return Err(AuthProductError::BackendConflict);
    }
    Ok(())
}
impl PgAuthProductServices {
    /// Read the actual stored document for the refresh coordinator. Unlike the
    /// ordinary account port, this validates the retained location with only
    /// the invocation difference allowed. Provider/requester checks stay in
    /// the attached refresh owner, and admission locks/rechecks this document.
    pub(crate) async fn read_refresh_account(
        &self,
        request: &CredentialRefreshRequest,
    ) -> Result<CredentialAccount, AuthProductError> {
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(pool_err)?,
        );
        let tx = client
            .build_transaction()
            .read_only(true)
            .start()
            .await
            .map_err(db_err)?;
        let original = CredentialRefreshOriginal::from(request);
        let (document, _) = account_document(&tx, &original, false).await?;
        tx.commit().await.map_err(db_err)?;
        client.recycle_after_commit();
        Ok(document.account)
    }

    #[cfg(feature = "root-llm-provider")]
    pub(super) async fn inspect_blocking_refresh_in_transaction(
        &self,
        transaction: &tokio_postgres::Transaction<'_>,
        account: &CredentialAccount,
        handle: &SecretHandle,
    ) -> Result<
        Option<brassclaw_product_workflow::NativeRefreshOriginalStatus>,
        brassclaw_product_workflow::LlmConfigServiceError,
    > {
        use brassclaw_product_workflow::{LlmConfigServiceError, NativeRefreshOriginalStatus};
        use futures::TryStreamExt;
        // Stream the complete exact-source history, including false flags.
        // Keep only one original and the minimal blocking projection in memory;
        // no arbitrary history cap or truncated-absence assertion.
        let tenant = account.scope.resource.tenant_id.as_str();
        let account_id = account.id.to_string();
        let handle_name = handle.as_str();
        let parameters: [&(dyn tokio_postgres::types::ToSql + Sync); 3] =
            [&tenant, &account_id, &handle_name];
        let rows = transaction.query_raw(
            "SELECT data,id,scope_ref,account_id,refresh_handle,blocks_refresh FROM brassclaw_product_auth_refreshes WHERE tenant_id=$1 AND account_id=$2 AND refresh_handle=$3",
            parameters,
        ).await.map_err(|_| LlmConfigServiceError::Unavailable)?;
        futures::pin_mut!(rows);
        let mut blocked = None;
        while let Some(row) = rows
            .try_next()
            .await
            .map_err(|_| LlmConfigServiceError::Unavailable)?
        {
            let action = decode_action(&row).map_err(|_| LlmConfigServiceError::Unavailable)?;
            let original = &action.original;
            let (_, scope_ref, id) =
                key(original).map_err(|_| LlmConfigServiceError::Unavailable)?;
            let blocking = action.blocks_credential(handle);
            if id != row.get::<_, String>(1)
                || scope_ref != row.get::<_, String>(2)
                || account.id.to_string() != row.get::<_, String>(3)
                || row.get::<_, Option<String>>(4).as_deref() != Some(handle.as_str())
                || row.get::<_, bool>(5) != blocking
                || original.account_id != account.id
                || original.provider != account.provider
                || original.scope != account.scope
                || original.requester_extension.is_some()
                || action.expected_account.scope != account.scope
                || action.expected_account.id != account.id
                || action.expected_account.provider != account.provider
                || action.expected_account.ownership != account.ownership
                || action.expected_account.owner_extension != account.owner_extension
                || action.expected_account.granted_extensions != account.granted_extensions
                || action.expected_account.refresh_secret.as_ref() != Some(handle)
            {
                return Err(LlmConfigServiceError::Unavailable);
            }
            if let Some(source) = &action.source {
                source
                    .verify(&brassclaw_auth::OAuthProviderRefreshRequest {
                        refresh_id: original.id,
                        provider: original.provider.clone(),
                        scope: original.scope.clone(),
                        account_id: original.account_id,
                        refresh_secret: handle.clone(),
                        scopes: action.expected_account.scopes.clone(),
                    })
                    .map_err(|_| LlmConfigServiceError::Unavailable)?;
            }
            if blocking {
                if blocked.is_some() {
                    return Err(LlmConfigServiceError::Unavailable);
                }
                let receipt = action
                    .receipt()
                    .map_err(|_| LlmConfigServiceError::Unavailable)?;
                blocked = Some(NativeRefreshOriginalStatus {
                    id: receipt.id,
                    outcome: receipt.outcome,
                    publication: receipt.publication,
                    error: receipt.error,
                });
            }
        }
        Ok(blocked)
    }

    pub(super) async fn read_refresh_action(
        &self,
        request: &CredentialRefreshRequest,
    ) -> Result<Option<CredentialRefreshAction>, AuthProductError> {
        let original = CredentialRefreshOriginal::from(request);
        let (tenant, scope_ref, id) = key(&original)?;
        let client = self.pool.get().await.map_err(pool_err)?;
        let row=client.query_opt(
            "SELECT data FROM brassclaw_product_auth_refreshes WHERE tenant_id=$1 AND scope_ref=$2 AND id=$3",
            &[&tenant,&scope_ref,&id],
        ).await.map_err(db_err)?;
        let action = row.as_ref().map(decode_action).transpose()?;
        if let Some(action) = &action {
            action.original.verify(request)?;
        }
        Ok(action)
    }
    pub(super) async fn begin_refresh_action(
        &self,
        prepared: CredentialRefreshPrepared,
    ) -> Result<CredentialRefreshAdmission, AuthProductError> {
        let original = prepared.original.clone();
        // A repeat does not need the account publication lock. A racing first
        // admission is still serialized and checked again in the transaction.
        if let Some(action) = self.read_refresh_action(&original.request()).await? {
            return Ok(CredentialRefreshAdmission::Original(action));
        }
        let mut client = self.pool.get().await.map_err(pool_err)?;
        let transaction = client.transaction().await.map_err(db_err)?;
        let (admission, changed) = self
            .begin_refresh_in_transaction(&transaction, prepared, CredentialRefreshAction::begin)
            .await?;
        if changed {
            transaction.commit().await.map_err(db_err)?;
        } else {
            transaction.rollback().await.map_err(db_err)?;
        }
        Ok(admission)
    }

    /// Native metadata admission in the EXISTING refresh journal. The caller
    /// must authenticate its original instance binding under the same account ->
    /// action -> encrypted-head lock order and COMMIT before actual issuer I/O.
    /// Caller labels, this metadata or a returned Dispatch are not permission
    /// before that winning acknowledged commit. No HTTP occurs in this helper.
    pub(crate) async fn begin_host_instance_refresh_in_transaction(
        &self,
        transaction: &tokio_postgres::Transaction<'_>,
        prepared: CredentialRefreshPrepared,
    ) -> Result<CredentialRefreshAdmission, AuthProductError> {
        self.begin_refresh_in_transaction(
            transaction,
            prepared,
            CredentialRefreshAction::begin_host_instance,
        )
        .await
        .map(|(admission, _)| admission)
    }

    async fn begin_refresh_in_transaction(
        &self,
        transaction: &tokio_postgres::Transaction<'_>,
        prepared: CredentialRefreshPrepared,
        admit: RefreshAdmission,
    ) -> Result<(CredentialRefreshAdmission, bool), AuthProductError> {
        let original = prepared.original.clone();
        let (tenant, scope_ref, id) = key(&original)?;
        // Recover the original before consulting today's account/installation.
        // A racing first admission is checked again after the account lock.
        if let Some(row)=transaction.query_opt(
            "SELECT data FROM brassclaw_product_auth_refreshes WHERE tenant_id=$1 AND scope_ref=$2 AND id=$3",
            &[&tenant,&scope_ref,&id],
        ).await.map_err(db_err)? {
            let action=decode_action(&row)?;
            if action.original!=original {return Err(AuthProductError::BackendConflict);}
            return Ok((CredentialRefreshAdmission::Original(action), false));
        }
        let (captured, _) = account_document(transaction, &original, false).await?;
        let captured_matches = captured.account == prepared.expected_account;
        // A stale prepared public snapshot has no proof of today's private
        // origin. Its existing SnapshotChanged receipt must not backfill one.
        let installation = captured
            .auth_installation_origin
            .clone()
            .filter(|_| captured_matches);
        if let Some(origin) = &installation {
            origin
                .lock_for_account(self, transaction, &captured.account)
                .await?;
        } else if captured_matches {
            // No installation is inferred for an unselected original. Hold the
            // owning lifecycle's negative removal barrier before Auth locks;
            // existing journal readback above stays available after removal.
            self.lock_unselected_owned_account(transaction, &captured.account)
                .await?;
        }
        let (stored, account_revision) = account_document(transaction, &original, true).await?;
        if stored.auth_installation_origin != captured.auth_installation_origin
            || (stored.account == prepared.expected_account && !captured_matches)
        {
            return Err(AuthProductError::BackendConflict);
        }
        let mut account = stored.account;
        if let Some(row)=transaction.query_opt(
            "SELECT data FROM brassclaw_product_auth_refreshes WHERE tenant_id=$1 AND scope_ref=$2 AND id=$3 FOR UPDATE",
            &[&tenant,&scope_ref,&id],
        ).await.map_err(db_err)? {
            let action=decode_action(&row)?;
            if action.original!=original {return Err(AuthProductError::BackendConflict);}
            return Ok((CredentialRefreshAdmission::Original(action), false));
        }
        let mut existing = Vec::new();
        if let Some(handle) = &account.refresh_secret {
            let rows=transaction.query(
                "SELECT data FROM brassclaw_product_auth_refreshes WHERE tenant_id=$1 AND account_id=$2 AND refresh_handle=$3 AND blocks_refresh",
                &[&tenant,&original.account_id.to_string(),&handle.as_str()],
            ).await.map_err(db_err)?;
            for row in &rows {
                existing.push(decode_action(row)?);
            }
        }
        let before = account.clone();
        let admission = admit(&mut account, &existing, prepared, crate::clock::auth_now()?)?;
        let action = match &admission {
            CredentialRefreshAdmission::Dispatch(action)
            | CredentialRefreshAdmission::Original(action) => action,
        };
        if let CredentialRefreshAdmission::Dispatch(action) = &admission {
            let source = action
                .source
                .as_ref()
                .ok_or(AuthProductError::BackendUnavailable)?;
            let selected = self
                .secret_store
                .inspect_record_reference_in_transaction(transaction, &source.scope, &source.handle)
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?;
            if selected.as_deref() != Some(source.record_reference.as_str()) {
                return Err(AuthProductError::BackendConflict);
            }
        }

        let json = serde_json::to_value(StoredRefreshAction {
            action: action.clone(),
            auth_installation_origin: installation,
            native_refresh: None,
        })
        .map_err(|_| AuthProductError::BackendUnavailable)?;
        let refresh = action
            .expected_account
            .refresh_secret
            .as_ref()
            .map(|h| h.as_str().to_owned());
        let inserted=transaction.execute(
            "INSERT INTO brassclaw_product_auth_refreshes (tenant_id,scope_ref,id,account_id,refresh_handle,blocks_refresh,data) VALUES ($1,$2,$3,$4,$5,$6,$7) ON CONFLICT (tenant_id,scope_ref,id) DO NOTHING",
            &[&tenant,&scope_ref,&id,&original.account_id.to_string(),&refresh,&blocks(action),&json],
        ).await.map_err(db_err)?;
        if inserted != 1 {
            return Err(AuthProductError::BackendConflict);
        }
        if before != account {
            update_account(transaction, &account, account_revision).await?;
        }
        // The owning wrapper must confirm its COMMIT before returning Dispatch.
        // A native caller verifies its exact provider binding in this SAME tx.
        Ok((admission, true))
    }

    async fn record_refresh_result(
        &self,
        completion: CredentialRefreshCompletion,
    ) -> Result<CredentialRefreshAction, AuthProductError> {
        let mut client = self.pool.get().await.map_err(pool_err)?;
        let transaction = client.transaction().await.map_err(db_err)?;
        let action = self
            .record_refresh_result_in_transaction(&transaction, completion)
            .await?;
        transaction.commit().await.map_err(db_err)?;
        Ok(action)
    }

    pub(super) async fn record_refresh_result_in_transaction(
        &self,
        transaction: &tokio_postgres::Transaction<'_>,
        completion: CredentialRefreshCompletion,
    ) -> Result<CredentialRefreshAction, AuthProductError> {
        let (tenant, scope_ref, id) = key(&completion.dispatched.original)?;
        let row=transaction.query_opt(
            "SELECT data,revision FROM brassclaw_product_auth_refreshes WHERE tenant_id=$1 AND scope_ref=$2 AND id=$3 FOR UPDATE",
            &[&tenant,&scope_ref,&id],
        ).await.map_err(db_err)?.ok_or(AuthProductError::BackendConflict)?;
        let mut document = decode_document(&row)?;
        self.refuse_native_refresh_legacy_write(transaction, &document)
            .await?;
        let revision: i64 = row.get(1);
        let before = document.action.clone();
        // Retain a late issuer response even when its installation is Removing.
        // The separate publication transaction applies the lifecycle fence.
        document
            .action
            .record_result(completion, crate::clock::observe())?;
        if before == document.action {
            return Ok(document.action);
        }
        let json =
            serde_json::to_value(&document).map_err(|_| AuthProductError::BackendUnavailable)?;
        let rows=transaction.execute(
            "UPDATE brassclaw_product_auth_refreshes SET data=$4,blocks_refresh=$5,revision=revision+1 WHERE tenant_id=$1 AND scope_ref=$2 AND id=$3 AND revision=$6",
            &[&tenant,&scope_ref,&id,&json,&blocks(&document.action),&revision],
        ).await.map_err(db_err)?;
        if rows != 1 {
            return Err(AuthProductError::BackendConflict);
        }
        Ok(document.action)
    }
    pub(super) async fn reconcile_refresh_action(
        &self,
        request: &CredentialRefreshRequest,
    ) -> Result<Option<CredentialRefreshAction>, AuthProductError> {
        let original_action = self.read_refresh_action(request).await?;
        if original_action
            .as_ref()
            .is_none_or(|action| !action.needs_publication())
        {
            return Ok(original_action);
        }
        let original = CredentialRefreshOriginal::from(request);
        let mut client = self.pool.get().await.map_err(pool_err)?;
        let transaction = client.transaction().await.map_err(db_err)?;
        let (action, changed) = self
            .reconcile_refresh_action_in_transaction(&transaction, &original)
            .await?;
        if changed {
            transaction.commit().await.map_err(db_err)?;
        } else {
            transaction.rollback().await.map_err(db_err)?;
        }
        Ok(action)
    }

    /// Existing account -> action publication in a caller-owned transaction.
    /// The trusted instance adapter can add its exact descriptor-head CAS before
    /// committing this SAME transaction. This grants no refresh/instance authority
    /// and makes no HTTP request; callers must authenticate the selected subject.
    pub(crate) async fn reconcile_refresh_action_in_transaction(
        &self,
        transaction: &tokio_postgres::Transaction<'_>,
        original: &CredentialRefreshOriginal,
    ) -> Result<(Option<CredentialRefreshAction>, bool), AuthProductError> {
        let (tenant, scope_ref, id) = key(original)?;
        let Some(initial_row)=transaction.query_opt(
            "SELECT data FROM brassclaw_product_auth_refreshes WHERE tenant_id=$1 AND scope_ref=$2 AND id=$3",
            &[&tenant,&scope_ref,&id],
        ).await.map_err(db_err)? else {
            return Ok((None, false));
        };
        let initial = decode_document(&initial_row)?;
        self.refuse_native_refresh_legacy_write(transaction, &initial)
            .await?;
        if initial.action.original != *original {
            return Err(AuthProductError::BackendConflict);
        }
        if !initial.action.needs_publication() {
            return Ok((Some(initial.action), false));
        }
        let (observed, _) = account_document(transaction, original, false).await?;
        let fresh_publication =
            changes_account(&initial.action) && observed.account == initial.action.expected_account;
        if fresh_publication {
            if observed.auth_installation_origin != initial.auth_installation_origin {
                return Err(AuthProductError::BackendConflict);
            }
            if let Some(origin) = &initial.auth_installation_origin {
                origin
                    .lock_for_account(self, transaction, &initial.action.expected_account)
                    .await?;
            } else {
                self.lock_unselected_owned_account(transaction, &initial.action.expected_account)
                    .await?;
            }
        }
        // A fresh managed publication holds installation -> account -> action
        // -> encrypted source. A changed account instead receives only its
        // original Superseded receipt, even while removal is in progress.
        // Native host-instance callers already authenticate System ownership;
        // they have no installation original and retain their existing order.
        let (stored_account, account_revision) =
            account_document(transaction, original, true).await?;
        let installation = stored_account.auth_installation_origin;
        let mut account = stored_account.account;
        let Some(row)=transaction.query_opt(
            "SELECT data,revision FROM brassclaw_product_auth_refreshes WHERE tenant_id=$1 AND scope_ref=$2 AND id=$3 FOR UPDATE",
            &[&tenant,&scope_ref,&id],
        ).await.map_err(db_err)? else {
            return Ok((None, false));
        };
        let document = decode_document(&row)?;
        self.refuse_native_refresh_legacy_write(transaction, &document)
            .await?;
        if document.auth_installation_origin != initial.auth_installation_origin
            || !document.action.same_intent(&initial.action)
            || document.action.original != *original
        {
            return Err(AuthProductError::BackendConflict);
        }
        let origin = document.auth_installation_origin;
        let mut action = document.action;
        let action_revision: i64 = row.get(1);
        let before_action = action.clone();
        let before_account = account.clone();
        if changes_account(&action)
            && account == action.expected_account
            && (!fresh_publication || installation != origin)
        {
            // A pre-lock superseded observation is not permission if another
            // writer restored the old public snapshot or changed its origin.
            return Err(AuthProductError::BackendConflict);
        }
        if account.ownership == CredentialOwnership::ExtensionOwned
            && account == action.expected_account
            && changes_account(&action)
        {
            // Account equality alone cannot detect replacement under the same
            // refresh handle. Keep the selected encrypted input fenced through
            // account/receipt publication, without consuming it or repeating I/O.
            // A changed account instead follows the existing Superseded path.
            let source = action
                .source
                .as_ref()
                .ok_or(AuthProductError::BackendUnavailable)?;
            source.verify(&brassclaw_auth::OAuthProviderRefreshRequest {
                refresh_id: action.original.id,
                provider: action.expected_account.provider.clone(),
                scope: action.expected_account.scope.clone(),
                account_id: action.expected_account.id,
                refresh_secret: action
                    .expected_account
                    .refresh_secret
                    .clone()
                    .ok_or(AuthProductError::BackendConflict)?,
                scopes: action.expected_account.scopes.clone(),
            })?;
            let selected = self
                .secret_store
                .lock_record_reference_in_transaction(transaction, &source.scope, &source.handle)
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?;
            if selected.as_deref() != Some(source.record_reference.as_str()) {
                return Err(AuthProductError::BackendConflict);
            }
        }
        action.publish(&mut account, crate::clock::auth_now()?)?;
        if action == before_action {
            return Ok((Some(action), false));
        }
        if account != before_account {
            update_account(transaction, &account, account_revision).await?;
        }
        let json = serde_json::to_value(StoredRefreshAction {
            action: action.clone(),
            auth_installation_origin: origin,
            native_refresh: None,
        })
        .map_err(|_| AuthProductError::BackendUnavailable)?;
        let rows=transaction.execute(
            "UPDATE brassclaw_product_auth_refreshes SET data=$4,blocks_refresh=$5,revision=revision+1 WHERE tenant_id=$1 AND scope_ref=$2 AND id=$3 AND revision=$6",
            &[&tenant,&scope_ref,&id,&json,&blocks(&action),&action_revision],
        ).await.map_err(db_err)?;
        if rows != 1 {
            return Err(AuthProductError::BackendConflict);
        }
        // Final account and its applied/superseded receipt are one transaction.
        Ok((Some(action), true))
    }
    pub(super) async fn complete_refresh_action(
        &self,
        completion: CredentialRefreshCompletion,
    ) -> Result<CredentialRefreshAction, AuthProductError> {
        let request = completion.dispatched.original.request();
        self.record_refresh_result(completion).await?;
        self.reconcile_refresh_action(&request)
            .await?
            .ok_or(AuthProductError::BackendUnavailable)
    }
}
