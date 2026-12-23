//! Native DCR custody in the existing Auth/Secret owner. Captured installation
//! or negative removal locks precede Auth/Secret locks; none spans issuer I/O.
use super::*;
use crate::auth_flow_custody::StoredAuthFlow;
use crate::oauth_dcr::{DcrOriginalStart, OAuthDcrProvider};
use brassclaw_auth::{
    DcrArtifactSlot, DcrChallengePublication, DcrMaterialReference, DcrRegistrationAction,
    DcrRegistrationAdmission, DcrRegistrationChallenge, DcrRegistrationOriginal,
    DcrRegistrationState, OAuthAuthorizationUrl,
};
use brassclaw_extensions::{ExtensionInstallation, PgExtensionInstallationStore};
use brassclaw_secrets::SecretCustodyState;
use secrecy::SecretString;

fn selected(
    document: &StoredAuthFlow,
    original: &DcrRegistrationOriginal,
) -> Result<DcrRegistrationState, AuthProductError> {
    document
        .auth_custody
        .dcr_original_state(&document.flow, original)?
        .ok_or(AuthProductError::BackendConflict)
}

impl PgAuthProductServices {
    pub(crate) async fn prepare_installed_dcr_original(
        &self,
        provider: &OAuthDcrProvider,
        request: &DcrOriginalStart,
        installation: &ExtensionInstallation,
    ) -> Result<DcrRegistrationState, AuthProductError> {
        self.prepare_native_dcr_original(provider, request, Some(installation))
            .await
    }

    pub(crate) async fn prepare_unselected_dcr_original(
        &self,
        provider: &OAuthDcrProvider,
        request: &DcrOriginalStart,
    ) -> Result<DcrRegistrationState, AuthProductError> {
        self.prepare_native_dcr_original(provider, request, None)
            .await
    }

    async fn prepare_native_dcr_original(
        &self,
        provider: &OAuthDcrProvider,
        request: &DcrOriginalStart,
        installation: Option<&ExtensionInstallation>,
    ) -> Result<DcrRegistrationState, AuthProductError> {
        let pin = installation
            .map(|i| super::oauth_installation::selection(&request.scope, i))
            .transpose()?;
        if request.selected_installation != pin {
            return Err(AuthProductError::BackendConflict);
        }
        if let Some(existing) = self
            .read_dcr_original(&request.scope, request.flow_id)
            .await?
        {
            provider.verify_registration_request(request, &existing.action.original)?;
            return Ok(existing);
        }
        if self
            .read_flow_document(&request.scope, request.flow_id)
            .await?
            .is_some()
            || provider.read_preparation_original(request).await?.is_some()
        {
            // A concurrent first transaction can commit between the first
            // flow read and the following private read. Converge only on its
            // exact authenticated original; never repair a genuine partial
            // managed record using a new candidate or today's account state.
            if let Some(after) = self
                .read_dcr_original(&request.scope, request.flow_id)
                .await?
            {
                provider.verify_registration_request(request, &after.action.original)?;
                let private = provider
                    .read_preparation_original(request)
                    .await?
                    .ok_or(AuthProductError::BackendConflict)?;
                after.action.original.verify(&private)?;
                return Ok(after);
            }
            return Err(AuthProductError::BackendConflict);
        }
        // Discovery and randomness finish outside SQL. Capture the old account
        // before publication and compare that exact snapshot under its row lock.
        let snapshot = match &request.update_binding {
            Some(binding) => Some(
                self.read_account(&request.scope, binding.account_id)
                    .await?
                    .ok_or(AuthProductError::CredentialMissing)?
                    .0,
            ),
            None => None,
        };
        let candidate = provider.prepare_registration_candidate(request).await?;
        let definition = candidate.definition;
        let write: Result<(), AuthProductError> = async {
            let mut client = crate::pg_transaction_client::TransactionClient::from_client(self.pool.get().await.map_err(pool_err)?);
            let transaction = client.transaction().await.map_err(db_err)?;
            let pending = StoredAuthFlow::new(definition.pending_flow(crate::clock::auth_now()?)?, snapshot.clone())?;
            match installation {
                Some(installation) => PgExtensionInstallationStore::new(self.pool.clone(), request.scope.resource.tenant_id.as_str())
                    .lock_selected_installation_manifest(&transaction, &request.scope.resource, installation)
                    .await.map_err(|_| AuthProductError::BackendUnavailable)?,
                None => {
                    // attach_dcr_original requires an untouched pending custody.
                    // The pure clone supplies negative usage keys only; it is
                    // never persisted or adopted as installation provenance.
                    let boundary = pending.clone().with_requirement_setup(definition.requirement_setup.clone())?;
                    super::oauth_installation::lock_original_installation(self, &transaction, &boundary).await?;
                }
            }
            let data = serde_json::to_value(&pending).map_err(|_| AuthProductError::BackendUnavailable)?;
            if transaction.execute(
                "INSERT INTO brassclaw_product_auth_flows (tenant_id,id,user_id,data) VALUES($1,$2,$3,$4) ON CONFLICT DO NOTHING",
                &[&request.scope.resource.tenant_id.as_str(), &request.flow_id.to_string(), &request.scope.resource.user_id.as_str(), &data],
            ).await.map_err(db_err)? != 1 { return Err(AuthProductError::BackendConflict); }
            if let Some(expected) = &snapshot {
                let actual = callback::locked_account(&transaction, &request.scope, expected.id).await?
                    .ok_or(AuthProductError::CredentialMissing)?.0;
                if &actual != expected { return Err(AuthProductError::BackendConflict); }
            }
            // No later registration/output/cleanup record can be adopted into
            // a new first definition, including a retained read alias.
            for slot in DcrArtifactSlot::ALL {
                let handle = definition.artifact_handle(&candidate.handle, slot)?;
                if self.secret_store.inspect_record_reference_in_transaction(&transaction, &request.scope.resource, &handle)
                    .await.map_err(|_| AuthProductError::BackendUnavailable)?.is_some() {
                    return Err(AuthProductError::BackendConflict);
                }
            }
            if definition.expires_at <= crate::clock::auth_now()? { return Err(AuthProductError::UnknownOrExpiredFlow); }
            let context = definition.preparation_context();
            let proof = self.secret_store.put_original_in_transaction(
                &transaction, request.scope.resource.clone(), candidate.handle.clone(), candidate.material, context.clone(),
            ).await.map_err(|_| AuthProductError::BackendUnavailable)?.ok_or(AuthProductError::BackendConflict)?;
            if proof.scope != request.scope.resource || proof.handle != candidate.handle
                || proof.state != (SecretCustodyState::Original { context }) {
                return Err(AuthProductError::BackendConflict);
            }
            let original = definition.clone().with_preparation(DcrMaterialReference { handle: proof.handle, reference: proof.reference })?;
            let mut document = pending;
            document.auth_custody.attach_dcr_original(&document.flow, original)?;
            callback::save_flow(&transaction, &document, 0).await?;
            transaction.commit().await.map_err(db_err)?;
            client.recycle_after_commit();
            Ok(())
        }.await;
        // Concurrent first writers and unknown COMMIT acknowledgements converge
        // on actual authenticated originals, never fresh PKCE or current state.
        let state = self
            .read_dcr_original(&request.scope, request.flow_id)
            .await?
            .ok_or_else(|| write.err().unwrap_or(AuthProductError::BackendUnavailable))?;
        provider.verify_registration_request(request, &state.action.original)?;
        let private = provider
            .read_preparation_original(request)
            .await?
            .ok_or(AuthProductError::BackendConflict)?;
        state.action.original.verify(&private)?;
        Ok(state)
    }

    pub(super) async fn claim_installed_dcr_original(
        &self,
        original: &DcrRegistrationOriginal,
    ) -> Result<DcrRegistrationAdmission, AuthProductError> {
        let (initial, _) = self
            .read_flow_document(&original.scope, original.flow_id)
            .await?
            .ok_or(AuthProductError::UnknownOrExpiredFlow)?;
        let write: Result<DcrRegistrationAdmission, AuthProductError> = async {
            let mut client = crate::pg_transaction_client::TransactionClient::from_client(
                self.pool.get().await.map_err(pool_err)?,
            );
            let transaction = client.transaction().await.map_err(db_err)?;
            super::oauth_installation::lock_original_installation(self, &transaction, &initial)
                .await?;
            let (mut document, revision) =
                callback::locked_flow(&transaction, &original.scope, original.flow_id).await?;
            if document.flow.update_binding != initial.flow.update_binding
                || document.auth_custody.requirement_setup != initial.auth_custody.requirement_setup
                || document.auth_custody.update_account_snapshot
                    != initial.auth_custody.update_account_snapshot
            {
                return Err(AuthProductError::BackendConflict);
            }
            selected(&document, original)?;
            let admission = document.auth_custody.admit_dcr_registration(
                &mut document.flow,
                original,
                crate::clock::auth_now()?,
            )?;
            if matches!(admission, DcrRegistrationAdmission::Original(_)) {
                return Ok(admission);
            }
            let proof = self
                .secret_store
                .custody_in_transaction(
                    &transaction,
                    &original.scope.resource,
                    &original.preparation.handle,
                )
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
                .ok_or(AuthProductError::BackendConflict)?;
            if proof.scope != original.scope.resource
                || proof.handle != original.preparation.handle
                || proof.reference != original.preparation.reference
                || proof.state
                    != (SecretCustodyState::Original {
                        context: original.preparation_context(),
                    })
            {
                return Err(AuthProductError::BackendConflict);
            }
            callback::save_flow(&transaction, &document, revision).await?;
            transaction.commit().await.map_err(db_err)?;
            client.recycle_after_commit();
            Ok(admission)
        }
        .await;
        match write {
            Ok(admission) => Ok(admission),
            Err(error) => {
                // Reading even our own committed claim cannot mint dispatch
                // authority after a lost acknowledgement.
                let after = self
                    .read_dcr_original(&original.scope, original.flow_id)
                    .await?;
                match after {
                    Some(after)
                        if !matches!(
                            after.action.outcome,
                            brassclaw_auth::DcrRegistrationOutcome::Prepared
                        ) =>
                    {
                        after.action.original.verify(original)?;
                        Ok(DcrRegistrationAdmission::Original(after))
                    }
                    _ => Err(error),
                }
            }
        }
    }

    pub(crate) async fn publish_installed_dcr_outputs(
        &self,
        offered: &DcrRegistrationAction,
        authorization_url: OAuthAuthorizationUrl,
        pkce: SecretString,
        client_material: SecretString,
    ) -> Result<DcrRegistrationState, AuthProductError> {
        let original = &offered.original;
        let (initial, _) = self
            .read_flow_document(&original.scope, original.flow_id)
            .await?
            .ok_or(AuthProductError::UnknownOrExpiredFlow)?;
        let before = selected(&initial, original)?;
        if let DcrChallengePublication::Ready(challenge) = &before.action.publication {
            if challenge.authorization_url != authorization_url {
                return Err(AuthProductError::BackendConflict);
            }
            return Ok(before);
        }
        let write: Result<DcrRegistrationState, AuthProductError> = async {
            let mut client = crate::pg_transaction_client::TransactionClient::from_client(
                self.pool.get().await.map_err(pool_err)?,
            );
            let transaction = client.transaction().await.map_err(db_err)?;
            super::oauth_installation::lock_original_installation(self, &transaction, &initial)
                .await?;
            let (mut document, revision) =
                callback::locked_flow(&transaction, &original.scope, original.flow_id).await?;
            if document.flow.update_binding != initial.flow.update_binding
                || document.auth_custody.requirement_setup != initial.auth_custody.requirement_setup
                || document.auth_custody.update_account_snapshot
                    != initial.auth_custody.update_account_snapshot
            {
                return Err(AuthProductError::BackendConflict);
            }
            let current = selected(&document, original)?;
            if let DcrChallengePublication::Ready(challenge) = &current.action.publication {
                if challenge.authorization_url != authorization_url {
                    return Err(AuthProductError::BackendConflict);
                }
                return Ok(current);
            }
            if &current.action != offered
                || brassclaw_auth::is_terminal_status(current.flow.status)
                || current.flow.expires_at <= crate::clock::auth_now()?
                || current.action.publication != DcrChallengePublication::Pending
            {
                return Err(AuthProductError::BackendConflict);
            }
            let mut outputs = Vec::new();
            for (usage, source, destination, material) in [
                (
                    "pkce",
                    DcrArtifactSlot::PkceOriginal,
                    DcrArtifactSlot::Pkce,
                    pkce,
                ),
                (
                    "client",
                    DcrArtifactSlot::ClientOriginal,
                    DcrArtifactSlot::Client,
                    client_material,
                ),
            ] {
                let source = original.artifact_handle(source)?;
                let destination = original.artifact_handle(destination)?;
                let context = offered.output_context(usage, &authorization_url)?;
                let (proof, retained) = self
                    .secret_store
                    .put_original_and_retained_in_transaction(
                        &transaction,
                        (original.scope.resource.clone(), source.clone()),
                        material,
                        context.clone(),
                        (original.scope.resource.clone(), destination.clone()),
                    )
                    .await
                    .map_err(|_| AuthProductError::BackendUnavailable)?
                    .ok_or(AuthProductError::BackendConflict)?;
                if proof.scope != original.scope.resource
                    || proof.handle != source
                    || proof.state != (SecretCustodyState::Original { context })
                    || retained.scope != original.scope.resource
                    || retained.handle != destination
                    || retained.state
                        != (SecretCustodyState::Retained {
                            source: brassclaw_secrets::SecretCustodySource {
                                scope: proof.scope,
                                handle: proof.handle,
                                reference: proof.reference,
                            },
                        })
                {
                    return Err(AuthProductError::BackendConflict);
                }
                outputs.push(DcrMaterialReference {
                    handle: retained.handle,
                    reference: retained.reference,
                });
            }
            let [pkce, client_reference]: [DcrMaterialReference; 2] = outputs
                .try_into()
                .map_err(|_| AuthProductError::BackendConflict)?;
            let state = document.auth_custody.publish_dcr_challenge(
                &mut document.flow,
                original,
                DcrRegistrationChallenge {
                    authorization_url: authorization_url.clone(),
                    pkce,
                    client: client_reference,
                },
                crate::clock::auth_now()?,
            )?;
            callback::save_flow(&transaction, &document, revision).await?;
            transaction.commit().await.map_err(db_err)?;
            client.recycle_after_commit();
            Ok(state)
        }
        .await;
        match write {
            Ok(state) => Ok(state),
            Err(error) => {
                let after = self
                    .read_dcr_original(&original.scope, original.flow_id)
                    .await?
                    .ok_or(AuthProductError::BackendUnavailable)?;
                after.action.original.verify(original)?;
                if matches!(&after.action.publication, DcrChallengePublication::Ready(challenge) if challenge.authorization_url == authorization_url)
                {
                    Ok(after)
                } else {
                    Err(error)
                }
            }
        }
    }
    pub(super) async fn publish_unselected_dcr_challenge(
        &self,
        original: &DcrRegistrationOriginal,
        challenge: DcrRegistrationChallenge,
    ) -> Result<DcrRegistrationState, AuthProductError> {
        if original.selected_installation.is_some() {
            return Err(AuthProductError::BackendUnavailable);
        }
        let (initial, _) = self
            .read_flow_document(&original.scope, original.flow_id)
            .await?
            .ok_or(AuthProductError::UnknownOrExpiredFlow)?;
        selected(&initial, original)?;
        let mut expected = None;
        let write: Result<DcrRegistrationState, AuthProductError> = async {
            let mut client = crate::pg_transaction_client::TransactionClient::from_client(
                self.pool.get().await.map_err(pool_err)?,
            );
            let transaction = client.transaction().await.map_err(db_err)?;
            super::oauth_installation::lock_original_installation(self, &transaction, &initial)
                .await?;
            let (mut document, revision) =
                callback::locked_flow(&transaction, &original.scope, original.flow_id).await?;
            if document.flow.update_binding != initial.flow.update_binding
                || document.auth_custody.requirement_setup != initial.auth_custody.requirement_setup
                || document.auth_custody.update_account_snapshot
                    != initial.auth_custody.update_account_snapshot
            {
                return Err(AuthProductError::BackendConflict);
            }
            let before = selected(&document, original)?;
            if before.action.publication == DcrChallengePublication::Pending {
                let scope = &original.scope.resource;
                for (usage, output) in [("pkce", &challenge.pkce), ("client", &challenge.client)] {
                    let retained = self
                        .secret_store
                        .custody_in_transaction(&transaction, scope, &output.handle)
                        .await
                        .map_err(|_| AuthProductError::BackendUnavailable)?
                        .ok_or(AuthProductError::BackendConflict)?;
                    if retained.scope != *scope
                        || retained.handle != output.handle
                        || retained.reference != output.reference
                    {
                        return Err(AuthProductError::BackendConflict);
                    }
                    let SecretCustodyState::Retained { source } = retained.state else {
                        return Err(AuthProductError::BackendConflict);
                    };
                    if source.scope != *scope {
                        return Err(AuthProductError::CrossScopeDenied);
                    }
                    let proof = self
                        .secret_store
                        .custody_in_transaction(&transaction, scope, &source.handle)
                        .await
                        .map_err(|_| AuthProductError::BackendUnavailable)?
                        .ok_or(AuthProductError::BackendConflict)?;
                    if proof.scope != *scope
                        || proof.handle != source.handle
                        || proof.reference != source.reference
                        || proof.state
                            != (SecretCustodyState::Original {
                                context: before
                                    .action
                                    .output_context(usage, &challenge.authorization_url)?,
                            })
                    {
                        return Err(AuthProductError::BackendConflict);
                    }
                }
            }
            let after = document.auth_custody.publish_dcr_challenge(
                &mut document.flow,
                original,
                challenge.clone(),
                crate::clock::auth_now()?,
            )?;
            if after == before {
                return Ok(after);
            }
            expected = Some(after.action.publication.clone());
            callback::save_flow(&transaction, &document, revision).await?;
            transaction.commit().await.map_err(db_err)?;
            client.recycle_after_commit();
            Ok(after)
        }
        .await;
        match write {
            Ok(after) => Ok(after),
            Err(error) => {
                let after = self
                    .read_dcr_original(&original.scope, original.flow_id)
                    .await?
                    .ok_or(AuthProductError::BackendUnavailable)?;
                after.action.original.verify(original)?;
                if matches!(&after.action.publication, DcrChallengePublication::Ready(actual) if actual == &challenge)
                    || expected.as_ref() == Some(&after.action.publication)
                {
                    Ok(after)
                } else {
                    Err(error)
                }
            }
        }
    }
}
