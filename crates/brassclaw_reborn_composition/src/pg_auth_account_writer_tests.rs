#![cfg(test)]

//! Actual native account writers under a captured managed installation.
use super::*;
use brassclaw_auth::{CredentialAccountMutation, CredentialAccountUpdate};

fn successor(account: &CredentialAccount) -> NewCredentialAccount {
    NewCredentialAccount {
        scope: account.scope.clone(),
        provider: account.provider.clone(),
        label: CredentialAccountLabel::new("generic-captured-successor").unwrap(),
        status: CredentialAccountStatus::Configured,
        ownership: account.ownership,
        owner_extension: account.owner_extension.clone(),
        granted_extensions: account.granted_extensions.clone(),
        access_secret: account.access_secret.clone(),
        access_expires_at: account.access_expires_at,
        refresh_secret: account.refresh_secret.clone(),
        scopes: account.scopes.clone(),
    }
}

#[tokio::test]
async fn captured_generic_mutations_refuse_during_removal_while_pure_revocation_still_commits() {
    let (f, account) = Fixture::refreshable_owned().await;
    let original = f.account_json(account.id).await;
    f.remove().await;
    assert!(matches!(
        f.auth
            .compare_and_update_account(&account, successor(&account))
            .await,
        Err(AuthProductError::BackendUnavailable)
    ));
    // Asking for Revoked does not hide a changed label/credential payload.
    let mut changed = successor(&account);
    changed.status = CredentialAccountStatus::Revoked;
    assert!(matches!(
        f.auth
            .create_or_update_account(CredentialAccountMutation::Update(CredentialAccountUpdate {
                account_id: account.id,
                account: changed
            }))
            .await,
        Err(AuthProductError::BackendUnavailable)
    ));
    assert!(matches!(
        f.auth
            .update_status(
                &account.scope,
                account.id,
                CredentialAccountStatus::Inactive
            )
            .await,
        Err(AuthProductError::BackendUnavailable)
    ));
    assert_eq!(f.account_json(account.id).await, original);
    let revoked = f
        .auth
        .update_status(&account.scope, account.id, CredentialAccountStatus::Revoked)
        .await
        .unwrap();
    assert_eq!(revoked.status, CredentialAccountStatus::Revoked);
    assert_eq!(revoked.access_secret, account.access_secret);
    assert_eq!(revoked.refresh_secret, account.refresh_secret);
    let retained = f.account_json(account.id).await;
    assert_eq!(
        retained["auth_installation_origin"],
        original["auth_installation_origin"]
    );
    assert!(matches!(
        f.auth
            .compare_and_update_account(&revoked, successor(&revoked))
            .await,
        Err(AuthProductError::BackendUnavailable)
    ));
    assert_eq!(f.account_json(account.id).await, retained);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn captured_generic_mutation_holds_installation_until_its_real_account_commit() {
    let (f, account) = Fixture::refreshable_owned().await;
    let origin = f.account_json(account.id).await["auth_installation_origin"].clone();
    let observer = f.native.pool.get().await.unwrap();
    let pid: i32 = observer
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    observer.batch_execute("SELECT pg_advisory_lock(1504001); CREATE FUNCTION hold_captured_account_writer() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(1504001); RETURN NEW; END $$; CREATE TRIGGER hold_captured_account_writer BEFORE UPDATE ON brassclaw_product_auth_accounts FOR EACH ROW EXECUTE FUNCTION hold_captured_account_writer();").await.unwrap();
    let auth = f.auth.clone();
    let expected = account.clone();
    let mutation = successor(&account);
    let writer =
        tokio::spawn(async move { auth.compare_and_update_account(&expected, mutation).await });
    let writer_pid = waiting_on(&f.native.pool, pid).await;
    let installations = f.installations.clone();
    let request = ExtensionRemovalRequest {
        scope: account.scope.resource.clone(),
        installation_id: f.installation.installation_id().clone(),
        generation: f.installation.generation().unwrap(),
    };
    let removal = tokio::spawn(async move { installations.claim_removal(request).await });
    waiting_on(&f.native.pool, writer_pid).await;
    assert!(!writer.is_finished() && !removal.is_finished());
    assert!(
        observer
            .query_one("SELECT pg_advisory_unlock(1504001)", &[])
            .await
            .unwrap()
            .get::<_, bool>(0)
    );
    let written = writer.await.unwrap().unwrap();
    removal.await.unwrap().unwrap();
    assert_eq!(
        f.auth
            .read_account(&account.scope, account.id)
            .await
            .unwrap()
            .unwrap()
            .0,
        written
    );
    assert_eq!(
        f.account_json(account.id).await["auth_installation_origin"],
        origin
    );
    observer.batch_execute("DROP TRIGGER hold_captured_account_writer ON brassclaw_product_auth_accounts; DROP FUNCTION hold_captured_account_writer();").await.unwrap();
}

#[tokio::test]
async fn historical_generic_writer_keeps_absent_origin_unknown_in_its_existing_scope() {
    let f = Fixture::new().await;
    let account = f
        .auth
        .create_account(NewCredentialAccount {
            scope: f.request.scope.clone(),
            provider: AuthProviderId::new("google").unwrap(),
            label: CredentialAccountLabel::new("historical-unselected-account").unwrap(),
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
    assert!(
        f.account_json(account.id)
            .await
            .get("auth_installation_origin")
            .is_none()
    );
    let inactive = f
        .auth
        .update_status(
            &account.scope,
            account.id,
            CredentialAccountStatus::Inactive,
        )
        .await
        .unwrap();
    assert_eq!(inactive.status, CredentialAccountStatus::Inactive);
    assert!(
        f.account_json(account.id)
            .await
            .get("auth_installation_origin")
            .is_none()
    );
    // This is not an unmanaged grant or an acceptance claim for an unknown
    // original during Removing; fresh generic Owned admission remains open.
}

#[tokio::test]
async fn captured_generic_commit_failure_rolls_back_account_and_keeps_custody() {
    let (f, account) = Fixture::refreshable_owned().await;
    let original = f.account_json(account.id).await;
    let client = f.native.pool.get().await.unwrap();
    client.batch_execute("CREATE FUNCTION reject_captured_account_commit() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'controlled deferred account commit failure'; END $$; CREATE CONSTRAINT TRIGGER reject_captured_account_commit AFTER UPDATE ON brassclaw_product_auth_accounts DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION reject_captured_account_commit();").await.unwrap();
    assert!(matches!(
        f.auth
            .compare_and_update_account(&account, successor(&account))
            .await,
        Err(AuthProductError::BackendUnavailable)
    ));
    assert_eq!(f.account_json(account.id).await, original);
    client.batch_execute("DROP TRIGGER reject_captured_account_commit ON brassclaw_product_auth_accounts; DROP FUNCTION reject_captured_account_commit();").await.unwrap();
    let updated = f
        .auth
        .compare_and_update_account(&account, successor(&account))
        .await
        .unwrap();
    assert_eq!(updated.label.as_str(), "generic-captured-successor");
    assert_eq!(
        f.account_json(account.id).await["auth_installation_origin"],
        original["auth_installation_origin"]
    );
    // The real server rejected COMMIT before applying it. This does not claim
    // a successful commit with a lost network acknowledgement or auto-replay.
}
