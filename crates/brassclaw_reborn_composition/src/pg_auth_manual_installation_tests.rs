//! Actual managed manual Auth publication and installation removal races.
#![cfg(test)]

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
            Utc::now(),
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
            expires_at: Utc::now() + chrono::Duration::minutes(5),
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
        Utc::now(),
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

async fn publication_serializes_removal(raw: bool) {
    let f = Fixture::new().await;
    if raw {
        f.setup().await.unwrap();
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
    observer.batch_execute(&format!("CREATE FUNCTION test_hold_manual_publication() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(1266001); RETURN NEW; END $$; CREATE TRIGGER z_test_hold_manual BEFORE INSERT ON {table} FOR EACH ROW EXECUTE FUNCTION test_hold_manual_publication(); SELECT pg_advisory_lock(1266001);")).await.unwrap();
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
        } else {
            auth.request_original_installed_manual_token_flow(identity, request, &installation)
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
    publication_serializes_removal(false).await;
}

#[tokio::test]
async fn managed_raw_publication_holds_installation_and_recovers_only_the_original_result() {
    publication_serializes_removal(true).await;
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
        .with_manifest_ref(reference, Utc::now())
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
            Utc::now(),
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
