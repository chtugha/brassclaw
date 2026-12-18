//! Bounded Manual retirement through the actual existing native Auth owner.
#![cfg(test)]
use super::*;
use brassclaw_extensions::{
    ExtensionRemovalAuthCheckpoint, ExtensionRemovalAuthProblem, ExtensionRemovalAuthQuarantine,
};

fn facade(f: &Fixture) -> crate::auth::RebornProductAuthServices {
    crate::auth::RebornProductAuthServicePorts::from_shared_with_provider(
        f.auth.clone(),
        Arc::new(crate::product_auth_durable::UnavailableAuthProviderClient),
    )
    .into_services(Arc::new(Continuations::default()))
    .with_native_auth_owner(f.auth.clone())
    .unwrap()
}
fn cursor(removal: &ExtensionRemoval) -> serde_json::Value {
    serde_json::from_str(removal.auth_checkpoint().unwrap().cursor().unwrap()).unwrap()
}
async fn manuals(f: &Fixture, mut removal: ExtensionRemoval) -> ExtensionRemoval {
    for _ in 0..8 {
        removal = facade(f)
            .retire_known_private_originals_page(&removal)
            .await
            .unwrap();
        if cursor(&removal)["phase"] == "manuals" {
            assert_eq!(
                cursor(&removal)["format"],
                "known-private-auth-retirement-page/2"
            );
            return removal;
        }
    }
    panic!("bounded native fixture must reach Manual phase");
}
// These existing Manual fixtures contain no DCR originals, but must traverse
// the real bounded pages, including the fixture with21rows. A resumed /1
// Manual phase first retains its old terminal; only then may /2 visit DCR rows.
async fn finish_empty_dcr_phase(f: &Fixture, mut removal: ExtensionRemoval) -> ExtensionRemoval {
    assert!(
        cursor(&removal)["phase"] == "dcrs"
            || (cursor(&removal)["format"] == "known-private-auth-retirement-page/1"
                && cursor(&removal)["phase"] == "inventory_required")
    );
    assert!(removal.auth_checkpoint().unwrap().quarantine().is_empty());
    for _ in 0..8 {
        removal = facade(f)
            .retire_known_private_originals_page(&removal)
            .await
            .unwrap();
        assert!(removal.auth_checkpoint().unwrap().quarantine().is_empty());
        if cursor(&removal)["phase"] == "inventory_required" {
            assert_eq!(
                cursor(&removal)["format"],
                "known-private-auth-retirement-page/2"
            );
            return removal;
        }
        assert_eq!(cursor(&removal)["phase"], "dcrs");
    }
    panic!("bounded Manual fixture must finish its empty DCR phase");
}
async fn actual(f: &Fixture) -> ExtensionRemoval {
    f.installations
        .removal_for_installation(&f.installation)
        .await
        .unwrap()
        .unwrap()
}
fn retired(metadata: &brassclaw_secrets::SecretCustodyMetadata) -> bool {
    matches!(metadata.state, SecretCustodyState::RetiredOriginal { .. })
}

#[tokio::test]
async fn known_private_pages_retire_manual_originals_without_confirming_general_settlement() {
    let f = completed(CredentialOwnership::ExtensionOwned).await;
    let original = f.original_metadata().await.unwrap();
    let removal = cleanup(&f).await;
    let pending = manuals(&f, removal).await;
    assert_eq!(f.original_metadata().await, Some(original.clone()));
    assert!(
        facade(&f)
            .retire_known_native_originals_page(&pending)
            .await
            .is_err()
    );
    let done = facade(&f)
        .retire_known_private_originals_page(&pending)
        .await
        .unwrap();
    let done = finish_empty_dcr_phase(&f, done).await;
    assert_eq!(cursor(&done)["phase"], "inventory_required");
    assert!(done.auth_checkpoint().unwrap().quarantine().is_empty());
    assert!(done.auth_checkpoint().unwrap().has_unsettled_inventory());
    let closed = f.original_metadata().await.unwrap();
    assert!(retired(&closed));
    assert!(
        matches!(&closed.state, SecretCustodyState::RetiredOriginal { original_reference, .. } if original_reference == &original.reference)
    );
    assert_eq!(actual(&f).await, done);
    assert!(
        facade(&f)
            .retire_known_private_originals_page(&done)
            .await
            .is_err()
    );
    assert!(
        f.installations
            .advance_removal(
                done.initiated_by().clone(),
                done.removal_id(),
                done.revision(),
                ExtensionRemovalProgress::AuthOriginalsSettled
            )
            .await
            .is_err()
    );
    assert!(f.submit("controlled-manual-uninstall-value").await.is_err());
    assert_eq!(f.original_metadata().await, Some(closed));
}

#[tokio::test]
async fn known_private_pages_adopt_only_unblocked_completed_native_cursor() {
    let f = completed(CredentialOwnership::ExtensionOwned).await;
    let original = f.original_metadata().await.unwrap();
    let removal = cleanup(&f).await;
    let callbacks = facade(&f)
        .retire_known_native_originals_page(&removal)
        .await
        .unwrap();
    assert_eq!(cursor(&callbacks)["phase"], "callbacks");
    assert!(
        facade(&f)
            .retire_known_private_originals_page(&callbacks)
            .await
            .is_err()
    );
    assert_eq!(actual(&f).await, callbacks);
    let native_done = facade(&f)
        .retire_known_native_originals_page(&callbacks)
        .await
        .unwrap();
    assert_eq!(
        cursor(&native_done)["format"],
        "native-auth-retirement-page/1"
    );
    assert_eq!(cursor(&native_done)["phase"], "inventory_required");
    assert_eq!(f.original_metadata().await, Some(original));
    let blocked = f
        .installations
        .checkpoint_removal_auth(
            native_done.initiated_by().clone(),
            native_done.removal_id(),
            native_done.revision(),
            ExtensionRemovalAuthCheckpoint::new(
                native_done
                    .auth_checkpoint()
                    .unwrap()
                    .cursor()
                    .map(str::to_owned),
                vec![
                    ExtensionRemovalAuthQuarantine::new(
                        "a".repeat(64),
                        ExtensionRemovalAuthProblem::IdentityConflict,
                    )
                    .unwrap(),
                ],
            )
            .unwrap(),
        )
        .await
        .unwrap();
    assert!(
        facade(&f)
            .retire_known_private_originals_page(&blocked)
            .await
            .is_err()
    );
    assert_eq!(actual(&f).await, blocked);
    // Controlled fixture restores the actual original unblocked checkpoint;
    // the production reader never erases a foreign/quarantined cursor.
    let restored = f
        .installations
        .checkpoint_removal_auth(
            blocked.initiated_by().clone(),
            blocked.removal_id(),
            blocked.revision(),
            native_done.auth_checkpoint().unwrap().clone(),
        )
        .await
        .unwrap();
    let done = facade(&f)
        .retire_known_private_originals_page(&restored)
        .await
        .unwrap();
    assert_eq!(
        cursor(&done)["format"],
        "known-private-auth-retirement-page/2"
    );
    let done = finish_empty_dcr_phase(&f, done).await;
    assert_eq!(cursor(&done)["phase"], "inventory_required");
    assert!(retired(&f.original_metadata().await.unwrap()));
    assert!(!done.auth_originals_complete());
}

#[tokio::test]
async fn known_private_pages_preserve_authenticated_shared_and_reusable_manual_sources() {
    for ownership in [
        CredentialOwnership::SharedAdminManaged,
        CredentialOwnership::UserReusable,
    ] {
        let f = completed(ownership).await;
        let original = f.original_metadata().await.unwrap();
        let removal = cleanup(&f).await;
        let pending = manuals(&f, removal).await;
        let done = facade(&f)
            .retire_known_private_originals_page(&pending)
            .await
            .unwrap();
        let done = finish_empty_dcr_phase(&f, done).await;
        assert_eq!(cursor(&done)["phase"], "inventory_required");
        assert!(done.auth_checkpoint().unwrap().quarantine().is_empty());
        assert_eq!(f.original_metadata().await, Some(original));
        assert!(f.submit("controlled-manual-uninstall-value").await.is_ok());
        assert!(!done.auth_originals_complete());
    }
}

#[tokio::test]
async fn known_private_manual_page_quarantines_lost_commit_ack_then_reconciles_exact_original() {
    use brassclaw_pg::test_support::{AckCutRule, AckCutTransport};
    use secrecy::ExposeSecret;
    let f = completed(CredentialOwnership::ExtensionOwned).await;
    let removal = cleanup(&f).await;
    let pending = manuals(&f, removal).await;
    let transport = AckCutTransport::start(
        f.native.url.expose_secret(),
        vec![AckCutRule::next_commit(1)],
    )
    .await
    .unwrap();
    transport.pool.resize(1);
    let owner = PgAuthProductServices::new(transport.pool.clone(), f.auth.secret_store.clone());
    transport.arm(1).unwrap();
    let quarantined = owner
        .retire_known_private_originals_page(&pending)
        .await
        .unwrap();
    assert_eq!(transport.cut_count(), 1);
    assert_eq!(cursor(&quarantined)["phase"], "manuals");
    assert_eq!(quarantined.auth_checkpoint().unwrap().quarantine().len(), 1);
    let closed = f.original_metadata().await.unwrap();
    assert!(retired(&closed));
    let done = facade(&f)
        .retire_known_private_originals_page(&quarantined)
        .await
        .unwrap();
    let done = finish_empty_dcr_phase(&f, done).await;
    assert_eq!(cursor(&done)["phase"], "inventory_required");
    assert!(done.auth_checkpoint().unwrap().quarantine().is_empty());
    assert_eq!(f.original_metadata().await, Some(closed));
    assert!(!done.auth_originals_complete());
    transport.shutdown().await.unwrap();
}

#[tokio::test]
async fn known_private_manual_page_failed_checkpoint_keeps_closed_source_for_metadata_retry() {
    let f = completed(CredentialOwnership::ExtensionOwned).await;
    let removal = cleanup(&f).await;
    let pending = manuals(&f, removal).await;
    f.native.pool.get().await.unwrap().batch_execute("CREATE FUNCTION suppress_fixture_manual_page_checkpoint() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NULL; END $$;
        CREATE TRIGGER suppress_fixture_manual_page_checkpoint BEFORE UPDATE ON brassclaw_extension_removals FOR EACH ROW EXECUTE FUNCTION suppress_fixture_manual_page_checkpoint();").await.unwrap();
    assert!(
        facade(&f)
            .retire_known_private_originals_page(&pending)
            .await
            .is_err()
    );
    let closed = f.original_metadata().await.unwrap();
    assert!(retired(&closed));
    assert_eq!(actual(&f).await, pending);
    f.native.pool.get().await.unwrap().batch_execute("DROP TRIGGER suppress_fixture_manual_page_checkpoint ON brassclaw_extension_removals; DROP FUNCTION suppress_fixture_manual_page_checkpoint();").await.unwrap();
    let done = facade(&f)
        .retire_known_private_originals_page(&pending)
        .await
        .unwrap();
    let done = finish_empty_dcr_phase(&f, done).await;
    assert_eq!(cursor(&done)["phase"], "inventory_required");
    assert_eq!(f.original_metadata().await, Some(closed));
    assert!(done.auth_checkpoint().unwrap().quarantine().is_empty());
}

#[tokio::test]
async fn known_private_manual_pages_bound_pending_rows_without_claiming_absence_of_obligations() {
    let f = Fixture::new().await;
    f.setup().await.unwrap();
    for _ in 0..20 {
        f.auth
            .request_original_installed_manual_token_flow(
                ManualTokenSetupIdentity::default(),
                f.request.clone(),
                &f.installation,
            )
            .await
            .unwrap();
    }
    let removal = cleanup(&f).await;
    let pending = manuals(&f, removal).await;
    let second = facade(&f)
        .retire_known_private_originals_page(&pending)
        .await
        .unwrap();
    assert_eq!(cursor(&second)["phase"], "manuals");
    assert!(cursor(&second)["after"]["id"].as_str().is_some());
    assert!(second.auth_checkpoint().unwrap().quarantine().is_empty());
    let done = facade(&f)
        .retire_known_private_originals_page(&second)
        .await
        .unwrap();
    let done = finish_empty_dcr_phase(&f, done).await;
    assert_eq!(cursor(&done)["phase"], "inventory_required");
    assert!(done.auth_checkpoint().unwrap().has_unsettled_inventory());
    assert!(!done.auth_originals_complete());
    assert!(f.original_metadata().await.is_none());
    assert!(
        f.installations
            .advance_removal(
                done.initiated_by().clone(),
                done.removal_id(),
                done.revision(),
                ExtensionRemovalProgress::AuthOriginalsSettled
            )
            .await
            .is_err()
    );
}

#[tokio::test]
async fn known_private_manual_pages_quarantine_physical_scope_mismatch_until_canonical_repair() {
    let f = completed(CredentialOwnership::ExtensionOwned).await;
    let original = f.original_metadata().await.unwrap();
    let removal = cleanup(&f).await;
    let pending = manuals(&f, removal).await;
    // Resume a real old-format partial page and retain its quarantine seed.
    let mut legacy = cursor(&pending);
    legacy["format"] = "known-private-auth-retirement-page/1".into();
    let pending = f
        .installations
        .checkpoint_removal_auth(
            pending.initiated_by().clone(),
            pending.removal_id(),
            pending.revision(),
            ExtensionRemovalAuthCheckpoint::new(
                Some(serde_json::to_string(&legacy).unwrap()),
                vec![],
            )
            .unwrap(),
        )
        .await
        .unwrap();
    let id = f.identity.flow_id.to_string();
    f.native.pool.get().await.unwrap().execute("UPDATE brassclaw_product_auth_flows SET user_id='controlled-wrong-physical-owner' WHERE id=$1",&[&id]).await.unwrap();
    let blocked = facade(&f)
        .retire_known_private_originals_page(&pending)
        .await
        .unwrap();
    assert_eq!(cursor(&blocked)["phase"], "manuals");
    assert_eq!(
        cursor(&blocked)["format"],
        "known-private-auth-retirement-page/1"
    );
    assert_eq!(blocked.auth_checkpoint().unwrap().quarantine().len(), 1);
    assert_eq!(f.original_metadata().await, Some(original));
    f.native
        .pool
        .get()
        .await
        .unwrap()
        .execute(
            "UPDATE brassclaw_product_auth_flows SET user_id=$1 WHERE id=$2",
            &[&f.request.scope.resource.user_id.as_str(), &id],
        )
        .await
        .unwrap();
    let done = facade(&f)
        .retire_known_private_originals_page(&blocked)
        .await
        .unwrap();
    assert_eq!(
        cursor(&done)["format"],
        "known-private-auth-retirement-page/1"
    );
    assert_eq!(cursor(&done)["phase"], "inventory_required");
    let done = finish_empty_dcr_phase(&f, done).await;
    assert_eq!(cursor(&done)["phase"], "inventory_required");
    assert!(done.auth_checkpoint().unwrap().quarantine().is_empty());
    assert!(retired(&f.original_metadata().await.unwrap()));
}
