//! Real refresh, account cleanup and exact private-original retirement.
#![cfg(test)]
use super::*;
use brassclaw_auth::{
    CredentialRefreshOriginal, SecretCleanupService, TenantSecretCleanupPageRequest,
};
use brassclaw_extensions::{ExtensionRemoval, ExtensionRemovalProgress};
use brassclaw_host_api::TenantId;
use brassclaw_secrets::{SecretCustodyMetadata, SecretCustodyState};

fn removal_request(f: &RefreshFixture) -> ExtensionRemovalRequest {
    let mut scope = f.initial.scope.resource.clone();
    scope.user_id = UserId::new("another-authenticated-tenant-operator").unwrap();
    ExtensionRemovalRequest {
        scope,
        installation_id: f.callback.f.installation.installation_id().clone(),
        generation: f.callback.f.installation.generation().unwrap(),
    }
}
async fn cleanup(f: &RefreshFixture) -> ExtensionRemoval {
    let removal = f
        .callback
        .f
        .installations
        .claim_removal(removal_request(f))
        .await
        .unwrap();
    let page = f
        .callback
        .f
        .auth
        .cleanup_tenant_uninstall_page(TenantSecretCleanupPageRequest {
            tenant_id: f.initial.scope.resource.tenant_id.clone(),
            extension_id: f.callback.f.installation.extension_id().clone(),
            after_account: None,
        })
        .await
        .unwrap();
    assert!(page.next_account.is_none());
    assert!(page.report.quarantined_accounts.is_empty());
    f.callback
        .f
        .installations
        .advance_removal(
            removal.initiated_by().clone(),
            removal.removal_id(),
            removal.revision(),
            ExtensionRemovalProgress::Accounts { next_account: None },
        )
        .await
        .unwrap()
}
fn reopened(f: &RefreshFixture) -> PgAuthProductServices {
    PgAuthProductServices::new(
        f.callback.f.native.pool.clone(),
        f.callback.f.auth.secret_store.clone(),
    )
}
async fn retire(f: &RefreshFixture, removal: &ExtensionRemoval) -> Result<(), AuthProductError> {
    reopened(f)
        .retire_native_refresh_for_uninstall(removal, &CredentialRefreshOriginal::from(&f.request))
        .await
}
async fn raw_slots(f: &RefreshFixture) -> Vec<SecretCustodyMetadata> {
    let mut result = Vec::new();
    for slot in [
        "input",
        "preparation",
        "request",
        "response",
        "publication",
        "input-read",
        "preparation-read",
        "response-read",
        "client-read",
    ] {
        let scope = if slot == "client-read" {
            &f.initial.scope.resource
        } else {
            &f.request.scope.resource
        };
        let handle =
            SecretHandle::new(format!("native-oauth-refresh-{}-{slot}", f.request.id)).unwrap();
        if let Some(value) = f
            .callback
            .f
            .auth
            .secret_store
            .custody(scope, &handle)
            .await
            .unwrap()
        {
            result.push(value);
        }
    }
    result
}
async fn account_document(f: &RefreshFixture) -> serde_json::Value {
    f.callback
        .f
        .native
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT data FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2",
            &[
                &f.initial.scope.resource.tenant_id.as_str(),
                &f.initial.id.to_string(),
            ],
        )
        .await
        .unwrap()
        .get(0)
}
async fn set_account(f: &RefreshFixture, data: &serde_json::Value) {
    assert_eq!(
        f.callback
            .f
            .native
            .pool
            .get()
            .await
            .unwrap()
            .execute(
                "UPDATE brassclaw_product_auth_accounts SET data=$3 WHERE tenant_id=$1 AND id=$2",
                &[
                    &f.initial.scope.resource.tenant_id.as_str(),
                    &f.initial.id.to_string(),
                    data
                ],
            )
            .await
            .unwrap(),
        1
    );
}
async fn set_refresh(f: &RefreshFixture, data: &serde_json::Value) {
    let original = CredentialRefreshOriginal::from(&f.request);
    assert_eq!(f.callback.f.native.pool.get().await.unwrap().execute(
        "UPDATE brassclaw_product_auth_refreshes SET data=$4 WHERE tenant_id=$1 AND scope_ref=$2 AND id=$3",
        &[&original.scope.resource.tenant_id.as_str(), &original.scope_ref().unwrap(), &original.id.to_string(), data],
    ).await.unwrap(), 1);
}
fn assert_closed(before: &[SecretCustodyMetadata], after: &[SecretCustodyMetadata]) {
    assert_eq!(before.len(), 9);
    assert_eq!(after.len(), before.len());
    for (before, after) in before.iter().zip(after) {
        assert_eq!(before.scope, after.scope);
        assert_eq!(before.handle, after.handle);
        match (&before.state, &after.state) {
            (
                SecretCustodyState::Original { context },
                SecretCustodyState::RetiredOriginal {
                    original_reference,
                    context: retained,
                },
            ) => {
                assert_eq!(original_reference, &before.reference);
                assert_eq!(context, retained);
            }
            (
                SecretCustodyState::Retained { source },
                SecretCustodyState::RetiredRetained {
                    retained_reference,
                    source: retained,
                },
            ) => {
                assert_eq!(retained_reference, &before.reference);
                assert_eq!(source, retained);
            }
            _ => panic!("refresh private slot did not close its exact generation"),
        }
    }
}
async fn client_source(f: &RefreshFixture) -> SecretCustodyMetadata {
    let doc = f.document().await;
    let source = &doc["native_refresh"]["client_binding"]["source"];
    let source: SecretCustodyMetadata = serde_json::from_value(source.clone()).unwrap();
    f.callback
        .f
        .auth
        .secret_store
        .custody(&source.scope, &source.handle)
        .await
        .unwrap()
        .unwrap()
}

async fn assert_original_with_current_projection(
    f: &RefreshFixture,
    first: &brassclaw_auth::CredentialRefreshReport,
) {
    let again = f.refresh().await.unwrap();
    // The Original receipt is historical; account/recovery projections report
    // current state and must never claim a revoked or replaced account refreshed.
    assert_eq!(again.original, first.original);
    assert!(!again.refreshed);
    assert_eq!(again.account, f.account().await.projection().unwrap());
}

#[tokio::test]
async fn owned_native_refresh_uninstall_closes_actual_private_slots_and_rebuilds_original() {
    let f = RefreshFixture::new(true, None).await;
    let result = f.refresh().await.unwrap();
    assert!(result.refreshed);
    let removal = cleanup(&f).await;
    assert_ne!(
        removal.initiated_by().user_id,
        f.initial.scope.resource.user_id
    );
    let before = raw_slots(&f).await;
    let parent = client_source(&f).await;
    f.facade
        .retire_native_refresh_for_uninstall(&removal, &CredentialRefreshOriginal::from(&f.request))
        .await
        .unwrap();
    let after = raw_slots(&f).await;
    assert_closed(&before, &after);
    for slot in &after {
        assert!(
            f.callback
                .f
                .auth
                .secret_store
                .lease_once(&slot.scope, &slot.handle)
                .await
                .is_err()
        );
    }
    assert_eq!(client_source(&f).await, parent);
    retire(&f, &removal).await.unwrap();
    assert_eq!(raw_slots(&f).await, after);
    let historical = reopened(&f)
        .recover_native_refresh(&f.request)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        serde_json::to_value(historical).unwrap()["published_account"],
        f.document().await["published_account"]
    );
    assert_original_with_current_projection(&f, &result).await;
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 1);
    f.finish().await;
}

#[tokio::test]
async fn owned_native_refresh_uninstall_preserves_no_rotation_client_source() {
    let f = RefreshFixture::new(true, None).await;
    *f.issuer.body.lock().unwrap() =
        br#"{"access_token":"native-refresh-private-access","expires_in":3600}"#.to_vec();
    let result = f.refresh().await.unwrap();
    assert!(result.refreshed);
    assert_eq!(f.account().await.refresh_secret, f.initial.refresh_secret);
    let doc = f.document().await;
    assert!(doc["native_refresh"]["projection"]["outputs"]["refresh"].is_null());
    assert!(doc["native_refresh"]["projection"]["outputs"]["refresh_client"].is_null());
    let removal = cleanup(&f).await;
    let parent = client_source(&f).await;
    let before = raw_slots(&f).await;
    retire(&f, &removal).await.unwrap();
    assert_closed(&before, &raw_slots(&f).await);
    assert_eq!(client_source(&f).await, parent);
    assert_original_with_current_projection(&f, &result).await;
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 1);
    f.finish().await;
}

#[tokio::test]
async fn native_refresh_uninstall_preserves_reusable_and_unknown_originals() {
    for (owned, lost, malformed) in [
        (false, false, false),
        (true, true, false),
        (true, false, true),
    ] {
        let f = RefreshFixture::new(owned, None).await;
        f.issuer.lose_return.store(lost, Ordering::SeqCst);
        if malformed {
            *f.issuer.body.lock().unwrap() = b"not-json".to_vec();
        }
        let result = f.refresh().await;
        let removal = cleanup(&f).await;
        let before = raw_slots(&f).await;
        assert!(!before.is_empty());
        assert!(retire(&f, &removal).await.is_err());
        assert_eq!(raw_slots(&f).await, before);
        let action: brassclaw_auth::CredentialRefreshAction =
            serde_json::from_value(f.document().await).unwrap();
        if lost || malformed {
            assert!(matches!(
                action.outcome,
                brassclaw_auth::CredentialRefreshOutcome::Submitted
                    | brassclaw_auth::CredentialRefreshOutcome::Unknown(_)
            ));
        } else {
            assert!(result.unwrap().refreshed);
        }
        assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 1);
        f.finish().await;
    }
}

#[tokio::test]
async fn owned_native_refresh_uninstall_requires_scope_account_progress_and_open_phase() {
    let f = RefreshFixture::new(true, None).await;
    f.refresh().await.unwrap();
    let first = f
        .callback
        .f
        .installations
        .claim_removal(removal_request(&f))
        .await
        .unwrap();
    let before = raw_slots(&f).await;
    assert!(retire(&f, &first).await.is_err());
    let removal = cleanup(&f).await;
    let mut foreign = CredentialRefreshOriginal::from(&f.request);
    foreign.scope.resource.tenant_id = TenantId::new("other-tenant").unwrap();
    assert!(
        reopened(&f)
            .retire_native_refresh_for_uninstall(&removal, &foreign)
            .await
            .is_err()
    );
    let mut foreign = CredentialRefreshOriginal::from(&f.request);
    foreign.scope.resource.invocation_id = InvocationId::new();
    assert!(
        reopened(&f)
            .retire_native_refresh_for_uninstall(&removal, &foreign)
            .await
            .is_err()
    );
    let settled = f
        .callback
        .f
        .installations
        .advance_removal(
            removal.initiated_by().clone(),
            removal.removal_id(),
            removal.revision(),
            ExtensionRemovalProgress::AuthOriginalsSettled,
        )
        .await
        .unwrap();
    assert!(retire(&f, &settled).await.is_err());
    assert_eq!(raw_slots(&f).await, before);
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 1);
    f.finish().await;
}

#[tokio::test]
async fn owned_native_refresh_uninstall_rejects_forged_capsule_and_output_proof() {
    let f = RefreshFixture::new(true, None).await;
    f.refresh().await.unwrap();
    let removal = cleanup(&f).await;
    let before = raw_slots(&f).await;
    let saved = account_document(&f).await;
    let mut missing = saved.clone();
    missing
        .as_object_mut()
        .unwrap()
        .remove("auth_lifecycle_cleanup");
    let mut unconfirmed = saved.clone();
    unconfirmed["auth_lifecycle_cleanup"][0]["targets"][0]["confirmed"] = serde_json::Value::Null;
    let mut generation = saved.clone();
    generation["auth_lifecycle_cleanup"][0]["targets"][0]["expected"]["reference"] =
        serde_json::json!("not-the-issued-generation");
    let mut confirmation = saved.clone();
    confirmation["auth_lifecycle_cleanup"][0]["targets"][0]["confirmed"] =
        serde_json::json!("not-the-closed-generation");
    let mut source = saved.clone();
    source["auth_lifecycle_cleanup"][0]["captured_account_at"] =
        serde_json::json!("2001-01-01T00:00:00Z");
    for candidate in [missing, unconfirmed, generation, confirmation, source] {
        set_account(&f, &candidate).await;
        assert!(retire(&f, &removal).await.is_err());
        assert_eq!(raw_slots(&f).await, before);
    }
    set_account(&f, &saved).await;
    let saved = f.document().await;
    let mut tampered = saved.clone();
    tampered["native_refresh"]["response"]["reference"] =
        serde_json::json!("not-the-response-original");
    set_refresh(&f, &tampered).await;
    assert!(retire(&f, &removal).await.is_err());
    assert_eq!(raw_slots(&f).await, before);
    set_refresh(&f, &saved).await;
    retire(&f, &removal).await.unwrap();
    f.finish().await;
}

#[tokio::test]
async fn owned_native_refresh_uninstall_rolls_back_later_suppressed_private_closure() {
    let f = RefreshFixture::new(true, None).await;
    f.refresh().await.unwrap();
    let removal = cleanup(&f).await;
    let before = raw_slots(&f).await;
    let sql = f.callback.f.native.pool.get().await.unwrap();
    sql.batch_execute("CREATE FUNCTION suppress_fixture_refresh_retirement() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.name LIKE '%-response' THEN RETURN NULL; END IF; RETURN NEW; END $$; CREATE TRIGGER suppress_fixture_refresh_retirement BEFORE UPDATE ON brassclaw_secrets FOR EACH ROW EXECUTE FUNCTION suppress_fixture_refresh_retirement();").await.unwrap();
    assert!(retire(&f, &removal).await.is_err());
    assert_eq!(raw_slots(&f).await, before);
    sql.batch_execute("DROP TRIGGER suppress_fixture_refresh_retirement ON brassclaw_secrets")
        .await
        .unwrap();
    drop(sql);
    retire(&f, &removal).await.unwrap();
    f.finish().await;
}

#[tokio::test]
async fn owned_native_refresh_uninstall_lost_ack_recovers_without_touching_successor() {
    use secrecy::ExposeSecret;
    let f = RefreshFixture::new(true, None).await;
    let result = f.refresh().await.unwrap();
    let removal = cleanup(&f).await;
    let before = raw_slots(&f).await;
    let transport = AckCutTransport::start(
        f.callback.f.native.url.expose_secret(),
        vec![AckCutRule::next_commit(1)],
    )
    .await
    .unwrap();
    transport.pool.resize(1);
    let owner = PgAuthProductServices::new(
        transport.pool.clone(),
        f.callback.f.auth.secret_store.clone(),
    );
    transport.arm(1).unwrap();
    assert!(
        owner
            .retire_native_refresh_for_uninstall(
                &removal,
                &CredentialRefreshOriginal::from(&f.request)
            )
            .await
            .is_err()
    );
    assert_eq!(transport.cut_count(), 1);
    let after = raw_slots(&f).await;
    assert_closed(&before, &after);
    // Controlled projection replacement tests historical reconstruction. It
    // does not qualify public reinstall or reauthorization routes.
    let successor = SecretHandle::new("refresh-retirement-successor-access").unwrap();
    f.callback
        .f
        .auth
        .secret_store
        .put(
            f.initial.scope.resource.clone(),
            successor.clone(),
            "independent-successor-material".into(),
        )
        .await
        .unwrap();
    let reference = f
        .callback
        .f
        .auth
        .secret_store
        .record_reference(&f.initial.scope.resource, &successor)
        .await
        .unwrap()
        .unwrap();
    let mut current = account_document(&f).await;
    current["status"] = serde_json::json!(CredentialAccountStatus::Configured);
    current["access_secret"] = serde_json::json!(successor);
    current["refresh_secret"] = serde_json::Value::Null;
    current
        .as_object_mut()
        .unwrap()
        .remove("auth_lifecycle_cleanup");
    set_account(&f, &current).await;
    retire(&f, &removal).await.unwrap();
    assert_eq!(account_document(&f).await, current);
    assert_eq!(raw_slots(&f).await, after);
    assert_eq!(
        f.callback
            .f
            .auth
            .secret_store
            .record_reference(&f.initial.scope.resource, &successor)
            .await
            .unwrap(),
        Some(reference)
    );
    assert_original_with_current_projection(&f, &result).await;
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 1);
    transport.shutdown().await.unwrap();
    f.finish().await;
}

#[tokio::test]
async fn partly_retired_refresh_cannot_bypass_current_cleanup_evidence() {
    let f = RefreshFixture::new(true, None).await;
    f.refresh().await.unwrap();
    let removal = cleanup(&f).await;
    let input = raw_slots(&f).await.remove(0);
    let SecretCustodyState::Original { context } = input.state else {
        panic!("expected actual refresh input original");
    };
    f.callback
        .f
        .auth
        .secret_store
        .close_identity(
            input.scope,
            input.handle,
            brassclaw_secrets::SecretIdentityClosure::Original {
                reference: input.reference,
                context,
            },
        )
        .await
        .unwrap()
        .unwrap();
    let before = raw_slots(&f).await;
    let mut current = account_document(&f).await;
    current["status"] = serde_json::json!(CredentialAccountStatus::Configured);
    current
        .as_object_mut()
        .unwrap()
        .remove("auth_lifecycle_cleanup");
    set_account(&f, &current).await;
    assert!(retire(&f, &removal).await.is_err());
    assert_eq!(account_document(&f).await, current);
    assert_eq!(raw_slots(&f).await, before);
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 1);
    f.finish().await;
}

#[path = "pg_auth_native_retirement_page_tests.rs"]
mod pages;
