#![cfg(test)]

//! Actual historical callback publication/removal ordering. No first-private setup claim.
use super::*;
use std::time::Duration;

async fn setup_unselected(f: &Fixture, mut request: GoogleSetupRequest) -> OAuthSetupState {
    request.selected_installation = None;
    // Existing historical lower setup, before any removal. This is not evidence
    // that first-private preparation is fenced; that separate gap remains open.
    let original = f.provider.prepare_setup_original(request).await.unwrap();
    f.auth.prepare_oauth_setup(original, None).await.unwrap()
}

#[tokio::test]
async fn unselected_google_removal_blocks_dispatch_and_preserves_returned_original() {
    let f = Fixture::new().await;
    let pending = setup_unselected(&f, f.request.clone()).await;
    let mut next = f.request.clone();
    next.flow_id = AuthFlowId::new();
    let active = setup_unselected(&f, next).await;
    let prepared = Fixture::callback(&active.original);
    let OAuthCallbackAdmission::Dispatch(dispatched) = f
        .auth
        .claim_oauth_callback(&f.request.scope, prepared.clone())
        .await
        .unwrap()
    else {
        panic!("first actual callback dispatch");
    };
    f.remove().await;
    assert_eq!(
        f.auth
            .claim_oauth_callback(&f.request.scope, Fixture::callback(&pending.original))
            .await
            .unwrap_err(),
        AuthProductError::BackendUnavailable
    );
    let returned = f.returned(&dispatched).await;
    assert_eq!(
        f.auth
            .complete_oauth_callback(&f.request.scope, returned)
            .await
            .unwrap_err(),
        AuthProductError::BackendUnavailable
    );
    let original = f
        .auth
        .read_oauth_callback_original(&f.request.scope, &prepared.original.reference())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        original.action.outcome,
        brassclaw_auth::OAuthCallbackOutcome::Returned(_)
    ));
    assert_eq!(
        original.action.publication,
        brassclaw_auth::OAuthCallbackPublication::Pending
    );
    assert!(original.flow.credential_account_id.is_none());
    assert!(
        f.auth
            .read_account(&f.request.scope, original.action.target_account_id())
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        f.auth
            .reconcile_oauth_callback(&f.request.scope, &prepared.original.reference())
            .await
            .unwrap_err(),
        AuthProductError::BackendUnavailable
    );
    assert!(matches!(
        f.auth
            .claim_oauth_callback(&f.request.scope, prepared)
            .await
            .unwrap(),
        OAuthCallbackAdmission::Original(_)
    ));
    assert_eq!(
        f.auth
            .prepare_oauth_setup(pending.original.clone(), None)
            .await
            .unwrap()
            .original,
        pending.original
    );
}

#[tokio::test]
async fn unselected_google_publication_holds_removal_boundary_through_commit() {
    let f = Fixture::new().await;
    let setup = setup_unselected(&f, f.request.clone()).await;
    let OAuthCallbackAdmission::Dispatch(dispatched) = f
        .auth
        .claim_oauth_callback(&f.request.scope, Fixture::callback(&setup.original))
        .await
        .unwrap()
    else {
        panic!("first actual callback dispatch");
    };
    let returned = f.returned(&dispatched).await;
    let observer = f.native.pool.get().await.unwrap();
    let observer_pid: i32 = observer
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    observer.batch_execute("CREATE FUNCTION hold_unselected_google_publication() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(1590001); RETURN NEW; END $$; CREATE TRIGGER hold_unselected_google_publication BEFORE INSERT ON brassclaw_product_auth_accounts FOR EACH ROW EXECUTE FUNCTION hold_unselected_google_publication(); SELECT pg_advisory_lock(1590001);").await.unwrap();
    let auth = f.auth.clone();
    let scope = f.request.scope.clone();
    let publication = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        auth.complete_oauth_callback(&scope, returned).await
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
            .query_one("SELECT pg_advisory_unlock(1590001)", &[])
            .await
            .unwrap()
            .get::<_, bool>(0)
    );
    let published = tokio::time::timeout(Duration::from_secs(10), publication)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(published.status, AuthFlowStatus::Completed);
    tokio::time::timeout(Duration::from_secs(10), removal)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let account = f
        .auth
        .read_account(&f.request.scope, published.credential_account_id.unwrap())
        .await
        .unwrap()
        .unwrap()
        .0;
    assert_eq!(account.ownership, CredentialOwnership::UserReusable);
    assert!(account.owner_extension.is_none());
    observer.batch_execute("DROP TRIGGER hold_unselected_google_publication ON brassclaw_product_auth_accounts; DROP FUNCTION hold_unselected_google_publication();").await.unwrap();
}

#[tokio::test]
async fn historical_callback_boundary_wait_cannot_adopt_changed_usage_under_auth_locks() {
    let f = Fixture::new().await;
    let setup = setup_unselected(&f, f.request.clone()).await;
    let mut document = f
        .auth
        .read_flow_document(&f.request.scope, f.request.flow_id)
        .await
        .unwrap()
        .unwrap()
        .0;
    // The historical envelope lacks a full setup original. Retain the real
    // provider's authenticated private original and exact public flow bytes.
    document.auth_custody.oauth_setup = None;
    let client = f.native.pool.get().await.unwrap();
    assert_eq!(client.execute("UPDATE brassclaw_product_auth_flows SET data=$3,revision=revision+1 WHERE tenant_id=$1 AND id=$2", &[&f.request.scope.resource.tenant_id.as_str(), &f.request.flow_id.to_string(), &serde_json::to_value(&document).unwrap()]).await.unwrap(), 1);
    drop(client);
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
            &f.request.scope.resource,
            f.installation.extension_id(),
        )
        .await
        .unwrap();
    let auth = f.auth.clone();
    let scope = f.request.scope.clone();
    let prepared = Fixture::callback(&setup.original);
    let reference = prepared.original.reference();
    let publisher = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        auth.claim_oauth_callback(&scope, prepared).await
    }));
    waiting_on(&f.native.pool, blocker_pid).await;
    let scopes: Vec<_> = f
        .request
        .requested_scopes
        .iter()
        .map(|s| s.as_str())
        .collect();
    document.auth_custody.requirement_setup = Some(Box::new(
        CredentialRequirementSetup::new(
            &f.request.scope,
            crate::webui_extension_credentials::test_requirement(
                "google",
                "different-unselected-google-usage",
                "oauth",
                &scopes,
            ),
            None,
        )
        .unwrap(),
    ));
    document
        .auth_custody
        .requirement_setup
        .as_ref()
        .unwrap()
        .verify_flow(&document.flow)
        .unwrap();
    let editor = f.native.pool.get().await.unwrap();
    assert_eq!(editor.execute("UPDATE brassclaw_product_auth_flows SET data=$3,revision=revision+1 WHERE tenant_id=$1 AND id=$2", &[&f.request.scope.resource.tenant_id.as_str(), &f.request.flow_id.to_string(), &serde_json::to_value(&document).unwrap()]).await.unwrap(), 1);
    drop(editor);
    guard.commit().await.unwrap();
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(10), publisher)
            .await
            .unwrap()
            .unwrap()
            .unwrap_err(),
        AuthProductError::BackendConflict
    );
    assert!(
        f.auth
            .read_oauth_callback_original(&f.request.scope, &reference)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        f.auth
            .read_flow_document(&f.request.scope, f.request.flow_id)
            .await
            .unwrap()
            .unwrap()
            .0,
        document
    );
    assert_eq!(
        f.native
            .pool
            .get()
            .await
            .unwrap()
            .query_one("SELECT count(*) FROM brassclaw_product_auth_accounts", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
}
