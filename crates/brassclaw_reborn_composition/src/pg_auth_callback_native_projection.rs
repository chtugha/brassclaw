//! One native output/account/flow publication from an already captured reply.
//! The encrypted capsule authenticates actual generations; flow JSON is not a
//! substitute for that proof. Unknown issuer effects never become NoEffect.
use super::*;
use crate::auth_flow_custody::{NativeOAuthCallbackOutputs, NativeOAuthCallbackProjection};
use crate::pg_auth_product_services::account_installation::{AccountInstallation, StoredAccount};
use brassclaw_auth::{AuthFlowRecord, OAuthCallbackState, OAuthProviderExchange};

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Publication {
    format: String,
    custody: NativeOAuthCallbackCustody,
    outputs: Option<NativeOAuthCallbackOutputs>,
    flow: AuthFlowRecord,
    action: OAuthCallbackAction,
    requirement_selection: Option<Box<brassclaw_auth::CredentialRequirementSelection>>,
    requirement_source: Option<Box<brassclaw_auth::CredentialRequirementSource>>,
    account_installation: Option<AccountInstallation>,
}

fn original_context(
    actual: brassclaw_secrets::SecretCustodyMetadata,
    expected: &SecretCustodySource,
) -> Result<serde_json::Value, AuthProductError> {
    if actual.scope != expected.scope || actual.handle != expected.handle {
        return Err(AuthProductError::BackendConflict);
    }
    match actual.state {
        SecretCustodyState::Original { context } if actual.reference == expected.reference => {
            Ok(context)
        }
        SecretCustodyState::RetiredOriginal {
            original_reference,
            context,
        } if original_reference == expected.reference => Ok(context),
        _ => Err(AuthProductError::BackendConflict),
    }
}

impl PgAuthProductServices {
    async fn read_native_callback_material(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        custody: &NativeOAuthCallbackCustody,
        source: &SecretCustodySource,
        context: serde_json::Value,
        slot: &str,
    ) -> Result<SecretString, AuthProductError> {
        self.authenticate_native_original(tx, source, context)
            .await?;
        let target = handle(custody.dispatched.original.flow_id, slot)?;
        let selected = self
            .secret_store
            .put_retained_from_original_in_transaction(
                tx,
                source.scope.clone(),
                target.clone(),
                source.clone(),
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        let actual = self
            .secret_store
            .custody_in_transaction(tx, &source.scope, &target)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?;
        if actual.as_ref() != Some(&selected)
            || selected.scope != source.scope
            || selected.handle != target
            || selected.state
                != (SecretCustodyState::Retained {
                    source: source.clone(),
                })
        {
            return Err(AuthProductError::BackendConflict);
        }
        let lease = self
            .secret_store
            .lease_once_if_record_reference_in_transaction(
                tx,
                &source.scope,
                &target,
                &selected.reference,
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        // Only local parsing/publication follows. No material is used for an
        // external effect before this owner commits its consumption.
        self.secret_store
            .consume_in_transaction(tx, &source.scope, lease.id)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)
    }

    async fn create_native_callback_value(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        scope: &brassclaw_host_api::ResourceScope,
        handle: &SecretHandle,
        material: &SecretString,
        expires_at: Option<Timestamp>,
    ) -> Result<SecretCustodySource, AuthProductError> {
        let written = self
            .secret_store
            .put_with_expiry_if_record_reference_in_transaction(
                tx,
                scope.clone(),
                handle.clone(),
                material.clone(),
                expires_at,
                None,
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        if written.scope != *scope || written.handle != *handle {
            return Err(AuthProductError::BackendConflict);
        }
        let reference = self
            .secret_store
            .inspect_record_reference_in_transaction(tx, scope, handle)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        let metadata = self
            .secret_store
            .inspect_runtime_metadata_in_transaction(tx, scope, handle)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        if !metadata.runtime_eligible
            || metadata.expires_at != expires_at
            || !self
                .secret_store
                .inspect_matches_if_record_reference_in_transaction(
                    tx, scope, handle, &reference, material,
                )
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
        {
            return Err(AuthProductError::BackendConflict);
        }
        Ok(SecretCustodySource {
            scope: scope.clone(),
            handle: handle.clone(),
            reference,
        })
    }

    async fn create_native_callback_binding(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        scope: &brassclaw_host_api::ResourceScope,
        binding: &NativeCallbackRefreshBinding,
    ) -> Result<SecretCustodySource, AuthProductError> {
        match binding {
            NativeCallbackRefreshBinding::Ordinary {
                handle, material, ..
            } => {
                self.create_native_callback_value(tx, scope, handle, material, None)
                    .await
            }
            NativeCallbackRefreshBinding::Original {
                handle,
                material,
                context,
                ..
            } => {
                if self
                    .secret_store
                    .inspect_record_reference_in_transaction(tx, scope, handle)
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
                        handle.clone(),
                        material.clone(),
                        context.clone(),
                    )
                    .await
                    .map_err(|_| AuthProductError::BackendUnavailable)?
                    .ok_or(AuthProductError::BackendConflict)?;
                let source = SecretCustodySource {
                    scope: written.scope,
                    handle: written.handle,
                    reference: written.reference,
                };
                if source.scope != *scope || source.handle != *handle {
                    return Err(AuthProductError::BackendConflict);
                }
                self.authenticate_native_original(tx, &source, context.clone())
                    .await?;
                Ok(source)
            }
        }
    }

    /// Capsule readback needs no live private token bytes and does not consult
    /// today's account, provider configuration, installation or issuer.
    async fn read_native_callback_publication(
        &self,
        document: &StoredAuthFlow,
    ) -> Result<OAuthCallbackState, AuthProductError> {
        let custody = native(document)?;
        let projection = custody
            .projection
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let source = &projection.publication;
        let scope = &custody.dispatched.original.scope.resource;
        if source.scope != *scope
            || source.handle != handle(document.flow.id, "publication")?
            || source.reference.is_empty()
        {
            return Err(AuthProductError::BackendConflict);
        }
        let actual = self
            .secret_store
            .custody(&source.scope, &source.handle)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        let context = original_context(actual, source)?;
        let sealed: Publication =
            serde_json::from_value(context).map_err(|_| AuthProductError::BackendConflict)?;
        let mut expected = custody.clone();
        expected.projection = None;
        let actual = document
            .auth_custody
            .original_state(&document.flow, &custody.dispatched.original.reference())?
            .ok_or(AuthProductError::BackendConflict)?;
        let mut comparable_flow = document.flow.clone();
        comparable_flow.updated_at = sealed.flow.updated_at;
        comparable_flow.continuation_emitted_at = sealed.flow.continuation_emitted_at;
        if sealed.format != "native-oauth-callback-publication/1"
            || sealed.custody != expected
            || sealed.outputs != projection.outputs
            || sealed.action != actual.action
            || sealed.flow != comparable_flow
            || sealed.requirement_selection != document.auth_custody.requirement_selection
            || sealed.requirement_source != document.auth_custody.requirement_source
        {
            return Err(AuthProductError::BackendConflict);
        }
        match (&projection.outputs, &actual.action.outcome) {
            (Some(outputs), OAuthCallbackOutcome::Returned(result)) => {
                if outputs.access.scope != *scope
                    || outputs.access.handle != custody.dispatched.destinations.access_secret
                    || outputs.access.handle != result.access_secret
                    || outputs.access.reference.is_empty()
                    || outputs.access_expires_at != result.access_expires_at
                    || outputs.refresh.as_ref().map(|s| &s.handle) != result.refresh_secret.as_ref()
                    || outputs.refresh.as_ref().is_some_and(|s| {
                        s.scope != *scope
                            || s.handle != custody.dispatched.destinations.refresh_secret
                            || s.reference.is_empty()
                    })
                    || outputs.refresh_client.as_ref().map(|s| &s.handle)
                        != outputs
                            .refresh
                            .as_ref()
                            .and(custody.refresh_client_target.as_ref())
                    || outputs.refresh_client.as_ref().is_some_and(|s| {
                        s.scope != *scope || s.reference.is_empty() || outputs.refresh.is_none()
                    })
                {
                    return Err(AuthProductError::BackendConflict);
                }
                if let Some(account) = &actual.action.published_account {
                    let installation = AccountInstallation::from_flow(account, document)?;
                    if installation != sealed.account_installation {
                        return Err(AuthProductError::BackendConflict);
                    }
                } else if sealed.account_installation.is_some() {
                    return Err(AuthProductError::BackendConflict);
                }
            }
            (None, OAuthCallbackOutcome::Unknown(_))
                if actual.action.published_account.is_none()
                    && sealed.account_installation.is_none() => {}
            _ => return Err(AuthProductError::BackendConflict),
        }
        Ok(actual)
    }
}

impl PgAuthProductServices {
    async fn project_native_callback(
        &self,
        scope: &AuthProductScope,
        reference: &OAuthCallbackReference,
    ) -> Result<OAuthCallbackState, AuthProductError> {
        let (initial, _) = self
            .read_flow_document(scope, reference.flow_id)
            .await?
            .ok_or(AuthProductError::BackendConflict)?;
        let first = native(&initial)?;
        first.dispatched.original.verify_reference(reference)?;
        // Caller scope authenticates the read; publication retains the exact
        // captured original scope/invocation rather than adopting a new one.
        let scope = &first.dispatched.original.scope;
        if first.projection.is_some() {
            return self.read_native_callback_publication(&initial).await;
        }
        if first.response.is_none() {
            return Err(AuthProductError::BackendUnavailable);
        }
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(pool_err)?,
        );
        let tx = client.transaction().await.map_err(db_err)?;
        super::super::super::oauth_installation::lock_original_installation(self, &tx, &initial)
            .await?;
        let (mut document, revision) = locked_flow(&tx, scope, reference.flow_id).await?;
        let custody = native(&document)?.clone();
        if custody.origin != first.origin
            || custody.dispatched != first.dispatched
            || initial.flow.update_binding != document.flow.update_binding
        {
            return Err(AuthProductError::BackendConflict);
        }
        if custody.projection.is_some() {
            tx.rollback().await.map_err(db_err)?;
            drop(client);
            return self.read_native_callback_publication(&document).await;
        }
        let current = locked_account(&tx, scope, custody.dispatched.target_account_id()).await?;
        let prepared_source = custody
            .preparation
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let response_source = custody
            .response
            .as_ref()
            .ok_or(AuthProductError::BackendUnavailable)?;
        let transport = custody
            .transport
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        self.lock_native_callback_slots(&tx, &custody, &[]).await?;
        self.authenticate_native_original_history(
            &tx,
            &custody.input,
            input_context(&custody.dispatched, &custody.origin),
        )
        .await?;
        self.authenticate_native_original_history(
            &tx,
            &transport.request,
            request_context(&custody, transport.request_started_at),
        )
        .await?;
        let prepared_raw = self
            .read_native_callback_material(
                &tx,
                &custody,
                prepared_source,
                preparation_context(&custody),
                "preparation-read",
            )
            .await?;
        let prepared = NativeCallbackPreparation::decode(&prepared_raw)?;
        prepared.verify_original(&custody.dispatched.original)?;
        if prepared.destinations != custody.dispatched.destinations
            || prepared
                .refresh_binding
                .as_ref()
                .map(|binding| binding.handle())
                != custody.refresh_client_target.as_ref()
        {
            return Err(AuthProductError::BackendConflict);
        }
        binding_parent(&document, &prepared)?;
        // The initial canonical lock set already included the binding target
        // authenticated by this preparation; no reverse subset lock is added.
        let raw_material = self
            .read_native_callback_material(
                &tx,
                &custody,
                response_source,
                response_context(&custody),
                "response-read",
            )
            .await?;
        let raw = transport::RawResponse::decode(&raw_material)?;
        if raw.request_started_at != transport.request_started_at {
            return Err(AuthProductError::BackendConflict);
        }
        let parsed = if !(200..300).contains(&raw.response.status) {
            Err(if (500..600).contains(&raw.response.status) {
                AuthProductError::BackendUnavailable
            } else {
                AuthProductError::TokenExchangeFailed
            })
        } else {
            prepared
                .tokens(
                    &raw.response.body,
                    &custody.dispatched.original.requested_scopes,
                )
                .and_then(|(tokens, scopes)| {
                    let expires_at =
                        prepared.access_deadline(transport.request_started_at, &tokens)?;
                    Ok((tokens, scopes, expires_at))
                })
        };
        let (outcome, outputs) = match parsed {
            Ok((tokens, scopes, expires_at)) => {
                let output_scope = &custody.dispatched.original.scope.resource;
                let access = self
                    .create_native_callback_value(
                        &tx,
                        output_scope,
                        &custody.dispatched.destinations.access_secret,
                        &tokens.access_token,
                        expires_at,
                    )
                    .await?;
                let refresh = match tokens.refresh_token.as_ref() {
                    Some(material) => Some(
                        self.create_native_callback_value(
                            &tx,
                            output_scope,
                            &custody.dispatched.destinations.refresh_secret,
                            material,
                            None,
                        )
                        .await?,
                    ),
                    None => None,
                };
                let refresh_client = if refresh.is_some() {
                    match prepared.refresh_binding.as_ref() {
                        Some(binding) => Some(
                            self.create_native_callback_binding(&tx, output_scope, binding)
                                .await?,
                        ),
                        None => None,
                    }
                } else {
                    None
                };
                let exchange = OAuthProviderExchange {
                    provider: custody.dispatched.original.provider.clone(),
                    account_label: custody.dispatched.original.account_label.clone(),
                    authorization_code_hash: custody
                        .dispatched
                        .original
                        .authorization_code_hash
                        .clone(),
                    pkce_verifier_hash: custody.dispatched.original.pkce_verifier_hash.clone(),
                    access_secret: access.handle.clone(),
                    access_expires_at: expires_at,
                    refresh_secret: refresh.as_ref().map(|s| s.handle.clone()),
                    scopes,
                    account_id: None,
                };
                (
                    OAuthCallbackOutcome::Returned(exchange),
                    Some(NativeOAuthCallbackOutputs {
                        access,
                        access_expires_at: expires_at,
                        refresh,
                        refresh_client,
                    }),
                )
            }
            // A captured unusable reply is an explicit unknown issuer effect,
            // with no local token publication. It is never absence-of-effect.
            Err(error) => (OAuthCallbackOutcome::Unknown(error.code()), None),
        };
        let account = {
            let action = document
                .auth_custody
                .oauth_callback
                .as_mut()
                .ok_or(AuthProductError::BackendConflict)?;
            action.record_result(
                OAuthCallbackCompletion {
                    dispatched: custody.dispatched.clone(),
                    outcome,
                },
                Utc::now(),
            )?;
            action.publish(
                &mut document.flow,
                current.as_ref().map(|(a, _)| a),
                Utc::now(),
            )?
        };
        let mut installation = None;
        if let Some(account) = account {
            installation = AccountInstallation::from_flow(&account, &document)?;
            self.publish_requirement_in_transaction(&tx, &mut document, &account)
                .await?;
            save_account_with_installation(
                &tx,
                &account,
                current.as_ref().map(|(_, revision)| *revision),
                installation.clone(),
            )
            .await?;
            let row = tx.query_opt(
                "SELECT data,revision,user_id FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2",
                &[&scope.resource.tenant_id.as_str(), &account.id.to_string()],
            ).await.map_err(db_err)?.ok_or(AuthProductError::BackendConflict)?;
            let actual: StoredAccount = serde_json::from_value(row.get(0))
                .map_err(|_| AuthProductError::BackendUnavailable)?;
            actual.validate(scope, account.id)?;
            let expected_revision = current
                .as_ref()
                .map_or(Some(0), |(_, r)| r.checked_add(1))
                .ok_or(AuthProductError::BackendConflict)?;
            if actual.account != account
                || actual.auth_installation_origin != installation
                || row.get::<_, i64>(1) != expected_revision
                || row.get::<_, String>(2) != account.scope.resource.user_id.as_str()
            {
                return Err(AuthProductError::BackendConflict);
            }
        }
        let action = document
            .auth_custody
            .oauth_callback
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?
            .clone();
        let publication = Publication {
            format: "native-oauth-callback-publication/1".into(),
            custody: custody.clone(),
            outputs: outputs.clone(),
            flow: document.flow.clone(),
            action: action.clone(),
            requirement_selection: document.auth_custody.requirement_selection.clone(),
            requirement_source: document.auth_custody.requirement_source.clone(),
            account_installation: installation,
        };
        let context =
            serde_json::to_value(publication).map_err(|_| AuthProductError::BackendUnavailable)?;
        let target = handle(document.flow.id, "publication")?;
        if self
            .secret_store
            .inspect_record_reference_in_transaction(&tx, &scope.resource, &target)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .is_some()
        {
            return Err(AuthProductError::BackendConflict);
        }
        let written = self
            .secret_store
            .put_original_in_transaction(
                &tx,
                scope.resource.clone(),
                target.clone(),
                raw_material,
                context.clone(),
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        let source = SecretCustodySource {
            scope: written.scope,
            handle: written.handle,
            reference: written.reference,
        };
        if source.scope != scope.resource || source.handle != target {
            return Err(AuthProductError::BackendConflict);
        }
        self.authenticate_native_original(&tx, &source, context)
            .await?;
        document
            .native_callback
            .as_mut()
            .ok_or(AuthProductError::BackendConflict)?
            .projection = Some(NativeOAuthCallbackProjection {
            publication: source,
            outputs,
        });
        self.save_native_callback_flow(&tx, &document, revision)
            .await?;
        tx.commit().await.map_err(db_err)?;
        client.recycle_after_commit();
        Ok(OAuthCallbackState {
            flow: document.flow,
            action,
        })
    }
}

impl PgAuthProductServices {
    pub(crate) async fn recover_native_callback(
        &self,
        scope: &AuthProductScope,
        reference: &OAuthCallbackReference,
    ) -> Result<Option<OAuthCallbackState>, AuthProductError> {
        let (document, _) = self
            .read_flow_document(scope, reference.flow_id)
            .await?
            .ok_or(AuthProductError::UnknownOrExpiredFlow)?;
        let state = document
            .auth_custody
            .original_state(&document.flow, reference)?
            .ok_or(AuthProductError::BackendConflict)?;
        if document.native_callback.is_none() {
            // A missing plaintext native link is not permission to reinterpret
            // an existing private original as legacy. Probe only reserved exact
            // identities; this creates no lease, migration or dispatch.
            let mut client = crate::pg_transaction_client::TransactionClient::from_client(
                self.pool.get().await.map_err(pool_err)?,
            );
            let tx = client
                .build_transaction()
                .read_only(true)
                .start()
                .await
                .map_err(db_err)?;
            for slot in ["input", "preparation", "request", "response", "publication"] {
                let target = handle(document.flow.id, slot)?;
                if self
                    .secret_store
                    .inspect_record_reference_in_transaction(
                        &tx,
                        &document.flow.scope.resource,
                        &target,
                    )
                    .await
                    .map_err(|_| AuthProductError::BackendUnavailable)?
                    .is_some()
                {
                    return Err(AuthProductError::BackendConflict);
                }
            }
            tx.commit().await.map_err(db_err)?;
            client.recycle_after_commit();
            return Ok(None);
        }
        let custody = native(&document)?;
        custody.dispatched.original.verify_reference(reference)?;
        if custody.projection.is_some() {
            return self
                .read_native_callback_publication(&document)
                .await
                .map(Some);
        }
        if state.action != custody.dispatched {
            return Err(AuthProductError::BackendConflict);
        }
        if custody.response.is_none() {
            // Return only an unconfirmed original (or its real cancellation/
            // expiry). In particular, never repeat preparation or issuer I/O.
            let mut client = crate::pg_transaction_client::TransactionClient::from_client(
                self.pool.get().await.map_err(pool_err)?,
            );
            let tx = client
                .build_transaction()
                .read_only(true)
                .start()
                .await
                .map_err(db_err)?;
            self.authenticate_native_original_history(
                &tx,
                &custody.input,
                input_context(&custody.dispatched, &custody.origin),
            )
            .await?;
            tx.commit().await.map_err(db_err)?;
            client.recycle_after_commit();
            return Ok(Some(state));
        }
        match self.project_native_callback(scope, reference).await {
            Ok(state) => Ok(Some(state)),
            Err(error) => {
                // A failed COMMIT acknowledgement is not evidence that the
                // token/account/publication transaction was rolled back.
                let (after, _) = self
                    .read_flow_document(scope, reference.flow_id)
                    .await?
                    .ok_or(AuthProductError::BackendConflict)?;
                let selected = native(&after)?;
                selected.dispatched.original.verify_reference(reference)?;
                if selected.projection.is_some() {
                    self.read_native_callback_publication(&after)
                        .await
                        .map(Some)
                } else {
                    Err(error)
                }
            }
        }
    }
}
