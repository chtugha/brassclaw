//! Native ordinary OAuth callback originals under the existing Auth flow owner.
//! No database connection spans issuer I/O; no raw bytes enter public records.
use super::*;
use crate::auth_flow_custody::{NativeOAuthCallbackCustody, NativeOAuthCallbackOrigin};
use brassclaw_auth::{OAuthCallbackOriginal, OAuthProviderCallbackRequest, Timestamp};
use brassclaw_secrets::{SecretCustodySource, SecretCustodyState};
use secrecy::SecretString;

fn handle(flow: AuthFlowId, slot: &str) -> Result<SecretHandle, AuthProductError> {
    SecretHandle::new(format!("native-oauth-callback-{flow}-{slot}"))
        .map_err(|_| AuthProductError::BackendConflict)
}

fn input_context(
    dispatched: &OAuthCallbackAction,
    origin: &NativeOAuthCallbackOrigin,
) -> serde_json::Value {
    serde_json::json!({"format":"native-oauth-callback-input/1",
        "dispatched":dispatched, "origin":origin})
}

impl PgAuthProductServices {
    pub(crate) async fn admit_native_callback(
        &self,
        scope: &AuthProductScope,
        claim: OAuthCallbackClaimRequest,
        request: &OAuthProviderCallbackRequest,
    ) -> Result<OAuthCallbackAdmission, AuthProductError> {
        let actual = OAuthCallbackOriginal::from_request(
            scope.clone(),
            claim.original.flow_id,
            claim.original.opaque_state_hash.clone(),
            request,
        )?;
        claim.original.verify(&actual)?;
        // This private encoder borrows the one-shot values only long enough to
        // encrypt them. The type is neither a route DTO nor Debug-capable.
        #[derive(serde::Serialize)]
        struct Input<'a> {
            authorization_code: &'a str,
            pkce_verifier: &'a str,
        }
        let input = SecretString::from(
            serde_json::to_string(&Input {
                authorization_code: request.authorization_code.expose_secret(),
                pkce_verifier: request.pkce_verifier.expose_secret(),
            })
            .map_err(|_| AuthProductError::BackendUnavailable)?,
        );
        self.admit_callback_input(scope, claim, Some(input)).await
    }

    pub(super) async fn retain_native_callback_input(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        document: &mut StoredAuthFlow,
        dispatched: &OAuthCallbackAction,
        input: SecretString,
    ) -> Result<(), AuthProductError> {
        if document.flow.scope != dispatched.original.scope {
            return Err(AuthProductError::CrossScopeDenied);
        }
        if document.native_callback.is_some()
            || document.auth_custody.oauth_callback.as_ref() != Some(dispatched)
            || !matches!(dispatched.outcome, OAuthCallbackOutcome::Submitted)
            || dispatched.publication != brassclaw_auth::OAuthCallbackPublication::Pending
        {
            return Err(AuthProductError::BackendConflict);
        }
        let scope = &dispatched.original.scope.resource;
        let handle = handle(dispatched.original.flow_id, "input")?;
        if self
            .secret_store
            .lock_record_reference_in_transaction(tx, scope, &handle)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .is_some()
        {
            return Err(AuthProductError::BackendConflict);
        }
        let origin = NativeOAuthCallbackOrigin {
            flow: document.flow.clone(),
            oauth_setup: document.auth_custody.oauth_setup.clone(),
            dcr_registration: document.auth_custody.dcr_registration.clone(),
            dcr_legacy: document.auth_custody.dcr_legacy.clone(),
            requirement_setup: document.auth_custody.requirement_setup.clone(),
            update_account_snapshot: document.auth_custody.update_account_snapshot.clone(),
        };
        let context = input_context(dispatched, &origin);
        let actual = self
            .secret_store
            .put_original_in_transaction(tx, scope.clone(), handle.clone(), input, context.clone())
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        if actual.scope != *scope
            || actual.handle != handle
            || actual.state
                != (SecretCustodyState::Original {
                    context: context.clone(),
                })
        {
            return Err(AuthProductError::BackendConflict);
        }
        let source = SecretCustodySource {
            scope: actual.scope,
            handle: actual.handle,
            reference: actual.reference,
        };
        self.authenticate_native_original(tx, &source, context)
            .await?;
        document.native_callback = Some(NativeOAuthCallbackCustody {
            format: "native-oauth-callback/1".into(),
            dispatched: dispatched.clone(),
            origin,
            input: source,
            preparation: None,
            refresh_client_target: None,
            transport: None,
            response: None,
            projection: None,
        });
        Ok(())
    }
}

use crate::oauth_provider_client::native_callback::{
    NativeCallbackPreparation, NativeCallbackRefreshBinding,
};

pub(crate) struct NativeCallbackDispatch {
    custody: NativeOAuthCallbackCustody,
    preparation: NativeCallbackPreparation,
}

fn native(document: &StoredAuthFlow) -> Result<&NativeOAuthCallbackCustody, AuthProductError> {
    let selected = document
        .native_callback
        .as_ref()
        .ok_or(AuthProductError::BackendConflict)?;
    let actual = document
        .auth_custody
        .original_state(&document.flow, &selected.dispatched.original.reference())?
        .ok_or(AuthProductError::BackendConflict)?;
    let scope = &selected.dispatched.original.scope.resource;
    let mut comparable_flow = document.flow.clone();
    comparable_flow.status = selected.origin.flow.status;
    comparable_flow.error = selected.origin.flow.error;
    comparable_flow.updated_at = selected.origin.flow.updated_at;
    comparable_flow.continuation_emitted_at = selected.origin.flow.continuation_emitted_at;
    if let Some(account) = &actual.action.published_account {
        if document.flow.credential_account_id != Some(account.id) {
            return Err(AuthProductError::BackendConflict);
        }
        comparable_flow.credential_account_id = selected.origin.flow.credential_account_id;
    }
    if selected.format != "native-oauth-callback/1"
        || !actual.action.same_intent(&selected.dispatched)
        || comparable_flow != selected.origin.flow
        || selected.origin.flow.scope != selected.dispatched.original.scope
        || selected.origin.oauth_setup != document.auth_custody.oauth_setup
        || selected.origin.dcr_legacy != document.auth_custody.dcr_legacy
        || selected.origin.requirement_setup != document.auth_custody.requirement_setup
        || selected.origin.update_account_snapshot != document.auth_custody.update_account_snapshot
        || selected
            .origin
            .dcr_registration
            .as_ref()
            .map(|a| &a.original)
            != document
                .auth_custody
                .dcr_registration
                .as_ref()
                .map(|a| &a.original)
        || !matches!(selected.dispatched.outcome, OAuthCallbackOutcome::Submitted)
        || selected.dispatched.publication != brassclaw_auth::OAuthCallbackPublication::Pending
        || selected.dispatched.published_account.is_some()
        || selected.input.scope != *scope
        || selected.input.handle != handle(document.flow.id, "input")?
        || selected.input.reference.is_empty()
        || selected
            .preparation
            .as_ref()
            .is_some_and(|s| s.scope != *scope || s.reference.is_empty())
        || (selected.refresh_client_target.is_some() && selected.preparation.is_none())
        || (selected.transport.is_some() && selected.preparation.is_none())
        || (selected.response.is_some() && selected.transport.is_none())
        || (selected.projection.is_some() && selected.response.is_none())
    {
        return Err(AuthProductError::BackendConflict);
    }
    if let Some(prepared) = &selected.preparation
        && prepared.handle != handle(document.flow.id, "preparation")?
    {
        return Err(AuthProductError::BackendConflict);
    }
    if let Some(transport) = &selected.transport
        && (transport.request.scope != *scope
            || transport.request.handle != handle(document.flow.id, "request")?
            || transport.request.reference.is_empty())
    {
        return Err(AuthProductError::BackendConflict);
    }
    if let Some(response) = &selected.response
        && (response.scope != *scope
            || response.handle != handle(document.flow.id, "response")?
            || response.reference.is_empty())
    {
        return Err(AuthProductError::BackendConflict);
    }
    Ok(selected)
}

fn preparation_context(custody: &NativeOAuthCallbackCustody) -> serde_json::Value {
    serde_json::json!({"format":"native-oauth-callback-preparation/1",
        "dispatched":custody.dispatched,"input":custody.input,
        "refresh_client_target":custody.refresh_client_target})
}

/// The selected private source must belong to this actual setup/registration;
/// an authenticated storage owner hint alone cannot establish that relationship.
fn binding_parent(
    document: &StoredAuthFlow,
    preparation: &NativeCallbackPreparation,
) -> Result<Option<(SecretCustodySource, serde_json::Value)>, AuthProductError> {
    let selected = native(document)?;
    let origin = &selected.origin;
    let Some(binding) = &preparation.refresh_binding else {
        return if origin.oauth_setup.is_none()
            && origin.dcr_registration.is_none()
            && origin.dcr_legacy.is_none()
        {
            Ok(None)
        } else {
            Err(AuthProductError::BackendConflict)
        };
    };
    let scope = &selected.dispatched.original.scope.resource;
    let source = binding.source();
    let SecretCustodyState::Retained { source: parent } = &source.state else {
        return Err(AuthProductError::BackendConflict);
    };
    if source.scope != *scope
        || parent.scope != *scope
        || source.reference.is_empty()
        || parent.reference.is_empty()
        || binding.handle() == &selected.dispatched.destinations.access_secret
        || binding.handle() == &selected.dispatched.destinations.refresh_secret
        || binding.handle() == &source.handle
        || binding.handle() == &parent.handle
    {
        return Err(AuthProductError::BackendConflict);
    }
    if let Some(setup) = origin.oauth_setup.as_deref() {
        setup.validate()?;
        setup.definition.verify_flow(&document.flow)?;
        let NativeCallbackRefreshBinding::Original {
            handle, context, ..
        } = binding
        else {
            return Err(AuthProductError::BackendConflict);
        };
        let expected = SecretCustodySource {
            scope: scope.clone(),
            handle: setup.preparation.handle.clone(),
            reference: setup.preparation.reference.clone(),
        };
        let handles = crate::oauth_gate::owned_google_refresh_material_handles(
            &selected.dispatched.destinations.refresh_secret,
        )?;
        if setup.definition.provider.as_str() != brassclaw_auth::GOOGLE_PROVIDER_ID
            || origin.dcr_registration.is_some()
            || origin.dcr_legacy.is_some()
            || parent != &expected
            || source.handle != setup.definition.exchange_use_handle()?
            || handles.first() != Some(handle)
            || context
                != &serde_json::json!({"format":"google-refresh-client/1",
                "refresh_secret":selected.dispatched.destinations.refresh_secret,
                "setup":setup,"exchange_use_reference":source.reference,"predecessor":null})
        {
            return Err(AuthProductError::BackendConflict);
        }
        return Ok(Some((expected, setup.definition.preparation_context())));
    }
    if !matches!(binding, NativeCallbackRefreshBinding::Ordinary { .. }) {
        return Err(AuthProductError::BackendConflict);
    }
    if let Some(action) = &origin.dcr_registration {
        if origin.dcr_legacy.is_some() {
            return Err(AuthProductError::BackendConflict);
        }
        document
            .auth_custody
            .dcr_original_state(&document.flow, &action.original)?
            .ok_or(AuthProductError::BackendConflict)?;
        let brassclaw_auth::DcrChallengePublication::Ready(challenge) = &action.publication else {
            return Err(AuthProductError::BackendConflict);
        };
        if source.handle != challenge.client.handle
            || source.reference != challenge.client.reference
        {
            return Err(AuthProductError::BackendConflict);
        }
        return Ok(Some((
            parent.clone(),
            action.output_context("client", &challenge.authorization_url)?,
        )));
    }
    if let Some(selection) = &origin.dcr_legacy {
        selection.validate()?;
        selection.original.verify_flow(&document.flow)?;
        let expected = SecretCustodySource {
            scope: scope.clone(),
            handle: selection.retained.handle.clone(),
            reference: selection.retained.reference.clone(),
        };
        if parent != &expected {
            return Err(AuthProductError::BackendConflict);
        }
        return Ok(Some((expected, selection.context())));
    }
    Err(AuthProductError::BackendConflict)
}

impl PgAuthProductServices {
    async fn authenticate_native_original(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        selected: &SecretCustodySource,
        context: serde_json::Value,
    ) -> Result<(), AuthProductError> {
        let actual = self
            .secret_store
            .custody_in_transaction(tx, &selected.scope, &selected.handle)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        if actual.scope != selected.scope
            || actual.handle != selected.handle
            || actual.reference != selected.reference
            || actual.state != (SecretCustodyState::Original { context })
        {
            return Err(AuthProductError::BackendConflict);
        }
        Ok(())
    }

    pub(crate) async fn register_native_callback_preparation(
        &self,
        dispatched: &OAuthCallbackAction,
        preparation: NativeCallbackPreparation,
    ) -> Result<NativeCallbackDispatch, AuthProductError> {
        let scope = &dispatched.original.scope;
        preparation.verify_original(&dispatched.original)?;
        let (initial, _) = self
            .read_flow_document(scope, dispatched.original.flow_id)
            .await?
            .ok_or(AuthProductError::BackendConflict)?;
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(pool_err)?,
        );
        let tx = client.transaction().await.map_err(db_err)?;
        super::super::oauth_installation::lock_original_installation(self, &tx, &initial).await?;
        let (mut document, revision) = locked_flow(&tx, scope, dispatched.original.flow_id).await?;
        let selected = native(&document)?.clone();
        if native(&initial)?.origin != selected.origin
            || native(&initial)?.dispatched != selected.dispatched
            || initial.flow.update_binding != document.flow.update_binding
            || selected.dispatched != *dispatched
            || preparation.destinations != dispatched.destinations
            || selected.preparation.is_some()
            || selected.transport.is_some()
            || selected.response.is_some()
            || selected.projection.is_some()
            || document.auth_custody.oauth_callback.as_ref() != Some(dispatched)
            || preparation.request.scope != scope.resource
            || !preparation.request.credential_injections.is_empty()
            || preparation.request.save_body_to.is_some()
            || document.flow.expires_at <= Utc::now()
            || brassclaw_auth::is_terminal_status(document.flow.status)
        {
            return Err(AuthProductError::BackendConflict);
        }
        let parent = binding_parent(&document, &preparation)?;
        let target = handle(document.flow.id, "preparation")?;
        let mut identities = vec![
            (scope.resource.clone(), target.clone()),
            (selected.input.scope.clone(), selected.input.handle.clone()),
        ];
        if let Some(binding) = &preparation.refresh_binding {
            identities.push((
                binding.source().scope.clone(),
                binding.source().handle.clone(),
            ));
        }
        if let Some((source, _)) = &parent {
            identities.push((source.scope.clone(), source.handle.clone()));
        }
        let locks: Vec<_> = identities
            .iter()
            .map(|(scope, handle)| (scope, handle))
            .collect();
        let _references = self
            .secret_store
            .lock_record_references_in_transaction(&tx, &locks)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?;
        self.authenticate_native_original(
            &tx,
            &selected.input,
            input_context(dispatched, &selected.origin),
        )
        .await?;
        if let Some(binding) = &preparation.refresh_binding {
            let source = binding.source();
            let actual = self
                .secret_store
                .custody_in_transaction(&tx, &source.scope, &source.handle)
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?;
            if actual.as_ref() != Some(source) {
                return Err(AuthProductError::BackendConflict);
            }
        }
        if let Some((source, context)) = parent {
            self.authenticate_native_original(&tx, &source, context)
                .await?;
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
        let mut custody = selected;
        custody.refresh_client_target = preparation
            .refresh_binding
            .as_ref()
            .map(|binding| binding.handle().clone());
        let actual = self
            .secret_store
            .put_original_in_transaction(
                &tx,
                scope.resource.clone(),
                target.clone(),
                preparation.encode()?,
                preparation_context(&custody),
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
        self.authenticate_native_original(&tx, &source, preparation_context(&custody))
            .await?;
        custody.preparation = Some(source);
        document.native_callback = Some(custody.clone());
        self.save_native_callback_flow(&tx, &document, revision)
            .await?;
        tx.commit().await.map_err(db_err)?;
        client.recycle_after_commit();
        Ok(NativeCallbackDispatch {
            custody,
            preparation,
        })
    }
}

#[path = "pg_auth_callback_native_transport.rs"]
mod transport;

fn request_context(
    custody: &NativeOAuthCallbackCustody,
    started_at: Timestamp,
) -> serde_json::Value {
    serde_json::json!({"format":"native-oauth-callback-request/1",
        "dispatched":custody.dispatched,"origin":custody.origin,
        "input":custody.input,"preparation":custody.preparation,
        "request_started_at":started_at})
}
fn response_context(custody: &NativeOAuthCallbackCustody) -> serde_json::Value {
    serde_json::json!({"format":"native-oauth-callback-response/1",
        "dispatched":custody.dispatched,"origin":custody.origin,
        "input":custody.input,"preparation":custody.preparation,
        "transport":custody.transport})
}

impl PgAuthProductServices {
    async fn lock_native_callback_slots(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        custody: &NativeOAuthCallbackCustody,
        additional: &[(brassclaw_host_api::ResourceScope, SecretHandle)],
    ) -> Result<(), AuthProductError> {
        let scope = &custody.dispatched.original.scope.resource;
        let mut identities = Vec::new();
        for slot in [
            "input",
            "preparation",
            "request",
            "response",
            "publication",
            "preparation-read",
            "response-read",
        ] {
            identities.push((
                scope.clone(),
                handle(custody.dispatched.original.flow_id, slot)?,
            ));
        }
        identities.push((
            scope.clone(),
            custody.dispatched.destinations.access_secret.clone(),
        ));
        identities.push((
            scope.clone(),
            custody.dispatched.destinations.refresh_secret.clone(),
        ));
        if let Some(target) = &custody.refresh_client_target {
            identities.push((scope.clone(), target.clone()));
        }
        identities.extend_from_slice(additional);
        let borrowed: Vec<_> = identities
            .iter()
            .map(|(scope, handle)| (scope, handle))
            .collect();
        let _references = self
            .secret_store
            .lock_record_references_in_transaction(tx, &borrowed)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?;
        Ok(())
    }

    async fn authenticate_native_original_history(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        selected: &SecretCustodySource,
        context: serde_json::Value,
    ) -> Result<(), AuthProductError> {
        let actual = self
            .secret_store
            .custody_in_transaction(tx, &selected.scope, &selected.handle)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        let matches = match actual.state {
            SecretCustodyState::Original {
                context: actual_context,
            } => actual.reference == selected.reference && actual_context == context,
            SecretCustodyState::RetiredOriginal {
                original_reference,
                context: actual_context,
            } => original_reference == selected.reference && actual_context == context,
            _ => false,
        };
        if actual.scope != selected.scope || actual.handle != selected.handle || !matches {
            return Err(AuthProductError::BackendConflict);
        }
        Ok(())
    }
}

impl PgAuthProductServices {
    pub(super) async fn save_native_callback_flow(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        document: &StoredAuthFlow,
        revision: i64,
    ) -> Result<(), AuthProductError> {
        save_flow(tx, document, revision).await?;
        let (actual, actual_revision) =
            locked_flow(tx, &document.flow.scope, document.flow.id).await?;
        if actual != *document || Some(actual_revision) != revision.checked_add(1) {
            return Err(AuthProductError::BackendConflict);
        }
        Ok(())
    }
}

#[path = "pg_auth_callback_native_projection.rs"]
mod projection;

impl PgAuthProductServices {
    pub(crate) async fn run_native_callback(
        &self,
        provider: &crate::product_auth_providers::NativeOAuthProviderClient,
        state: &OAuthCallbackState,
        request: &OAuthProviderCallbackRequest,
    ) -> Result<OAuthCallbackState, AuthProductError> {
        let original = &state.action.original;
        let actual = OAuthCallbackOriginal::from_request(
            original.scope.clone(),
            original.flow_id,
            original.opaque_state_hash.clone(),
            request,
        )?;
        original.verify(&actual)?;
        let egress = provider.original_egress()?;
        let client = provider.client_for(original.provider.as_str())?;
        let preparation = client
            .prepare_native_callback(
                &brassclaw_auth::OAuthProviderExchangeContext {
                    scope: original.scope.clone(),
                    flow_id: original.flow_id,
                },
                request,
            )
            .await?;
        let dispatch = self
            .register_native_callback_preparation(&state.action, preparation)
            .await?;
        let _transport_result = egress
            .execute_with_original_custody(
                dispatch.preparation.request.clone(),
                Box::new(transport::CallbackCustodian::new(self, &dispatch)),
            )
            .await;
        // Both normal and failed/lost host returns resolve only the original.
        // An absent raw return remains unconfirmed; no legacy exchange follows.
        self.recover_native_callback(&original.scope, &original.reference())
            .await?
            .ok_or(AuthProductError::BackendConflict)
    }
}
