//! The existing host's final-request admission and lossless raw return custody.
//! No database transaction spans the HTTP transport, including late replies.
use super::*;
use crate::auth_flow_custody::NativeOAuthCallbackTransport;
use brassclaw_host_api::RuntimeHttpEgressRequest;
use brassclaw_host_runtime::{HostHttpOriginalCustody, HostHttpOriginalCustodyError};
use secrecy::ExposeSecret;

pub(super) struct CallbackCustodian<'a> {
    auth: &'a PgAuthProductServices,
    dispatch: &'a NativeCallbackDispatch,
    transport: Option<NativeOAuthCallbackTransport>,
}
impl<'a> CallbackCustodian<'a> {
    pub(super) fn new(
        auth: &'a PgAuthProductServices,
        dispatch: &'a NativeCallbackDispatch,
    ) -> Self {
        Self {
            auth,
            dispatch,
            transport: None,
        }
    }
}
#[async_trait::async_trait]
impl HostHttpOriginalCustody for CallbackCustodian<'_> {
    async fn authenticate_request(
        &mut self,
        actual: &RuntimeHttpEgressRequest,
    ) -> Result<(), HostHttpOriginalCustodyError> {
        if self.transport.is_some() {
            return Err(HostHttpOriginalCustodyError);
        }
        let mut expected = self.dispatch.preparation.request.clone();
        // Only the actual host's staged current network policy may replace the
        // retained request fallback. No raw body/header/scope substitution.
        expected.network_policy = actual.network_policy.clone();
        if expected != *actual
            || !actual.credential_injections.is_empty()
            || actual.save_body_to.is_some()
        {
            return Err(HostHttpOriginalCustodyError);
        }
        self.transport = Some(
            self.auth
                .register_native_callback_transport(self.dispatch, actual)
                .await
                .map_err(|_| HostHttpOriginalCustodyError)?,
        );
        Ok(())
    }

    async fn retain(
        self: Box<Self>,
        original: brassclaw_secrets::SecretMaterial,
    ) -> Result<(), HostHttpOriginalCustodyError> {
        let transport = self
            .transport
            .as_ref()
            .ok_or(HostHttpOriginalCustodyError)?;
        // Decode ONLY the existing trusted host's lossless codec, never its
        // normally sanitized RuntimeHttpEgressResponse.
        let response = serde_json::from_str(original.expose_secret())
            .map_err(|_| HostHttpOriginalCustodyError)?;
        self.auth
            .record_native_callback_response(
                self.dispatch,
                transport,
                RawResponse {
                    request_started_at: transport.request_started_at,
                    received_at: Utc::now(),
                    response,
                },
            )
            .await
            .map_err(|_| HostHttpOriginalCustodyError)
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawResponse {
    pub(super) request_started_at: Timestamp,
    pub(super) received_at: Timestamp,
    pub(super) response: NetworkResponse,
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NetworkResponse {
    pub(super) status: u16,
    pub(super) headers: Vec<(String, String)>,
    pub(super) body: Vec<u8>,
    pub(super) usage: NetworkUsage,
}
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NetworkUsage {
    request_bytes: u64,
    response_bytes: u64,
    resolved_ip: Option<std::net::IpAddr>,
}
impl RawResponse {
    pub(super) fn encode(&self) -> Result<SecretString, AuthProductError> {
        serde_json::to_string(self)
            .map(SecretString::from)
            .map_err(|_| AuthProductError::BackendUnavailable)
    }
    pub(super) fn decode(value: &SecretString) -> Result<Self, AuthProductError> {
        serde_json::from_str(value.expose_secret()).map_err(|_| AuthProductError::BackendConflict)
    }
}

impl PgAuthProductServices {
    async fn register_native_callback_transport(
        &self,
        dispatch: &NativeCallbackDispatch,
        request: &RuntimeHttpEgressRequest,
    ) -> Result<NativeOAuthCallbackTransport, AuthProductError> {
        let custody = &dispatch.custody;
        let original = &custody.dispatched.original;
        let scope = &original.scope;
        let (initial, _) = self
            .read_flow_document(scope, original.flow_id)
            .await?
            .ok_or(AuthProductError::BackendConflict)?;
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(pool_err)?,
        );
        let tx = client.transaction().await.map_err(db_err)?;
        super::super::super::oauth_installation::lock_original_installation(self, &tx, &initial)
            .await?;
        let (mut document, revision) = locked_flow(&tx, scope, original.flow_id).await?;
        let selected = native(&document)?;
        if selected != custody
            || native(&initial)?.origin != selected.origin
            || initial.flow.update_binding != document.flow.update_binding
            || selected.transport.is_some()
            || selected.response.is_some()
            || selected.projection.is_some()
            || document.auth_custody.oauth_callback.as_ref() != Some(&custody.dispatched)
            || brassclaw_auth::is_terminal_status(document.flow.status)
            || document.flow.expires_at <= Utc::now()
        {
            return Err(AuthProductError::BackendConflict);
        }
        let preparation = selected
            .preparation
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        self.lock_native_callback_slots(&tx, custody, &[]).await?;
        self.authenticate_native_original(
            &tx,
            &custody.input,
            input_context(&custody.dispatched, &custody.origin),
        )
        .await?;
        self.authenticate_native_original(&tx, preparation, preparation_context(custody))
            .await?;
        if !self
            .secret_store
            .inspect_matches_if_record_reference_in_transaction(
                &tx,
                &preparation.scope,
                &preparation.handle,
                &preparation.reference,
                &dispatch.preparation.encode()?,
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
        {
            return Err(AuthProductError::BackendConflict);
        }
        for target in [
            Some(&custody.dispatched.destinations.access_secret),
            Some(&custody.dispatched.destinations.refresh_secret),
            custody.refresh_client_target.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            if self
                .secret_store
                .inspect_record_reference_in_transaction(&tx, &scope.resource, target)
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
                .is_some()
            {
                return Err(AuthProductError::BackendConflict);
            }
        }
        let target = handle(original.flow_id, "request")?;
        if self
            .secret_store
            .inspect_record_reference_in_transaction(&tx, &scope.resource, &target)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .is_some()
        {
            return Err(AuthProductError::BackendConflict);
        }
        let started_at = Utc::now();
        let material = SecretString::from(
            serde_json::to_string(request).map_err(|_| AuthProductError::BackendUnavailable)?,
        );
        let actual = self
            .secret_store
            .put_original_in_transaction(
                &tx,
                scope.resource.clone(),
                target.clone(),
                material,
                request_context(custody, started_at),
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        if actual.scope != scope.resource || actual.handle != target {
            return Err(AuthProductError::BackendConflict);
        }
        let transport = NativeOAuthCallbackTransport {
            request: SecretCustodySource {
                scope: actual.scope,
                handle: actual.handle,
                reference: actual.reference,
            },
            request_started_at: started_at,
        };
        self.authenticate_native_original(
            &tx,
            &transport.request,
            request_context(custody, started_at),
        )
        .await?;
        let expiry = document.flow.expires_at;
        document
            .native_callback
            .as_mut()
            .ok_or(AuthProductError::BackendConflict)?
            .transport = Some(transport.clone());
        self.save_native_callback_flow(&tx, &document, revision)
            .await?;
        tx.commit().await.map_err(db_err)?;
        client.recycle_after_commit();
        if Utc::now() >= expiry {
            return Err(AuthProductError::UnknownOrExpiredFlow);
        }
        Ok(transport)
    }

    async fn record_native_callback_response(
        &self,
        dispatch: &NativeCallbackDispatch,
        transport: &NativeOAuthCallbackTransport,
        response: RawResponse,
    ) -> Result<(), AuthProductError> {
        let mut expected = dispatch.custody.clone();
        expected.transport = Some(transport.clone());
        let original = &expected.dispatched.original;
        let scope = &original.scope;
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(pool_err)?,
        );
        let tx = client.transaction().await.map_err(db_err)?;
        // Already-admitted issuer effects remain attributable while Removing.
        // No installation-liveness check can discard the actual late reply.
        let (mut document, revision) = locked_flow(&tx, scope, original.flow_id).await?;
        let selected = native(&document)?.clone();
        let mut comparable = selected.clone();
        comparable.response = None;
        if comparable != expected
            || selected.projection.is_some()
            || response.request_started_at != transport.request_started_at
        {
            return Err(AuthProductError::BackendConflict);
        }
        self.lock_native_callback_slots(&tx, &expected, &[]).await?;
        self.authenticate_native_original_history(
            &tx,
            &expected.input,
            input_context(&expected.dispatched, &expected.origin),
        )
        .await?;
        let preparation = expected
            .preparation
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        self.authenticate_native_original_history(&tx, preparation, preparation_context(&expected))
            .await?;
        self.authenticate_native_original_history(
            &tx,
            &transport.request,
            request_context(&expected, transport.request_started_at),
        )
        .await?;
        let target = handle(original.flow_id, "response")?;
        let context = response_context(&expected);
        let material = response.encode()?;
        if let Some(selected) = &selected.response {
            self.authenticate_native_original(&tx, selected, context)
                .await?;
            if !self
                .secret_store
                .inspect_matches_if_record_reference_in_transaction(
                    &tx,
                    &selected.scope,
                    &selected.handle,
                    &selected.reference,
                    &material,
                )
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
            {
                return Err(AuthProductError::BackendConflict);
            }
            tx.rollback().await.map_err(db_err)?;
            return Ok(());
        }
        if self
            .secret_store
            .inspect_record_reference_in_transaction(&tx, &scope.resource, &target)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .is_some()
        {
            return Err(AuthProductError::BackendConflict);
        }
        let actual = self
            .secret_store
            .put_original_in_transaction(
                &tx,
                scope.resource.clone(),
                target.clone(),
                material,
                context.clone(),
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        if actual.scope != scope.resource || actual.handle != target {
            return Err(AuthProductError::BackendConflict);
        }
        let source = SecretCustodySource {
            scope: actual.scope,
            handle: actual.handle,
            reference: actual.reference,
        };
        self.authenticate_native_original(&tx, &source, context)
            .await?;
        document
            .native_callback
            .as_mut()
            .ok_or(AuthProductError::BackendConflict)?
            .response = Some(source);
        self.save_native_callback_flow(&tx, &document, revision)
            .await?;
        tx.commit().await.map_err(db_err)?;
        client.recycle_after_commit();
        Ok(())
    }
}
