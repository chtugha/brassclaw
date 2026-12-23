//! Exact output generations, account/action and encrypted publication capsule
//! share one transaction. A captured reply is never a new issuer operation.
use super::*;

impl PgAuthProductServices {
    pub(super) async fn read_native_refresh_publication(
        &self,
        document: &StoredRefreshAction,
    ) -> Result<CredentialRefreshAction, AuthProductError> {
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(pool_err)?,
        );
        let tx = client
            .build_transaction()
            .read_only(true)
            .start()
            .await
            .map_err(db_err)?;
        let result = self
            .read_native_refresh_publication_in_transaction(&tx, document)
            .await?;
        tx.commit().await.map_err(db_err)?;
        client.recycle_after_commit();
        Ok(result)
    }

    pub(super) async fn read_native_refresh_publication_in_transaction(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        document: &StoredRefreshAction,
    ) -> Result<CredentialRefreshAction, AuthProductError> {
        validate_document(document)?;
        let c = native(document)?;
        let projection = c
            .projection
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let transport = c
            .transport
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let preparation = c
            .preparation
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let response = c
            .response
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let destinations = c
            .dispatched
            .destinations
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let output_scope = &c.dispatched.expected_account.scope.resource;
        match (&projection.outputs, &document.action.outcome) {
            (Some(outputs), CredentialRefreshOutcome::Returned(result)) => {
                if !selected(&outputs.access, output_scope, &destinations.access_secret)
                    || result.access_secret != outputs.access.handle
                    || result.access_expires_at != outputs.access_expires_at
                    || result.provider != c.dispatched.original.provider
                    || result.refresh_secret.as_ref() != outputs.refresh.as_ref().map(|s| &s.handle)
                    || outputs
                        .refresh
                        .as_ref()
                        .is_some_and(|s| !selected(s, output_scope, &destinations.refresh_secret))
                    || outputs.refresh_client.is_some()
                        != (outputs.refresh.is_some() && c.client_binding.is_some())
                {
                    return Err(AuthProductError::BackendConflict);
                }
                if let Some(client) = &outputs.refresh_client {
                    let binding = c
                        .client_binding
                        .as_ref()
                        .ok_or(AuthProductError::BackendConflict)?;
                    if !selected(client, output_scope, binding.replacement()) {
                        return Err(AuthProductError::BackendConflict);
                    }
                }
            }
            (None, CredentialRefreshOutcome::Unknown(_)) => {}
            _ => return Err(AuthProductError::BackendConflict),
        }
        if document.action.publication == CredentialRefreshPublication::Pending {
            return Err(AuthProductError::BackendConflict);
        }
        self.authenticate_native_original_history(tx, &c.input, context(c))
            .await?;
        self.authenticate_native_original_history(tx, preparation, preparation_context(c))
            .await?;
        self.authenticate_native_original_history(
            tx,
            &transport.request,
            request_context(c, transport.request_started_at),
        )
        .await?;
        self.authenticate_native_original_history(tx, response, response_context(c))
            .await?;
        self.authenticate_native_original_history(
            tx,
            &projection.source,
            publication_context(document, &projection.outputs)?,
        )
        .await?;
        Ok(document.action.clone())
    }

    pub(super) async fn project_native_refresh(
        &self,
        initial: &StoredRefreshAction,
    ) -> Result<CredentialRefreshAction, AuthProductError> {
        let first = native(initial)?.clone();
        let original = &first.dispatched.original;
        if first.projection.is_some() {
            return self.read_native_refresh_publication(initial).await;
        }
        if first.response.is_none() {
            return Err(AuthProductError::BackendUnavailable);
        }
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(pool_err)?,
        );
        let tx = client.transaction().await.map_err(db_err)?;
        self.fresh_native_refresh_installation(&tx, initial).await?;
        let (stored_account, account_revision) = account_document(&tx, original, true).await?;
        let (mut document, revision) = self.locked_native_refresh(&tx, original).await?;
        let custody = native(&document)?.clone();
        if custody.projection.is_some() {
            tx.rollback().await.map_err(db_err)?;
            drop(client);
            return self.read_native_refresh_publication(&document).await;
        }
        if custody != first || document.auth_installation_origin != initial.auth_installation_origin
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
        let prepared_source = custody
            .preparation
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let prepared_raw = self
            .read_native_original_material(
                &tx,
                prepared_source,
                preparation_context(&custody),
                &handle(original.id, "preparation-read")?,
            )
            .await?;
        let prepared = NativeRefreshPreparation::decode(&prepared_raw)?;
        prepared.verify(&custody.dispatched, &input)?;
        let transport = custody
            .transport
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        self.authenticate_native_original_history(
            &tx,
            &transport.request,
            request_context(&custody, transport.request_started_at),
        )
        .await?;
        let response_source = custody
            .response
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let raw_material = self
            .read_native_original_material(
                &tx,
                response_source,
                response_context(&custody),
                &handle(original.id, "response-read")?,
            )
            .await?;
        let raw = RawResponse::decode(&raw_material)?;
        if raw.request_started_at != transport.request_started_at
            || raw
                .received_at
                .is_some_and(|received| received < raw.request_started_at)
        {
            return Err(AuthProductError::BackendConflict);
        }
        let mut account = stored_account.account;
        if account == custody.dispatched.expected_account {
            if stored_account.auth_installation_origin != custody.installation {
                return Err(AuthProductError::BackendConflict);
            }
            let source = custody
                .dispatched
                .source
                .as_ref()
                .ok_or(AuthProductError::BackendConflict)?;
            if !self
                .secret_store
                .inspect_matches_if_record_reference_in_transaction(
                    &tx,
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
        }
        let parsed = if !(200..300).contains(&raw.response.status) {
            Err(if (500..600).contains(&raw.response.status) {
                AuthProductError::BackendUnavailable
            } else {
                AuthProductError::RefreshFailed
            })
        } else {
            prepared
                .tokens(
                    &raw.response.body,
                    &custody.dispatched.expected_account.scopes,
                )
                .and_then(|(tokens, scopes)| {
                    let expires =
                        prepared.access_deadline(transport.request_started_at, &tokens)?;
                    Ok((tokens, scopes, expires))
                })
        };
        let destinations = custody
            .dispatched
            .destinations
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let output_scope = &custody.dispatched.expected_account.scope.resource;
        let (outcome, outputs) = match parsed {
            Ok((tokens, scopes, expires)) => {
                let access = self
                    .create_native_original_output(
                        &tx,
                        output_scope,
                        &destinations.access_secret,
                        &tokens.access_token,
                        expires,
                    )
                    .await?;
                let refresh = match &tokens.refresh_token {
                    Some(material) => Some(
                        self.create_native_original_output(
                            &tx,
                            output_scope,
                            &destinations.refresh_secret,
                            material,
                            None,
                        )
                        .await?,
                    ),
                    None => None,
                };
                let refresh_client = if refresh.is_some() {
                    if let Some(binding) = &custody.client_binding {
                        let material = SecretString::from(
                            serde_json::to_string(&input.client)
                                .map_err(|_| AuthProductError::BackendUnavailable)?,
                        );
                        Some(match binding {
                            NativeRefreshClientBinding::Original {
                                replacement,
                                replacement_context,
                                ..
                            } => {
                                self.create_native_refresh_original(
                                    &tx,
                                    output_scope,
                                    replacement,
                                    material,
                                    replacement_context.clone(),
                                )
                                .await?
                            }
                            NativeRefreshClientBinding::Ordinary { replacement, .. } => {
                                self.create_native_original_output(
                                    &tx,
                                    output_scope,
                                    replacement,
                                    &material,
                                    None,
                                )
                                .await?
                            }
                        })
                    } else {
                        None
                    }
                } else {
                    None
                };
                let result = brassclaw_auth::OAuthProviderRefresh {
                    provider: original.provider.clone(),
                    access_secret: access.handle.clone(),
                    access_expires_at: expires,
                    refresh_secret: refresh.as_ref().map(|s| s.handle.clone()),
                    scopes,
                };
                (
                    CredentialRefreshOutcome::Returned(result),
                    Some(NativeRefreshOutputs {
                        access,
                        access_expires_at: expires,
                        refresh,
                        refresh_client,
                    }),
                )
            }
            Err(error) => (CredentialRefreshOutcome::Unknown(error.code()), None),
        };
        let before = account.clone();
        document.action.record_result(
            CredentialRefreshCompletion {
                dispatched: custody.dispatched.clone(),
                outcome,
            },
            crate::clock::observe(),
        )?;
        document
            .action
            .publish(&mut account, crate::clock::auth_now()?)?;
        if account != before {
            update_account(&tx, &account, account_revision).await?;
            let (actual, actual_revision) = account_document(&tx, original, false).await?;
            if actual.account != account
                || actual.auth_installation_origin != stored_account.auth_installation_origin
                || Some(actual_revision) != account_revision.checked_add(1)
            {
                return Err(AuthProductError::BackendConflict);
            }
        }
        let publication = self
            .create_native_refresh_original(
                &tx,
                &original.scope.resource,
                &handle(original.id, "publication")?,
                raw_material,
                publication_context(&document, &outputs)?,
            )
            .await?;
        document
            .native_refresh
            .as_mut()
            .ok_or(AuthProductError::BackendConflict)?
            .projection = Some(NativeRefreshProjection {
            source: publication,
            outputs,
        });
        self.save_native_refresh(&tx, &document, revision).await?;
        tx.commit().await.map_err(db_err)?;
        client.recycle_after_commit();
        Ok(document.action)
    }
}
