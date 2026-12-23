//! Actual managed manual Auth publication and installation removal races.
#![cfg(test)]

#[path = "pg_auth_manual_uninstall_tests.rs"]
mod uninstall;

use super::*;
use brassclaw_auth::{AuthContinuationRef, AuthSurface, CredentialRequirementSetup};
use brassclaw_extensions::{
    ExtensionActivationState, ExtensionInstallationId, ExtensionInstallationStore,
    ExtensionManifestRef, ExtensionRemovalRequest,
};
use brassclaw_host_api::{InvocationId, ResourceScope, UserId};
use std::time::Duration;

struct Fixture {
    native: crate::runtime::test_pg::native_pg::NativePostgres,
    auth: Arc<PgAuthProductServices>,
    installations: Arc<PgExtensionInstallationStore>,
    installation: ExtensionInstallation,
    request: ManualTokenSetupRequest,
    identity: ManualTokenSetupIdentity,
}
impl Fixture {
    async fn new() -> Self {
        let native = crate::runtime::test_pg::native_pg::NativePostgres::start().await;
        run_auth_migrations(&native.pool).await.unwrap();
        let scope = AuthProductScope::new(
            ResourceScope::local_default(
                UserId::new("managed-manual-owner").unwrap(),
                InvocationId::new(),
            )
            .unwrap(),
            AuthSurface::Web,
        );
        let catalog =
            crate::available_extensions::AvailableExtensionCatalog::from_first_party_assets()
                .unwrap();
        let available = catalog.search("").next().unwrap();
        let (manifest, hash) = crate::extension_lifecycle::prepare_manifest(available).unwrap();
        let installation = ExtensionInstallation::new(
            ExtensionInstallationId::new("managed-manual-fixture").unwrap(),
            available.package.id.clone(),
            ExtensionActivationState::Installed,
            ExtensionManifestRef::new(available.package.id.clone(), Some(hash)),
            vec![],
            crate::clock::observe().unwrap(),
        )
        .unwrap();
        // Only installation identity is used. This controlled Auth usage does
        // not qualify or execute any capability declared by the real package.
        let installations = Arc::new(
            PgExtensionInstallationStore::new(
                native.pool.clone(),
                scope.resource.tenant_id.as_str(),
            )
            .with_canonical_manifests(vec![manifest.clone()]),
        );
        installations
            .upsert_manifest_and_installation(manifest, installation.clone())
            .await
            .unwrap();
        let auth = Arc::new(PgAuthProductServices::new(
            native.pool.clone(),
            Arc::new(
                PgSecretStore::new(
                    native.pool.as_ref().clone(),
                    "managed-manual-fixture-encryption-key".into(),
                    "managed-manual-fixture",
                )
                .unwrap(),
            ),
        ));
        let usage = crate::webui_extension_credentials::test_requirement(
            "managed-manual-provider",
            installation.extension_id().as_str(),
            "manual-token",
            &[],
        );
        let setup = CredentialRequirementSetup::new(&scope, usage, None).unwrap();
        let request = ManualTokenSetupRequest {
            requirement_setup: Some(Box::new(setup)),
            scope,
            provider: AuthProviderId::new("managed-manual-provider").unwrap(),
            label: CredentialAccountLabel::new("Managed manual fixture").unwrap(),
            continuation: AuthContinuationRef::SetupOnly,
            update_binding: None,
            expires_at: crate::clock::observe()
                .unwrap()
                .checked_add(time::SignedDuration::minutes(5))
                .unwrap(),
        };
        Self {
            native,
            auth,
            installations,
            installation,
            request,
            identity: ManualTokenSetupIdentity::default(),
        }
    }
    async fn setup(&self) -> Result<AuthFlowRecord, AuthProductError> {
        self.auth
            .request_original_installed_manual_token_flow(
                self.identity,
                self.request.clone(),
                &self.installation,
            )
            .await
    }
    async fn bind_owned_account(&mut self) -> CredentialAccount {
        // A pre-existing owned row is not itself installation provenance. The
        // selected setup operation determines whether it captures an origin.
        let account = self
            .auth
            .create_account(NewCredentialAccount {
                scope: self.request.scope.clone(),
                provider: self.request.provider.clone(),
                label: self.request.label.clone(),
                status: CredentialAccountStatus::Missing,
                ownership: CredentialOwnership::ExtensionOwned,
                owner_extension: Some(self.installation.extension_id().clone()),
                granted_extensions: vec![],
                access_secret: None,
                access_expires_at: None,
                refresh_secret: None,
                scopes: vec![],
            })
            .await
            .unwrap();
        self.request.update_binding = Some(
            brassclaw_auth::CredentialAccountUpdateBinding::from_projection(
                &account.projection().unwrap(),
            ),
        );
        account
    }
    async fn stored_account(&self, id: CredentialAccountId) -> serde_json::Value {
        self.native
            .pool
            .get()
            .await
            .unwrap()
            .query_one(
                "SELECT data FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2",
                &[
                    &self.request.scope.resource.tenant_id.as_str(),
                    &id.to_string(),
                ],
            )
            .await
            .unwrap()
            .get(0)
    }
    fn removal(&self) -> ExtensionRemovalRequest {
        ExtensionRemovalRequest {
            scope: self.request.scope.resource.clone(),
            installation_id: self.installation.installation_id().clone(),
            generation: self.installation.generation().unwrap(),
        }
    }
    async fn submit(
        &self,
        value: &str,
    ) -> Result<(SecretSubmitResult, AuthFlowRecord), AuthProductError> {
        self.auth
            .submit_original_manual_token_flow(
                &self.request.scope,
                self.identity,
                value.to_owned().into(),
            )
            .await
    }
    async fn original_metadata(&self) -> Option<brassclaw_secrets::SecretCustodyMetadata> {
        let handle = SecretHandle::new(format!(
            "product-auth-manual-original-{}",
            self.identity.interaction_id
        ))
        .unwrap();
        self.auth
            .secret_store
            .custody(&self.request.scope.resource, &handle)
            .await
            .unwrap()
    }
}

async fn waiting_on(pool: &brassclaw_pg::PgPool, blocker: i32) -> i32 {
    tokio::time::timeout(Duration::from_secs(10),async {
        let client=pool.get().await.unwrap();
        loop {
            let rows=client.query("SELECT pid FROM pg_stat_activity WHERE datname=current_database() AND pid<>pg_backend_pid() AND $1=ANY(pg_blocking_pids(pid))",&[&blocker]).await.unwrap();
            if let [row]=rows.as_slice(){return row.get(0)}
            assert!(rows.len()<2,"unexpected private fixture waiters");
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }).await.expect("actual PostgreSQL blocking owner")
}

#[tokio::test]
async fn managed_setup_keeps_original_generation_and_refuses_new_work_after_removal() {
    let f = Fixture::new().await;
    let first = f.setup().await.unwrap();
    let data: serde_json::Value = f
        .native
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT data FROM brassclaw_product_auth_interactions WHERE id=$1",
            &[&f.identity.interaction_id.to_string()],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        data["selected_installation"]["generation"],
        serde_json::to_value(f.installation.generation().unwrap()).unwrap()
    );
    f.installations.claim_removal(f.removal()).await.unwrap();
    assert_eq!(f.setup().await.unwrap(), first);
    assert_eq!(
        f.auth
            .request_original_installed_manual_token_flow(
                ManualTokenSetupIdentity::default(),
                f.request.clone(),
                &f.installation
            )
            .await
            .unwrap_err(),
        AuthProductError::BackendUnavailable
    );
    let replacement = ExtensionInstallation::new(
        f.installation.installation_id().clone(),
        f.installation.extension_id().clone(),
        ExtensionActivationState::Installed,
        f.installation.manifest_ref().clone(),
        vec![],
        crate::clock::observe().unwrap(),
    )
    .unwrap();
    assert_eq!(
        f.auth
            .request_original_installed_manual_token_flow(
                f.identity,
                f.request.clone(),
                &replacement
            )
            .await
            .unwrap_err(),
        AuthProductError::BackendConflict
    );
    assert!(f.original_metadata().await.is_none());
    assert_eq!(
        f.native
            .pool
            .get()
            .await
            .unwrap()
            .query_one("SELECT count(*) FROM brassclaw_product_auth_flows", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
}

#[tokio::test]
async fn managed_raw_ingress_refuses_removing_before_private_or_account_publication() {
    let f = Fixture::new().await;
    f.setup().await.unwrap();
    f.installations.claim_removal(f.removal()).await.unwrap();
    assert_eq!(
        f.submit("controlled-unpublished-manual-value")
            .await
            .unwrap_err(),
        AuthProductError::BackendUnavailable
    );
    assert!(f.original_metadata().await.is_none());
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
    assert_eq!(
        f.auth
            .recover_original_manual_token_flow(&f.request.scope, f.identity)
            .await
            .unwrap()
            .unwrap()
            .status,
        AuthFlowStatus::AwaitingUser
    );
    assert!(
        f.auth
            .abandon_manual_token_flow(&f.request.scope, f.identity.interaction_id)
            .await
            .unwrap()
    );
    assert_eq!(
        f.auth
            .recover_original_manual_token_flow(&f.request.scope, f.identity)
            .await
            .unwrap()
            .unwrap()
            .status,
        AuthFlowStatus::Canceled
    );
}

#[tokio::test]
async fn managed_missing_flow_pin_cannot_be_reinterpreted_as_unmanaged() {
    let f = Fixture::new().await;
    f.setup().await.unwrap();
    f.native
        .pool
        .get()
        .await
        .unwrap()
        .execute(
            "UPDATE brassclaw_product_auth_flows SET data=data-'manual_installation' WHERE id=$1",
            &[&f.identity.flow_id.to_string()],
        )
        .await
        .unwrap();
    assert_eq!(
        f.setup().await.unwrap_err(),
        AuthProductError::BackendConflict
    );
    assert_eq!(
        f.submit("must-not-be-published-without-the-original-pin")
            .await
            .unwrap_err(),
        AuthProductError::BackendConflict
    );
    assert!(f.original_metadata().await.is_none());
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

async fn publication_serializes_removal(raw: bool, selected: bool) {
    let mut f = Fixture::new().await;
    if raw {
        if selected {
            f.setup().await.unwrap();
        } else {
            f.bind_owned_account().await;
            f.auth
                .request_original_manual_token_flow(f.identity, f.request.clone())
                .await
                .unwrap();
        }
    }
    let observer = f.native.pool.get().await.unwrap();
    let observer_pid: i32 = observer
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    let table = if raw {
        "brassclaw_product_auth_accounts"
    } else {
        "brassclaw_product_auth_interactions"
    };
    let event = if raw && !selected { "UPDATE" } else { "INSERT" };
    observer.batch_execute(&format!("CREATE FUNCTION test_hold_manual_publication() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(1266001); RETURN NEW; END $$; CREATE TRIGGER z_test_hold_manual BEFORE {event} ON {table} FOR EACH ROW EXECUTE FUNCTION test_hold_manual_publication(); SELECT pg_advisory_lock(1266001);")).await.unwrap();
    let auth = f.auth.clone();
    let request = f.request.clone();
    let identity = f.identity;
    let installation = f.installation.clone();
    let publisher = tokio::spawn(async move {
        if raw {
            auth.submit_original_manual_token_flow(
                &request.scope,
                identity,
                "controlled-committed-manual-value".into(),
            )
            .await
            .map(|_| ())
        } else if selected {
            auth.request_original_installed_manual_token_flow(identity, request, &installation)
                .await
                .map(|_| ())
        } else {
            auth.request_original_manual_token_flow(identity, request)
                .await
                .map(|_| ())
        }
    });
    let publisher_pid = waiting_on(&f.native.pool, observer_pid).await;
    let store = f.installations.clone();
    let request = f.removal();
    let removal = tokio::spawn(async move { store.claim_removal(request).await });
    waiting_on(&f.native.pool, publisher_pid).await;
    assert!(
        observer
            .query_one("SELECT pg_advisory_unlock(1266001)", &[])
            .await
            .unwrap()
            .get::<_, bool>(0)
    );
    tokio::time::timeout(Duration::from_secs(10), publisher)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    tokio::time::timeout(Duration::from_secs(10), removal)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    if raw {
        let before = f.original_metadata().await.unwrap();
        let repeated = f.submit("controlled-committed-manual-value").await.unwrap();
        let referenced = f
            .auth
            .continue_original_manual_token_flow(&f.request.scope, f.identity)
            .await
            .unwrap();
        assert_eq!(repeated, referenced);
        assert_eq!(f.original_metadata().await.unwrap(), before);
        assert!(f.submit("different-unaccepted-manual-value").await.is_err());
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
            1
        );
    } else {
        assert!(f.original_metadata().await.is_none());
        assert_eq!(
            f.submit("never-accepted-after-removal").await.unwrap_err(),
            AuthProductError::BackendUnavailable
        );
    }
}

#[tokio::test]
async fn managed_initial_metadata_holds_installation_before_the_actual_removal_owner() {
    publication_serializes_removal(false, true).await;
}

#[tokio::test]
async fn owned_manual_publication_retains_installation_origin_through_status_and_cleanup() {
    let mut f = Fixture::new().await;
    // A legacy owned row has no installation provenance. Only this newly
    // captured managed setup can establish the origin for its new material.
    let account = f.bind_owned_account().await;
    f.setup().await.unwrap();
    let (result, _) = f.submit("controlled-owned-manual-material").await.unwrap();
    assert_eq!(result.account_id, account.id);
    let client = f.native.pool.get().await.unwrap();
    let read = || async {
        client
            .query_one(
                "SELECT data FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2",
                &[
                    &f.request.scope.resource.tenant_id.as_str(),
                    &account.id.to_string(),
                ],
            )
            .await
            .unwrap()
            .get::<_, serde_json::Value>(0)
    };
    let stored = read().await;
    let origin = stored["auth_installation_origin"].clone();
    assert_eq!(origin["kind"], "credential-account-installation/1");
    assert_eq!(
        origin["installation_id"],
        serde_json::to_value(f.installation.installation_id()).unwrap()
    );
    assert_eq!(
        origin["generation"],
        serde_json::to_value(f.installation.generation().unwrap()).unwrap()
    );
    assert_eq!(
        origin["extension_id"],
        serde_json::to_value(f.installation.extension_id()).unwrap()
    );
    assert_eq!(
        origin["tenant_id"],
        serde_json::to_value(&f.request.scope.resource.tenant_id).unwrap()
    );
    f.auth
        .update_status(
            &f.request.scope,
            account.id,
            CredentialAccountStatus::Inactive,
        )
        .await
        .unwrap();
    let after_status = read().await;
    assert_eq!(after_status["auth_installation_origin"], origin);
    let report = f
        .auth
        .cleanup_for_lifecycle(brassclaw_auth::SecretCleanupRequest {
            scope: f.request.scope.clone(),
            extension_id: f.installation.extension_id().clone(),
            action: brassclaw_auth::SecretCleanupAction::Uninstall,
        })
        .await
        .unwrap();
    assert_eq!(report.revoked_accounts, vec![account.id]);
    assert!(report.quarantined_accounts.is_empty());
    let after_cleanup = read().await;
    assert_eq!(after_cleanup["auth_installation_origin"], origin);
    assert!(
        !after_cleanup["auth_lifecycle_cleanup"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let projected: CredentialAccount = serde_json::from_value(after_cleanup).unwrap();
    assert_eq!(projected.status, CredentialAccountStatus::Revoked);
    assert!(projected.access_secret.is_none());
    assert!(
        serde_json::to_value(projected)
            .unwrap()
            .get("auth_installation_origin")
            .is_none()
    );
    // Existing original readback remains available after cleanup and removal;
    // it must not republish the returned secret or select a new generation.
    f.installations.claim_removal(f.removal()).await.unwrap();
    assert_eq!(
        f.submit("controlled-owned-manual-material")
            .await
            .unwrap()
            .0,
        result
    );
    let final_row = read().await;
    assert_eq!(final_row["auth_installation_origin"], origin);
    assert_eq!(final_row["status"], "revoked");
    assert!(final_row["access_secret"].is_null());
}

#[tokio::test]
async fn unselected_owned_manual_original_remains_unknown_and_keeps_its_historical_result() {
    let mut f = Fixture::new().await;
    let account = f.bind_owned_account().await;
    // Exercise the existing lower operation explicitly, not the public managed
    // adapter. Even an installed matching package cannot backfill this original.
    f.auth
        .request_original_manual_token_flow(f.identity, f.request.clone())
        .await
        .unwrap();
    let (result, completed) = f
        .submit("controlled-unselected-owned-manual")
        .await
        .unwrap();
    assert_eq!(completed.status, AuthFlowStatus::Completed);
    assert_eq!(result.account_id, account.id);
    let stored = f.stored_account(account.id).await;
    assert!(stored.get("auth_installation_origin").is_none());
    let flow = f
        .auth
        .read_flow_document(&f.request.scope, f.identity.flow_id)
        .await
        .unwrap()
        .unwrap()
        .0;
    assert!(flow.manual_installation.is_none());
    let cleanup = f
        .auth
        .cleanup_for_lifecycle(brassclaw_auth::SecretCleanupRequest {
            scope: f.request.scope.clone(),
            extension_id: f.installation.extension_id().clone(),
            action: brassclaw_auth::SecretCleanupAction::Uninstall,
        })
        .await
        .unwrap();
    assert_eq!(cleanup.revoked_accounts, vec![account.id]);
    assert!(cleanup.quarantined_accounts.is_empty());
    f.installations.claim_removal(f.removal()).await.unwrap();
    assert_eq!(
        f.submit("controlled-unselected-owned-manual")
            .await
            .unwrap()
            .0,
        result
    );
    let after = f.stored_account(account.id).await;
    assert!(after.get("auth_installation_origin").is_none());
    assert_eq!(after["status"], "revoked");
    assert!(after["access_secret"].is_null());
}

#[tokio::test]
async fn managed_raw_publication_holds_installation_and_recovers_only_the_original_result() {
    publication_serializes_removal(true, true).await;
}

#[tokio::test]
async fn managed_initial_manifest_mismatch_refuses_new_metadata_but_keeps_original_setup() {
    let f = Fixture::new().await;
    let reference = ExtensionManifestRef::new(
        f.installation.extension_id().clone(),
        Some(
            brassclaw_extensions::ManifestHash::new(format!("sha256:{}", "b".repeat(64))).unwrap(),
        ),
    );
    let mismatched = f
        .installation
        .with_manifest_ref(reference, crate::clock::observe().unwrap())
        .unwrap();
    assert_eq!(mismatched.generation(), f.installation.generation());
    assert_eq!(
        f.auth
            .request_original_installed_manual_token_flow(
                f.identity,
                f.request.clone(),
                &mismatched,
            )
            .await
            .unwrap_err(),
        AuthProductError::BackendUnavailable
    );
    let missing_manifest = f
        .installation
        .with_manifest_ref(
            ExtensionManifestRef::new(f.installation.extension_id().clone(), None),
            crate::clock::observe().unwrap(),
        )
        .unwrap();
    assert_eq!(
        f.auth
            .request_original_installed_manual_token_flow(
                ManualTokenSetupIdentity::default(),
                f.request.clone(),
                &missing_manifest,
            )
            .await
            .unwrap_err(),
        AuthProductError::BackendUnavailable
    );
    let client = f.native.pool.get().await.unwrap();
    for table in [
        "brassclaw_product_auth_flows",
        "brassclaw_product_auth_interactions",
    ] {
        assert_eq!(
            client
                .query_one(&format!("SELECT count(*) FROM {table}"), &[])
                .await
                .unwrap()
                .get::<_, i64>(0),
            0
        );
    }
    drop(client);
    assert!(f.original_metadata().await.is_none());
    let original = f.setup().await.unwrap();
    // Same-incarnation catalogue changes cannot replace an already accepted
    // setup. Only first admission checks the selected manifest; actual raw
    // publication continues to use the retained generation/effect custody.
    assert_eq!(
        f.auth
            .request_original_installed_manual_token_flow(
                f.identity,
                f.request.clone(),
                &mismatched,
            )
            .await
            .unwrap(),
        original
    );
    assert_eq!(
        f.auth
            .request_original_installed_manual_token_flow(
                ManualTokenSetupIdentity::default(),
                f.request.clone(),
                &mismatched,
            )
            .await
            .unwrap_err(),
        AuthProductError::BackendUnavailable
    );
}

#[tokio::test]
async fn unselected_initial_manual_metadata_holds_negative_removal_boundary() {
    publication_serializes_removal(false, false).await;
}

#[tokio::test]
async fn unselected_manual_raw_publication_holds_boundary_and_keeps_original_readback() {
    publication_serializes_removal(true, false).await;
}

#[tokio::test]
async fn unselected_manual_removal_refuses_new_work_but_keeps_original_setup_and_cancel() {
    let mut f = Fixture::new().await;
    let account = f.bind_owned_account().await;
    let setup = f
        .auth
        .request_original_manual_token_flow(f.identity, f.request.clone())
        .await
        .unwrap();
    let mut bare_request = f.request.clone();
    bare_request.requirement_setup = None;
    let bare = brassclaw_auth::AuthInteractionService::request_secret_input(
        f.auth.as_ref(),
        bare_request.clone(),
    )
    .await
    .unwrap();
    let AuthChallenge::ManualTokenRequired { interaction_id, .. } = bare else {
        panic!("actual manual interaction");
    };
    f.installations.claim_removal(f.removal()).await.unwrap();
    assert_eq!(
        f.auth
            .request_original_manual_token_flow(f.identity, f.request.clone())
            .await
            .unwrap(),
        setup
    );
    assert_eq!(
        f.auth
            .request_original_manual_token_flow(
                ManualTokenSetupIdentity::default(),
                f.request.clone()
            )
            .await
            .unwrap_err(),
        AuthProductError::BackendUnavailable
    );
    assert_eq!(
        brassclaw_auth::AuthInteractionService::request_secret_input(f.auth.as_ref(), bare_request)
            .await
            .unwrap_err(),
        AuthProductError::BackendUnavailable
    );
    assert_eq!(
        f.submit("must-not-be-published-after-removal")
            .await
            .unwrap_err(),
        AuthProductError::BackendUnavailable
    );
    assert_eq!(
        brassclaw_auth::AuthInteractionService::submit_manual_token(
            f.auth.as_ref(),
            &f.request.scope,
            SecretSubmitRequest {
                interaction_id,
                secret: "bare-owned-input-must-not-be-accepted".into()
            },
        )
        .await
        .unwrap_err(),
        AuthProductError::BackendUnavailable,
    );
    let bare_original =
        SecretHandle::new(format!("product-auth-manual-original-{interaction_id}")).unwrap();
    assert!(
        f.auth
            .secret_store
            .custody(&f.request.scope.resource, &bare_original)
            .await
            .unwrap()
            .is_none()
    );
    assert!(f.original_metadata().await.is_none());
    let actual = f
        .auth
        .read_account(&f.request.scope, account.id)
        .await
        .unwrap()
        .unwrap()
        .0;
    assert_eq!(actual, account);
    assert!(
        f.auth
            .abandon_manual_interaction_owned(&f.request.scope, interaction_id)
            .await
            .unwrap()
    );
    let (canceled, _) = f
        .auth
        .read_interaction(&f.request.scope, interaction_id)
        .await
        .unwrap()
        .unwrap();
    assert!(canceled.canceled_at.is_some());
    assert!(canceled.selected_installation.is_none());
    let row = f.native.pool.get().await.unwrap().query_one(
        "SELECT (SELECT count(*) FROM brassclaw_product_auth_flows),(SELECT count(*) FROM brassclaw_product_auth_interactions)", &[]
    ).await.unwrap();
    assert_eq!((row.get::<_, i64>(0), row.get::<_, i64>(1)), (1, 2));
}

#[tokio::test]
async fn unselected_manual_boundary_wait_cannot_adopt_changed_usage_under_auth_locks() {
    let f = Fixture::new().await;
    f.auth
        .request_original_manual_token_flow(f.identity, f.request.clone())
        .await
        .unwrap();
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
    let identity = f.identity;
    let publisher = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        auth.submit_original_manual_token_flow(
            &scope,
            identity,
            "changed-usage-must-not-be-accepted".into(),
        )
        .await
    }));
    waiting_on(&f.native.pool, blocker_pid).await;
    let changed = Box::new(
        CredentialRequirementSetup::new(
            &f.request.scope,
            crate::webui_extension_credentials::test_requirement(
                f.request.provider.as_str(),
                "different-unselected-manual-usage",
                "manual-token",
                &[],
            ),
            None,
        )
        .unwrap(),
    );
    let mut document = f
        .auth
        .read_flow_document(&f.request.scope, f.identity.flow_id)
        .await
        .unwrap()
        .unwrap()
        .0;
    let (mut pending, _) = f
        .auth
        .read_interaction(&f.request.scope, f.identity.interaction_id)
        .await
        .unwrap()
        .unwrap();
    document.auth_custody.requirement_setup = Some(changed.clone());
    pending.requirement_setup = Some(changed);
    // Change the real private fixture rows coherently while the publisher has
    // observed the old usage and is still waiting before every Auth row lock.
    let mut editor = f.native.pool.get().await.unwrap();
    let edit = editor.transaction().await.unwrap();
    assert_eq!(edit.execute(
        "UPDATE brassclaw_product_auth_flows SET data=$3,revision=revision+1 WHERE tenant_id=$1 AND id=$2",
        &[&f.request.scope.resource.tenant_id.as_str(), &f.identity.flow_id.to_string(), &serde_json::to_value(&document).unwrap()],
    ).await.unwrap(), 1);
    assert_eq!(edit.execute(
        "UPDATE brassclaw_product_auth_interactions SET data=$3,revision=revision+1 WHERE tenant_id=$1 AND id=$2",
        &[&f.request.scope.resource.tenant_id.as_str(), &f.identity.interaction_id.to_string(), &serde_json::to_value(&pending).unwrap()],
    ).await.unwrap(), 1);
    edit.commit().await.unwrap();
    guard.commit().await.unwrap();
    assert_eq!(
        tokio::time::timeout(Duration::from_secs(10), publisher)
            .await
            .unwrap()
            .unwrap()
            .unwrap_err(),
        AuthProductError::BackendConflict
    );
    assert!(f.original_metadata().await.is_none());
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
