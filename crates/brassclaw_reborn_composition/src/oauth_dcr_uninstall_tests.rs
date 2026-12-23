//! Actual native account/removal/flow/secret owners; provider responses remain
//! controlled external inputs. This is not public uninstall or live issuer proof.
#![cfg(test)]

use super::super::cleanup_tests::CleanupEgress;
use super::*;
use brassclaw_auth::{
    CredentialAccountService, CredentialAccountStatus, CredentialOwnership, DcrCleanupReason,
    DcrCleanupState, NewCredentialAccount, SecretCleanupService, TenantSecretCleanupPageRequest,
};
use brassclaw_extensions::ExtensionRemovalProgress;

#[path = "oauth_dcr_local_retirement_tests.rs"]
mod local_retirement;

struct Completed {
    fixture: Fixture,
    state: DcrRegistrationState,
    egress: Arc<CleanupEgress>,
}

impl Completed {
    async fn new(owned: bool, unknown_delete: bool) -> Self {
        Self::with_ownership(
            owned.then_some(CredentialOwnership::ExtensionOwned),
            unknown_delete,
        )
        .await
    }

    async fn with_ownership(ownership: Option<CredentialOwnership>, unknown_delete: bool) -> Self {
        let mut f = Fixture::new().await;
        let egress = Arc::new(CleanupEgress::new(204, b"", unknown_delete));
        let mut provider = f.provider.as_ref().clone();
        provider.egress = egress.clone();
        provider.obligation_handler = Arc::new(super::super::tests::TestObligationHandler);
        *provider.metadata_cache.write().await = Some(CachedAuthorizationServerMetadata {
            metadata: AuthorizationServerMetadata {
                authorization_endpoint: "https://oauth.notion.com/authorize".into(),
                token_endpoint: "https://oauth.notion.com/token".into(),
                registration_endpoint: "https://oauth.notion.com/register".into(),
            },
            stored_at: Instant::now(),
            ttl_secs: 120,
        });
        f.provider = Arc::new(provider);
        if let Some(ownership) = ownership {
            let account = f
                .auth
                .create_account(NewCredentialAccount {
                    scope: f.request.scope.clone(),
                    provider: AuthProviderId::new(f.provider.spec.provider_id).unwrap(),
                    label: f.request.account_label.clone(),
                    status: CredentialAccountStatus::Missing,
                    ownership,
                    owner_extension: (ownership == CredentialOwnership::ExtensionOwned)
                        .then(|| f.installation.extension_id().clone()),
                    granted_extensions: if ownership == CredentialOwnership::ExtensionOwned {
                        vec![]
                    } else {
                        vec![f.installation.extension_id().clone()]
                    },
                    access_secret: None,
                    access_expires_at: None,
                    refresh_secret: None,
                    scopes: vec![],
                })
                .await
                .unwrap();
            f.request.update_binding = Some(
                brassclaw_auth::CredentialAccountUpdateBinding::from_projection(
                    &account.projection().unwrap(),
                ),
            );
        }
        let state = f.prepare(&f.request).await.unwrap();
        let state=f.returned_with_body(state,br#"{"client_id":"controlled-installed-dcr-client","registration_access_token":"registration-token","registration_client_uri":"https://oauth.notion.com/register/dcr-client"}"#.to_vec()).await;
        f.finish(state.clone()).await.unwrap();
        let brassclaw_auth::OAuthCallbackAdmission::Dispatch(dispatched) = f
            .auth
            .claim_oauth_callback(&f.request.scope, callback(&state.action.original))
            .await
            .unwrap()
        else {
            panic!("first actual callback claim");
        };
        let flow = f
            .auth
            .complete_oauth_callback(&f.request.scope, callback_returned(&f, &dispatched).await)
            .await
            .unwrap();
        assert_eq!(flow.status, AuthFlowStatus::Completed);
        let state = f
            .auth
            .read_dcr_registration(&f.request.scope, flow.id)
            .await
            .unwrap()
            .unwrap();
        assert!(state.action.uninstall_cleanup.is_none());
        Self {
            fixture: f,
            state,
            egress,
        }
    }

    async fn claim(&self) -> brassclaw_extensions::ExtensionRemoval {
        let f = &self.fixture;
        f.installations
            .claim_removal(ExtensionRemovalRequest {
                scope: f.request.scope.resource.clone(),
                installation_id: f.installation.installation_id().clone(),
                generation: f.installation.generation().unwrap(),
            })
            .await
            .unwrap()
    }

    async fn cleanup_accounts(&self) -> brassclaw_extensions::ExtensionRemoval {
        let original = self.claim().await;
        let f = &self.fixture;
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
                original.removal_id(),
                original.revision(),
                ExtensionRemovalProgress::Accounts { next_account: None },
            )
            .await
            .unwrap()
    }

    fn reopened(&self) -> Arc<PgAuthProductServices> {
        Arc::new(PgAuthProductServices::new(
            self.fixture.native.pool.clone(),
            self.fixture.secrets.clone(),
        ))
    }
}

#[tokio::test]
async fn native_completed_dcr_requires_confirmed_account_cleanup_before_original_retirement() {
    let c = Completed::new(true, false).await;
    let f = &c.fixture;
    let original = &c.state.action.original;
    assert!(
        f.auth
            .require_dcr_uninstall_cleanup(original, uuid::Uuid::new_v4())
            .await
            .is_err()
    );
    let removal = c.claim().await;
    assert!(
        f.auth
            .require_dcr_uninstall_cleanup(original, removal.removal_id())
            .await
            .is_err()
    );
    let manager: Arc<dyn AuthFlowManager> = f.auth.clone();
    f.provider
        .cleanup_original_registration(&manager, c.state.clone())
        .await
        .unwrap();
    assert_eq!(c.egress.effect_counts(), (0, 0));
    let removal = c.cleanup_accounts().await;
    let selected = f
        .auth
        .require_dcr_uninstall_cleanup(original, removal.removal_id())
        .await
        .unwrap();
    assert_eq!(
        selected.flow, c.state.flow,
        "completed callback remains immutable"
    );
    assert_eq!(
        selected
            .action
            .uninstall_cleanup
            .as_ref()
            .unwrap()
            .removal_id,
        removal.removal_id()
    );
    assert!(matches!(
        selected.action.cleanup,
        DcrCleanupState::Required {
            reason: DcrCleanupReason::Uninstalled,
            ..
        }
    ));
    let reopened = c.reopened();
    let manager: Arc<dyn AuthFlowManager> = reopened.clone();
    f.provider
        .cleanup_original_registration(&manager, selected)
        .await
        .unwrap();
    let after = reopened
        .read_dcr_registration(&f.request.scope, original.flow_id)
        .await
        .unwrap()
        .unwrap();
    assert!(after.action.cleanup.remote_confirmed());
    assert!(after.action.retirement.as_ref().unwrap().confirmed());
    assert_eq!(after.flow, c.state.flow);
    assert_eq!(c.egress.effect_counts(), (0, 1));
    assert_eq!(
        reopened
            .require_dcr_uninstall_cleanup(original, removal.removal_id())
            .await
            .unwrap(),
        after
    );
    assert!(
        reopened
            .require_dcr_uninstall_cleanup(original, uuid::Uuid::new_v4())
            .await
            .is_err()
    );
    f.provider
        .cleanup_original_registration(&manager, after.clone())
        .await
        .unwrap();
    assert_eq!(c.egress.effect_counts(), (0, 1));
    assert_eq!(
        reopened
            .read_dcr_registration(&f.request.scope, original.flow_id)
            .await
            .unwrap(),
        Some(after)
    );
}

#[tokio::test]
async fn native_completed_dcr_preserves_user_reusable_registration_and_material() {
    let c = Completed::new(false, false).await;
    let f = &c.fixture;
    let original = &c.state.action.original;
    let before = f
        .secrets
        .custody(&original.scope.resource, &original.preparation.handle)
        .await
        .unwrap()
        .unwrap();
    let removal = c.cleanup_accounts().await;
    assert!(
        f.auth
            .require_dcr_uninstall_cleanup(original, removal.removal_id())
            .await
            .is_err()
    );
    let manager: Arc<dyn AuthFlowManager> = c.reopened();
    f.provider
        .cleanup_original_registration(&manager, c.state.clone())
        .await
        .unwrap();
    assert_eq!(c.egress.effect_counts(), (0, 0));
    assert_eq!(
        f.secrets
            .custody(&original.scope.resource, &original.preparation.handle)
            .await
            .unwrap(),
        Some(before)
    );
    assert_eq!(
        manager
            .read_dcr_registration(&f.request.scope, original.flow_id)
            .await
            .unwrap(),
        Some(c.state)
    );
}

#[tokio::test]
async fn native_completed_dcr_unknown_delete_retains_effect_and_never_replays() {
    let c = Completed::new(true, true).await;
    let f = &c.fixture;
    let removal = c.cleanup_accounts().await;
    let original = &c.state.action.original;
    let selected = f
        .auth
        .require_dcr_uninstall_cleanup(original, removal.removal_id())
        .await
        .unwrap();
    let manager: Arc<dyn AuthFlowManager> = f.auth.clone();
    let _ = f
        .provider
        .cleanup_original_registration(&manager, selected)
        .await;
    let actual = c
        .reopened()
        .read_dcr_registration(&f.request.scope, original.flow_id)
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        actual.action.cleanup,
        DcrCleanupState::Unknown { .. }
    ));
    assert!(actual.action.retirement.is_none());
    assert!(!actual.action.cleanup.remote_confirmed());
    let manager: Arc<dyn AuthFlowManager> = c.reopened();
    f.provider
        .cleanup_original_registration(&manager, actual.clone())
        .await
        .unwrap();
    assert_eq!(c.egress.effect_counts(), (0, 1));
    assert_eq!(
        manager
            .read_dcr_registration(&f.request.scope, original.flow_id)
            .await
            .unwrap(),
        Some(actual)
    );
    assert!(!c.claim().await.auth_originals_complete());
}

#[tokio::test]
async fn native_completed_dcr_uninstall_receipt_rolls_back_a_suppressed_flow_write() {
    let c = Completed::new(true, false).await;
    let f = &c.fixture;
    let removal = c.cleanup_accounts().await;
    let original = &c.state.action.original;
    let client = f.native.pool.get().await.unwrap();
    client.batch_execute("CREATE FUNCTION suppress_fixture_dcr_uninstall() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.data #> '{auth_custody,dcr_registration,uninstall_cleanup}' IS NOT NULL THEN RETURN NULL; END IF; RETURN NEW; END $$;
        CREATE TRIGGER suppress_fixture_dcr_uninstall BEFORE UPDATE ON brassclaw_product_auth_flows FOR EACH ROW EXECUTE FUNCTION suppress_fixture_dcr_uninstall();").await.unwrap();
    assert!(
        f.auth
            .require_dcr_uninstall_cleanup(original, removal.removal_id())
            .await
            .is_err()
    );
    assert_eq!(
        f.auth
            .read_dcr_registration(&f.request.scope, original.flow_id)
            .await
            .unwrap(),
        Some(c.state.clone())
    );
    client
        .batch_execute(
            "DROP TRIGGER suppress_fixture_dcr_uninstall ON brassclaw_product_auth_flows",
        )
        .await
        .unwrap();
    assert!(
        f.auth
            .require_dcr_uninstall_cleanup(original, removal.removal_id())
            .await
            .unwrap()
            .action
            .uninstall_cleanup
            .is_some()
    );
    assert_eq!(c.egress.effect_counts(), (0, 0));
}

#[tokio::test]
async fn native_completed_dcr_uninstall_lost_commit_reply_reads_original_without_dispatch() {
    use brassclaw_pg::test_support::{AckCutRule, AckCutTransport};
    let c = Completed::new(true, false).await;
    let f = &c.fixture;
    let removal = c.cleanup_accounts().await;
    let original = &c.state.action.original;
    let transport = AckCutTransport::start(
        f.native.url.expose_secret(),
        vec![AckCutRule::next_commit(1)],
    )
    .await
    .unwrap();
    let writer = PgAuthProductServices::new(transport.pool.clone(), f.secrets.clone());
    transport.arm(1).unwrap();
    assert!(
        writer
            .require_dcr_uninstall_cleanup(original, removal.removal_id())
            .await
            .is_err()
    );
    assert_eq!(transport.cut_count(), 1);
    let reopened = c.reopened();
    let actual = reopened
        .require_dcr_uninstall_cleanup(original, removal.removal_id())
        .await
        .unwrap();
    assert_eq!(actual.flow, c.state.flow);
    assert!(matches!(
        actual.action.cleanup,
        DcrCleanupState::Required {
            reason: DcrCleanupReason::Uninstalled,
            ..
        }
    ));
    assert_eq!(
        reopened
            .require_dcr_uninstall_cleanup(original, removal.removal_id())
            .await
            .unwrap(),
        actual
    );
    assert_eq!(c.egress.effect_counts(), (0, 0));
    transport.shutdown().await.unwrap();
}

#[tokio::test]
async fn native_completed_dcr_uninstall_competing_owners_keep_one_disposition() {
    let c = Completed::new(true, false).await;
    let f = &c.fixture;
    let removal = c.cleanup_accounts().await;
    let original = c.state.action.original.clone();
    let mut observer = f.native.pool.get().await.unwrap();
    let blocker: i32 = observer
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    let tx = observer.transaction().await.unwrap();
    let before:i64=tx.query_one("SELECT revision FROM brassclaw_product_auth_flows WHERE tenant_id=$1 AND id=$2 FOR UPDATE",
        &[&original.scope.resource.tenant_id.as_str(),&original.flow_id.to_string()]).await.unwrap().get(0);
    let a = c.reopened();
    let b = c.reopened();
    let rid = removal.removal_id();
    let oa = original.clone();
    let ob = original.clone();
    let first = tokio::spawn(async move { a.require_dcr_uninstall_cleanup(&oa, rid).await });
    let second = tokio::spawn(async move { b.require_dcr_uninstall_cleanup(&ob, rid).await });
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let client = f.native.pool.get().await.unwrap();
            // PostgreSQL may queue the second writer behind the first writer.
            // Both must reach this held original, directly or through that
            // actual row-lock queue, before the observer releases it.
            let count: i64 = client
                .query_one(
                    "WITH RECURSIVE waiters(pid) AS (
                        SELECT pid FROM pg_stat_activity
                        WHERE datname=current_database() AND $1=ANY(pg_blocking_pids(pid))
                        UNION
                        SELECT a.pid FROM pg_stat_activity a JOIN waiters w
                        ON w.pid=ANY(pg_blocking_pids(a.pid))
                        WHERE a.datname=current_database()
                     ) SELECT count(*) FROM waiters",
                    &[&blocker],
                )
                .await
                .unwrap()
                .get(0);
            assert!(!first.is_finished());
            assert!(!second.is_finished());
            if count == 2 {
                break;
            }
            assert!(count < 2);
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("both actual native flow writers waited for their row lock");
    tx.commit().await.unwrap();
    let first = first.await.unwrap().unwrap();
    let second = second.await.unwrap().unwrap();
    assert_eq!(first, second);
    let after: i64 = observer
        .query_one(
            "SELECT revision FROM brassclaw_product_auth_flows WHERE tenant_id=$1 AND id=$2",
            &[
                &original.scope.resource.tenant_id.as_str(),
                &original.flow_id.to_string(),
            ],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(after, before + 1);
    assert_eq!(c.egress.effect_counts(), (0, 0));
}

#[tokio::test]
async fn native_completed_dcr_uninstall_rejects_missing_or_unauthenticated_account_receipts() {
    let c = Completed::new(true, false).await;
    let f = &c.fixture;
    let removal = c.cleanup_accounts().await;
    let original = &c.state.action.original;
    let account_id = c.state.flow.credential_account_id.unwrap();
    let client = f.native.pool.get().await.unwrap();
    let account: serde_json::Value = client
        .query_one(
            "SELECT data FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2",
            &[
                &original.scope.resource.tenant_id.as_str(),
                &account_id.to_string(),
            ],
        )
        .await
        .unwrap()
        .get(0);
    client.execute("UPDATE brassclaw_product_auth_accounts SET data=data-'auth_lifecycle_cleanup' WHERE tenant_id=$1 AND id=$2",
        &[&original.scope.resource.tenant_id.as_str(),&account_id.to_string()]).await.unwrap();
    assert!(
        f.auth
            .require_dcr_uninstall_cleanup(original, removal.removal_id())
            .await
            .is_err()
    );
    client
        .execute(
            "UPDATE brassclaw_product_auth_accounts SET data=$3 WHERE tenant_id=$1 AND id=$2",
            &[
                &original.scope.resource.tenant_id.as_str(),
                &account_id.to_string(),
                &account,
            ],
        )
        .await
        .unwrap();
    let target: crate::credential_cleanup_custody::CredentialCleanupReceipt =
        serde_json::from_value(account["auth_lifecycle_cleanup"][0].clone()).unwrap();
    let selected = &target.targets[0];
    // Keep a syntactically confirmed receipt with an untrue closure reference.
    // The actual authenticated closure must remain unchanged.
    assert!(crate::credential_cleanup_custody::same_secret_owner(
        &selected.scope,
        &original.scope.resource,
    ));
    let actual = f
        .secrets
        .custody(&selected.scope, &selected.handle)
        .await
        .unwrap()
        .unwrap();
    let mut corrupt = account.clone();
    corrupt["auth_lifecycle_cleanup"][0]["targets"][0]["confirmed"] =
        serde_json::json!("not-the-authenticated-closure");
    client
        .execute(
            "UPDATE brassclaw_product_auth_accounts SET data=$3 WHERE tenant_id=$1 AND id=$2",
            &[
                &original.scope.resource.tenant_id.as_str(),
                &account_id.to_string(),
                &corrupt,
            ],
        )
        .await
        .unwrap();
    assert!(
        f.auth
            .require_dcr_uninstall_cleanup(original, removal.removal_id())
            .await
            .is_err()
    );
    assert_eq!(
        f.secrets
            .custody(&selected.scope, &selected.handle)
            .await
            .unwrap(),
        Some(actual)
    );
    assert_eq!(
        f.auth
            .read_dcr_registration(&f.request.scope, original.flow_id)
            .await
            .unwrap(),
        Some(c.state)
    );
    assert_eq!(c.egress.effect_counts(), (0, 0));
}

#[tokio::test]
async fn native_completed_dcr_preserves_shared_account_and_its_registration() {
    // System accounts cannot satisfy an extension requirement. Their material
    // preservation is covered by the native tenant-uninstall regression.
    let ownership = CredentialOwnership::SharedAdminManaged;
    let c = Completed::with_ownership(Some(ownership), false).await;
    let f = &c.fixture;
    let original = &c.state.action.original;
    let account_id = c.state.flow.credential_account_id.unwrap();
    let before_account: brassclaw_auth::CredentialAccount = {
        let client = f.native.pool.get().await.unwrap();
        let data: serde_json::Value = client
            .query_one(
                "SELECT data FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2",
                &[
                    &original.scope.resource.tenant_id.as_str(),
                    &account_id.to_string(),
                ],
            )
            .await
            .unwrap()
            .get(0);
        serde_json::from_value(data).unwrap()
    };
    let lookup = || {
        brassclaw_auth::CredentialAccountLookupRequest::new(f.request.scope.clone(), account_id)
            .for_extension(f.installation.extension_id().clone())
    };
    if ownership == CredentialOwnership::SharedAdminManaged {
        assert!(f.auth.get_account(lookup()).await.unwrap().is_some());
    }
    let mut material_before = Vec::new();
    for handle in [
        &before_account.access_secret,
        &before_account.refresh_secret,
    ]
    .into_iter()
    .flatten()
    {
        let reference = f
            .secrets
            .record_reference(&before_account.scope.resource, handle)
            .await
            .unwrap()
            .unwrap();
        material_before.push((handle.clone(), reference));
    }
    assert!(!material_before.is_empty());
    let before = f
        .secrets
        .custody(&original.scope.resource, &original.preparation.handle)
        .await
        .unwrap()
        .unwrap();
    let removal = c.cleanup_accounts().await;
    assert!(
        f.auth
            .require_dcr_uninstall_cleanup(original, removal.removal_id())
            .await
            .is_err()
    );
    // The removed extension has no credential read grant. Inspect this
    // fixture's native owner metadata to prove preservation; granting a
    // user lookup here would change the authorization contract under test.
    assert!(matches!(
        f.auth.get_account(lookup()).await,
        Err(AuthProductError::CrossScopeDenied)
    ));
    let account: brassclaw_auth::CredentialAccount = {
        let client = f.native.pool.get().await.unwrap();
        let data: serde_json::Value = client
            .query_one(
                "SELECT data FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2",
                &[
                    &original.scope.resource.tenant_id.as_str(),
                    &account_id.to_string(),
                ],
            )
            .await
            .unwrap()
            .get(0);
        serde_json::from_value(data).unwrap()
    };
    assert_eq!(account.scope, before_account.scope);
    assert_eq!(account.access_secret, before_account.access_secret);
    assert_eq!(account.refresh_secret, before_account.refresh_secret);
    for (handle, reference) in material_before {
        assert_eq!(
            f.secrets
                .record_reference(&account.scope.resource, &handle)
                .await
                .unwrap(),
            Some(reference),
            "preserved account material keeps its actual encrypted generation"
        );
    }
    assert_eq!(account.ownership, ownership);
    assert_eq!(account.status, CredentialAccountStatus::Configured);
    assert!(account.access_secret.is_some());
    assert!(
        !account
            .granted_extensions
            .contains(f.installation.extension_id())
    );
    let manager: Arc<dyn AuthFlowManager> = c.reopened();
    f.provider
        .cleanup_original_registration(&manager, c.state.clone())
        .await
        .unwrap();
    assert_eq!(c.egress.effect_counts(), (0, 0));
    assert_eq!(
        f.secrets
            .custody(&original.scope.resource, &original.preparation.handle)
            .await
            .unwrap(),
        Some(before)
    );
}

#[tokio::test]
async fn native_completed_dcr_rejects_forged_uninstall_dispositions_and_keeps_old_original_shape() {
    let c = Completed::new(true, false).await;
    let f = &c.fixture;
    let historical = serde_json::to_value(&c.state.action).unwrap();
    assert!(historical.get("uninstall_cleanup").is_none());
    assert_eq!(
        serde_json::from_value::<brassclaw_auth::DcrRegistrationAction>(historical).unwrap(),
        c.state.action
    );
    let removal = c.cleanup_accounts().await;
    let original = &c.state.action.original;
    let saved = f
        .auth
        .require_dcr_uninstall_cleanup(original, removal.removal_id())
        .await
        .unwrap();
    let client = f.native.pool.get().await.unwrap();
    let document: serde_json::Value = client
        .query_one(
            "SELECT data FROM brassclaw_product_auth_flows WHERE tenant_id=$1 AND id=$2",
            &[
                &original.scope.resource.tenant_id.as_str(),
                &original.flow_id.to_string(),
            ],
        )
        .await
        .unwrap()
        .get(0);
    let mut malformed = document.clone();
    malformed["auth_custody"]["dcr_registration"]["uninstall_cleanup"]["account_cleanup_sha256"] =
        serde_json::json!("bad-digest");
    let mut absent = document.clone();
    absent["auth_custody"]["dcr_registration"]
        .as_object_mut()
        .unwrap()
        .remove("uninstall_cleanup");
    let mut no_effect = document.clone();
    no_effect["auth_custody"]["dcr_registration"]["cleanup"] = serde_json::json!({"kind":"not_registered","reason":"uninstalled","requested_at":crate::clock::observe().unwrap()});
    for candidate in [malformed, absent, no_effect] {
        client
            .execute(
                "UPDATE brassclaw_product_auth_flows SET data=$3 WHERE tenant_id=$1 AND id=$2",
                &[
                    &original.scope.resource.tenant_id.as_str(),
                    &original.flow_id.to_string(),
                    &candidate,
                ],
            )
            .await
            .unwrap();
        assert!(
            c.reopened()
                .read_dcr_registration(&f.request.scope, original.flow_id)
                .await
                .is_err()
        );
    }
    client
        .execute(
            "UPDATE brassclaw_product_auth_flows SET data=$3 WHERE tenant_id=$1 AND id=$2",
            &[
                &original.scope.resource.tenant_id.as_str(),
                &original.flow_id.to_string(),
                &document,
            ],
        )
        .await
        .unwrap();
    assert_eq!(
        c.reopened()
            .read_dcr_registration(&f.request.scope, original.flow_id)
            .await
            .unwrap(),
        Some(saved)
    );
    let unsupported = brassclaw_auth::InMemoryAuthProductServices::new();
    assert_eq!(
        unsupported
            .require_dcr_uninstall_cleanup(original, removal.removal_id())
            .await,
        Err(AuthProductError::BackendUnavailable)
    );
    assert_eq!(c.egress.effect_counts(), (0, 0));
}
