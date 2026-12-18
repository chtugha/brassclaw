//! Actual callback originals, tenant cleanup and conditional private retirement.
#![cfg(test)]
use super::*;
use brassclaw_auth::{SecretCleanupService, TenantSecretCleanupPageRequest};
use brassclaw_extensions::{ExtensionRemoval, ExtensionRemovalProgress};
use brassclaw_host_api::TenantId;
use brassclaw_secrets::{SecretCustodyMetadata, SecretCustodyState};

fn removal_request(c: &CallbackFixture) -> ExtensionRemovalRequest {
    let mut scope = c.f.request.scope.resource.clone();
    scope.user_id = UserId::new("another-authenticated-tenant-operator").unwrap();
    ExtensionRemovalRequest {
        scope,
        installation_id: c.f.installation.installation_id().clone(),
        generation: c.f.installation.generation().unwrap(),
    }
}
async fn cleanup(c: &CallbackFixture) -> ExtensionRemoval {
    let original =
        c.f.installations
            .claim_removal(removal_request(c))
            .await
            .unwrap();
    let page =
        c.f.auth
            .cleanup_tenant_uninstall_page(TenantSecretCleanupPageRequest {
                tenant_id: c.f.request.scope.resource.tenant_id.clone(),
                extension_id: c.f.installation.extension_id().clone(),
                after_account: None,
            })
            .await
            .unwrap();
    assert!(page.next_account.is_none());
    assert!(page.report.quarantined_accounts.is_empty());
    c.f.installations
        .advance_removal(
            original.initiated_by().clone(),
            original.removal_id(),
            original.revision(),
            ExtensionRemovalProgress::Accounts { next_account: None },
        )
        .await
        .unwrap()
}
fn reopened(c: &CallbackFixture) -> PgAuthProductServices {
    PgAuthProductServices::new(c.f.native.pool.clone(), c.f.auth.secret_store.clone())
}
async fn raw_slots(c: &CallbackFixture) -> Vec<SecretCustodyMetadata> {
    let mut result = Vec::new();
    for slot in [
        "input",
        "preparation",
        "request",
        "response",
        "publication",
        "preparation-read",
        "response-read",
    ] {
        let target = SecretHandle::new(format!(
            "native-oauth-callback-{}-{slot}",
            c.f.request.flow_id
        ))
        .unwrap();
        if let Some(value) =
            c.f.auth
                .secret_store
                .custody(&c.f.request.scope.resource, &target)
                .await
                .unwrap()
        {
            result.push(value);
        }
    }
    result
}
async fn account_document(c: &CallbackFixture) -> serde_json::Value {
    c.f.native
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT data FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2",
            &[
                &c.f.request.scope.resource.tenant_id.as_str(),
                &c.f.request
                    .update_account_snapshot
                    .as_ref()
                    .unwrap()
                    .id
                    .to_string(),
            ],
        )
        .await
        .unwrap()
        .get(0)
}
async fn set_account(c: &CallbackFixture, data: &serde_json::Value) {
    assert_eq!(
        c.f.native
            .pool
            .get()
            .await
            .unwrap()
            .execute(
                "UPDATE brassclaw_product_auth_accounts SET data=$3 WHERE tenant_id=$1 AND id=$2",
                &[
                    &c.f.request.scope.resource.tenant_id.as_str(),
                    &c.f.request
                        .update_account_snapshot
                        .as_ref()
                        .unwrap()
                        .id
                        .to_string(),
                    data
                ],
            )
            .await
            .unwrap(),
        1
    );
}
async fn retire(c: &CallbackFixture, removal: &ExtensionRemoval) -> Result<(), AuthProductError> {
    let doc = c.document().await;
    reopened(c)
        .retire_native_callback_for_uninstall(
            removal,
            &c.f.request.scope,
            &doc.native_callback
                .as_ref()
                .unwrap()
                .dispatched
                .original
                .reference(),
        )
        .await
}

#[tokio::test]
async fn owned_callback_uninstall_retires_all_raw_slots_and_retains_original_rebuild_readback() {
    let c = CallbackFixture::new_inner(false, false, false, false, true).await;
    let result = c.facade.handle_oauth_callback(c.request()).await.unwrap();
    let original = c
        .document()
        .await
        .native_callback
        .unwrap()
        .dispatched
        .original
        .reference();
    let removal = cleanup(&c).await;
    assert_ne!(
        removal.initiated_by().user_id,
        c.f.request.scope.resource.user_id
    );
    let before = raw_slots(&c).await;
    assert_eq!(before.len(), 7);
    c.facade
        .retire_native_callback_for_uninstall(&removal, &c.f.request.scope, &original)
        .await
        .unwrap();
    let after = raw_slots(&c).await;
    assert_eq!(after.len(), before.len());
    for (before, after) in before.iter().zip(&after) {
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
            _ => panic!("callback private slot did not close its exact generation"),
        }
        assert!(
            c.f.auth
                .secret_store
                .lease_once(&after.scope, &after.handle)
                .await
                .is_err()
        );
    }
    retire(&c, &removal).await.unwrap();
    assert_eq!(raw_slots(&c).await, after);
    let historical = reopened(&c)
        .recover_native_callback(&c.f.request.scope, &original)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(historical.flow.status, result.status);
    assert_eq!(
        historical.flow.credential_account_id,
        result.credential_account_id
    );
    let settled =
        c.f.installations
            .advance_removal(
                removal.initiated_by().clone(),
                removal.removal_id(),
                removal.revision(),
                ExtensionRemovalProgress::AuthOriginalsSettled,
            )
            .await
            .unwrap();
    retire(&c, &settled).await.unwrap();
    assert_eq!(raw_slots(&c).await, after);
    assert_eq!(c.issuer.calls.load(Ordering::SeqCst), 1);
    c.finish().await;
}

#[tokio::test]
async fn owned_callback_uninstall_requires_account_progress_exact_scope_and_open_auth_phase() {
    let c = CallbackFixture::new_inner(false, false, false, false, true).await;
    c.facade.handle_oauth_callback(c.request()).await.unwrap();
    let first =
        c.f.installations
            .claim_removal(removal_request(&c))
            .await
            .unwrap();
    let before = raw_slots(&c).await;
    assert!(retire(&c, &first).await.is_err());
    let removal = cleanup(&c).await;
    let reference = c
        .document()
        .await
        .native_callback
        .unwrap()
        .dispatched
        .original
        .reference();
    let mut foreign_scope = c.f.request.scope.clone();
    foreign_scope.resource.tenant_id = TenantId::new("other-tenant").unwrap();
    assert!(
        reopened(&c)
            .retire_native_callback_for_uninstall(&removal, &foreign_scope, &reference)
            .await
            .is_err()
    );
    let mut foreign_scope = c.f.request.scope.clone();
    foreign_scope.resource.invocation_id = InvocationId::new();
    assert!(
        reopened(&c)
            .retire_native_callback_for_uninstall(&removal, &foreign_scope, &reference)
            .await
            .is_err()
    );
    let settled =
        c.f.installations
            .advance_removal(
                removal.initiated_by().clone(),
                removal.removal_id(),
                removal.revision(),
                ExtensionRemovalProgress::AuthOriginalsSettled,
            )
            .await
            .unwrap();
    assert!(retire(&c, &settled).await.is_err());
    assert_eq!(raw_slots(&c).await, before);
    assert_eq!(c.issuer.calls.load(Ordering::SeqCst), 1);
    c.finish().await;
}

#[tokio::test]
async fn callback_uninstall_preserves_user_reusable_originals_and_unknown_issuer_results() {
    for (owned, lost, malformed) in [
        (false, false, false),
        (true, true, false),
        (true, false, true),
    ] {
        let c = CallbackFixture::new_inner(false, lost, malformed, false, owned).await;
        let result = c.facade.handle_oauth_callback(c.request()).await;
        assert_eq!(result.is_err(), lost || malformed);
        let removal = cleanup(&c).await;
        let before = raw_slots(&c).await;
        assert!(retire(&c, &removal).await.is_err());
        assert_eq!(raw_slots(&c).await, before);
        let original = c
            .document()
            .await
            .native_callback
            .unwrap()
            .dispatched
            .original
            .reference();
        let historical = reopened(&c)
            .recover_native_callback(&c.f.request.scope, &original)
            .await
            .unwrap()
            .unwrap();
        if let Ok(result) = result {
            assert_eq!(historical.flow.status, result.status);
        }
        if lost || malformed {
            assert!(matches!(
                historical.action.outcome,
                brassclaw_auth::OAuthCallbackOutcome::Submitted
                    | brassclaw_auth::OAuthCallbackOutcome::Unknown(_)
            ));
        }
        assert_eq!(c.issuer.calls.load(Ordering::SeqCst), 1);
        c.finish().await;
    }
}

#[tokio::test]
async fn owned_callback_uninstall_rejects_missing_forged_and_unconfirmed_output_closures() {
    let c = CallbackFixture::new_inner(false, false, false, false, true).await;
    c.facade.handle_oauth_callback(c.request()).await.unwrap();
    let removal = cleanup(&c).await;
    let before = raw_slots(&c).await;
    let saved = account_document(&c).await;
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
        set_account(&c, &candidate).await;
        assert!(retire(&c, &removal).await.is_err());
        assert_eq!(raw_slots(&c).await, before);
    }
    set_account(&c, &saved).await;
    retire(&c, &removal).await.unwrap();
    c.finish().await;
}

#[tokio::test]
async fn owned_callback_uninstall_authenticates_the_encrypted_capsule_before_any_closure() {
    let c = CallbackFixture::new_inner(false, false, false, false, true).await;
    c.facade.handle_oauth_callback(c.request()).await.unwrap();
    let removal = cleanup(&c).await;
    let before = raw_slots(&c).await;
    let sql = c.f.native.pool.get().await.unwrap();
    let saved: serde_json::Value = sql
        .query_one(
            "SELECT data FROM brassclaw_product_auth_flows WHERE tenant_id=$1 AND id=$2",
            &[
                &c.f.request.scope.resource.tenant_id.as_str(),
                &c.f.request.flow_id.to_string(),
            ],
        )
        .await
        .unwrap()
        .get(0);
    let mut tampered = saved.clone();
    tampered["native_callback"]["response"]["reference"] =
        serde_json::json!("not-the-response-original");
    sql.execute(
        "UPDATE brassclaw_product_auth_flows SET data=$3 WHERE tenant_id=$1 AND id=$2",
        &[
            &c.f.request.scope.resource.tenant_id.as_str(),
            &c.f.request.flow_id.to_string(),
            &tampered,
        ],
    )
    .await
    .unwrap();
    assert!(retire(&c, &removal).await.is_err());
    assert_eq!(raw_slots(&c).await, before);
    sql.execute(
        "UPDATE brassclaw_product_auth_flows SET data=$3 WHERE tenant_id=$1 AND id=$2",
        &[
            &c.f.request.scope.resource.tenant_id.as_str(),
            &c.f.request.flow_id.to_string(),
            &saved,
        ],
    )
    .await
    .unwrap();
    retire(&c, &removal).await.unwrap();
    c.finish().await;
}

#[tokio::test]
async fn owned_callback_uninstall_rolls_back_all_slots_if_a_later_closure_is_suppressed() {
    let c = CallbackFixture::new_inner(false, false, false, false, true).await;
    c.facade.handle_oauth_callback(c.request()).await.unwrap();
    let removal = cleanup(&c).await;
    let before = raw_slots(&c).await;
    let sql = c.f.native.pool.get().await.unwrap();
    // input/preparation/request close first; withholding response must roll all
    // of them back, not leave a partial private-retirement acknowledgement.
    sql.batch_execute("CREATE FUNCTION suppress_fixture_callback_retirement() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.name LIKE '%-response' THEN RETURN NULL; END IF; RETURN NEW; END $$;
        CREATE TRIGGER suppress_fixture_callback_retirement BEFORE UPDATE ON brassclaw_secrets FOR EACH ROW EXECUTE FUNCTION suppress_fixture_callback_retirement();").await.unwrap();
    assert!(retire(&c, &removal).await.is_err());
    assert_eq!(raw_slots(&c).await, before);
    sql.batch_execute("DROP TRIGGER suppress_fixture_callback_retirement ON brassclaw_secrets")
        .await
        .unwrap();
    retire(&c, &removal).await.unwrap();
    c.finish().await;
}

#[tokio::test]
async fn owned_callback_uninstall_lost_commit_ack_recovers_exact_retired_original_without_post() {
    use secrecy::ExposeSecret;
    let c = CallbackFixture::new_inner(false, false, false, false, true).await;
    c.facade.handle_oauth_callback(c.request()).await.unwrap();
    let removal = cleanup(&c).await;
    let before = raw_slots(&c).await;
    let transport = AckCutTransport::start(
        c.f.native.url.expose_secret(),
        vec![AckCutRule::next_commit(1)],
    )
    .await
    .unwrap();
    let owner = PgAuthProductServices::new(transport.pool.clone(), c.f.auth.secret_store.clone());
    let reference = c
        .document()
        .await
        .native_callback
        .unwrap()
        .dispatched
        .original
        .reference();
    transport.arm(1).unwrap();
    assert!(
        owner
            .retire_native_callback_for_uninstall(&removal, &c.f.request.scope, &reference)
            .await
            .is_err()
    );
    assert_eq!(transport.cut_count(), 1);
    let after = raw_slots(&c).await;
    assert_ne!(after, before);
    assert_eq!(
        after
            .iter()
            .filter(|s| matches!(s.state, SecretCustodyState::RetiredOriginal { .. }))
            .count(),
        5
    );
    retire(&c, &removal).await.unwrap();
    assert_eq!(raw_slots(&c).await, after);
    assert_eq!(c.issuer.calls.load(Ordering::SeqCst), 1);
    transport.shutdown().await.unwrap();
    c.finish().await;
}

async fn replace_current_projection(c: &CallbackFixture) -> SecretHandle {
    let handle = SecretHandle::new("callback-retirement-successor-access").unwrap();
    c.f.auth
        .secret_store
        .put(
            c.f.request.scope.resource.clone(),
            handle.clone(),
            "independent-successor-material".into(),
        )
        .await
        .unwrap();
    let mut account = account_document(c).await;
    account["status"] = serde_json::json!(CredentialAccountStatus::Configured);
    account["access_secret"] = serde_json::json!(handle);
    account["refresh_secret"] = serde_json::Value::Null;
    account
        .as_object_mut()
        .unwrap()
        .remove("auth_lifecycle_cleanup");
    set_account(c, &account).await;
    handle
}

#[tokio::test]
async fn retired_callback_uninstall_rebuild_ignores_replaced_current_account_projection() {
    let c = CallbackFixture::new_inner(false, false, false, false, true).await;
    c.facade.handle_oauth_callback(c.request()).await.unwrap();
    let removal = cleanup(&c).await;
    retire(&c, &removal).await.unwrap();
    let closed = raw_slots(&c).await;
    let successor = replace_current_projection(&c).await;
    let current = account_document(&c).await;
    let secret =
        c.f.auth
            .secret_store
            .record_reference(&c.f.request.scope.resource, &successor)
            .await
            .unwrap()
            .unwrap();
    // The restarted owner must reconstruct the already closed original rather
    // than requiring the old account receipt or touching the successor value.
    retire(&c, &removal).await.unwrap();
    assert_eq!(account_document(&c).await, current);
    assert_eq!(raw_slots(&c).await, closed);
    assert_eq!(
        c.f.auth
            .secret_store
            .record_reference(&c.f.request.scope.resource, &successor)
            .await
            .unwrap(),
        Some(secret)
    );
    assert_eq!(c.issuer.calls.load(Ordering::SeqCst), 1);
    c.finish().await;
}

#[tokio::test]
async fn partly_retired_callback_cannot_bypass_current_account_cleanup_evidence() {
    let c = CallbackFixture::new_inner(false, false, false, false, true).await;
    c.facade.handle_oauth_callback(c.request()).await.unwrap();
    let removal = cleanup(&c).await;
    let input = raw_slots(&c).await.remove(0);
    let SecretCustodyState::Original { context } = input.state else {
        panic!("expected the actual callback input original");
    };
    c.f.auth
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
    let before = raw_slots(&c).await;
    replace_current_projection(&c).await;
    let current = account_document(&c).await;
    assert!(retire(&c, &removal).await.is_err());
    assert_eq!(account_document(&c).await, current);
    assert_eq!(raw_slots(&c).await, before);
    assert_eq!(c.issuer.calls.load(Ordering::SeqCst), 1);
    c.finish().await;
}
