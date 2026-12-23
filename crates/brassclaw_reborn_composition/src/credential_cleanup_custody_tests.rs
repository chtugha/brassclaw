//! Real local-owner lifecycle contracts. No issuer deregistration or global
//! retained-source garbage-collection acceptance follows from these cases.
#![cfg(test)]

use crate::product_auth_durable::FilesystemAuthProductServices;
use brassclaw_auth::*;
use brassclaw_filesystem::{InMemoryBackend, ScopedFilesystem};
use brassclaw_host_api::{
    ExtensionId, InvocationId, MountAlias, MountGrant, MountPermissions, MountView, ResourceScope,
    SecretHandle, UserId, VirtualPath,
};
use brassclaw_secrets::{InMemorySecretStore, SecretCustodyState, SecretStore};
use std::sync::Arc;

fn scope() -> AuthProductScope {
    AuthProductScope::new(
        ResourceScope::local_default(UserId::new("lifecycle-owner").unwrap(), InvocationId::new())
            .unwrap(),
        AuthSurface::Web,
    )
}
fn fs() -> Arc<ScopedFilesystem<InMemoryBackend>> {
    let view = MountView::new(vec![MountGrant::new(
        MountAlias::new("/secrets").unwrap(),
        VirtualPath::new("/secrets/lifecycle-custody-tests").unwrap(),
        MountPermissions::read_write_list_delete(),
    )])
    .unwrap();
    Arc::new(ScopedFilesystem::with_fixed_view(
        Arc::new(InMemoryBackend::new()),
        view,
    ))
}
async fn account<S: CredentialAccountService>(
    service: &S,
    store: &dyn SecretStore,
    scope: &AuthProductScope,
) -> CredentialAccount {
    account_for(
        service,
        store,
        scope,
        CredentialOwnership::ExtensionOwned,
        Some(ExtensionId::new("notion-extension").unwrap()),
        vec![],
    )
    .await
}
async fn account_for<S: CredentialAccountService>(
    service: &S,
    store: &dyn SecretStore,
    scope: &AuthProductScope,
    ownership: CredentialOwnership,
    owner_extension: Option<ExtensionId>,
    granted_extensions: Vec<ExtensionId>,
) -> CredentialAccount {
    let identity = uuid::Uuid::new_v4();
    let access = SecretHandle::new(format!("lifecycle-exact-access-{identity}")).unwrap();
    let refresh = SecretHandle::new(format!("lifecycle-exact-refresh-{identity}")).unwrap();
    store
        .put(
            scope.resource.clone(),
            access.clone(),
            "private original access".into(),
        )
        .await
        .unwrap();
    store
        .put(
            scope.resource.clone(),
            refresh.clone(),
            "private original refresh".into(),
        )
        .await
        .unwrap();
    service
        .create_account(NewCredentialAccount {
            scope: scope.clone(),
            provider: AuthProviderId::new("notion").unwrap(),
            label: CredentialAccountLabel::new("lifecycle account").unwrap(),
            status: CredentialAccountStatus::Configured,
            ownership,
            owner_extension,
            granted_extensions,
            access_secret: Some(access),
            access_expires_at: None,
            refresh_secret: Some(refresh),
            scopes: vec![],
        })
        .await
        .unwrap()
}

#[cfg(feature = "skills-db")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_tenant_uninstall_pages_all_owners_and_preserves_other_material() {
    use brassclaw_host_api::{AgentId, ProjectId, TenantId, ThreadId};
    use brassclaw_pg::test_support::{AckCutRule, AckCutTransport};
    use secrecy::ExposeSecret;
    let rig = crate::runtime::test_pg::native_pg::NativePostgres::start().await;
    rig.pool
        .get()
        .await
        .unwrap()
        .batch_execute(crate::pg_auth_product_services::MIGRATIONS)
        .await
        .unwrap();
    let secrets = Arc::new(
        brassclaw_secrets::PgSecretStore::new(
            rig.pool.as_ref().clone(),
            "tenant-uninstall-controlled-master-key".into(),
            "tenant-uninstall-custody",
        )
        .unwrap(),
    );
    let service = crate::pg_auth_product_services::PgAuthProductServices::new(
        rig.pool.clone(),
        secrets.clone(),
    );
    let tenant = scope().resource.tenant_id;
    let extension = ExtensionId::new("notion-extension").unwrap();
    let mut originals = Vec::new();
    for i in 0..=CredentialAccountListRequest::MAX_LIMIT {
        let mut owner = scope();
        owner.resource.user_id = UserId::new(format!("tenant-uninstall-user-{i}")).unwrap();
        owner.resource.agent_id = Some(AgentId::new(format!("agent-{i}")).unwrap());
        owner.resource.project_id = Some(ProjectId::new(format!("project-{i}")).unwrap());
        owner.resource.thread_id = Some(ThreadId::new(format!("thread-{i}")).unwrap());
        owner.session_id = Some(AuthSessionId::new(format!("session-{i}")).unwrap());
        originals.push(account(&service, secrets.as_ref(), &owner).await);
    }
    let mut retained = Vec::new();
    for ownership in [
        CredentialOwnership::UserReusable,
        CredentialOwnership::SharedAdminManaged,
        CredentialOwnership::System,
    ] {
        retained.push(
            account_for(
                &service,
                secrets.as_ref(),
                &scope(),
                ownership,
                None,
                vec![
                    extension.clone(),
                    ExtensionId::new("another-extension").unwrap(),
                ],
            )
            .await,
        );
    }
    let mut other_tenant = scope();
    other_tenant.resource.tenant_id = TenantId::new("other-uninstall-tenant").unwrap();
    let foreign = account(&service, secrets.as_ref(), &other_tenant).await;
    let other_extension = account_for(
        &service,
        secrets.as_ref(),
        &scope(),
        CredentialOwnership::ExtensionOwned,
        Some(ExtensionId::new("another-extension").unwrap()),
        vec![],
    )
    .await;
    let mut after_account = None;
    let mut revoked = Vec::new();
    let mut removed_grants = Vec::new();
    let mut pages = 0;
    let transport =
        AckCutTransport::start(rig.url.expose_secret(), vec![AckCutRule::next_commit(1)])
            .await
            .unwrap();
    let writer = crate::pg_auth_product_services::PgAuthProductServices::new(
        transport.pool.clone(),
        secrets.clone(),
    );
    transport.pool.resize(1);
    transport.arm(1).unwrap();
    loop {
        let page = writer
            .cleanup_tenant_uninstall_page(TenantSecretCleanupPageRequest {
                tenant_id: tenant.clone(),
                extension_id: extension.clone(),
                after_account,
            })
            .await
            .unwrap();
        assert!(page.report.quarantined_accounts.is_empty());
        assert!(page.report.revoked_accounts.len() <= CredentialAccountListRequest::MAX_LIMIT);
        revoked.extend(page.report.revoked_accounts);
        removed_grants.extend(page.report.removed_grants);
        pages += 1;
        let Some(next) = page.next_account else {
            break;
        };
        assert!(after_account.is_none_or(|old| next > old));
        after_account = Some(next);
    }
    assert_eq!(
        pages, 2,
        "the tenant is not truncated at one account-list page"
    );
    assert_eq!(
        transport.cut_count(),
        1,
        "one real cleanup COMMIT acknowledgement was lost"
    );
    revoked.sort();
    let mut wanted: Vec<_> = originals.iter().map(|account| account.id).collect();
    wanted.sort();
    assert_eq!(revoked, wanted);
    removed_grants.sort();
    let mut wanted: Vec<_> = retained.iter().map(|account| account.id).collect();
    wanted.sort();
    assert_eq!(removed_grants, wanted);
    for original in &originals {
        let actual = service
            .get_account(
                CredentialAccountLookupRequest::new(original.scope.clone(), original.id)
                    .for_extension(extension.clone()),
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(actual.status, CredentialAccountStatus::Revoked);
        assert!(actual.access_secret.is_none() && actual.refresh_secret.is_none());
        for handle in [&original.access_secret, &original.refresh_secret]
            .into_iter()
            .flatten()
        {
            assert!(matches!(
                secrets
                    .custody(&original.scope.resource, handle)
                    .await
                    .unwrap()
                    .unwrap()
                    .state,
                SecretCustodyState::RetiredOrdinary { .. }
            ));
            assert!(
                secrets
                    .lease_once(&original.scope.resource, handle)
                    .await
                    .is_err()
            );
        }
    }
    for original in retained {
        // The metadata owner can inspect System accounts without granting a
        // consumer access to their material. Ordinary lookup keeps its policy.
        let actual = service
            .account_record(&original.scope, original.id)
            .await
            .unwrap()
            .unwrap();
        let lookup = CredentialAccountLookupRequest::new(original.scope.clone(), original.id)
            .for_extension(ExtensionId::new("another-extension").unwrap());
        if original.ownership == CredentialOwnership::System {
            assert_eq!(
                service.get_account(lookup).await,
                Err(AuthProductError::CrossScopeDenied)
            );
        } else {
            assert_eq!(
                service.get_account(lookup).await.unwrap(),
                Some(actual.clone())
            );
        }
        assert_eq!(actual.status, original.status);
        assert_eq!(actual.access_secret, original.access_secret);
        assert_eq!(actual.refresh_secret, original.refresh_secret);
        assert_eq!(
            actual.granted_extensions,
            vec![ExtensionId::new("another-extension").unwrap()]
        );
        assert!(
            secrets
                .matches(
                    &original.scope.resource,
                    original.access_secret.as_ref().unwrap(),
                    &"private original access".into()
                )
                .await
                .unwrap()
        );
    }
    for original in [foreign, other_extension] {
        let actual = service
            .get_account(
                CredentialAccountLookupRequest::new(original.scope.clone(), original.id)
                    .for_extension(original.owner_extension.clone().unwrap()),
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            actual, original,
            "uninstall cannot widen its tenant or extension identity"
        );
        assert!(
            secrets
                .matches(
                    &original.scope.resource,
                    original.access_secret.as_ref().unwrap(),
                    &"private original access".into()
                )
                .await
                .unwrap()
        );
    }
    let receipts: i64 = rig
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT count(*) FROM brassclaw_product_auth_accounts WHERE tenant_id=$1
         AND jsonb_array_length(data->'auth_lifecycle_cleanup')=1",
            &[&tenant.as_str()],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(receipts, i64::try_from(originals.len()).unwrap());
    let revision_sum = || async {
        rig.pool.get().await.unwrap().query_one(
            "SELECT sum(revision)::bigint FROM brassclaw_product_auth_accounts WHERE tenant_id=$1",
            &[&tenant.as_str()],
        ).await.unwrap().get::<_, i64>(0)
    };
    let before = revision_sum().await;
    let reopened = crate::pg_auth_product_services::PgAuthProductServices::new(
        rig.pool.clone(),
        secrets.clone(),
    );
    let mut after_account = None;
    let mut replayed = Vec::new();
    loop {
        let page = reopened
            .cleanup_tenant_uninstall_page(TenantSecretCleanupPageRequest {
                tenant_id: tenant.clone(),
                extension_id: extension.clone(),
                after_account,
            })
            .await
            .unwrap();
        assert!(page.report.quarantined_accounts.is_empty());
        replayed.extend(page.report.revoked_accounts);
        assert!(page.report.removed_grants.is_empty());
        let Some(next) = page.next_account else {
            break;
        };
        after_account = Some(next);
    }
    replayed.sort();
    let mut expected: Vec<_> = originals.iter().map(|account| account.id).collect();
    expected.sort();
    assert_eq!(replayed, expected);
    assert_eq!(
        revision_sum().await,
        before,
        "reopened cleanup reads exact completed receipts without a new account revision"
    );
}

#[cfg(feature = "skills-db")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_tenant_uninstall_rejects_cross_tenant_metadata_before_page_effects() {
    let rig = crate::runtime::test_pg::native_pg::NativePostgres::start().await;
    rig.pool
        .get()
        .await
        .unwrap()
        .batch_execute(crate::pg_auth_product_services::MIGRATIONS)
        .await
        .unwrap();
    let secrets = Arc::new(
        brassclaw_secrets::PgSecretStore::new(
            rig.pool.as_ref().clone(),
            "tenant-uninstall-rejection-master-key".into(),
            "tenant-uninstall-rejection",
        )
        .unwrap(),
    );
    let service = crate::pg_auth_product_services::PgAuthProductServices::new(
        rig.pool.clone(),
        secrets.clone(),
    );
    let owner = scope();
    let original = account(&service, secrets.as_ref(), &owner).await;
    let second = account(&service, secrets.as_ref(), &owner).await;
    // Validate the entire selected page before its first secret effect,
    // including the SQL key/index and the decoded original owner.
    let original_data = serde_json::to_value(&second).unwrap();
    let mut wrong_tenant = original_data.clone();
    wrong_tenant["scope"]["resource"]["tenant_id"] = serde_json::json!("foreign-uninstall-tenant");
    let mut wrong_id = original_data.clone();
    wrong_id["id"] = serde_json::json!(uuid::Uuid::new_v4());
    let page_request = TenantSecretCleanupPageRequest {
        tenant_id: owner.resource.tenant_id.clone(),
        extension_id: ExtensionId::new("notion-extension").unwrap(),
        after_account: None,
    };
    for (indexed_user, data) in [
        (owner.resource.user_id.as_str().to_owned(), wrong_tenant),
        ("wrong-indexed-user".to_owned(), original_data.clone()),
        (owner.resource.user_id.as_str().to_owned(), wrong_id),
    ] {
        rig.pool.get().await.unwrap().execute(
            "UPDATE brassclaw_product_auth_accounts SET user_id=$3,data=$4 WHERE tenant_id=$1 AND id=$2",
            &[&owner.resource.tenant_id.as_str(), &second.id.to_string(), &indexed_user, &data],
        ).await.unwrap();
        assert_eq!(
            service
                .cleanup_tenant_uninstall_page(page_request.clone())
                .await,
            Err(AuthProductError::CrossScopeDenied)
        );
        let after = service
            .get_account(
                CredentialAccountLookupRequest::new(owner.clone(), original.id)
                    .for_extension(page_request.extension_id.clone()),
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(after, original);
        for account in [&original, &second] {
            assert!(
                secrets
                    .matches(
                        &owner.resource,
                        account.access_secret.as_ref().unwrap(),
                        &"private original access".into()
                    )
                    .await
                    .unwrap()
            );
            assert!(
                secrets
                    .matches(
                        &owner.resource,
                        account.refresh_secret.as_ref().unwrap(),
                        &"private original refresh".into()
                    )
                    .await
                    .unwrap()
            );
        }
    }
    rig.pool.get().await.unwrap().execute(
        "UPDATE brassclaw_product_auth_accounts SET user_id=$3,data=$4 WHERE tenant_id=$1 AND id=$2",
        &[&owner.resource.tenant_id.as_str(), &second.id.to_string(), &owner.resource.user_id.as_str(), &original_data],
    ).await.unwrap();
    rig.pool.get().await.unwrap().batch_execute(
        "CREATE FUNCTION reject_tenant_uninstall_close() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'controlled tenant uninstall close rejection'; END; $$;
         CREATE TRIGGER reject_tenant_uninstall_close BEFORE UPDATE ON brassclaw_secrets FOR EACH ROW EXECUTE FUNCTION reject_tenant_uninstall_close();",
    ).await.unwrap();
    let pending = service
        .cleanup_tenant_uninstall_page(page_request.clone())
        .await
        .unwrap();
    assert!(pending.report.revoked_accounts.is_empty());
    assert!(pending.report.removed_grants.is_empty());
    let mut quarantined: Vec<_> = pending
        .report
        .quarantined_accounts
        .iter()
        .map(|q| q.account_id)
        .collect();
    quarantined.sort();
    let mut expected = vec![original.id, second.id];
    expected.sort();
    assert_eq!(quarantined, expected);
    for account in [&original, &second] {
        let after = service
            .get_account(
                CredentialAccountLookupRequest::new(owner.clone(), account.id)
                    .for_extension(page_request.extension_id.clone()),
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            &after, account,
            "failed closure preserves original account and handles"
        );
        assert!(
            secrets
                .matches(
                    &owner.resource,
                    account.access_secret.as_ref().unwrap(),
                    &"private original access".into()
                )
                .await
                .unwrap()
        );
    }
    rig.pool.get().await.unwrap().batch_execute(
        "DROP TRIGGER reject_tenant_uninstall_close ON brassclaw_secrets; DROP FUNCTION reject_tenant_uninstall_close();",
    ).await.unwrap();
    let reconciled = service
        .cleanup_tenant_uninstall_page(page_request)
        .await
        .unwrap();
    assert!(reconciled.report.quarantined_accounts.is_empty());
    let mut revoked = reconciled.report.revoked_accounts;
    revoked.sort();
    assert_eq!(revoked, expected);
    for account in [&original, &second] {
        assert!(matches!(
            secrets
                .custody(&owner.resource, account.access_secret.as_ref().unwrap())
                .await
                .unwrap()
                .unwrap()
                .state,
            SecretCustodyState::RetiredOrdinary { .. }
        ));
    }
}

fn request(scope: &AuthProductScope) -> SecretCleanupRequest {
    let mut event_scope = scope.clone();
    event_scope.resource.invocation_id = InvocationId::new();
    event_scope.surface = AuthSurface::Callback;
    SecretCleanupRequest {
        scope: event_scope,
        extension_id: ExtensionId::new("notion-extension").unwrap(),
        action: SecretCleanupAction::Uninstall,
    }
}
async fn verify_owner_boundaries<S: CredentialAccountService + SecretCleanupService>(
    service: &S,
    store: &dyn SecretStore,
) {
    let mut selected_scope = scope();
    selected_scope.resource.thread_id =
        Some(brassclaw_host_api::ThreadId::new("lifecycle-selected-thread").unwrap());
    selected_scope.session_id = Some(AuthSessionId::new("lifecycle-selected-session").unwrap());
    let selected = account(service, store, &selected_scope).await;
    let mut foreign_scopes = Vec::new();
    let mut foreign = selected_scope.clone();
    foreign.resource.user_id = UserId::new("other-lifecycle-owner").unwrap();
    foreign_scopes.push(foreign);
    let mut foreign = selected_scope.clone();
    foreign.resource.project_id =
        Some(brassclaw_host_api::ProjectId::new("other-lifecycle-project").unwrap());
    foreign_scopes.push(foreign);
    let mut foreign = selected_scope.clone();
    foreign.resource.thread_id =
        Some(brassclaw_host_api::ThreadId::new("other-lifecycle-thread").unwrap());
    foreign_scopes.push(foreign);
    let mut foreign = selected_scope.clone();
    foreign.session_id = Some(AuthSessionId::new("other-lifecycle-session").unwrap());
    foreign_scopes.push(foreign);
    let mut unselected = Vec::new();
    for foreign in foreign_scopes {
        unselected.push(account(service, store, &foreign).await);
    }
    let report = service
        .cleanup_for_lifecycle(request(&selected_scope))
        .await
        .unwrap();
    assert_eq!(report.revoked_accounts, vec![selected.id]);
    assert!(report.quarantined_accounts.is_empty());
    for original in unselected {
        let actual = service
            .get_account(
                CredentialAccountLookupRequest::new(original.scope.clone(), original.id)
                    .for_extension(ExtensionId::new("notion-extension").unwrap()),
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            actual, original,
            "a later lifecycle request cannot expand its stable owner selection"
        );
        assert!(
            store
                .matches(
                    &original.scope.resource,
                    original.access_secret.as_ref().unwrap(),
                    &"private original access".into()
                )
                .await
                .unwrap()
        );
    }
}
async fn verify<S: CredentialAccountService + SecretCleanupService>(
    service: &S,
    store: &dyn SecretStore,
    scope: &AuthProductScope,
    account: &CredentialAccount,
) {
    let report = service.cleanup_for_lifecycle(request(scope)).await.unwrap();
    assert_eq!(report.revoked_accounts, vec![account.id]);
    assert!(report.quarantined_accounts.is_empty());
    let after = service
        .get_account(
            CredentialAccountLookupRequest::new(scope.clone(), account.id)
                .for_extension(ExtensionId::new("notion-extension").unwrap()),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(after.status, CredentialAccountStatus::Revoked);
    assert!(after.access_secret.is_none() && after.refresh_secret.is_none());
    for handle in [&account.access_secret, &account.refresh_secret]
        .into_iter()
        .flatten()
    {
        let metadata = store
            .custody(&scope.resource, handle)
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(
            metadata.state,
            SecretCustodyState::RetiredOrdinary { .. }
        ));
        assert!(store.lease_once(&scope.resource, handle).await.is_err());
        assert!(
            store
                .put(
                    scope.resource.clone(),
                    handle.clone(),
                    "late replacement".into()
                )
                .await
                .is_err()
        );
    }
    let text = serde_json::to_string(&report).unwrap();
    assert!(!text.contains("lifecycle-exact-access"));
    assert!(!text.contains("private original"));
    let repeated = service.cleanup_for_lifecycle(request(scope)).await.unwrap();
    assert!(repeated.quarantined_accounts.is_empty());
    let mut deactivate = request(scope);
    deactivate.action = SecretCleanupAction::Deactivate;
    service.cleanup_for_lifecycle(deactivate).await.unwrap();
    assert_eq!(
        service
            .get_account(
                CredentialAccountLookupRequest::new(scope.clone(), account.id)
                    .for_extension(ExtensionId::new("notion-extension").unwrap())
            )
            .await
            .unwrap()
            .unwrap()
            .status,
        CredentialAccountStatus::Revoked,
        "deactivation cannot undo an already revoked account state"
    );
}
#[tokio::test]
async fn filesystem_lifecycle_keeps_account_owned_receipts_after_success_and_restart() {
    let fs = fs();
    let store: Arc<dyn SecretStore> = Arc::new(InMemorySecretStore::new());
    let scope = scope();
    let service = FilesystemAuthProductServices::new(fs.clone(), store.clone());
    let original = account(&service, store.as_ref(), &scope).await;
    verify(&service, store.as_ref(), &scope, &original).await;
    let restarted = FilesystemAuthProductServices::new(fs, store);
    assert!(
        restarted
            .cleanup_for_lifecycle(request(&scope))
            .await
            .unwrap()
            .quarantined_accounts
            .is_empty()
    );
}
#[tokio::test]
async fn filesystem_lifecycle_uses_stable_owner_and_preserves_declared_owner_boundaries() {
    let store: Arc<dyn SecretStore> = Arc::new(InMemorySecretStore::new());
    let service = FilesystemAuthProductServices::new(fs(), store.clone());
    verify_owner_boundaries(&service, store.as_ref()).await;
}
#[tokio::test]
async fn filesystem_lifecycle_rejects_duplicated_account_identity_before_any_secret_effect() {
    use brassclaw_filesystem::{CasExpectation, Entry};
    use brassclaw_host_api::ScopedPath;
    let fs = fs();
    let store: Arc<dyn SecretStore> = Arc::new(InMemorySecretStore::new());
    let service = FilesystemAuthProductServices::new(fs.clone(), store.clone());
    let scope = scope();
    let original = account(&service, store.as_ref(), &scope).await;
    // A controlled corrupt second row reuses an existing real account UUID in
    // another surface. It must not be silently deduplicated during lifecycle scan.
    let root = ScopedPath::from_trusted(format!(
        "/secrets/{}/product-auth/callback/accounts",
        scope.resource.within_agent_project_segment()
    ));
    let path = ScopedPath::from_trusted(format!("{}/{}.json", root.as_str(), original.id));
    fs.put(
        &scope.resource,
        &path,
        Entry::bytes(serde_json::to_vec(&original).unwrap()),
        CasExpectation::Absent,
    )
    .await
    .unwrap();
    assert!(
        service
            .cleanup_for_lifecycle(request(&scope))
            .await
            .is_err()
    );
    assert_eq!(
        service
            .get_account(
                CredentialAccountLookupRequest::new(scope.clone(), original.id)
                    .for_extension(ExtensionId::new("notion-extension").unwrap())
            )
            .await
            .unwrap()
            .unwrap(),
        original
    );
    assert!(
        store
            .matches(
                &scope.resource,
                original.access_secret.as_ref().unwrap(),
                &"private original access".into()
            )
            .await
            .unwrap()
    );
}
#[tokio::test]
async fn filesystem_lifecycle_covers_all_accounts_and_sessions_beyond_the_former_owner_ceiling() {
    let store: Arc<dyn SecretStore> = Arc::new(InMemorySecretStore::new());
    let service = FilesystemAuthProductServices::new(fs(), store);
    let mut owner = scope();
    owner.resource.thread_id =
        Some(brassclaw_host_api::ThreadId::new("bulk-lifecycle-thread").unwrap());
    let mut expected = std::collections::BTreeSet::new();
    let mut expected_flows = std::collections::BTreeSet::new();
    let expiry = crate::clock::observe()
        .unwrap()
        .checked_add(time::SignedDuration::minutes(10))
        .unwrap();
    // The old reader rejected either more than 1024 accounts in one root or
    // more than 1024 session roots. Neither is a lifecycle selection boundary.
    for index in 0..1025 {
        for separate_session in [false, true] {
            let mut source = owner.clone();
            if separate_session {
                source.session_id =
                    Some(AuthSessionId::new(format!("bulk-lifecycle-session-{index}")).unwrap());
            }
            let account = service
                .create_account(NewCredentialAccount {
                    scope: source.clone(),
                    provider: AuthProviderId::new("notion").unwrap(),
                    label: CredentialAccountLabel::new(format!(
                        "bulk lifecycle {index} {separate_session}"
                    ))
                    .unwrap(),
                    status: CredentialAccountStatus::PendingSetup,
                    ownership: CredentialOwnership::ExtensionOwned,
                    owner_extension: Some(ExtensionId::new("notion-extension").unwrap()),
                    granted_extensions: vec![],
                    access_secret: None,
                    access_expires_at: None,
                    refresh_secret: None,
                    scopes: vec![],
                })
                .await
                .unwrap();
            assert!(expected.insert(account.id));
            let flow = service
                .create_flow(NewAuthFlow {
                    requirement_setup: None,
                    id: None,
                    scope: source,
                    kind: AuthFlowKind::IntegrationCredential,
                    provider: AuthProviderId::new("notion").unwrap(),
                    challenge: AuthChallenge::OAuthUrl {
                        authorization_url: OAuthAuthorizationUrl::new(
                            "https://provider.invalid/authorize",
                        )
                        .unwrap(),
                        expires_at: expiry,
                    },
                    continuation: AuthContinuationRef::SetupOnly,
                    update_binding: None,
                    opaque_state_hash: None,
                    pkce_verifier_hash: None,
                    expires_at: expiry,
                })
                .await
                .unwrap();
            assert!(expected_flows.insert(flow.id));
        }
    }
    let listed = service
        .flows_for_owner(AuthFlowOwnerScope {
            tenant_id: owner.resource.tenant_id.clone(),
            user_id: owner.resource.user_id.clone(),
            agent_id: owner.resource.agent_id.clone(),
            project_id: owner.resource.project_id.clone(),
            thread_id: owner.resource.thread_id.clone().unwrap(),
        })
        .await
        .unwrap();
    assert_eq!(listed.len(), expected_flows.len());
    assert_eq!(
        listed
            .into_iter()
            .map(|flow| flow.id)
            .collect::<std::collections::BTreeSet<_>>(),
        expected_flows
    );
    let report = service
        .cleanup_for_lifecycle(request(&owner))
        .await
        .unwrap();
    assert!(report.quarantined_accounts.is_empty());
    assert_eq!(report.revoked_accounts.len(), expected.len());
    assert_eq!(
        report
            .revoked_accounts
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>(),
        expected
    );
}
#[tokio::test]
async fn filesystem_lifecycle_retains_pending_handles_and_reconciles_before_and_after_closure_failure()
 {
    for after_commit in [false, true] {
        let fs = fs();
        let store = Arc::new(crate::oauth_dcr::TestSecretFaultStore::new_at(
            usize::MAX,
            false,
        ));
        let scope = scope();
        let service = FilesystemAuthProductServices::new(fs.clone(), store.clone());
        let original = account(&service, store.as_ref(), &scope).await;
        store.fail_next_closure(after_commit);
        let report = service
            .cleanup_for_lifecycle(request(&scope))
            .await
            .unwrap();
        assert_eq!(report.quarantined_accounts.is_empty(), after_commit);
        let current = service
            .get_account(
                CredentialAccountLookupRequest::new(scope.clone(), original.id)
                    .for_extension(ExtensionId::new("notion-extension").unwrap()),
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(current.status, CredentialAccountStatus::Revoked);
        if !after_commit {
            assert_eq!(current.access_secret, original.access_secret);
            assert_eq!(current.refresh_secret, original.refresh_secret);
        }
        let restarted = FilesystemAuthProductServices::new(fs, store.clone());
        verify(&restarted, store.as_ref(), &scope, &original).await;
    }
}
#[tokio::test]
async fn filesystem_lifecycle_never_purges_a_replacement_generation_after_pending_failure() {
    let store = Arc::new(crate::oauth_dcr::TestSecretFaultStore::new_at(
        usize::MAX,
        false,
    ));
    let scope = scope();
    let service = FilesystemAuthProductServices::new(fs(), store.clone());
    let original = account(&service, store.as_ref(), &scope).await;
    store.fail_next_closure(false);
    assert!(
        !service
            .cleanup_for_lifecycle(request(&scope))
            .await
            .unwrap()
            .quarantined_accounts
            .is_empty()
    );
    let access = original.access_secret.clone().unwrap();
    store
        .put(
            scope.resource.clone(),
            access.clone(),
            "newer unselected generation".into(),
        )
        .await
        .unwrap();
    let report = service
        .cleanup_for_lifecycle(request(&scope))
        .await
        .unwrap();
    assert_eq!(report.quarantined_accounts.len(), 1);
    assert!(
        store
            .matches(
                &scope.resource,
                &access,
                &"newer unselected generation".into()
            )
            .await
            .unwrap()
    );
    let current = service
        .get_account(
            CredentialAccountLookupRequest::new(scope.clone(), original.id)
                .for_extension(ExtensionId::new("notion-extension").unwrap()),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(current.access_secret, Some(access));
    assert_eq!(current.status, CredentialAccountStatus::Revoked);
}
#[cfg(feature = "skills-db")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_lifecycle_commits_account_and_exact_secret_closures_together_with_ack_readback() {
    use brassclaw_pg::test_support::{AckCutRule, AckCutTransport};
    use secrecy::ExposeSecret;
    let rig = crate::runtime::test_pg::native_pg::NativePostgres::start().await;
    rig.pool
        .get()
        .await
        .unwrap()
        .batch_execute(crate::pg_auth_product_services::MIGRATIONS)
        .await
        .unwrap();
    let store = Arc::new(
        brassclaw_secrets::PgSecretStore::new(
            rig.pool.as_ref().clone(),
            "controlled-native-lifecycle-master-key".into(),
            "native-lifecycle-custody",
        )
        .unwrap(),
    );
    let plain = crate::pg_auth_product_services::PgAuthProductServices::new(
        rig.pool.clone(),
        store.clone(),
    );
    let scope = scope();
    let original = account(&plain, store.as_ref(), &scope).await;
    let transport =
        AckCutTransport::start(rig.url.expose_secret(), vec![AckCutRule::next_commit(1)])
            .await
            .unwrap();
    let writer = crate::pg_auth_product_services::PgAuthProductServices::new(
        transport.pool.clone(),
        store.clone(),
    );
    transport.arm(1).unwrap();
    verify(&writer, store.as_ref(), &scope, &original).await;
    assert_eq!(transport.cut_count(), 1);
    let client = rig.pool.get().await.unwrap();
    let row = client
        .query_one(
            "SELECT data,revision FROM brassclaw_product_auth_accounts WHERE id=$1",
            &[&original.id.to_string()],
        )
        .await
        .unwrap();
    let data: serde_json::Value = row.get(0);
    let revision: i64 = row.get(1);
    assert_eq!(data["auth_lifecycle_cleanup"].as_array().unwrap().len(), 1);
    assert_eq!(
        data["auth_lifecycle_cleanup"][0]["targets"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    plain.cleanup_for_lifecycle(request(&scope)).await.unwrap();
    assert_eq!(
        client
            .query_one(
                "SELECT revision FROM brassclaw_product_auth_accounts WHERE id=$1",
                &[&original.id.to_string()]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        revision,
        "repeat/readback of finished cleanup makes no new account revision"
    );
    verify_owner_boundaries(&plain, store.as_ref()).await;
}

#[cfg(feature = "skills-db")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_lifecycle_unknown_ack_cannot_report_a_replacement_generation_revoked() {
    use brassclaw_pg::test_support::{AckBoundary, AckCutRule, AckCutTransport};
    use secrecy::ExposeSecret;
    use std::time::Duration;
    let rig = crate::runtime::test_pg::native_pg::NativePostgres::start().await;
    rig.pool
        .get()
        .await
        .unwrap()
        .batch_execute(crate::pg_auth_product_services::MIGRATIONS)
        .await
        .unwrap();
    let store = Arc::new(
        brassclaw_secrets::PgSecretStore::new(
            rig.pool.as_ref().clone(),
            "controlled-native-lifecycle-replacement-master-key".into(),
            "native-lifecycle-replacement",
        )
        .unwrap(),
    );
    let plain = crate::pg_auth_product_services::PgAuthProductServices::new(
        rig.pool.clone(),
        store.clone(),
    );
    let scope = scope();
    let original = account(&plain, store.as_ref(), &scope).await;
    let replacement_handle =
        SecretHandle::new(format!("lifecycle-replacement-{}", uuid::Uuid::new_v4())).unwrap();
    store
        .put(
            scope.resource.clone(),
            replacement_handle.clone(),
            "newer unselected account material".into(),
        )
        .await
        .unwrap();
    let transport = AckCutTransport::start(
        rig.url.expose_secret(),
        vec![AckCutRule::next_commit(1).hold()],
    )
    .await
    .unwrap();
    transport.pool.resize(1);
    let backend_pid: i32 = transport
        .pool
        .get()
        .await
        .unwrap()
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    let mut ticket = transport.arm_hold(1, backend_pid).unwrap();
    let writer = crate::pg_auth_product_services::PgAuthProductServices::new(
        transport.pool.clone(),
        store.clone(),
    );
    let event = request(&scope);
    let cleanup = tokio::spawn(async move { writer.cleanup_for_lifecycle(event).await });
    let held = tokio::time::timeout(Duration::from_secs(30), ticket.wait_held())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(held.backend_pid, backend_pid);
    assert_eq!(held.boundary, AckBoundary::Commit);
    let committed = plain
        .account_record(&scope, original.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(committed.status, CredentialAccountStatus::Revoked);
    assert!(committed.access_secret.is_none() && committed.refresh_secret.is_none());
    let replacement = plain
        .compare_and_update_account(
            &committed,
            NewCredentialAccount {
                scope: committed.scope.clone(),
                provider: committed.provider.clone(),
                label: committed.label.clone(),
                status: CredentialAccountStatus::Configured,
                ownership: committed.ownership,
                owner_extension: committed.owner_extension.clone(),
                granted_extensions: committed.granted_extensions.clone(),
                access_secret: Some(replacement_handle.clone()),
                access_expires_at: None,
                refresh_secret: None,
                scopes: committed.scopes.clone(),
            },
        )
        .await
        .unwrap();
    // Abandon the observed real COMMIT ACK. This closes the selected wire
    // session; it does not fabricate a successful response or use a delay.
    drop(ticket);
    let report = tokio::time::timeout(Duration::from_secs(30), cleanup)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(report.revoked_accounts.is_empty());
    assert!(report.removed_grants.is_empty());
    assert_eq!(report.quarantined_accounts.len(), 1);
    assert_eq!(report.quarantined_accounts[0].account_id, original.id);
    assert_eq!(
        plain.account_record(&scope, original.id).await.unwrap(),
        Some(replacement)
    );
    assert!(
        store
            .matches(
                &scope.resource,
                &replacement_handle,
                &"newer unselected account material".into()
            )
            .await
            .unwrap()
    );
    for handle in [&original.access_secret, &original.refresh_secret]
        .into_iter()
        .flatten()
    {
        assert!(matches!(
            store
                .custody(&scope.resource, handle)
                .await
                .unwrap()
                .unwrap()
                .state,
            SecretCustodyState::RetiredOrdinary { .. }
        ));
    }
    let retained: i32 = rig.pool.get().await.unwrap().query_one(
        "SELECT jsonb_array_length(data->'auth_lifecycle_cleanup') FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2",
        &[&scope.resource.tenant_id.as_str(), &original.id.to_string()],
    ).await.unwrap().get(0);
    assert_eq!(
        retained, 1,
        "the real publisher preserves the historical original receipt"
    );
    transport.shutdown().await.unwrap();
}

#[cfg(feature = "skills-db")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_lifecycle_rejected_secret_close_rolls_back_account_and_keeps_original_handles() {
    let rig = crate::runtime::test_pg::native_pg::NativePostgres::start().await;
    rig.pool
        .get()
        .await
        .unwrap()
        .batch_execute(crate::pg_auth_product_services::MIGRATIONS)
        .await
        .unwrap();
    let store = Arc::new(
        brassclaw_secrets::PgSecretStore::new(
            rig.pool.as_ref().clone(),
            "controlled-native-lifecycle-rollback-key".into(),
            "native-lifecycle-rollback",
        )
        .unwrap(),
    );
    let service = crate::pg_auth_product_services::PgAuthProductServices::new(
        rig.pool.clone(),
        store.clone(),
    );
    let scope = scope();
    let original = account(&service, store.as_ref(), &scope).await;
    let client = rig.pool.get().await.unwrap();
    client.batch_execute("CREATE FUNCTION reject_lifecycle_close() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'controlled lifecycle close rejection'; END; $$; CREATE TRIGGER reject_lifecycle_close BEFORE UPDATE ON brassclaw_secrets FOR EACH ROW EXECUTE FUNCTION reject_lifecycle_close();").await.unwrap();
    let report = service
        .cleanup_for_lifecycle(request(&scope))
        .await
        .unwrap();
    assert!(report.revoked_accounts.is_empty());
    assert_eq!(report.quarantined_accounts.len(), 1);
    let actual = service
        .get_account(
            CredentialAccountLookupRequest::new(scope.clone(), original.id)
                .for_extension(ExtensionId::new("notion-extension").unwrap()),
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        actual, original,
        "failed secret closure cannot commit handle removal or account revocation"
    );
    assert!(
        store
            .matches(
                &scope.resource,
                original.access_secret.as_ref().unwrap(),
                &"private original access".into()
            )
            .await
            .unwrap()
    );
    client.batch_execute("DROP TRIGGER reject_lifecycle_close ON brassclaw_secrets; DROP FUNCTION reject_lifecycle_close();").await.unwrap();
    verify(&service, store.as_ref(), &scope, &original).await;
}
