#![cfg(test)]
//! Actual unselected native DCR transactions and retained-reference publication.
use super::*;
use brassclaw_auth::{
    AuthFlowId, AuthProviderId, CredentialAccountLabel, CredentialAccountService,
    CredentialAccountStatus, CredentialAccountUpdateBinding, CredentialOwnership,
    NewCredentialAccount,
};

struct UnselectedFixture(super::Fixture);
impl std::ops::Deref for UnselectedFixture {
    type Target = super::Fixture;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl UnselectedFixture {
    async fn new() -> Self {
        let mut f = super::Fixture::new().await;
        f.request.selected_installation = None;
        Self(f)
    }
    async fn prepare(
        &self,
        request: &DcrOriginalStart,
    ) -> Result<DcrRegistrationState, AuthProductError> {
        let state = self
            .auth
            .prepare_unselected_dcr_original(self.provider.as_ref(), request)
            .await?;
        assert!(state.action.original.selected_installation.is_none());
        Ok(state)
    }
}

#[tokio::test]
async fn unselected_dcr_first_private_and_flow_rollback_together_and_converge() {
    let f = UnselectedFixture::new().await;
    let foreign: Arc<dyn AuthFlowManager> =
        Arc::new(brassclaw_auth::InMemoryAuthProductServices::new());
    assert!(matches!(
        f.provider
            .start_original_registration(&foreign, f.request.clone())
            .await,
        Err(AuthProductError::BackendConflict)
    ));
    assert!(
        f.auth
            .get_flow(&f.request.scope, f.request.flow_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        f.provider
            .read_preparation_original(&f.request)
            .await
            .unwrap()
            .is_none()
    );
    let sql = f.native.pool.get().await.unwrap();
    sql.batch_execute("CREATE FUNCTION reject_installed_dcr_first() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.data->'auth_custody'->'dcr_registration'->'original' IS NOT NULL THEN RAISE EXCEPTION 'controlled final DCR flow failure'; END IF; RETURN NEW; END $$; CREATE TRIGGER reject_installed_dcr_first BEFORE INSERT OR UPDATE ON brassclaw_product_auth_flows FOR EACH ROW EXECUTE FUNCTION reject_installed_dcr_first();").await.unwrap();
    let manager: Arc<dyn AuthFlowManager> = f.auth.clone();
    assert!(
        f.provider
            .start_original_registration(&manager, f.request.clone())
            .await
            .is_err()
    );
    assert!(
        f.auth
            .get_flow(&f.request.scope, f.request.flow_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        f.provider
            .read_preparation_original(&f.request)
            .await
            .unwrap()
            .is_none()
    );
    sql.batch_execute("DROP TRIGGER reject_installed_dcr_first ON brassclaw_product_auth_flows; DROP FUNCTION reject_installed_dcr_first();").await.unwrap();
    drop(sql);
    let second = PgAuthProductServices::new(f.native.pool.clone(), f.secrets.clone());
    let (a, b) = tokio::join!(
        f.prepare(&f.request),
        second.prepare_unselected_dcr_original(f.provider.as_ref(), &f.request)
    );
    let a = a.unwrap();
    assert_eq!(a, b.unwrap());
    assert_eq!(
        a.action.original.preparation_context()["format"],
        "dcr-registration-preparation/2"
    );
    assert_eq!(
        a.action.original.selected_installation,
        f.request.selected_installation
    );
    let mut stale = f.request.clone();
    stale.flow_id = AuthFlowId::new();
    stale.selected_installation = Some(
        crate::pg_auth_product_services::oauth_installation::selection(
            &stale.scope,
            &f.installation,
        )
        .unwrap(),
    );
    assert!(f.prepare(&stale).await.is_err());
    assert!(
        f.provider
            .read_preparation_original(&stale)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn unselected_dcr_removal_blocks_new_registration_and_preserves_returned_original() {
    let f = UnselectedFixture::new().await;
    let first = f.prepare(&f.request).await.unwrap();
    let mut other = f.request.clone();
    other.flow_id = AuthFlowId::new();
    let pending = f.prepare(&other).await.unwrap();
    let DcrRegistrationAdmission::Dispatch(dispatched) = f
        .auth
        .claim_dcr_registration(&first.action.original)
        .await
        .unwrap()
    else {
        panic!("first DCR claim");
    };
    f.remove().await;
    assert!(
        f.auth
            .claim_dcr_registration(&pending.action.original)
            .await
            .is_err()
    );
    let original = &dispatched.action.original;
    let response = f
        .provider
        .retain_dcr_original(
            &original.scope.resource,
            original
                .artifact_handle(brassclaw_auth::DcrArtifactSlot::RegistrationResponse)
                .unwrap(),
            SecretString::from("controlled late issuer response"),
            dispatched.action.response_context(201).unwrap(),
        )
        .await
        .unwrap();
    let submitted_at = dispatched.action.submitted_at().unwrap();
    let returned = f
        .auth
        .record_dcr_registration(
            &original.scope.clone(),
            DcrRegistrationCompletion {
                dispatched: dispatched.action,
                outcome: DcrRegistrationOutcome::Returned {
                    submitted_at,
                    status: 201,
                    response: response.clone(),
                },
            },
        )
        .await
        .unwrap();
    assert!(matches!(
        returned.action.outcome,
        DcrRegistrationOutcome::Returned { .. }
    ));
    assert!(matches!(
        f.auth
            .claim_dcr_registration(&returned.action.original)
            .await
            .unwrap(),
        DcrRegistrationAdmission::Original(_)
    ));
    assert!(
        f.auth
            .publish_installed_dcr_outputs(
                &returned.action,
                brassclaw_auth::OAuthAuthorizationUrl::new(
                    "https://127.0.0.1:9/authorize?client_id=controlled"
                )
                .unwrap(),
                SecretString::from("unused after removal"),
                SecretString::from("unused after removal")
            )
            .await
            .is_err()
    );
    assert!(
        f.secrets
            .custody(&returned.flow.scope.resource, &response.handle)
            .await
            .unwrap()
            .is_some()
    );
    f.assert_outputs_absent(&returned.action.original).await;
    assert_eq!(f.prepare(&f.request).await.unwrap(), returned);
    let mut fresh = f.request.clone();
    fresh.flow_id = AuthFlowId::new();
    assert!(f.prepare(&fresh).await.is_err());
    assert!(
        f.provider
            .read_preparation_original(&fresh)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn unselected_dcr_outputs_and_challenge_rollback_together_and_original_survives_removal() {
    let f = UnselectedFixture::new().await;
    let returned = f.returned(f.prepare(&f.request).await.unwrap()).await;
    let sql = f.native.pool.get().await.unwrap();
    sql.batch_execute("CREATE FUNCTION reject_installed_dcr_ready() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.data->'auth_custody'->'dcr_registration'->'publication'->>'kind'='ready' THEN RAISE EXCEPTION 'controlled DCR Ready failure after output writes'; END IF; RETURN NEW; END $$; CREATE TRIGGER reject_installed_dcr_ready BEFORE UPDATE ON brassclaw_product_auth_flows FOR EACH ROW EXECUTE FUNCTION reject_installed_dcr_ready();").await.unwrap();
    assert!(f.finish(returned.clone()).await.is_err());
    f.assert_outputs_absent(&returned.action.original).await;
    assert_eq!(
        f.auth
            .read_dcr_registration(&f.request.scope, f.request.flow_id)
            .await
            .unwrap()
            .unwrap(),
        returned
    );
    sql.batch_execute("DROP TRIGGER reject_installed_dcr_ready ON brassclaw_product_auth_flows; DROP FUNCTION reject_installed_dcr_ready();").await.unwrap();
    drop(sql);
    let flow = f.finish(returned.clone()).await.unwrap();
    assert_eq!(flow.status, AuthFlowStatus::AwaitingUser);
    let ready = f
        .auth
        .read_dcr_registration(&f.request.scope, f.request.flow_id)
        .await
        .unwrap()
        .unwrap();
    let brassclaw_auth::DcrChallengePublication::Ready(challenge) = &ready.action.publication
    else {
        panic!("actual Ready challenge");
    };
    crate::auth_dcr_custody::outputs(f.secrets.as_ref(), &ready.action, challenge)
        .await
        .unwrap();
    f.remove().await;
    assert_eq!(f.finish(ready.clone()).await.unwrap(), flow);
    let prepared = brassclaw_auth::OAuthCallbackPrepared {
        original: brassclaw_auth::OAuthCallbackOriginal {
            scope: f.request.scope.clone(),
            flow_id: f.request.flow_id,
            provider: ready.action.original.provider.clone(),
            account_label: ready.action.original.account_label.clone(),
            requested_scopes: vec![],
            opaque_state_hash: ready.action.original.opaque_state_hash.clone(),
            pkce_verifier_hash: ready.action.original.pkce_verifier_hash.clone(),
            authorization_code_hash: brassclaw_auth::AuthorizationCodeHash::new("d".repeat(64))
                .unwrap(),
        },
        destinations: brassclaw_auth::OAuthTokenDestinations {
            access_secret: SecretHandle::new("installed-dcr-access").unwrap(),
            refresh_secret: SecretHandle::new("installed-dcr-refresh").unwrap(),
        },
    };
    assert!(
        f.auth
            .claim_oauth_callback(&f.request.scope, prepared)
            .await
            .is_err()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unselected_dcr_challenge_publication_holds_generation_fence_through_commit() {
    let f = UnselectedFixture::new().await;
    let returned = f.returned(f.prepare(&f.request).await.unwrap()).await;
    let observer = f.native.pool.get().await.unwrap();
    let observer_pid: i32 = observer
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    observer.batch_execute("CREATE FUNCTION hold_installed_dcr_ready() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.data->'auth_custody'->'dcr_registration'->'publication'->>'kind'='ready' THEN PERFORM pg_advisory_xact_lock(1311001); END IF; RETURN NEW; END $$; CREATE TRIGGER hold_installed_dcr_ready BEFORE UPDATE ON brassclaw_product_auth_flows FOR EACH ROW EXECUTE FUNCTION hold_installed_dcr_ready(); SELECT pg_advisory_lock(1311001);").await.unwrap();
    let provider = f.provider.clone();
    let manager: Arc<dyn AuthFlowManager> = f.auth.clone();
    let state = returned.clone();
    let publication = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        let raw = provider
            .read_dcr_material(
                &state.action.original,
                state.action.original.preparation.clone(),
                "preparation-read",
            )
            .await
            .unwrap();
        let preparation = private_material::DcrPreparationRecord::decode(&raw).unwrap();
        provider
            .finish_original_registration(&manager, state, &preparation)
            .await
    }));
    let publication_pid = waiting_on(&f.native.pool, observer_pid).await;
    let store = f.installations.clone();
    let request = ExtensionRemovalRequest {
        scope: f.request.scope.resource.clone(),
        installation_id: f.installation.installation_id().clone(),
        generation: f.installation.generation().unwrap(),
    };
    let removal = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        store.claim_removal(request).await
    }));
    waiting_on(&f.native.pool, publication_pid).await;
    assert!(!publication.is_finished() && !removal.is_finished());
    assert!(
        observer
            .query_one("SELECT pg_advisory_unlock(1311001)", &[])
            .await
            .unwrap()
            .get::<_, bool>(0)
    );
    assert_eq!(
        publication.await.unwrap().unwrap().status,
        AuthFlowStatus::AwaitingUser
    );
    removal.await.unwrap().unwrap();
    let ready = f
        .auth
        .read_dcr_registration(&f.request.scope, f.request.flow_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(f.finish(ready.clone()).await.unwrap(), ready.flow);
    observer.batch_execute("DROP TRIGGER hold_installed_dcr_ready ON brassclaw_product_auth_flows; DROP FUNCTION hold_installed_dcr_ready();").await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unselected_dcr_first_private_holds_boundary_through_actual_flow_commit() {
    let f = UnselectedFixture::new().await;
    let observer = f.native.pool.get().await.unwrap();
    let observer_pid: i32 = observer
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    observer.batch_execute("CREATE FUNCTION hold_unselected_dcr_first() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.data->'auth_custody'->'dcr_registration'->'original' IS NOT NULL THEN PERFORM pg_advisory_xact_lock(1632001); END IF; RETURN NEW; END $$; CREATE TRIGGER hold_unselected_dcr_first BEFORE UPDATE ON brassclaw_product_auth_flows FOR EACH ROW EXECUTE FUNCTION hold_unselected_dcr_first(); SELECT pg_advisory_lock(1632001);").await.unwrap();
    let auth = f.auth.clone();
    let provider = f.provider.clone();
    let request = f.request.clone();
    let writer = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        auth.prepare_unselected_dcr_original(provider.as_ref(), &request)
            .await
    }));
    let writer_pid = waiting_on(&f.native.pool, observer_pid).await;
    let store = f.installations.clone();
    let request = ExtensionRemovalRequest {
        scope: f.request.scope.resource.clone(),
        installation_id: f.installation.installation_id().clone(),
        generation: f.installation.generation().unwrap(),
    };
    let removal = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        store.claim_removal(request).await
    }));
    waiting_on(&f.native.pool, writer_pid).await;
    assert!(!writer.is_finished() && !removal.is_finished());
    assert!(
        observer
            .query_one("SELECT pg_advisory_unlock(1632001)", &[])
            .await
            .unwrap()
            .get::<_, bool>(0)
    );
    let state = tokio::time::timeout(std::time::Duration::from_secs(10), writer)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(10), removal)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(state.action.original.selected_installation.is_none());
    assert_eq!(
        f.provider
            .read_preparation_original(&f.request)
            .await
            .unwrap()
            .unwrap(),
        state.action.original
    );
    assert_eq!(
        f.auth
            .read_dcr_registration(&f.request.scope, f.request.flow_id)
            .await
            .unwrap()
            .unwrap(),
        state
    );
    observer.batch_execute("DROP TRIGGER hold_unselected_dcr_first ON brassclaw_product_auth_flows; DROP FUNCTION hold_unselected_dcr_first();").await.unwrap();
}

async fn owned_target(f: &UnselectedFixture) -> brassclaw_auth::CredentialAccount {
    f.auth
        .create_account(NewCredentialAccount {
            scope: f.request.scope.clone(),
            provider: AuthProviderId::new(f.provider.spec.provider_id).unwrap(),
            label: f.request.account_label.clone(),
            status: CredentialAccountStatus::Missing,
            ownership: CredentialOwnership::ExtensionOwned,
            owner_extension: Some(f.installation.extension_id().clone()),
            granted_extensions: vec![],
            access_secret: None,
            access_expires_at: None,
            refresh_secret: None,
            scopes: vec![],
        })
        .await
        .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unselected_dcr_owned_binding_without_usage_cannot_prepare_after_removal() {
    let f = UnselectedFixture::new().await;
    let account = owned_target(&f).await;
    let mut request = f.request.clone();
    request.requirement_setup = None;
    request.update_binding = Some(CredentialAccountUpdateBinding::from_projection(
        &account.projection().unwrap(),
    ));
    let sql = f.native.pool.get().await.unwrap();
    let before: serde_json::Value = sql
        .query_one(
            "SELECT data FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2",
            &[
                &request.scope.resource.tenant_id.as_str(),
                &account.id.to_string(),
            ],
        )
        .await
        .unwrap()
        .get(0);
    f.remove().await;
    assert_eq!(
        f.prepare(&request).await.unwrap_err(),
        AuthProductError::BackendUnavailable
    );
    assert!(
        f.provider
            .read_preparation_original(&request)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        f.auth
            .get_flow(&request.scope, request.flow_id)
            .await
            .unwrap()
            .is_none()
    );
    let after: serde_json::Value = sql
        .query_one(
            "SELECT data FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2",
            &[
                &request.scope.resource.tenant_id.as_str(),
                &account.id.to_string(),
            ],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(before, after);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unselected_dcr_admission_cannot_adopt_changed_account_snapshot_during_boundary_wait() {
    let f = UnselectedFixture::new().await;
    let account = owned_target(&f).await;
    let mut request = f.request.clone();
    request.update_binding = Some(CredentialAccountUpdateBinding::from_projection(
        &account.projection().unwrap(),
    ));
    let state = f.prepare(&request).await.unwrap();
    let mut blocker = f.native.pool.get().await.unwrap();
    let blocker_pid: i32 = blocker
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    let guard = blocker.transaction().await.unwrap();
    f.installations
        .lock_unselected_extension_mutation(
            &guard,
            &request.scope.resource,
            f.installation.extension_id(),
        )
        .await
        .unwrap();
    let auth = f.auth.clone();
    let original = state.action.original.clone();
    let claim = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        auth.claim_dcr_registration(&original).await
    }));
    waiting_on(&f.native.pool, blocker_pid).await;
    let editor = f.native.pool.get().await.unwrap();
    let data: serde_json::Value = editor
        .query_one(
            "SELECT data FROM brassclaw_product_auth_flows WHERE tenant_id=$1 AND id=$2",
            &[
                &request.scope.resource.tenant_id.as_str(),
                &request.flow_id.to_string(),
            ],
        )
        .await
        .unwrap()
        .get(0);
    let mut document: crate::auth_flow_custody::StoredAuthFlow =
        serde_json::from_value(data).unwrap();
    document
        .auth_custody
        .update_account_snapshot
        .as_mut()
        .unwrap()
        .label = CredentialAccountLabel::new("coherently changed stored snapshot").unwrap();
    assert_eq!(editor.execute("UPDATE brassclaw_product_auth_flows SET data=$3,revision=revision+1 WHERE tenant_id=$1 AND id=$2", &[&request.scope.resource.tenant_id.as_str(), &request.flow_id.to_string(), &serde_json::to_value(&document).unwrap()]).await.unwrap(),1);
    drop(editor);
    guard.commit().await.unwrap();
    assert_eq!(
        tokio::time::timeout(std::time::Duration::from_secs(10), claim)
            .await
            .unwrap()
            .unwrap()
            .unwrap_err(),
        AuthProductError::BackendConflict
    );
    let after = f
        .auth
        .read_dcr_registration(&request.scope, request.flow_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(after.action.outcome, DcrRegistrationOutcome::Prepared);
    assert_eq!(after.action.original, state.action.original);
    assert!(after.flow.credential_account_id.is_none());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unselected_dcr_generic_retained_outputs_publish_before_removal_and_refuse_afterward() {
    let mut f = UnselectedFixture::new().await;
    // Deliberate External trait-port coverage: a physical PG backend does not
    // establish the registry-injected Native private-byte transaction.
    Arc::get_mut(&mut f.0.provider).unwrap().native_auth_owner = None;
    let first = f.returned(f.prepare(&f.request).await.unwrap()).await;
    let mut other = f.request.clone();
    other.flow_id = AuthFlowId::new();
    let second = f.returned(f.prepare(&other).await.unwrap()).await;
    let sql = f.native.pool.get().await.unwrap();
    sql.batch_execute("CREATE FUNCTION reject_unselected_generic_ready() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.data->'auth_custody'->'dcr_registration'->'publication'->>'kind'='ready' THEN RAISE EXCEPTION 'controlled referenced-output publication failure'; END IF; RETURN NEW; END $$; CREATE TRIGGER reject_unselected_generic_ready BEFORE UPDATE ON brassclaw_product_auth_flows FOR EACH ROW EXECUTE FUNCTION reject_unselected_generic_ready();").await.unwrap();
    assert!(f.finish(first.clone()).await.is_err());
    assert!(f.finish(second.clone()).await.is_err());
    assert_eq!(
        f.auth
            .read_dcr_registration(&other.scope, other.flow_id)
            .await
            .unwrap()
            .unwrap(),
        second
    );
    // These already retained outputs intentionally survive the failed generic
    // flow write. They are the exact old-reference publication contract.
    let mut before = Vec::new();
    for slot in [
        brassclaw_auth::DcrArtifactSlot::PkceOriginal,
        brassclaw_auth::DcrArtifactSlot::Pkce,
        brassclaw_auth::DcrArtifactSlot::ClientOriginal,
        brassclaw_auth::DcrArtifactSlot::Client,
    ] {
        let metadata = f
            .secrets
            .custody(
                &other.scope.resource,
                &second.action.original.artifact_handle(slot).unwrap(),
            )
            .await
            .unwrap()
            .unwrap();
        before.push((metadata.handle, metadata.reference, metadata.state));
    }
    sql.batch_execute("DROP TRIGGER reject_unselected_generic_ready ON brassclaw_product_auth_flows; DROP FUNCTION reject_unselected_generic_ready();").await.unwrap();
    drop(sql);
    let published = f.finish(first.clone()).await.unwrap();
    assert_eq!(published.status, AuthFlowStatus::AwaitingUser);
    let ready = f
        .auth
        .read_dcr_registration(&first.flow.scope, first.flow.id)
        .await
        .unwrap()
        .unwrap();
    f.remove().await;
    assert!(f.finish(second.clone()).await.is_err());
    assert_eq!(
        f.auth
            .read_dcr_registration(&other.scope, other.flow_id)
            .await
            .unwrap()
            .unwrap(),
        second
    );
    assert_eq!(f.finish(ready).await.unwrap(), published);
    let mut after = Vec::new();
    for slot in [
        brassclaw_auth::DcrArtifactSlot::PkceOriginal,
        brassclaw_auth::DcrArtifactSlot::Pkce,
        brassclaw_auth::DcrArtifactSlot::ClientOriginal,
        brassclaw_auth::DcrArtifactSlot::Client,
    ] {
        let metadata = f
            .secrets
            .custody(
                &other.scope.resource,
                &second.action.original.artifact_handle(slot).unwrap(),
            )
            .await
            .unwrap()
            .unwrap();
        after.push((metadata.handle, metadata.reference, metadata.state));
    }
    assert_eq!(before, after);
}
