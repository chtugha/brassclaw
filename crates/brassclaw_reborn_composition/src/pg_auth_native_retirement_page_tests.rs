//! Real tenant removal checkpoints and existing native callback/refresh owners.
#![cfg(test)]
use super::*;
use brassclaw_extensions::{ExtensionInstallationStore, ExtensionRemovalAuthCheckpoint};

fn phase(removal: &ExtensionRemoval) -> String {
    serde_json::from_str::<serde_json::Value>(removal.auth_checkpoint().unwrap().cursor().unwrap())
        .unwrap()["phase"]
        .as_str()
        .unwrap()
        .into()
}
async fn callback_input(f: &RefreshFixture) -> SecretCustodyMetadata {
    f.callback
        .f
        .auth
        .secret_store
        .custody(
            &f.callback.f.request.scope.resource,
            &SecretHandle::new(format!(
                "native-oauth-callback-{}-input",
                f.callback.f.request.flow_id
            ))
            .unwrap(),
        )
        .await
        .unwrap()
        .unwrap()
}
fn is_closed(value: &SecretCustodyMetadata) -> bool {
    matches!(value.state, SecretCustodyState::RetiredOriginal { .. })
}
async fn actual_removal(f: &RefreshFixture) -> ExtensionRemoval {
    f.callback
        .f
        .installations
        .removal_for_installation(&f.callback.f.installation)
        .await
        .unwrap()
        .unwrap()
}
async fn set_checkpoint(
    f: &RefreshFixture,
    removal: &ExtensionRemoval,
    checkpoint: ExtensionRemovalAuthCheckpoint,
) -> ExtensionRemoval {
    f.callback
        .f
        .installations
        .checkpoint_removal_auth(
            removal.initiated_by().clone(),
            removal.removal_id(),
            removal.revision(),
            checkpoint,
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn known_native_pages_retire_callback_but_require_general_inventory_before_settlement() {
    let f = RefreshFixture::new(true, None).await;
    let removal = cleanup(&f).await;
    let before = callback_input(&f).await;
    let account = account_document(&f).await;
    let callbacks = f
        .facade
        .retire_known_native_originals_page(&removal)
        .await
        .unwrap();
    assert_eq!(phase(&callbacks), "callbacks");
    assert_eq!(callback_input(&f).await, before);
    let pending = f
        .facade
        .retire_known_native_originals_page(&callbacks)
        .await
        .unwrap();
    assert_eq!(phase(&pending), "inventory_required");
    assert!(pending.auth_checkpoint().unwrap().quarantine().is_empty());
    assert!(pending.auth_checkpoint().unwrap().has_unsettled_inventory());
    assert!(!pending.auth_originals_complete());
    let closed = callback_input(&f).await;
    assert!(is_closed(&closed));
    assert!(
        matches!(&closed.state, SecretCustodyState::RetiredOriginal { original_reference, .. }
        if original_reference == &before.reference)
    );
    assert_eq!(account_document(&f).await, account);
    assert!(
        f.facade
            .retire_known_native_originals_page(&pending)
            .await
            .is_err()
    );
    assert!(
        f.callback
            .f
            .installations
            .advance_removal(
                pending.initiated_by().clone(),
                pending.removal_id(),
                pending.revision(),
                ExtensionRemovalProgress::AuthOriginalsSettled,
            )
            .await
            .is_err()
    );
    assert_eq!(actual_removal(&f).await, pending);
    assert_eq!(f.callback.issuer.calls.load(Ordering::SeqCst), 1);
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 0);
    f.finish().await;
}

#[tokio::test]
async fn known_native_pages_close_current_refresh_before_quarantining_older_callback_outputs() {
    let f = RefreshFixture::new(true, None).await;
    assert!(f.refresh().await.unwrap().refreshed);
    let removal = cleanup(&f).await;
    let old_callback = callback_input(&f).await;
    let before = raw_slots(&f).await;
    let callbacks = f
        .facade
        .retire_known_native_originals_page(&removal)
        .await
        .unwrap();
    assert_eq!(phase(&callbacks), "callbacks");
    let closed = raw_slots(&f).await;
    assert_eq!(closed.len(), before.len());
    for (old, actual) in before.iter().zip(&closed) {
        assert_eq!(old.handle, actual.handle);
        assert!(matches!(
            &actual.state,
            SecretCustodyState::RetiredOriginal { .. } | SecretCustodyState::RetiredRetained { .. }
        ));
    }
    let blocked = f
        .facade
        .retire_known_native_originals_page(&callbacks)
        .await
        .unwrap();
    assert_eq!(phase(&blocked), "callbacks");
    assert_eq!(blocked.auth_checkpoint().unwrap().quarantine().len(), 1);
    assert!(!blocked.auth_originals_complete());
    assert_eq!(callback_input(&f).await, old_callback);
    let repeated = f
        .facade
        .retire_known_native_originals_page(&blocked)
        .await
        .unwrap();
    assert_eq!(repeated.auth_checkpoint(), blocked.auth_checkpoint());
    assert_eq!(raw_slots(&f).await, closed);
    assert_eq!(callback_input(&f).await, old_callback);
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 1);
    f.finish().await;
}

#[tokio::test]
async fn known_native_pages_refuse_stale_foreign_cursor_and_mismatched_physical_flow_scope() {
    let f = RefreshFixture::new(true, None).await;
    let initial = cleanup(&f).await;
    let callbacks = f
        .facade
        .retire_known_native_originals_page(&initial)
        .await
        .unwrap();
    let before = callback_input(&f).await;
    assert!(
        f.facade
            .retire_known_native_originals_page(&initial)
            .await
            .is_err()
    );
    let saved = callbacks.auth_checkpoint().unwrap().clone();
    let mut current = callbacks;
    for changed in ["foreign_format", "foreign_removal"] {
        let mut cursor: serde_json::Value = serde_json::from_str(saved.cursor().unwrap()).unwrap();
        if changed == "foreign_format" {
            cursor["format"] = serde_json::json!("other-auth-owner/1");
        } else {
            cursor["binding"]["removal"] = serde_json::json!(uuid::Uuid::new_v4());
        }
        current = set_checkpoint(
            &f,
            &current,
            ExtensionRemovalAuthCheckpoint::new(
                Some(serde_json::to_string(&cursor).unwrap()),
                vec![],
            )
            .unwrap(),
        )
        .await;
        assert!(
            f.facade
                .retire_known_native_originals_page(&current)
                .await
                .is_err()
        );
        assert_eq!(actual_removal(&f).await, current);
        assert_eq!(callback_input(&f).await, before);
    }
    current = set_checkpoint(&f, &current, saved).await;
    let tenant = f.callback.f.request.scope.resource.tenant_id.as_str();
    let id = f.callback.f.request.flow_id.to_string();
    f.callback.f.native.pool.get().await.unwrap().execute(
        "UPDATE brassclaw_product_auth_flows SET user_id='foreign-physical-user' WHERE tenant_id=$1 AND id=$2",
        &[&tenant, &id],
    ).await.unwrap();
    let blocked = f
        .facade
        .retire_known_native_originals_page(&current)
        .await
        .unwrap();
    assert_eq!(phase(&blocked), "callbacks");
    assert_eq!(blocked.auth_checkpoint().unwrap().quarantine().len(), 1);
    assert_eq!(callback_input(&f).await, before);
    f.callback
        .f
        .native
        .pool
        .get()
        .await
        .unwrap()
        .execute(
            "UPDATE brassclaw_product_auth_flows SET user_id=$3 WHERE tenant_id=$1 AND id=$2",
            &[
                &tenant,
                &id,
                &f.callback.f.request.scope.resource.user_id.as_str(),
            ],
        )
        .await
        .unwrap();
    let pending = f
        .facade
        .retire_known_native_originals_page(&blocked)
        .await
        .unwrap();
    assert_eq!(phase(&pending), "inventory_required");
    assert!(pending.auth_checkpoint().unwrap().quarantine().is_empty());
    assert!(is_closed(&callback_input(&f).await));
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 0);
    f.finish().await;
}

#[tokio::test]
async fn known_native_page_lost_private_commit_ack_is_quarantined_then_reconciled_without_replay() {
    let f = RefreshFixture::new(true, None).await;
    assert!(f.refresh().await.unwrap().refreshed);
    let removal = cleanup(&f).await;
    let transport = AckCutTransport::start(
        secrecy::ExposeSecret::expose_secret(&f.callback.f.native.url),
        vec![AckCutRule::next_commit(1)],
    )
    .await
    .unwrap();
    // One checkout proves the enumeration connection is released before both
    // the existing original owner and the retained checkpoint writer run.
    transport.pool.resize(1);
    let owner = PgAuthProductServices::new(
        transport.pool.clone(),
        f.callback.f.auth.secret_store.clone(),
    );
    transport.arm(1).unwrap();
    let blocked = owner
        .retire_known_native_originals_page(&removal)
        .await
        .unwrap();
    assert_eq!(transport.cut_count(), 1);
    assert_eq!(phase(&blocked), "refreshes");
    assert_eq!(blocked.auth_checkpoint().unwrap().quarantine().len(), 1);
    let closed = raw_slots(&f).await;
    assert!(closed.iter().all(|s| matches!(
        &s.state,
        SecretCustodyState::RetiredOriginal { .. } | SecretCustodyState::RetiredRetained { .. }
    )));
    let recovered = f
        .facade
        .retire_known_native_originals_page(&blocked)
        .await
        .unwrap();
    assert_eq!(phase(&recovered), "callbacks");
    assert!(recovered.auth_checkpoint().unwrap().quarantine().is_empty());
    assert_eq!(raw_slots(&f).await, closed);
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 1);
    transport.shutdown().await.unwrap();
    f.finish().await;
}

#[tokio::test]
async fn known_native_page_failed_checkpoint_keeps_closed_originals_and_retries_metadata_only() {
    let f = RefreshFixture::new(true, None).await;
    let initial = cleanup(&f).await;
    let callbacks = f
        .facade
        .retire_known_native_originals_page(&initial)
        .await
        .unwrap();
    f.callback.f.native.pool.get().await.unwrap().batch_execute(
        "CREATE FUNCTION suppress_native_retirement_checkpoint() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NULL; END $$;
         CREATE TRIGGER suppress_native_retirement_checkpoint BEFORE UPDATE ON brassclaw_extension_removals FOR EACH ROW EXECUTE FUNCTION suppress_native_retirement_checkpoint();",
    ).await.unwrap();
    assert!(
        f.facade
            .retire_known_native_originals_page(&callbacks)
            .await
            .is_err()
    );
    let closed = callback_input(&f).await;
    assert!(is_closed(&closed));
    assert_eq!(actual_removal(&f).await, callbacks);
    f.callback
        .f
        .native
        .pool
        .get()
        .await
        .unwrap()
        .batch_execute(
            "DROP TRIGGER suppress_native_retirement_checkpoint ON brassclaw_extension_removals",
        )
        .await
        .unwrap();
    let pending = f
        .facade
        .retire_known_native_originals_page(&callbacks)
        .await
        .unwrap();
    assert_eq!(phase(&pending), "inventory_required");
    assert_eq!(callback_input(&f).await, closed);
    assert_eq!(f.callback.issuer.calls.load(Ordering::SeqCst), 1);
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 0);
    f.finish().await;
}

#[tokio::test]
async fn known_native_pages_bound_legacy_row_progress_without_approving_their_material() {
    let f = RefreshFixture::new(true, None).await;
    let client = f.callback.f.native.pool.get().await.unwrap();
    let tenant = f.callback.f.request.scope.resource.tenant_id.as_str();
    let id = f.callback.f.request.flow_id.to_string();
    let mut legacy: serde_json::Value = client
        .query_one(
            "SELECT data FROM brassclaw_product_auth_flows WHERE tenant_id=$1 AND id=$2",
            &[&tenant, &id],
        )
        .await
        .unwrap()
        .get(0);
    // Historical metadata-only rows deliberately carry no native publication
    // or private-origin qualification. The later inventory phase remains due.
    legacy.as_object_mut().unwrap().remove("native_callback");
    legacy.as_object_mut().unwrap().remove("auth_custody");
    for n in 1..=21_u128 {
        let legacy_id = uuid::Uuid::from_u128(n).to_string();
        assert!(legacy_id < id);
        legacy["id"] = serde_json::json!(legacy_id);
        client.execute("INSERT INTO brassclaw_product_auth_flows (tenant_id,id,user_id,data) VALUES($1,$2,$3,$4)",
            &[&tenant, &legacy_id, &f.callback.f.request.scope.resource.user_id.as_str(), &legacy],
        ).await.unwrap();
    }
    drop(client);
    let removal = cleanup(&f).await;
    let before = callback_input(&f).await;
    let callbacks = f
        .facade
        .retire_known_native_originals_page(&removal)
        .await
        .unwrap();
    let next = f
        .facade
        .retire_known_native_originals_page(&callbacks)
        .await
        .unwrap();
    assert_eq!(phase(&next), "callbacks");
    let cursor: serde_json::Value =
        serde_json::from_str(next.auth_checkpoint().unwrap().cursor().unwrap()).unwrap();
    assert_eq!(cursor["after"]["id"], uuid::Uuid::from_u128(20).to_string());
    assert_eq!(callback_input(&f).await, before);
    let pending = f
        .facade
        .retire_known_native_originals_page(&next)
        .await
        .unwrap();
    assert_eq!(phase(&pending), "inventory_required");
    assert!(pending.auth_checkpoint().unwrap().has_unsettled_inventory());
    assert!(!pending.auth_originals_complete());
    assert!(is_closed(&callback_input(&f).await));
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 0);
    f.finish().await;
}

#[tokio::test]
async fn known_native_pages_quarantine_oversized_documents_and_keep_prior_ineligible_rows() {
    let f = RefreshFixture::new(true, None).await;
    let initial = cleanup(&f).await;
    let callbacks = f
        .facade
        .retire_known_native_originals_page(&initial)
        .await
        .unwrap();
    let tenant = f.callback.f.request.scope.resource.tenant_id.as_str();
    let id = f.callback.f.request.flow_id.to_string();
    let client = f.callback.f.native.pool.get().await.unwrap();
    let original: serde_json::Value = client
        .query_one(
            "SELECT data FROM brassclaw_product_auth_flows WHERE tenant_id=$1 AND id=$2",
            &[&tenant, &id],
        )
        .await
        .unwrap()
        .get(0);
    let mut oversized = original.clone();
    oversized["historical_extra"] = serde_json::json!("x".repeat(300_000));
    client
        .execute(
            "UPDATE brassclaw_product_auth_flows SET data=$3 WHERE tenant_id=$1 AND id=$2",
            &[&tenant, &id, &oversized],
        )
        .await
        .unwrap();
    drop(client);
    let before = callback_input(&f).await;
    let blocked = f
        .facade
        .retire_known_native_originals_page(&callbacks)
        .await
        .unwrap();
    assert_eq!(
        blocked.auth_checkpoint().unwrap().cursor(),
        callbacks.auth_checkpoint().unwrap().cursor()
    );
    let quarantines = blocked.auth_checkpoint().unwrap().quarantine();
    assert_eq!(quarantines.len(), 1);
    assert_eq!(quarantines[0].opaque_reference().len(), 64);
    assert_eq!(callback_input(&f).await, before);
    let mut legacy = original.clone();
    legacy.as_object_mut().unwrap().remove("native_callback");
    legacy.as_object_mut().unwrap().remove("auth_custody");
    f.callback
        .f
        .native
        .pool
        .get()
        .await
        .unwrap()
        .execute(
            "UPDATE brassclaw_product_auth_flows SET data=$3 WHERE tenant_id=$1 AND id=$2",
            &[&tenant, &id, &legacy],
        )
        .await
        .unwrap();
    let still_blocked = f
        .facade
        .retire_known_native_originals_page(&blocked)
        .await
        .unwrap();
    assert_eq!(still_blocked.auth_checkpoint(), blocked.auth_checkpoint());
    assert_eq!(callback_input(&f).await, before);
    f.callback
        .f
        .native
        .pool
        .get()
        .await
        .unwrap()
        .execute(
            "UPDATE brassclaw_product_auth_flows SET data=$3 WHERE tenant_id=$1 AND id=$2",
            &[&tenant, &id, &original],
        )
        .await
        .unwrap();
    let pending = f
        .facade
        .retire_known_native_originals_page(&still_blocked)
        .await
        .unwrap();
    assert_eq!(phase(&pending), "inventory_required");
    assert!(pending.auth_checkpoint().unwrap().quarantine().is_empty());
    assert!(pending.auth_checkpoint().unwrap().has_unsettled_inventory());
    assert!(is_closed(&callback_input(&f).await));
    assert_eq!(f.callback.issuer.calls.load(Ordering::SeqCst), 1);
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 0);
    f.finish().await;
}
