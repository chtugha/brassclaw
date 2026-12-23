#![cfg(test)]

//! Actual account admission/removal ordering. No public uninstall acceptance.
use super::*;
use brassclaw_extensions::ExtensionRemovalProgress;

fn unselected_owned(f: &Fixture, label: &str) -> NewCredentialAccount {
    NewCredentialAccount {
        scope: f.request.scope.clone(),
        provider: AuthProviderId::new("google").unwrap(),
        label: CredentialAccountLabel::new(label).unwrap(),
        status: CredentialAccountStatus::Missing,
        ownership: CredentialOwnership::ExtensionOwned,
        owner_extension: Some(f.installation.extension_id().clone()),
        granted_extensions: vec![],
        access_secret: None,
        access_expires_at: None,
        refresh_secret: None,
        scopes: vec![],
    }
}

fn successor_installation(f: &Fixture) -> ExtensionInstallation {
    ExtensionInstallation::new(
        f.installation.installation_id().clone(),
        f.installation.extension_id().clone(),
        ExtensionActivationState::Installed,
        f.installation.manifest_ref().clone(),
        vec![],
        crate::clock::observe().unwrap(),
    )
    .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unselected_creation_without_current_installation_commits_before_new_removal() {
    let f = Fixture::new().await;
    f.installations
        .delete_installation(f.installation.installation_id())
        .await
        .unwrap();
    assert!(
        f.installations
            .get_installation(f.installation.installation_id())
            .await
            .unwrap()
            .is_none()
    );
    let observer = f.native.pool.get().await.unwrap();
    let observer_pid: i32 = observer
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    observer.batch_execute("SELECT pg_advisory_lock(1510001); CREATE FUNCTION hold_unselected_account_creation() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(1510001); RETURN NEW; END $$; CREATE TRIGGER hold_unselected_account_creation BEFORE INSERT ON brassclaw_product_auth_accounts FOR EACH ROW EXECUTE FUNCTION hold_unselected_account_creation();").await.unwrap();
    let auth = f.auth.clone();
    let request = unselected_owned(&f, "before-installation");
    let writer = tokio::spawn(async move { auth.create_account(request).await });
    let writer_pid = waiting_on(&f.native.pool, observer_pid).await;
    // Install after admission found no current row, while its INSERT is still
    // blocked. Removal must wait on the writer's existing transaction boundary.
    let current = successor_installation(&f);
    assert!(
        f.installations
            .upsert_installation(current.clone())
            .await
            .is_err()
    );
    let manifest = f
        .installations
        .get_manifest(current.extension_id())
        .await
        .unwrap()
        .unwrap();
    f.installations
        .upsert_manifest_and_installation(manifest, current.clone())
        .await
        .unwrap();
    let store = f.installations.clone();
    let request = ExtensionRemovalRequest {
        scope: f.request.scope.resource.clone(),
        installation_id: current.installation_id().clone(),
        generation: current.generation().unwrap(),
    };
    let claim = tokio::spawn(async move { store.claim_removal(request).await });
    waiting_on(&f.native.pool, writer_pid).await;
    assert!(!writer.is_finished() && !claim.is_finished());
    assert!(
        observer
            .query_one("SELECT pg_advisory_unlock(1510001)", &[])
            .await
            .unwrap()
            .get::<_, bool>(0)
    );
    let created = writer.await.unwrap().unwrap();
    let removal = claim.await.unwrap().unwrap();
    assert_eq!(removal.installation().generation(), current.generation());
    let json = f.account_json(created.id).await;
    assert!(json.get("auth_installation_origin").is_none());
    assert!(matches!(
        f.auth
            .create_account(unselected_owned(&f, "after-removal"))
            .await,
        Err(AuthProductError::BackendUnavailable)
    ));
    assert_eq!(
        f.auth
            .read_account(&created.scope, created.id)
            .await
            .unwrap()
            .unwrap()
            .0,
        created
    );
    observer.batch_execute("DROP TRIGGER hold_unselected_account_creation ON brassclaw_product_auth_accounts; DROP FUNCTION hold_unselected_account_creation();").await.unwrap();
}

#[tokio::test]
async fn unknown_origin_mutation_is_fenced_but_revocation_and_other_owners_remain_available() {
    let f = Fixture::new().await;
    let account = f
        .auth
        .create_account(unselected_owned(&f, "historical-before-removal"))
        .await
        .unwrap();
    let before = f.account_json(account.id).await;
    assert!(before.get("auth_installation_origin").is_none());
    f.remove().await;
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
    assert_eq!(f.account_json(account.id).await, before);
    let revoked = f
        .auth
        .update_status(&account.scope, account.id, CredentialAccountStatus::Revoked)
        .await
        .unwrap();
    assert_eq!(revoked.status, CredentialAccountStatus::Revoked);
    assert!(
        f.account_json(account.id)
            .await
            .get("auth_installation_origin")
            .is_none()
    );
    let mut mutation = unselected_owned(&f, "historical-after-removal");
    mutation.status = CredentialAccountStatus::Configured;
    assert!(matches!(
        f.auth.compare_and_update_account(&revoked, mutation).await,
        Err(AuthProductError::BackendUnavailable)
    ));
    // A negative barrier has the authenticated tenant AND exact extension key.
    let mut other_extension = unselected_owned(&f, "other-extension");
    other_extension.owner_extension =
        Some(brassclaw_host_api::ExtensionId::new("other-extension").unwrap());
    f.auth.create_account(other_extension).await.unwrap();
    let mut other_tenant = unselected_owned(&f, "other-tenant");
    other_tenant.scope.resource.tenant_id =
        brassclaw_host_api::TenantId::new("other-tenant").unwrap();
    f.auth.create_account(other_tenant).await.unwrap();
    for (ownership, label) in [
        (CredentialOwnership::UserReusable, "reusable-after-removal"),
        (
            CredentialOwnership::SharedAdminManaged,
            "shared-after-removal",
        ),
        (CredentialOwnership::System, "system-after-removal"),
    ] {
        let mut request = unselected_owned(&f, label);
        request.ownership = ownership;
        request.owner_extension = None;
        let created = f.auth.create_account(request).await.unwrap();
        assert_eq!(created.ownership, ownership);
    }
}

#[tokio::test]
async fn completed_removal_remains_a_negative_barrier_after_reinstall_without_backfilling_origin() {
    let f = Fixture::new().await;
    let account = f
        .auth
        .create_account(unselected_owned(&f, "historical-owned"))
        .await
        .unwrap();
    let scope = f.request.scope.resource.clone();
    let mut removal = f
        .installations
        .claim_removal(ExtensionRemovalRequest {
            scope: scope.clone(),
            installation_id: f.installation.installation_id().clone(),
            generation: f.installation.generation().unwrap(),
        })
        .await
        .unwrap();
    let page = brassclaw_auth::SecretCleanupService::cleanup_tenant_uninstall_page(
        f.auth.as_ref(),
        brassclaw_auth::TenantSecretCleanupPageRequest {
            tenant_id: scope.tenant_id.clone(),
            extension_id: f.installation.extension_id().clone(),
            after_account: None,
        },
    )
    .await
    .unwrap();
    assert!(page.report.quarantined_accounts.is_empty() && page.next_account.is_none());
    assert!(page.report.revoked_accounts.contains(&account.id));
    // Direct installation-store progress inputs qualify its retained barrier,
    // not product Auth-original settlement or filesystem cleanup. This fixture
    // created no flow/interaction/refresh or materialized extension files.
    let client = f.native.pool.get().await.unwrap();
    assert_eq!(client.query_one("SELECT (SELECT count(*) FROM brassclaw_product_auth_flows) + (SELECT count(*) FROM brassclaw_product_auth_interactions) + (SELECT count(*) FROM brassclaw_product_auth_refreshes)", &[]).await.unwrap().get::<_, i64>(0), 0);
    drop(client);
    for progress in [
        ExtensionRemovalProgress::Accounts { next_account: None },
        ExtensionRemovalProgress::AuthOriginalsSettled,
        ExtensionRemovalProgress::FilesRemoved,
        ExtensionRemovalProgress::Finish,
    ] {
        removal = f
            .installations
            .advance_removal(
                scope.clone(),
                removal.removal_id(),
                removal.revision(),
                progress,
            )
            .await
            .unwrap();
    }
    let current = successor_installation(&f);
    assert_ne!(current.generation(), f.installation.generation());
    // An ordinary update cannot restore a removed identity. Reinstall uses
    // the existing coherent manifest/installation owner with a fresh generation.
    assert!(
        f.installations
            .upsert_installation(current.clone())
            .await
            .is_err()
    );
    let manifest = f
        .installations
        .get_manifest(current.extension_id())
        .await
        .unwrap()
        .unwrap();
    f.installations
        .upsert_manifest_and_installation(manifest, current.clone())
        .await
        .unwrap();
    let before = f.account_json(account.id).await;
    assert!(before.get("auth_installation_origin").is_none());
    assert!(matches!(
        f.auth
            .create_account(unselected_owned(&f, "unproven-after-reinstall"))
            .await,
        Err(AuthProductError::BackendUnavailable)
    ));
    let expected = f
        .auth
        .read_account(&account.scope, account.id)
        .await
        .unwrap()
        .unwrap()
        .0;
    let mut mutation = unselected_owned(&f, "unproven-after-reinstall-update");
    mutation.status = CredentialAccountStatus::Configured;
    assert!(matches!(
        f.auth.compare_and_update_account(&expected, mutation).await,
        Err(AuthProductError::BackendUnavailable)
    ));
    assert_eq!(f.account_json(account.id).await, before);
    assert_eq!(
        f.installations
            .get_installation(current.installation_id())
            .await
            .unwrap()
            .unwrap(),
        current
    );
}

#[tokio::test]
async fn unselected_boundary_refuses_stale_isolation_and_cross_tenant_scope() {
    let f = Fixture::new().await;
    let mut client = f.native.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
        .start()
        .await
        .unwrap();
    // Establish the stale absence before asking the shared boundary to admit it.
    assert!(
        !tx.query_one(
            "SELECT EXISTS(SELECT 1 FROM brassclaw_extension_removals)",
            &[]
        )
        .await
        .unwrap()
        .get::<_, bool>(0)
    );
    assert!(
        f.installations
            .lock_unselected_extension_mutation(
                &tx,
                &f.request.scope.resource,
                f.installation.extension_id()
            )
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    let tx = client.transaction().await.unwrap();
    let mut foreign = f.request.scope.resource.clone();
    foreign.tenant_id = brassclaw_host_api::TenantId::new("foreign-tenant").unwrap();
    assert!(
        f.installations
            .lock_unselected_extension_mutation(&tx, &foreign, f.installation.extension_id())
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
    assert!(
        f.installations
            .removal_for_installation(&f.installation)
            .await
            .unwrap()
            .is_none()
    );
}
