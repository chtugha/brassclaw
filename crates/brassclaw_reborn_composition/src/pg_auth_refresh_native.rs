//! Original refresh custody in the existing account refresh journal. No
//! database transaction spans host authorization or an issuer request.
use super::*;
use crate::oauth_provider_client::native_refresh::{
    NativeRefreshClientBinding, NativeRefreshClientSelection, NativeRefreshInput,
    NativeRefreshPreparation,
};
use crate::pg_auth_product_services::http_original::RawResponse;
use brassclaw_auth::{
    AuthProviderClient, CredentialRefreshId, CredentialRefreshOutcome,
    CredentialRefreshPublication, OAuthProviderRefreshRequest,
};
use brassclaw_host_api::{ResourceScope, RuntimeHttpEgressRequest};
use brassclaw_secrets::{SecretCustodySource, SecretCustodyState};
use secrecy::{ExposeSecret, SecretString};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NativeRefreshCustody {
    format: String,
    dispatched: CredentialRefreshAction,
    installation: Option<AccountInstallation>,
    client_binding: Option<NativeRefreshClientBinding>,
    input: SecretCustodySource,
    preparation: Option<SecretCustodySource>,
    transport: Option<NativeRefreshTransport>,
    response: Option<SecretCustodySource>,
    projection: Option<NativeRefreshProjection>,
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeRefreshTransport {
    request: SecretCustodySource,
    request_started_at: brassclaw_auth::Timestamp,
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeRefreshProjection {
    source: SecretCustodySource,
    outputs: Option<NativeRefreshOutputs>,
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NativeRefreshOutputs {
    access: SecretCustodySource,
    access_expires_at: Option<brassclaw_auth::Timestamp>,
    refresh: Option<SecretCustodySource>,
    refresh_client: Option<SecretCustodySource>,
}

fn handle(id: CredentialRefreshId, slot: &str) -> Result<SecretHandle, AuthProductError> {
    SecretHandle::new(format!("native-oauth-refresh-{id}-{slot}"))
        .map_err(|_| AuthProductError::BackendConflict)
}
fn context(custody: &NativeRefreshCustody) -> serde_json::Value {
    serde_json::json!({"format":"native-oauth-refresh-input/1", "dispatched":custody.dispatched,
        "installation":custody.installation,"client_binding":custody.client_binding})
}
fn preparation_context(custody: &NativeRefreshCustody) -> serde_json::Value {
    serde_json::json!({"format":"native-oauth-refresh-preparation/1","input_context":context(custody),"input":custody.input})
}
fn request_context(
    custody: &NativeRefreshCustody,
    started: brassclaw_auth::Timestamp,
) -> serde_json::Value {
    serde_json::json!({"format":"native-oauth-refresh-request/1","input_context":context(custody),"input":custody.input,"preparation":custody.preparation,"request_started_at":started})
}
fn response_context(custody: &NativeRefreshCustody) -> serde_json::Value {
    serde_json::json!({"format":"native-oauth-refresh-response/1","input_context":context(custody),"input":custody.input,"preparation":custody.preparation,"transport":custody.transport})
}
fn publication_context(
    document: &StoredRefreshAction,
    outputs: &Option<NativeRefreshOutputs>,
) -> Result<serde_json::Value, AuthProductError> {
    let c = native(document)?;
    Ok(
        serde_json::json!({"format":"native-oauth-refresh-publication/1","input_context":context(c),"input":c.input,"preparation":c.preparation,"transport":c.transport,"response":c.response,"outputs":outputs,"action":document.action,"installation":document.auth_installation_origin}),
    )
}
fn native(document: &StoredRefreshAction) -> Result<&NativeRefreshCustody, AuthProductError> {
    document
        .native_refresh
        .as_ref()
        .ok_or(AuthProductError::BackendConflict)
}
fn selected(source: &SecretCustodySource, scope: &ResourceScope, expected: &SecretHandle) -> bool {
    source.scope == *scope && source.handle == *expected && !source.reference.is_empty()
}
pub(super) fn validate_document(document: &StoredRefreshAction) -> Result<(), AuthProductError> {
    let Some(c) = &document.native_refresh else {
        return Ok(());
    };
    let action = &c.dispatched;
    let scope = &action.original.scope.resource;
    let id = action.original.id;
    action.provider_dispatch()?;
    if c.format != "native-oauth-refresh/1"
        || !document.action.same_intent(action)
        || document.auth_installation_origin != c.installation
        || !matches!(action.outcome, CredentialRefreshOutcome::Submitted)
        || action.publication != CredentialRefreshPublication::Pending
        || action.destinations.is_none()
        || action.source.is_none()
        || !selected(&c.input, scope, &handle(id, "input")?)
        || (c.transport.is_some() && c.preparation.is_none())
        || (c.response.is_some() && c.transport.is_none())
        || (c.projection.is_some() && c.response.is_none())
    {
        return Err(AuthProductError::BackendConflict);
    }
    for (source, slot) in [
        (c.preparation.as_ref(), "preparation"),
        (c.transport.as_ref().map(|t| &t.request), "request"),
        (c.response.as_ref(), "response"),
        (c.projection.as_ref().map(|p| &p.source), "publication"),
    ] {
        if let Some(source) = source
            && !selected(source, scope, &handle(id, slot)?)
        {
            return Err(AuthProductError::BackendConflict);
        }
    }
    if let Some(binding) = &c.client_binding {
        let s = binding.source();
        if s.scope != action.expected_account.scope.resource
            || s.reference.is_empty()
            || &s.handle == binding.replacement()
        {
            return Err(AuthProductError::BackendConflict);
        }
    }
    Ok(())
}

impl PgAuthProductServices {
    pub(super) async fn refuse_native_refresh_legacy_write(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        document: &StoredRefreshAction,
    ) -> Result<(), AuthProductError> {
        if document.native_refresh.is_some()
            || self
                .secret_store
                .custody_in_transaction(
                    tx,
                    &document.action.original.scope.resource,
                    &handle(document.action.original.id, "input")?,
                )
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
                .is_some()
        {
            return Err(AuthProductError::BackendConflict);
        }
        Ok(())
    }

    async fn lock_native_refresh_slots(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        custody: &NativeRefreshCustody,
    ) -> Result<(), AuthProductError> {
        self.lock_native_refresh_slots_with_additional(tx, custody, &[])
            .await
    }

    async fn lock_native_refresh_slots_with_additional(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        custody: &NativeRefreshCustody,
        additional: &[(ResourceScope, SecretHandle)],
    ) -> Result<(), AuthProductError> {
        let scope = &custody.dispatched.original.scope.resource;
        let id = custody.dispatched.original.id;
        let mut identities = Vec::new();
        for slot in [
            "input",
            "preparation",
            "request",
            "response",
            "publication",
            "input-read",
            "preparation-read",
            "response-read",
        ] {
            identities.push((scope.clone(), handle(id, slot)?));
        }
        let destinations = custody
            .dispatched
            .destinations
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let account_scope = &custody.dispatched.expected_account.scope.resource;
        identities.push((account_scope.clone(), handle(id, "client-read")?));
        identities.extend([
            (account_scope.clone(), destinations.access_secret.clone()),
            (account_scope.clone(), destinations.refresh_secret.clone()),
        ]);
        let source = custody
            .dispatched
            .source
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        identities.push((source.scope.clone(), source.handle.clone()));
        if let Some(binding) = &custody.client_binding {
            let source = binding.source();
            identities.push((source.scope, source.handle));
            identities.push((account_scope.clone(), binding.replacement().clone()));
        }
        identities.extend(additional.iter().cloned());
        let borrowed: Vec<_> = identities
            .iter()
            .map(|(scope, handle)| (scope, handle))
            .collect();
        self.secret_store
            .lock_record_references_in_transaction(tx, &borrowed)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?;
        Ok(())
    }

    async fn locked_native_refresh(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        original: &CredentialRefreshOriginal,
    ) -> Result<(StoredRefreshAction, i64), AuthProductError> {
        let (tenant, scope, id) = key(original)?;
        let row=tx.query_opt("SELECT data,revision FROM brassclaw_product_auth_refreshes WHERE tenant_id=$1 AND scope_ref=$2 AND id=$3 FOR UPDATE",&[&tenant,&scope,&id]).await.map_err(db_err)?.ok_or(AuthProductError::BackendConflict)?;
        let document = decode_document(&row)?;
        if document.action.original != *original {
            return Err(AuthProductError::BackendConflict);
        }
        Ok((document, row.get(1)))
    }

    async fn save_native_refresh(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        document: &StoredRefreshAction,
        revision: i64,
    ) -> Result<(), AuthProductError> {
        validate_document(document)?;
        let (tenant, scope, id) = key(&document.action.original)?;
        let json =
            serde_json::to_value(document).map_err(|_| AuthProductError::BackendUnavailable)?;
        let rows=tx.execute("UPDATE brassclaw_product_auth_refreshes SET data=$4,blocks_refresh=$5,revision=revision+1 WHERE tenant_id=$1 AND scope_ref=$2 AND id=$3 AND revision=$6",&[&tenant,&scope,&id,&json,&blocks(&document.action),&revision]).await.map_err(db_err)?;
        if rows != 1 {
            return Err(AuthProductError::BackendConflict);
        }
        let (actual, actual_revision) = self
            .locked_native_refresh(tx, &document.action.original)
            .await?;
        if actual != *document || Some(actual_revision) != revision.checked_add(1) {
            return Err(AuthProductError::BackendConflict);
        }
        Ok(())
    }
}

struct AdmittedRefresh {
    custody: NativeRefreshCustody,
    input: NativeRefreshInput,
}
struct PreparedRefresh {
    custody: NativeRefreshCustody,
    preparation: NativeRefreshPreparation,
}

impl PgAuthProductServices {
    async fn read_native_refresh_document(
        &self,
        request: &CredentialRefreshRequest,
    ) -> Result<Option<StoredRefreshAction>, AuthProductError> {
        let original = CredentialRefreshOriginal::from(request);
        let (tenant, scope, id) = key(&original)?;
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(pool_err)?,
        );
        let tx = client.transaction().await.map_err(db_err)?;
        let row=tx.query_opt("SELECT data FROM brassclaw_product_auth_refreshes WHERE tenant_id=$1 AND scope_ref=$2 AND id=$3",&[&tenant,&scope,&id]).await.map_err(db_err)?;
        let document = row.as_ref().map(decode_document).transpose()?;
        if let Some(document) = &document {
            document.action.original.verify(request)?;
        }
        if document.as_ref().is_none_or(|d| d.native_refresh.is_none())
            && self
                .secret_store
                .custody_in_transaction(
                    &tx,
                    &original.scope.resource,
                    &handle(original.id, "input")?,
                )
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
                .is_some()
        {
            return Err(AuthProductError::BackendConflict);
        }
        tx.rollback().await.map_err(db_err)?;
        Ok(document)
    }

    pub(crate) async fn recover_native_refresh(
        &self,
        request: &CredentialRefreshRequest,
    ) -> Result<Option<CredentialRefreshAction>, AuthProductError> {
        let Some(document) = self.read_native_refresh_document(request).await? else {
            return Ok(None);
        };
        let Some(custody) = &document.native_refresh else {
            return Ok(None);
        };
        if custody.projection.is_some() {
            return self
                .read_native_refresh_publication(&document)
                .await
                .map(Some);
        }
        if document.action != custody.dispatched {
            return Err(AuthProductError::BackendConflict);
        }
        if custody.response.is_none() {
            let mut client = crate::pg_transaction_client::TransactionClient::from_client(
                self.pool.get().await.map_err(pool_err)?,
            );
            let tx = client
                .build_transaction()
                .read_only(true)
                .start()
                .await
                .map_err(db_err)?;
            self.authenticate_native_original_history(&tx, &custody.input, context(custody))
                .await?;
            if let Some(preparation) = &custody.preparation {
                self.authenticate_native_original_history(
                    &tx,
                    preparation,
                    preparation_context(custody),
                )
                .await?;
            }
            if let Some(transport) = &custody.transport {
                self.authenticate_native_original_history(
                    &tx,
                    &transport.request,
                    request_context(custody, transport.request_started_at),
                )
                .await?;
            }
            tx.commit().await.map_err(db_err)?;
            client.recycle_after_commit();
            return Ok(Some(document.action));
        }
        match Box::pin(self.project_native_refresh(&document)).await {
            Ok(action) => Ok(Some(action)),
            Err(error) => {
                let after = self
                    .read_native_refresh_document(request)
                    .await?
                    .ok_or(AuthProductError::BackendConflict)?;
                if native(&after)?.projection.is_some() {
                    self.read_native_refresh_publication(&after).await.map(Some)
                } else {
                    Err(error)
                }
            }
        }
    }

    async fn fresh_native_refresh_installation(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        document: &StoredRefreshAction,
    ) -> Result<(), AuthProductError> {
        match &document.auth_installation_origin {
            Some(origin) => {
                origin
                    .lock_for_account(self, tx, &document.action.expected_account)
                    .await
            }
            None => {
                self.lock_unselected_owned_account(tx, &document.action.expected_account)
                    .await
            }
        }
    }

    async fn create_native_refresh_original(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        scope: &ResourceScope,
        target: &SecretHandle,
        material: SecretString,
        context: serde_json::Value,
    ) -> Result<SecretCustodySource, AuthProductError> {
        if self
            .secret_store
            .inspect_record_reference_in_transaction(tx, scope, target)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .is_some()
        {
            return Err(AuthProductError::BackendConflict);
        }
        let written = self
            .secret_store
            .put_original_in_transaction(
                tx,
                scope.clone(),
                target.clone(),
                material.clone(),
                context.clone(),
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        let source = SecretCustodySource {
            scope: scope.clone(),
            handle: target.clone(),
            reference: written.reference,
        };
        self.authenticate_native_original(tx, &source, context)
            .await?;
        if !self
            .secret_store
            .matches_in_transaction(tx, scope, target, &material)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
        {
            return Err(AuthProductError::BackendConflict);
        }
        Ok(source)
    }

    async fn read_native_refresh_ordinary(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        source: &SecretCustodySource,
    ) -> Result<SecretString, AuthProductError> {
        if self
            .secret_store
            .custody_in_transaction(tx, &source.scope, &source.handle)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .is_some()
        {
            return Err(AuthProductError::BackendConflict);
        }
        let lease = self
            .secret_store
            .lease_once_if_record_reference_in_transaction(
                tx,
                &source.scope,
                &source.handle,
                &source.reference,
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        self.secret_store
            .consume_in_transaction(tx, &source.scope, lease.id)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)
    }

    async fn admit_native_refresh(
        &self,
        prepared: CredentialRefreshPrepared,
        selection: NativeRefreshClientSelection,
        provider: &crate::oauth_provider_client::HostOAuthProviderClient,
    ) -> Result<Option<AdmittedRefresh>, AuthProductError> {
        let original = prepared.original.clone();
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(pool_err)?,
        );
        let tx = client.transaction().await.map_err(db_err)?;
        let (admission, changed) = self
            .begin_refresh_in_transaction(&tx, prepared, CredentialRefreshAction::begin)
            .await?;
        let CredentialRefreshAdmission::Dispatch(dispatched) = admission else {
            if changed {
                tx.commit().await.map_err(db_err)?;
            } else {
                tx.rollback().await.map_err(db_err)?;
            }
            return Ok(None);
        };
        let (mut document, revision) = self.locked_native_refresh(&tx, &original).await?;
        if document.action != dispatched || document.native_refresh.is_some() {
            return Err(AuthProductError::BackendConflict);
        }
        let binding = match &selection {
            NativeRefreshClientSelection::Static(_) => None,
            NativeRefreshClientSelection::Bound(binding) => Some(binding.clone()),
        };
        let scope = &original.scope.resource;
        let account_scope = &dispatched.expected_account.scope.resource;
        let mut custody = NativeRefreshCustody {
            format: "native-oauth-refresh/1".into(),
            dispatched: dispatched.clone(),
            installation: document.auth_installation_origin.clone(),
            client_binding: binding,
            input: SecretCustodySource {
                scope: scope.clone(),
                handle: handle(original.id, "input")?,
                reference: String::new(),
            },
            preparation: None,
            transport: None,
            response: None,
            projection: None,
        };
        self.lock_native_refresh_slots(&tx, &custody).await?;
        let destinations = dispatched
            .destinations
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let mut empty = vec![
            (account_scope.clone(), destinations.access_secret.clone()),
            (account_scope.clone(), destinations.refresh_secret.clone()),
        ];
        for slot in [
            "input",
            "preparation",
            "request",
            "response",
            "publication",
            "input-read",
            "preparation-read",
            "response-read",
        ] {
            empty.push((scope.clone(), handle(original.id, slot)?));
        }
        empty.push((account_scope.clone(), handle(original.id, "client-read")?));
        if let Some(binding) = &custody.client_binding {
            empty.push((account_scope.clone(), binding.replacement().clone()));
        }
        for (target_scope, target) in empty {
            if self
                .secret_store
                .inspect_record_reference_in_transaction(&tx, &target_scope, &target)
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
                .is_some()
            {
                return Err(AuthProductError::BackendConflict);
            }
        }
        let source = dispatched
            .source
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let lease = self
            .secret_store
            .lease_once_if_record_reference_in_transaction(
                &tx,
                &source.scope,
                &source.handle,
                &source.record_reference,
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        let token = self
            .secret_store
            .consume_in_transaction(&tx, &source.scope, lease.id)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?;
        let material = match selection {
            NativeRefreshClientSelection::Static(material) => {
                crate::oauth_dcr_protocol::StoredDcrClientMaterial {
                    client_id: material.client_id.as_str().to_owned(),
                    client_secret: material.client_secret,
                    redirect_uri: material.redirect_uri.as_str().to_owned(),
                    token_endpoint: material.token_endpoint,
                }
            }
            NativeRefreshClientSelection::Bound(binding) => {
                let raw = match &binding {
                    NativeRefreshClientBinding::Original { source, .. } => {
                        if source.scope != *account_scope {
                            return Err(AuthProductError::BackendConflict);
                        }
                        let context = match &source.state {
                            SecretCustodyState::Original { context } => context.clone(),
                            _ => return Err(AuthProductError::BackendConflict),
                        };
                        self.read_native_original_material(
                            &tx,
                            &binding.source(),
                            context,
                            &handle(original.id, "client-read")?,
                        )
                        .await?
                    }
                    NativeRefreshClientBinding::Ordinary { source, .. } => {
                        if source.scope != *account_scope {
                            return Err(AuthProductError::BackendConflict);
                        }
                        self.verify_native_refresh_client_lineage(&tx, &document, source)
                            .await?;
                        self.read_native_refresh_ordinary(&tx, source).await?
                    }
                };
                serde_json::from_str::<crate::oauth_dcr_protocol::StoredDcrClientMaterial>(
                    raw.expose_secret(),
                )
                .map_err(|_| AuthProductError::BackendConflict)?
            }
        };
        material.clone().into_client_material()?;
        let input = provider.capture_native_refresh_input(token, material);
        custody.input = self
            .create_native_refresh_original(
                &tx,
                scope,
                &handle(original.id, "input")?,
                input.encode()?,
                context(&custody),
            )
            .await?;
        document.native_refresh = Some(custody.clone());
        self.save_native_refresh(&tx, &document, revision).await?;
        tx.commit().await.map_err(db_err)?;
        client.recycle_after_commit();
        Ok(Some(AdmittedRefresh { custody, input }))
    }

    async fn register_native_refresh_preparation(
        &self,
        admitted: &AdmittedRefresh,
        preparation: NativeRefreshPreparation,
    ) -> Result<PreparedRefresh, AuthProductError> {
        preparation.verify(&admitted.custody.dispatched, &admitted.input)?;
        let original = &admitted.custody.dispatched.original;
        let Some(initial) = self
            .read_native_refresh_document(&original.request())
            .await?
        else {
            return Err(AuthProductError::BackendConflict);
        };
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(pool_err)?,
        );
        let tx = client.transaction().await.map_err(db_err)?;
        self.fresh_native_refresh_installation(&tx, &initial)
            .await?;
        let (current, _) = account_document(&tx, original, true).await?;
        let (mut document, revision) = self.locked_native_refresh(&tx, original).await?;
        if native(&document)? != &admitted.custody
            || current.account != document.action.expected_account
            || current.auth_installation_origin != document.auth_installation_origin
        {
            return Err(AuthProductError::BackendConflict);
        }
        let mut custody = native(&document)?.clone();
        self.lock_native_refresh_slots(&tx, &custody).await?;
        self.authenticate_native_original(&tx, &custody.input, context(&custody))
            .await?;
        if !self
            .secret_store
            .matches_in_transaction(
                &tx,
                &custody.input.scope,
                &custody.input.handle,
                &admitted.input.encode()?,
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
        {
            return Err(AuthProductError::BackendConflict);
        }
        custody.preparation = Some(
            self.create_native_refresh_original(
                &tx,
                &original.scope.resource,
                &handle(original.id, "preparation")?,
                preparation.encode()?,
                preparation_context(&custody),
            )
            .await?,
        );
        document.native_refresh = Some(custody.clone());
        self.save_native_refresh(&tx, &document, revision).await?;
        tx.commit().await.map_err(db_err)?;
        client.recycle_after_commit();
        Ok(PreparedRefresh {
            custody,
            preparation,
        })
    }

    pub(crate) async fn try_native_refresh(
        &self,
        request: &CredentialRefreshRequest,
        expected: &CredentialAccount,
        provider: Option<&crate::product_auth_providers::NativeOAuthProviderClient>,
    ) -> Result<Option<CredentialRefreshAction>, AuthProductError> {
        if let Some(action) = Box::pin(self.recover_native_refresh(request)).await? {
            return Ok(Some(action));
        }
        let Some(provider) = provider else {
            return Ok(None);
        };
        let Some(refresh_secret) = &expected.refresh_secret else {
            return Ok(None);
        };
        let egress = provider.original_egress()?;
        let client = provider.client_for(request.provider.as_str())?;
        let provider_request = OAuthProviderRefreshRequest {
            refresh_id: request.id,
            provider: expected.provider.clone(),
            scope: expected.scope.clone(),
            account_id: expected.id,
            refresh_secret: refresh_secret.clone(),
            scopes: expected.scopes.clone(),
        };
        let preparation = client.prepare_refresh(&provider_request).await?;
        let selection = client
            .select_native_refresh_client(&provider_request, &preparation)
            .await?;
        let admitted = self
            .admit_native_refresh(
                CredentialRefreshPrepared {
                    original: CredentialRefreshOriginal::from(request),
                    expected_account: expected.clone(),
                    preparation: Some(preparation),
                },
                selection,
                &client,
            )
            .await?;
        let Some(admitted) = admitted else {
            if let Some(action) = Box::pin(self.recover_native_refresh(request)).await? {
                return Ok(Some(action));
            }
            return self
                .reconcile_refresh_action(request)
                .await?
                .map(Some)
                .ok_or(AuthProductError::BackendUnavailable);
        };
        let preparation = client
            .prepare_native_refresh(&admitted.custody.dispatched, &admitted.input)
            .await?;
        let dispatch = self
            .register_native_refresh_preparation(&admitted, preparation)
            .await?;
        let _transport_result = egress
            .execute_with_original_custody(
                dispatch.preparation.request.clone(),
                Box::new(transport::RefreshCustodian::new(self, &dispatch)),
            )
            .await;
        Box::pin(self.recover_native_refresh(request))
            .await?
            .map(Some)
            .ok_or(AuthProductError::BackendUnavailable)
    }
}

fn same_refresh_credential_subject(
    parent: &CredentialAccount,
    current: &CredentialAccount,
    refresh: &SecretHandle,
) -> bool {
    parent.id == current.id
        && parent.provider == current.provider
        && parent.scope == current.scope
        && parent.ownership == current.ownership
        && parent.owner_extension == current.owner_extension
        && parent.refresh_secret.as_ref() == Some(refresh)
}

impl PgAuthProductServices {
    async fn verify_native_refresh_client_lineage(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        document: &StoredRefreshAction,
        client_source: &SecretCustodySource,
    ) -> Result<(), AuthProductError> {
        use futures::TryStreamExt;
        let account = &document.action.expected_account;
        let token = document
            .action
            .source
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let token_source = SecretCustodySource {
            scope: token.scope.clone(),
            handle: token.handle.clone(),
            reference: token.record_reference.clone(),
        };
        let tenant = account.scope.resource.tenant_id.as_str();
        let token_reference = token_source.reference.as_str();
        let client_reference = client_source.reference.as_str();
        let mut proven = 0usize;
        {
            // These are exact candidate lookups, not an inventory/absence
            // claim. Only the canonical encrypted publication proves lineage.
            let parameters: [&(dyn tokio_postgres::types::ToSql + Sync); 3] =
                [&tenant, &token_reference, &client_reference];
            let rows=tx.query_raw("SELECT data,id FROM brassclaw_product_auth_flows WHERE tenant_id=$1 AND data->'native_callback'->'projection'->'outputs'->'refresh'->>'reference'=$2 AND data->'native_callback'->'projection'->'outputs'->'refresh_client'->>'reference'=$3",parameters).await.map_err(db_err)?;
            futures::pin_mut!(rows);
            while let Some(row) = rows.try_next().await.map_err(db_err)? {
                let parent: crate::auth_flow_custody::StoredAuthFlow =
                    serde_json::from_value(row.get(0))
                        .map_err(|_| AuthProductError::BackendConflict)?;
                if parent.flow.id.to_string() != row.get::<_, String>(1) {
                    return Err(AuthProductError::BackendConflict);
                }
                let outputs = parent
                    .native_callback
                    .as_ref()
                    .and_then(|c| c.projection.as_ref())
                    .and_then(|p| p.outputs.as_ref())
                    .ok_or(AuthProductError::BackendConflict)?;
                if outputs.refresh.as_ref() != Some(&token_source)
                    || outputs.refresh_client.as_ref() != Some(client_source)
                {
                    return Err(AuthProductError::BackendConflict);
                }
                let actual = self
                    .read_native_callback_publication_in_transaction(tx, &parent)
                    .await?;
                let published = actual
                    .action
                    .published_account
                    .as_ref()
                    .ok_or(AuthProductError::BackendConflict)?;
                if !same_refresh_credential_subject(published, account, &token_source.handle)
                    || AccountInstallation::from_flow(published, &parent)?
                        != document.auth_installation_origin
                {
                    return Err(AuthProductError::BackendConflict);
                }
                proven = proven
                    .checked_add(1)
                    .ok_or(AuthProductError::BackendConflict)?;
            }
        }
        {
            let account_id = account.id.to_string();
            let parameters: [&(dyn tokio_postgres::types::ToSql + Sync); 4] =
                [&tenant, &account_id, &token_reference, &client_reference];
            let rows=tx.query_raw("SELECT data,id,scope_ref,account_id FROM brassclaw_product_auth_refreshes WHERE tenant_id=$1 AND account_id=$2 AND data->'native_refresh'->'projection'->'outputs'->'refresh'->>'reference'=$3 AND data->'native_refresh'->'projection'->'outputs'->'refresh_client'->>'reference'=$4",parameters).await.map_err(db_err)?;
            futures::pin_mut!(rows);
            while let Some(row) = rows.try_next().await.map_err(db_err)? {
                let parent = decode_document(&row)?;
                let (_, scope_ref, id) = key(&parent.action.original)?;
                if row.get::<_, String>(1) != id
                    || row.get::<_, String>(2) != scope_ref
                    || row.get::<_, String>(3) != account_id
                {
                    return Err(AuthProductError::BackendConflict);
                }
                let outputs = native(&parent)?
                    .projection
                    .as_ref()
                    .and_then(|p| p.outputs.as_ref())
                    .ok_or(AuthProductError::BackendConflict)?;
                if outputs.refresh.as_ref() != Some(&token_source)
                    || outputs.refresh_client.as_ref() != Some(client_source)
                {
                    return Err(AuthProductError::BackendConflict);
                }
                let actual = self
                    .read_native_refresh_publication_in_transaction(tx, &parent)
                    .await?;
                let published = actual
                    .published_account
                    .as_ref()
                    .ok_or(AuthProductError::BackendConflict)?;
                if !same_refresh_credential_subject(published, account, &token_source.handle)
                    || parent.auth_installation_origin != document.auth_installation_origin
                {
                    return Err(AuthProductError::BackendConflict);
                }
                proven = proven
                    .checked_add(1)
                    .ok_or(AuthProductError::BackendConflict)?;
            }
        }
        if proven != 1 {
            return Err(AuthProductError::BackendConflict);
        }
        Ok(())
    }
}

#[path = "pg_auth_refresh_native_projection.rs"]
mod projection;
#[path = "pg_auth_refresh_native_transport.rs"]
mod transport;
#[path = "pg_auth_refresh_native_uninstall.rs"]
mod uninstall;
