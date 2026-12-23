//! Final host admission and actual lossless return under the existing refresh
//! original. Late replies remain attributable while an installation is Removing.
use super::*;
use brassclaw_host_runtime::{HostHttpOriginalCustody, HostHttpOriginalCustodyError};

pub(super) struct RefreshCustodian<'a> {
    auth: &'a PgAuthProductServices,
    dispatch: &'a PreparedRefresh,
    transport: Option<NativeRefreshTransport>,
}
impl<'a> RefreshCustodian<'a> {
    pub(super) fn new(auth: &'a PgAuthProductServices, dispatch: &'a PreparedRefresh) -> Self {
        Self {
            auth,
            dispatch,
            transport: None,
        }
    }
}
#[async_trait::async_trait]
impl HostHttpOriginalCustody for RefreshCustodian<'_> {
    async fn authenticate_request(
        &mut self,
        actual: &RuntimeHttpEgressRequest,
    ) -> Result<(), HostHttpOriginalCustodyError> {
        if self.transport.is_some() {
            return Err(HostHttpOriginalCustodyError);
        }
        let mut expected = self.dispatch.preparation.request.clone();
        expected.network_policy = actual.network_policy.clone();
        if expected != *actual
            || !actual.credential_injections.is_empty()
            || actual.save_body_to.is_some()
        {
            return Err(HostHttpOriginalCustodyError);
        }
        self.transport = Some(
            self.auth
                .register_native_refresh_transport(self.dispatch, actual)
                .await
                .map_err(|_| HostHttpOriginalCustodyError)?,
        );
        Ok(())
    }
    async fn retain(
        self: Box<Self>,
        material: brassclaw_secrets::SecretMaterial,
    ) -> Result<(), HostHttpOriginalCustodyError> {
        let transport = self
            .transport
            .as_ref()
            .ok_or(HostHttpOriginalCustodyError)?;
        let response = serde_json::from_str(material.expose_secret())
            .map_err(|_| HostHttpOriginalCustodyError)?;
        self.auth
            .record_native_refresh_response(
                self.dispatch,
                transport,
                RawResponse {
                    request_started_at: transport.request_started_at,
                    received_at: crate::clock::observe(),
                    response,
                },
            )
            .await
            .map_err(|_| HostHttpOriginalCustodyError)
    }
}

impl PgAuthProductServices {
    async fn verify_fresh_native_refresh_source(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        custody: &NativeRefreshCustody,
        input: &NativeRefreshInput,
    ) -> Result<(), AuthProductError> {
        let source = custody
            .dispatched
            .source
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        // The conditional lease also checks current material usability/expiry;
        // the canonical source lock remains held through acknowledged admission.
        let lease = self
            .secret_store
            .lease_once_if_record_reference_in_transaction(
                tx,
                &source.scope,
                &source.handle,
                &source.record_reference,
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        let _material = self
            .secret_store
            .consume_in_transaction(tx, &source.scope, lease.id)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?;
        if !self
            .secret_store
            .inspect_matches_if_record_reference_in_transaction(
                tx,
                &source.scope,
                &source.handle,
                &source.record_reference,
                &input.refresh_token,
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
        {
            return Err(AuthProductError::BackendConflict);
        }
        if let Some(binding) = &custody.client_binding {
            match binding {
                NativeRefreshClientBinding::Original { source, .. } => {
                    let current = self
                        .secret_store
                        .custody_in_transaction(tx, &source.scope, &source.handle)
                        .await
                        .map_err(|_| AuthProductError::BackendUnavailable)?;
                    if current.as_ref() != Some(source.as_ref()) {
                        return Err(AuthProductError::BackendConflict);
                    }
                }
                NativeRefreshClientBinding::Ordinary { source, .. } => {
                    if self
                        .secret_store
                        .inspect_record_reference_in_transaction(tx, &source.scope, &source.handle)
                        .await
                        .map_err(|_| AuthProductError::BackendUnavailable)?
                        .as_ref()
                        != Some(&source.reference)
                        || self
                            .secret_store
                            .custody_in_transaction(tx, &source.scope, &source.handle)
                            .await
                            .map_err(|_| AuthProductError::BackendUnavailable)?
                            .is_some()
                    {
                        return Err(AuthProductError::BackendConflict);
                    }
                }
            }
        }
        Ok(())
    }

    async fn register_native_refresh_transport(
        &self,
        dispatch: &PreparedRefresh,
        actual: &RuntimeHttpEgressRequest,
    ) -> Result<NativeRefreshTransport, AuthProductError> {
        let first = &dispatch.custody;
        let original = &first.dispatched.original;
        let initial = self
            .read_native_refresh_document(&original.request())
            .await?
            .ok_or(AuthProductError::BackendConflict)?;
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(pool_err)?,
        );
        let tx = client.transaction().await.map_err(db_err)?;
        self.fresh_native_refresh_installation(&tx, &initial)
            .await?;
        let (account, _) = account_document(&tx, original, true).await?;
        let (mut document, revision) = self.locked_native_refresh(&tx, original).await?;
        let custody = native(&document)?.clone();
        if custody != *first
            || custody.transport.is_some()
            || custody.response.is_some()
            || custody.projection.is_some()
            || account.account != custody.dispatched.expected_account
            || account.auth_installation_origin != custody.installation
        {
            return Err(AuthProductError::BackendConflict);
        }
        self.lock_native_refresh_slots(&tx, &custody).await?;
        let input_raw = self
            .read_native_original_material(
                &tx,
                &custody.input,
                context(&custody),
                &handle(original.id, "input-read")?,
            )
            .await?;
        let input = NativeRefreshInput::decode(&input_raw)?;
        dispatch.preparation.verify(&custody.dispatched, &input)?;
        self.verify_fresh_native_refresh_source(&tx, &custody, &input)
            .await?;
        let prepared = custody
            .preparation
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        self.authenticate_native_original(&tx, prepared, preparation_context(&custody))
            .await?;
        if !self
            .secret_store
            .matches_in_transaction(
                &tx,
                &prepared.scope,
                &prepared.handle,
                &dispatch.preparation.encode()?,
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
        {
            return Err(AuthProductError::BackendConflict);
        }
        let destinations = custody
            .dispatched
            .destinations
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let mut targets = vec![&destinations.access_secret, &destinations.refresh_secret];
        if let Some(binding) = &custody.client_binding {
            targets.push(binding.replacement());
        }
        for target in targets {
            if self
                .secret_store
                .inspect_record_reference_in_transaction(
                    &tx,
                    &custody.dispatched.expected_account.scope.resource,
                    target,
                )
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
                .is_some()
            {
                return Err(AuthProductError::BackendConflict);
            }
        }
        let started = crate::clock::auth_now()?;
        #[derive(Serialize)]
        struct RequestOriginal<'a> {
            request_started_at: brassclaw_auth::Timestamp,
            request: &'a RuntimeHttpEgressRequest,
        }
        let raw = SecretString::from(
            serde_json::to_string(&RequestOriginal {
                request_started_at: started,
                request: actual,
            })
            .map_err(|_| AuthProductError::BackendUnavailable)?,
        );
        let source = self
            .create_native_refresh_original(
                &tx,
                &original.scope.resource,
                &handle(original.id, "request")?,
                raw,
                request_context(&custody, started),
            )
            .await?;
        let transport = NativeRefreshTransport {
            request: source,
            request_started_at: started,
        };
        document
            .native_refresh
            .as_mut()
            .ok_or(AuthProductError::BackendConflict)?
            .transport = Some(transport.clone());
        self.save_native_refresh(&tx, &document, revision).await?;
        tx.commit().await.map_err(db_err)?;
        client.recycle_after_commit();
        Ok(transport)
    }

    async fn record_native_refresh_response(
        &self,
        dispatch: &PreparedRefresh,
        transport: &NativeRefreshTransport,
        response: RawResponse,
    ) -> Result<(), AuthProductError> {
        if response.request_started_at != transport.request_started_at
            || response
                .received_at
                .is_some_and(|received| received < response.request_started_at)
        {
            return Err(AuthProductError::BackendConflict);
        }
        let mut expected = dispatch.custody.clone();
        expected.transport = Some(transport.clone());
        let original = &expected.dispatched.original;
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(pool_err)?,
        );
        let tx = client.transaction().await.map_err(db_err)?;
        let (mut document, revision) = self.locked_native_refresh(&tx, original).await?;
        let custody = native(&document)?.clone();
        let mut without_response = custody.clone();
        without_response.response = None;
        without_response.projection = None;
        if without_response != expected {
            return Err(AuthProductError::BackendConflict);
        }
        self.lock_native_refresh_slots(&tx, &custody).await?;
        self.authenticate_native_original_history(&tx, &expected.input, context(&expected))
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
        let raw = response.encode()?;
        if let Some(source) = &custody.response {
            self.authenticate_native_original_history(&tx, source, response_context(&expected))
                .await?;
            if !self
                .secret_store
                .matches_in_transaction(&tx, &source.scope, &source.handle, &raw)
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
            {
                return Err(AuthProductError::BackendConflict);
            }
            tx.rollback().await.map_err(db_err)?;
            return Ok(());
        }
        let source = self
            .create_native_refresh_original(
                &tx,
                &original.scope.resource,
                &handle(original.id, "response")?,
                raw,
                response_context(&expected),
            )
            .await?;
        document
            .native_refresh
            .as_mut()
            .ok_or(AuthProductError::BackendConflict)?
            .response = Some(source);
        self.save_native_refresh(&tx, &document, revision).await?;
        tx.commit().await.map_err(db_err)?;
        client.recycle_after_commit();
        Ok(())
    }
}
