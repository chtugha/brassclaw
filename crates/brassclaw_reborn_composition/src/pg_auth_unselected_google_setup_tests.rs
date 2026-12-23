#![cfg(test)]
//! First native unselected preparation, distinct from historical lower fixtures.
use super::*;

async fn setup_first(
    f: &Fixture,
    mut request: GoogleSetupRequest,
) -> Result<OAuthSetupState, AuthProductError> {
    request.selected_installation = None;
    f.auth
        .prepare_unselected_google_original(f.provider.as_ref(), request)
        .await
}

#[tokio::test]
async fn unselected_google_first_private_and_flow_rollback_together_and_converge() {
    let f = Fixture::new().await;
    let sql = f.native.pool.get().await.unwrap();
    sql.batch_execute("CREATE FUNCTION reject_unselected_google_final_flow() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.data->'auth_custody' ? 'oauth_setup' THEN RAISE EXCEPTION 'controlled final flow failure after private write'; END IF; RETURN NEW; END $$; CREATE TRIGGER reject_unselected_google_final_flow BEFORE UPDATE ON brassclaw_product_auth_flows FOR EACH ROW EXECUTE FUNCTION reject_unselected_google_final_flow();").await.unwrap();
    assert!(setup_first(&f, f.request.clone()).await.is_err());
    assert!(
        f.provider
            .retained_setup_original(&f.request.scope, f.request.flow_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        f.auth
            .get_flow(&f.request.scope, f.request.flow_id)
            .await
            .unwrap()
            .is_none()
    );
    sql.batch_execute("DROP TRIGGER reject_unselected_google_final_flow ON brassclaw_product_auth_flows; DROP FUNCTION reject_unselected_google_final_flow();").await.unwrap();
    drop(sql);
    let second = PgAuthProductServices::new(f.native.pool.clone(), f.auth.secret_store.clone());
    let mut request = f.request.clone();
    request.selected_installation = None;
    let (a, b) = tokio::join!(
        setup_first(&f, f.request.clone()),
        second.prepare_unselected_google_original(f.provider.as_ref(), request)
    );
    let a = a.unwrap();
    let b = b.unwrap();
    assert_eq!(a, b);
    assert!(a.original.definition.selected_installation.is_none());
    f.remove().await;
    assert_eq!(setup_first(&f, f.request.clone()).await.unwrap(), a);
    let mut fresh = f.request.clone();
    fresh.flow_id = AuthFlowId::new();
    assert_eq!(
        setup_first(&f, fresh.clone()).await.unwrap_err(),
        AuthProductError::BackendUnavailable
    );
    assert!(
        f.provider
            .retained_setup_original(&fresh.scope, fresh.flow_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        f.auth
            .get_flow(&fresh.scope, fresh.flow_id)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn unselected_google_first_private_holds_removal_boundary_through_flow_commit() {
    let f = Fixture::new().await;
    let observer = f.native.pool.get().await.unwrap();
    let observer_pid: i32 = observer
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    observer.batch_execute("CREATE FUNCTION hold_unselected_google_first() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.data->'auth_custody' ? 'oauth_setup' THEN PERFORM pg_advisory_xact_lock(1605001); END IF; RETURN NEW; END $$; CREATE TRIGGER hold_unselected_google_first BEFORE UPDATE ON brassclaw_product_auth_flows FOR EACH ROW EXECUTE FUNCTION hold_unselected_google_first(); SELECT pg_advisory_lock(1605001);").await.unwrap();
    let auth = f.auth.clone();
    let provider = f.provider.clone();
    let mut request = f.request.clone();
    request.selected_installation = None;
    let writer = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        auth.prepare_unselected_google_original(provider.as_ref(), request)
            .await
    }));
    let writer_pid = waiting_on(&f.native.pool, observer_pid).await;
    let store = f.installations.clone();
    let removal_request = ExtensionRemovalRequest {
        scope: f.request.scope.resource.clone(),
        installation_id: f.installation.installation_id().clone(),
        generation: f.installation.generation().unwrap(),
    };
    let removal = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        store.claim_removal(removal_request).await
    }));
    waiting_on(&f.native.pool, writer_pid).await;
    assert!(!writer.is_finished() && !removal.is_finished());
    assert!(
        observer
            .query_one("SELECT pg_advisory_unlock(1605001)", &[])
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
    assert!(state.original.definition.selected_installation.is_none());
    assert_eq!(
        f.provider
            .retained_setup_original(&f.request.scope, f.request.flow_id)
            .await
            .unwrap()
            .unwrap(),
        state.original
    );
    assert_eq!(
        f.auth
            .read_oauth_setup(&f.request.scope, f.request.flow_id)
            .await
            .unwrap()
            .unwrap(),
        state
    );
    observer.batch_execute("DROP TRIGGER hold_unselected_google_first ON brassclaw_product_auth_flows; DROP FUNCTION hold_unselected_google_first();").await.unwrap();
}

#[tokio::test]
async fn unselected_google_binding_only_removal_refuses_first_private_without_usage() {
    let f = Fixture::new().await;
    let account = f
        .auth
        .create_account(NewCredentialAccount {
            scope: f.request.scope.clone(),
            provider: AuthProviderId::new("google").unwrap(),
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
        .unwrap();
    let mut request = f.request.clone();
    request.selected_installation = None;
    request.requirement_setup = None;
    request.update_binding = Some(
        brassclaw_auth::CredentialAccountUpdateBinding::from_projection(
            &account.projection().unwrap(),
        ),
    );
    request.update_account_snapshot = Some(account.clone());
    f.remove().await;
    assert_eq!(
        f.auth
            .prepare_unselected_google_original(f.provider.as_ref(), request.clone())
            .await
            .unwrap_err(),
        AuthProductError::BackendUnavailable
    );
    assert!(
        f.provider
            .retained_setup_original(&request.scope, request.flow_id)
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
    assert_eq!(
        f.auth
            .read_account(&account.scope, account.id)
            .await
            .unwrap()
            .unwrap()
            .0,
        account
    );
}

struct NoContinuation;
#[async_trait::async_trait]
impl crate::RebornAuthContinuationDispatcher for NoContinuation {
    async fn dispatch_auth_continuation(
        &self,
        _: brassclaw_auth::AuthContinuationEvent,
    ) -> Result<(), AuthProductError> {
        Ok(())
    }
}

#[tokio::test]
async fn native_public_user_reusable_google_setup_uses_joint_first_private_transaction() {
    let f = Fixture::new().await;
    let account = f
        .auth
        .create_account(NewCredentialAccount {
            scope: f.request.scope.clone(),
            provider: AuthProviderId::new("google").unwrap(),
            label: f.request.account_label.clone(),
            status: CredentialAccountStatus::Missing,
            ownership: CredentialOwnership::UserReusable,
            owner_extension: None,
            granted_extensions: vec![],
            access_secret: None,
            access_expires_at: None,
            refresh_secret: None,
            scopes: vec![],
        })
        .await
        .unwrap();
    let facade = crate::RebornProductAuthServicePorts::from_shared_with_provider(
        f.auth.clone(),
        Arc::new(crate::product_auth_durable::UnavailableAuthProviderClient),
    )
    .into_services(Arc::new(NoContinuation))
    .with_native_auth_owner(f.auth.clone())
    .unwrap()
    .with_custody_state(crate::RebornAuthCustodyState::Native)
    .with_oauth_gate_registry(Arc::new(
        crate::oauth_gate::GoogleOAuthGateProviderRegistry::new(vec![f.provider.clone()]),
    ));
    let route = brassclaw_auth::GoogleOAuthRouteConfig::new(
        "installed-google-client",
        "https://app.example/api/reborn/product-auth/oauth/google/callback",
    )
    .unwrap();
    let mut request = f.request.clone();
    request.selected_installation = None;
    request.requirement_setup = None;
    request.update_binding = Some(
        brassclaw_auth::CredentialAccountUpdateBinding::from_projection(
            &account.projection().unwrap(),
        ),
    );
    request.update_account_snapshot = None;
    let sql = f.native.pool.get().await.unwrap();
    sql.batch_execute("CREATE FUNCTION reject_public_google_final_flow() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.data->'auth_custody' ? 'oauth_setup' THEN RAISE EXCEPTION 'controlled public final flow rejection'; END IF; RETURN NEW; END $$; CREATE TRIGGER reject_public_google_final_flow BEFORE INSERT OR UPDATE ON brassclaw_product_auth_flows FOR EACH ROW EXECUTE FUNCTION reject_public_google_final_flow();").await.unwrap();
    assert!(
        facade
            .start_captured_google_setup(request.clone(), &route)
            .await
            .is_err()
    );
    assert!(
        f.provider
            .retained_setup_original(&request.scope, request.flow_id)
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
    sql.batch_execute("DROP TRIGGER reject_public_google_final_flow ON brassclaw_product_auth_flows; DROP FUNCTION reject_public_google_final_flow();").await.unwrap();
    drop(sql);
    let flow = facade
        .start_captured_google_setup(request.clone(), &route)
        .await
        .unwrap();
    let original = f
        .provider
        .retained_setup_original(&request.scope, request.flow_id)
        .await
        .unwrap()
        .unwrap();
    assert!(
        original.definition.selected_installation.is_none()
            && original.definition.requirement_setup.is_none()
    );
    f.remove().await;
    assert_eq!(
        facade
            .start_captured_google_setup(request.clone(), &route)
            .await
            .unwrap(),
        flow
    );
    request.flow_id = AuthFlowId::new();
    let next = facade
        .start_captured_google_setup(request.clone(), &route)
        .await
        .unwrap();
    assert_eq!(next.id, request.flow_id);
    assert!(
        f.provider
            .retained_setup_original(&request.scope, request.flow_id)
            .await
            .unwrap()
            .is_some()
    );
    assert_eq!(
        f.auth
            .read_account(&account.scope, account.id)
            .await
            .unwrap()
            .unwrap()
            .0,
        account
    );
}
