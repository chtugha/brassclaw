//! Actual Manual publication, account cleanup and exact original retirement.
#![cfg(test)]

#[path = "pg_auth_manual_retirement_page_tests.rs"]
mod pages;

use super::*;
use brassclaw_auth::{SecretCleanupService, TenantSecretCleanupPageRequest};
use brassclaw_extensions::{ExtensionRemoval, ExtensionRemovalProgress};
use brassclaw_secrets::SecretCustodyState;

#[derive(Default)]
struct Continuations(std::sync::atomic::AtomicUsize);

#[async_trait]
impl crate::auth::RebornAuthContinuationDispatcher for Continuations {
    async fn dispatch_auth_continuation(
        &self,
        _: brassclaw_auth::AuthContinuationEvent,
    ) -> Result<(), AuthProductError> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Err(AuthProductError::BackendConflict)
    }
}

async fn completed(ownership: CredentialOwnership) -> Fixture {
    let mut f = Fixture::new().await;
    if ownership == CredentialOwnership::ExtensionOwned {
        f.bind_owned_account().await;
    } else if ownership == CredentialOwnership::SharedAdminManaged {
        let account = f
            .auth
            .create_account(NewCredentialAccount {
                scope: f.request.scope.clone(),
                provider: f.request.provider.clone(),
                label: f.request.label.clone(),
                status: CredentialAccountStatus::Missing,
                ownership,
                owner_extension: None,
                granted_extensions: vec![f.installation.extension_id().clone()],
                access_secret: None,
                access_expires_at: None,
                refresh_secret: None,
                scopes: vec![],
            })
            .await
            .unwrap();
        f.request.update_binding = Some(CredentialAccountUpdateBinding::from_projection(
            &account.projection().unwrap(),
        ));
    } else {
        assert_eq!(ownership, CredentialOwnership::UserReusable);
    }
    f.setup().await.unwrap();
    let (_, flow) = f.submit("controlled-manual-uninstall-value").await.unwrap();
    assert_eq!(flow.status, AuthFlowStatus::Completed);
    f
}

async fn cleanup(f: &Fixture) -> ExtensionRemoval {
    let removal = f.installations.claim_removal(f.removal()).await.unwrap();
    let page = f
        .auth
        .cleanup_tenant_uninstall_page(TenantSecretCleanupPageRequest {
            tenant_id: f.request.scope.resource.tenant_id.clone(),
            extension_id: f.installation.extension_id().clone(),
            after_account: None,
        })
        .await
        .unwrap();
    assert!(page.report.quarantined_accounts.is_empty());
    assert!(page.next_account.is_none());
    f.installations
        .advance_removal(
            f.request.scope.resource.clone(),
            removal.removal_id(),
            removal.revision(),
            ExtensionRemovalProgress::Accounts { next_account: None },
        )
        .await
        .unwrap()
}

fn reopened(f: &Fixture) -> PgAuthProductServices {
    PgAuthProductServices::new(f.native.pool.clone(), f.auth.secret_store.clone())
}

#[tokio::test]
async fn owned_manual_uninstall_retires_exact_source_and_preserves_original_readback() {
    let f = completed(CredentialOwnership::ExtensionOwned).await;
    let before = f.original_metadata().await.unwrap();
    assert!(matches!(before.state, SecretCustodyState::Original { .. }));
    let result = f
        .auth
        .continue_native_manual_original(&f.request.scope, f.identity)
        .await
        .unwrap();
    let mut operator_removal = f.removal();
    operator_removal.scope.user_id = UserId::new("another-tenant-operator").unwrap();
    let claimed = f
        .installations
        .claim_removal(operator_removal)
        .await
        .unwrap();
    assert_ne!(
        claimed.initiated_by().user_id,
        f.request.scope.resource.user_id
    );
    let removal = cleanup(&f).await;
    assert_eq!(removal.removal_id(), claimed.removal_id());
    let continuations = Arc::new(Continuations::default());
    let facade = crate::auth::RebornProductAuthServicePorts::from_shared_with_provider(
        f.auth.clone(),
        Arc::new(crate::product_auth_durable::UnavailableAuthProviderClient),
    )
    .into_services(continuations.clone());
    assert!(
        facade
            .retire_manual_original_for_uninstall(&removal, &f.request.scope, f.identity)
            .await
            .is_err()
    );
    let facade = facade.with_native_auth_owner(f.auth.clone()).unwrap();
    facade
        .retire_manual_original_for_uninstall(&removal, &f.request.scope, f.identity)
        .await
        .unwrap();
    assert_eq!(continuations.0.load(std::sync::atomic::Ordering::SeqCst), 0);
    let owner = reopened(&f);
    owner
        .retire_manual_original_for_uninstall(&removal, &f.request.scope, f.identity)
        .await
        .unwrap();
    let after = f.original_metadata().await.unwrap();
    assert!(
        matches!(&after.state, SecretCustodyState::RetiredOriginal { original_reference, .. }
        if original_reference == &before.reference)
    );
    assert_ne!(before.reference, after.reference);
    assert_eq!(
        owner
            .continue_native_manual_original(&f.request.scope, f.identity)
            .await
            .unwrap(),
        result
    );
    // Raw resubmission must not recreate or reaccept retired material.
    assert!(f.submit("controlled-manual-uninstall-value").await.is_err());
    assert!(
        f.submit("a-new-value-cannot-reuse-the-original")
            .await
            .is_err()
    );
    owner
        .retire_manual_original_for_uninstall(&removal, &f.request.scope, f.identity)
        .await
        .unwrap();
    assert_eq!(f.original_metadata().await, Some(after.clone()));
    // Retired local custody remains readable after the actual operation ends;
    // it does not recreate a removed or replacement installation.
    let removal = f
        .installations
        .advance_removal(
            f.request.scope.resource.clone(),
            removal.removal_id(),
            removal.revision(),
            ExtensionRemovalProgress::AuthOriginalsSettled,
        )
        .await
        .unwrap();
    let removal = f
        .installations
        .advance_removal(
            f.request.scope.resource.clone(),
            removal.removal_id(),
            removal.revision(),
            ExtensionRemovalProgress::FilesRemoved,
        )
        .await
        .unwrap();
    let removal = f
        .installations
        .advance_removal(
            f.request.scope.resource.clone(),
            removal.removal_id(),
            removal.revision(),
            ExtensionRemovalProgress::Finish,
        )
        .await
        .unwrap();
    reopened(&f)
        .retire_manual_original_for_uninstall(&removal, &f.request.scope, f.identity)
        .await
        .unwrap();
    assert_eq!(f.original_metadata().await, Some(after));
    assert_eq!(
        reopened(&f)
            .continue_native_manual_original(&f.request.scope, f.identity)
            .await
            .unwrap(),
        result
    );
}

#[tokio::test]
async fn owned_manual_uninstall_requires_account_phase_and_exact_original_identity() {
    let f = completed(CredentialOwnership::ExtensionOwned).await;
    let original = f.original_metadata().await;
    let removal = f.installations.claim_removal(f.removal()).await.unwrap();
    assert!(
        f.auth
            .retire_manual_original_for_uninstall(&removal, &f.request.scope, f.identity)
            .await
            .is_err()
    );
    let removal = cleanup(&f).await;
    let wrong = ManualTokenSetupIdentity::default();
    assert!(
        f.auth
            .retire_manual_original_for_uninstall(&removal, &f.request.scope, wrong)
            .await
            .is_err()
    );
    let wrong_flow = ManualTokenSetupIdentity {
        flow_id: wrong.flow_id,
        ..f.identity
    };
    assert!(
        f.auth
            .retire_manual_original_for_uninstall(&removal, &f.request.scope, wrong_flow)
            .await
            .is_err()
    );
    let mut wrong_scope = f.request.scope.clone();
    wrong_scope.resource.invocation_id = InvocationId::new();
    assert!(
        f.auth
            .retire_manual_original_for_uninstall(&removal, &wrong_scope, f.identity)
            .await
            .is_err()
    );
    let settled = f
        .installations
        .advance_removal(
            f.request.scope.resource.clone(),
            removal.removal_id(),
            removal.revision(),
            ExtensionRemovalProgress::AuthOriginalsSettled,
        )
        .await
        .unwrap();
    assert!(
        f.auth
            .retire_manual_original_for_uninstall(&settled, &f.request.scope, f.identity)
            .await
            .is_err()
    );
    assert_eq!(f.original_metadata().await, original);
}

#[tokio::test]
async fn manual_uninstall_preserves_shared_and_user_reusable_sources() {
    for ownership in [
        CredentialOwnership::SharedAdminManaged,
        CredentialOwnership::UserReusable,
    ] {
        let f = completed(ownership).await;
        let before = f.original_metadata().await;
        let result = f
            .auth
            .continue_native_manual_original(&f.request.scope, f.identity)
            .await
            .unwrap();
        let removal = cleanup(&f).await;
        assert!(
            f.auth
                .retire_manual_original_for_uninstall(&removal, &f.request.scope, f.identity)
                .await
                .is_err()
        );
        assert_eq!(f.original_metadata().await, before);
        assert_eq!(
            f.auth
                .continue_native_manual_original(&f.request.scope, f.identity)
                .await
                .unwrap(),
            result
        );
        assert_eq!(
            f.submit("controlled-manual-uninstall-value").await.unwrap(),
            result
        );
    }
}

#[tokio::test]
async fn owned_manual_uninstall_rejects_missing_forged_and_unconfirmed_child_receipts() {
    let f = completed(CredentialOwnership::ExtensionOwned).await;
    let result = f
        .auth
        .continue_native_manual_original(&f.request.scope, f.identity)
        .await
        .unwrap();
    let removal = cleanup(&f).await;
    let before = f.original_metadata().await;
    let saved = f.stored_account(result.0.account_id).await;
    let mut missing = saved.clone();
    missing
        .as_object_mut()
        .unwrap()
        .remove("auth_lifecycle_cleanup");
    let mut unconfirmed = saved.clone();
    unconfirmed["auth_lifecycle_cleanup"][0]["targets"][0]["confirmed"] = serde_json::Value::Null;
    let mut source_ref = saved.clone();
    source_ref["auth_lifecycle_cleanup"][0]["targets"][0]["expected"]["source"]["reference"] =
        serde_json::json!("not-the-source-original");
    let mut source_scope = saved.clone();
    source_scope["auth_lifecycle_cleanup"][0]["targets"][0]["expected"]["source"]["scope"]["invocation_id"] =
        serde_json::to_value(InvocationId::new()).unwrap();
    let mut confirmation = saved.clone();
    confirmation["auth_lifecycle_cleanup"][0]["targets"][0]["confirmed"] =
        serde_json::json!("not-the-actual-closed-child");
    let client = f.native.pool.get().await.unwrap();
    for candidate in [missing, unconfirmed, source_ref, source_scope, confirmation] {
        client
            .execute(
                "UPDATE brassclaw_product_auth_accounts SET data=$3 WHERE tenant_id=$1 AND id=$2",
                &[
                    &f.request.scope.resource.tenant_id.as_str(),
                    &result.0.account_id.to_string(),
                    &candidate,
                ],
            )
            .await
            .unwrap();
        assert!(
            reopened(&f)
                .retire_manual_original_for_uninstall(&removal, &f.request.scope, f.identity)
                .await
                .is_err()
        );
        assert_eq!(f.original_metadata().await, before);
    }
    client
        .execute(
            "UPDATE brassclaw_product_auth_accounts SET data=$3 WHERE tenant_id=$1 AND id=$2",
            &[
                &f.request.scope.resource.tenant_id.as_str(),
                &result.0.account_id.to_string(),
                &saved,
            ],
        )
        .await
        .unwrap();
    reopened(&f)
        .retire_manual_original_for_uninstall(&removal, &f.request.scope, f.identity)
        .await
        .unwrap();
}

#[tokio::test]
async fn owned_manual_uninstall_suppressed_secret_write_rolls_back_the_source() {
    let f = completed(CredentialOwnership::ExtensionOwned).await;
    let removal = cleanup(&f).await;
    let before = f.original_metadata().await;
    let client = f.native.pool.get().await.unwrap();
    client.batch_execute("CREATE FUNCTION suppress_fixture_manual_retirement() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NULL; END $$;
        CREATE TRIGGER suppress_fixture_manual_retirement BEFORE UPDATE ON brassclaw_secrets FOR EACH ROW EXECUTE FUNCTION suppress_fixture_manual_retirement();").await.unwrap();
    assert!(
        f.auth
            .retire_manual_original_for_uninstall(&removal, &f.request.scope, f.identity)
            .await
            .is_err()
    );
    assert_eq!(f.original_metadata().await, before);
    client
        .batch_execute("DROP TRIGGER suppress_fixture_manual_retirement ON brassclaw_secrets")
        .await
        .unwrap();
    f.auth
        .retire_manual_original_for_uninstall(&removal, &f.request.scope, f.identity)
        .await
        .unwrap();
}

#[tokio::test]
async fn owned_manual_uninstall_lost_commit_reply_reads_retired_source_without_reacceptance() {
    use brassclaw_pg::test_support::{AckCutRule, AckCutTransport};
    use secrecy::ExposeSecret;
    let f = completed(CredentialOwnership::ExtensionOwned).await;
    let removal = cleanup(&f).await;
    let before = f.original_metadata().await.unwrap();
    let transport = AckCutTransport::start(
        f.native.url.expose_secret(),
        vec![AckCutRule::next_commit(1)],
    )
    .await
    .unwrap();
    let owner = PgAuthProductServices::new(transport.pool.clone(), f.auth.secret_store.clone());
    transport.arm(1).unwrap();
    assert!(
        owner
            .retire_manual_original_for_uninstall(&removal, &f.request.scope, f.identity)
            .await
            .is_err()
    );
    assert_eq!(transport.cut_count(), 1);
    let after = f.original_metadata().await.unwrap();
    assert!(
        matches!(&after.state, SecretCustodyState::RetiredOriginal { original_reference, .. } if original_reference == &before.reference)
    );
    reopened(&f)
        .retire_manual_original_for_uninstall(&removal, &f.request.scope, f.identity)
        .await
        .unwrap();
    assert_eq!(f.original_metadata().await, Some(after));
    assert!(f.submit("controlled-manual-uninstall-value").await.is_err());
    transport.shutdown().await.unwrap();
}

#[tokio::test]
async fn owned_manual_uninstall_competing_native_owners_keep_one_retired_generation() {
    let f = completed(CredentialOwnership::ExtensionOwned).await;
    let removal = cleanup(&f).await;
    let mut observer = f.native.pool.get().await.unwrap();
    let blocker: i32 = observer
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    let tx = observer.transaction().await.unwrap();
    tx.query_one(
        "SELECT revision FROM brassclaw_product_auth_flows WHERE tenant_id=$1 AND id=$2 FOR UPDATE",
        &[
            &f.request.scope.resource.tenant_id.as_str(),
            &f.identity.flow_id.to_string(),
        ],
    )
    .await
    .unwrap();
    let a = reopened(&f);
    let b = reopened(&f);
    let ra = removal.clone();
    let rb = removal.clone();
    let sa = f.request.scope.clone();
    let sb = sa.clone();
    let id = f.identity;
    let first =
        tokio::spawn(async move { a.retire_manual_original_for_uninstall(&ra, &sa, id).await });
    let second =
        tokio::spawn(async move { b.retire_manual_original_for_uninstall(&rb, &sb, id).await });
    tokio::time::timeout(Duration::from_secs(10),async {
        loop {
            let client=f.native.pool.get().await.unwrap();
            let count:i64=client.query_one("WITH RECURSIVE waiters(pid) AS (
                SELECT pid FROM pg_stat_activity WHERE datname=current_database() AND $1=ANY(pg_blocking_pids(pid))
                UNION SELECT a.pid FROM pg_stat_activity a JOIN waiters w ON w.pid=ANY(pg_blocking_pids(a.pid))
                WHERE a.datname=current_database()) SELECT count(*) FROM waiters", &[&blocker]).await.unwrap().get(0);
            assert!(!first.is_finished()); assert!(!second.is_finished());
            if count==2 {break;} assert!(count<2);
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }).await.expect("both actual native owners waited on the original flow");
    tx.commit().await.unwrap();
    first.await.unwrap().unwrap();
    second.await.unwrap().unwrap();
    let once = f.original_metadata().await;
    reopened(&f)
        .retire_manual_original_for_uninstall(&removal, &f.request.scope, f.identity)
        .await
        .unwrap();
    assert_eq!(f.original_metadata().await, once);
}
