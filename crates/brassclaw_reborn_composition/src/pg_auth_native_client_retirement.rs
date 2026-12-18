//! Private ordinary client-copy disposition in the existing native Auth owner.
//! Callers authenticate their canonical publication and account cleanup first.
//! This metadata is neither issuer settlement nor generic account provenance.
use super::*;
use brassclaw_host_api::ResourceScope;
use brassclaw_secrets::{SecretCustodySource, SecretCustodyState, SecretIdentityClosure};

pub(super) struct NativeClientRetirement {
    publication: SecretCustodySource,
    refresh: SecretCustodySource,
    client: SecretCustodySource,
    original: serde_json::Value,
    disposition: SecretHandle,
}

impl NativeClientRetirement {
    pub(super) fn new(
        publication: SecretCustodySource,
        refresh: SecretCustodySource,
        client: SecretCustodySource,
        original: serde_json::Value,
        disposition: SecretHandle,
    ) -> Result<Self, AuthProductError> {
        if refresh.scope != client.scope
            || publication.scope.tenant_id != client.scope.tenant_id
            || publication.reference.is_empty()
            || refresh.reference.is_empty()
            || client.reference.is_empty()
            || refresh.handle == client.handle
            || disposition == publication.handle
            || disposition == refresh.handle
            || disposition == client.handle
        {
            return Err(AuthProductError::BackendConflict);
        }
        Ok(Self {
            publication,
            refresh,
            client,
            original,
            disposition,
        })
    }

    pub(super) fn identity(&self) -> (ResourceScope, SecretHandle) {
        (self.publication.scope.clone(), self.disposition.clone())
    }

    fn client_context(&self) -> serde_json::Value {
        serde_json::json!({"format":"native-auth-client-copy-close/1",
            "original":self.original,"publication":self.publication,
            "refresh":self.refresh,"client":self.client})
    }

    fn disposition_context(&self, closed_reference: &str) -> serde_json::Value {
        serde_json::json!({"format":"native-auth-client-copy-retirement/1",
            "client_closure":self.client_context(),
            "closed_client_reference":closed_reference})
    }
}

impl PgAuthProductServices {
    /// Historical read uses only this exact authenticated disposition. It must
    /// remain valid when a successor replaces the mutable client/account rows.
    pub(super) async fn native_client_retirement_complete(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        selected: &NativeClientRetirement,
    ) -> Result<bool, AuthProductError> {
        let (scope, handle) = selected.identity();
        let actual = self
            .secret_store
            .custody_in_transaction(tx, &scope, &handle)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?;
        let Some(actual) = actual else {
            // None may also mean an ordinary value occupies the identity.
            if self
                .secret_store
                .inspect_record_reference_in_transaction(tx, &scope, &handle)
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
                .is_some()
            {
                return Err(AuthProductError::BackendConflict);
            }
            return Ok(false);
        };
        let SecretCustodyState::RetiredOriginal {
            original_reference,
            context,
        } = actual.state
        else {
            return Err(AuthProductError::BackendConflict);
        };
        let closed = context
            .get("closed_client_reference")
            .and_then(serde_json::Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or(AuthProductError::BackendConflict)?;
        if actual.scope != scope
            || actual.handle != handle
            || original_reference.is_empty()
            || context != selected.disposition_context(closed)
        {
            return Err(AuthProductError::BackendConflict);
        }
        Ok(true)
    }

    /// The caller holds the complete canonical lock set and closes all private
    /// Originals in this same transaction. No absent/foreign generation closes.
    pub(super) async fn retire_native_client_copy(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        selected: &NativeClientRetirement,
    ) -> Result<(), AuthProductError> {
        if self.native_client_retirement_complete(tx, selected).await? {
            return Err(AuthProductError::BackendConflict);
        }
        let source = &selected.client;
        if self
            .secret_store
            .custody_in_transaction(tx, &source.scope, &source.handle)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .is_some()
            || self
                .secret_store
                .inspect_record_reference_in_transaction(tx, &source.scope, &source.handle)
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
                .as_ref()
                != Some(&source.reference)
        {
            return Err(AuthProductError::BackendConflict);
        }
        let expected = SecretIdentityClosure::Ordinary {
            reference: source.reference.clone(),
            context: selected.client_context(),
        };
        let closed = self
            .secret_store
            .close_identity_in_transaction(
                tx,
                source.scope.clone(),
                source.handle.clone(),
                expected.clone(),
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        if closed.handle != source.handle || !expected.accepts(&source.scope, &closed) {
            return Err(AuthProductError::BackendConflict);
        }
        let context = selected.disposition_context(&closed.reference);
        let (scope, handle) = selected.identity();
        let written = self
            .secret_store
            .put_original_in_transaction(
                tx,
                scope.clone(),
                handle.clone(),
                "native-auth-client-copy-retirement/1".into(),
                context.clone(),
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        if written.scope != scope
            || written.handle != handle
            || written.state
                != (SecretCustodyState::Original {
                    context: context.clone(),
                })
        {
            return Err(AuthProductError::BackendConflict);
        }
        let expected = SecretIdentityClosure::Original {
            reference: written.reference,
            context,
        };
        let actual = self
            .secret_store
            .close_identity_in_transaction(tx, scope.clone(), handle.clone(), expected.clone())
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        if actual.handle != handle || !expected.accepts(&scope, &actual) {
            return Err(AuthProductError::BackendConflict);
        }
        Ok(())
    }
}
