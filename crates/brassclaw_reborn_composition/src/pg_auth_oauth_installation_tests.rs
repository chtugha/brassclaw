//! Actual native installation/Auth/encrypted-secret transactions. Provider
//! outcomes below are controlled boundary inputs, not live issuer evidence.
#![cfg(test)]

use super::*;
use crate::oauth_provider_client::OAuthSetupDeadline;
use brassclaw_auth::{
    AuthContinuationRef, AuthSurface, CredentialRequirementSetup, OAuthCallbackAdmission,
    OAuthCallbackOriginal, OAuthCallbackPrepared, OAuthTokenDestinations, ProviderScope,
};
use brassclaw_extensions::{
    ExtensionActivationState, ExtensionInstallationStore, ExtensionManifestRef,
    ExtensionRemovalRequest,
};
use brassclaw_host_api::{InvocationId, ResourceScope, UserId};

#[path = "pg_auth_refresh_installation_tests.rs"]
mod refresh_installation;

#[path = "pg_auth_account_writer_tests.rs"]
mod account_writers;

#[path = "pg_auth_unselected_account_tests.rs"]
mod unselected_accounts;

#[path = "pg_auth_unselected_oauth_tests.rs"]
mod unselected_oauth;

#[path = "pg_auth_unselected_google_setup_tests.rs"]
mod unselected_google_setup;

struct Fixture {
    native: crate::runtime::test_pg::native_pg::NativePostgres,
    auth: Arc<PgAuthProductServices>,
    provider: Arc<GoogleOAuthGateProvider>,
    installations: Arc<PgExtensionInstallationStore>,
    installation: ExtensionInstallation,
    request: GoogleSetupRequest,
}
impl Fixture {
    async fn new() -> Self {
        let native = crate::runtime::test_pg::native_pg::NativePostgres::start().await;
        run_auth_migrations(&native.pool).await.unwrap();
        let scope = AuthProductScope::new(
            ResourceScope::local_default(
                UserId::new("installed-google-owner").unwrap(),
                InvocationId::new(),
            )
            .unwrap(),
            AuthSurface::Web,
        );
        let catalog =
            crate::available_extensions::AvailableExtensionCatalog::from_first_party_assets()
                .unwrap();
        let available = catalog
            .search("")
            .find(|e| e.package.id.as_str() == "google-calendar")
            .unwrap();
        let (manifest, hash) = crate::extension_lifecycle::prepare_manifest(available).unwrap();
        let requirement = available.summary().unwrap().credential_requirements[0]
            .runtime_requirement
            .clone()
            .unwrap();
        let brassclaw_host_api::RuntimeCredentialRequirementSource::ProductAuthAccount {
            setup: brassclaw_host_api::RuntimeCredentialAccountSetup::OAuth { scopes },
            ..
        } = &requirement.requirement().source
        else {
            panic!("canonical Google OAuth requirement");
        };
        let scopes = scopes
            .iter()
            .map(|s| ProviderScope::new(s.clone()).unwrap())
            .collect();
        let installation = ExtensionInstallation::new(
            ExtensionInstallationId::new("installed-google-fixture").unwrap(),
            available.package.id.clone(),
            ExtensionActivationState::Installed,
            ExtensionManifestRef::new(available.package.id.clone(), Some(hash)),
            vec![],
            crate::clock::observe().unwrap(),
        )
        .unwrap();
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
        let secrets = Arc::new(
            PgSecretStore::new(
                native.pool.as_ref().clone(),
                "installed-google-fixture-encryption-key".into(),
                "installed-google-fixture",
            )
            .unwrap(),
        );
        let auth = Arc::new(PgAuthProductServices::new(
            native.pool.clone(),
            secrets.clone(),
        ));
        let provider = Arc::new(GoogleOAuthGateProvider::new(
            crate::OAuthClientConfig::new(
                "installed-google-client",
                "https://app.example/api/reborn/product-auth/oauth/google/callback",
                Some("installed-private-client".into()),
            )
            .unwrap(),
            secrets,
        ));
        let setup = CredentialRequirementSetup::new(&scope, requirement, None).unwrap();
        let selected = selection(&scope, &installation).unwrap();
        let request = GoogleSetupRequest {
            scope,
            flow_id: AuthFlowId::new(),
            account_label: CredentialAccountLabel::new("Installed Google fixture").unwrap(),
            requested_scopes: scopes,
            continuation: AuthContinuationRef::SetupOnly,
            requirement_setup: Some(Box::new(setup)),
            update_binding: None,
            update_account_snapshot: None,
            selected_installation: Some(selected),
            deadline: OAuthSetupDeadline::Exact(
                crate::clock::observe()
                    .unwrap()
                    .checked_add(time::SignedDuration::minutes(5))
                    .unwrap(),
            ),
        };
        Self {
            native,
            auth,
            provider,
            installations,
            installation,
            request,
        }
    }
    async fn setup(
        &self,
        request: GoogleSetupRequest,
    ) -> Result<OAuthSetupState, AuthProductError> {
        self.auth
            .prepare_installed_google_original(self.provider.as_ref(), request, &self.installation)
            .await
    }
    fn callback(original: &OAuthSetupOriginal) -> OAuthCallbackPrepared {
        let d = &original.definition;
        OAuthCallbackPrepared {
            original: OAuthCallbackOriginal {
                scope: d.scope.clone(),
                flow_id: d.flow_id,
                provider: d.provider.clone(),
                account_label: d.account_label.clone(),
                requested_scopes: d.requested_scopes.clone(),
                opaque_state_hash: d.opaque_state_hash.clone(),
                pkce_verifier_hash: d.pkce_verifier_hash.clone(),
                authorization_code_hash: brassclaw_auth::AuthorizationCodeHash::new("d".repeat(64))
                    .unwrap(),
            },
            destinations: OAuthTokenDestinations {
                access_secret: SecretHandle::new(format!("installed-google-access-{}", d.flow_id))
                    .unwrap(),
                refresh_secret: SecretHandle::new(format!(
                    "installed-google-refresh-{}",
                    d.flow_id
                ))
                .unwrap(),
            },
        }
    }
    async fn returned(&self, state: &brassclaw_auth::OAuthCallbackState) -> OAuthCallbackInput {
        let original = &state.action.original;
        self.auth
            .secret_store
            .put(
                original.scope.resource.clone(),
                state.action.destinations.access_secret.clone(),
                "controlled-returned-access".into(),
            )
            .await
            .unwrap();
        OAuthCallbackInput {
            dispatched: Some(state.action.clone()),
            flow_id: original.flow_id,
            opaque_state_hash: original.opaque_state_hash.clone(),
            outcome: ProviderCallbackOutcome::Authorized {
                exchange: Box::new(brassclaw_auth::OAuthProviderExchange {
                    provider: original.provider.clone(),
                    account_label: original.account_label.clone(),
                    authorization_code_hash: original.authorization_code_hash.clone(),
                    pkce_verifier_hash: original.pkce_verifier_hash.clone(),
                    access_secret: state.action.destinations.access_secret.clone(),
                    access_expires_at: Some(
                        crate::clock::observe()
                            .unwrap()
                            .checked_add(time::SignedDuration::hours(1))
                            .unwrap(),
                    ),
                    refresh_secret: None,
                    scopes: original.requested_scopes.clone(),
                    account_id: None,
                }),
            },
        }
    }
    async fn remove(&self) {
        self.installations
            .claim_removal(ExtensionRemovalRequest {
                scope: self.request.scope.resource.clone(),
                installation_id: self.installation.installation_id().clone(),
                generation: self.installation.generation().unwrap(),
            })
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn installed_google_private_original_and_flow_rollback_together_and_converge() {
    let f = Fixture::new().await;
    let sql = f.native.pool.get().await.unwrap();
    sql.batch_execute("CREATE FUNCTION reject_installed_google_final_flow() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.data->'auth_custody' ? 'oauth_setup' THEN RAISE EXCEPTION 'controlled final flow failure after private write'; END IF; RETURN NEW; END $$; CREATE TRIGGER reject_installed_google_final_flow BEFORE UPDATE ON brassclaw_product_auth_flows FOR EACH ROW EXECUTE FUNCTION reject_installed_google_final_flow();").await.unwrap();
    assert!(f.setup(f.request.clone()).await.is_err());
    assert!(
        f.provider
            .retained_setup_original(&f.request.scope, f.request.flow_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        f.auth
            .get_flow(&f.request.scope, f.request.flow_id)
            .await
            .unwrap()
            .is_none()
    );
    sql.batch_execute("DROP TRIGGER reject_installed_google_final_flow ON brassclaw_product_auth_flows; DROP FUNCTION reject_installed_google_final_flow();").await.unwrap();
    drop(sql);
    let second = PgAuthProductServices::new(f.native.pool.clone(), f.auth.secret_store.clone());
    let (a, b) = tokio::join!(
        f.setup(f.request.clone()),
        second.prepare_installed_google_original(
            f.provider.as_ref(),
            f.request.clone(),
            &f.installation
        )
    );
    let a = a.unwrap();
    let b = b.unwrap();
    assert_eq!(a.original, b.original);
    assert_eq!(a.flow, b.flow);
    assert_eq!(
        a.original.definition.selected_installation,
        f.request.selected_installation
    );
    let metadata = f
        .auth
        .secret_store
        .custody(&f.request.scope.resource, &a.original.preparation.handle)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        metadata.state,
        SecretCustodyState::Original {
            context: a.original.definition.preparation_context()
        }
    );
    assert_eq!(
        a.original.definition.preparation_context()["format"],
        "oauth-setup-original/2"
    );
    // Forged fresh generation and same-generation manifest changes are refused
    // before either first record can commit.
    for field in ["manifest", "generation"] {
        let mut changed = serde_json::to_value(&f.installation).unwrap();
        if field == "manifest" {
            changed["manifest_ref"]["manifest_hash"] = serde_json::json!("different-manifest");
        } else {
            changed["generation"] = serde_json::to_value(uuid::Uuid::new_v4()).unwrap();
        }
        let stale: ExtensionInstallation = serde_json::from_value(changed).unwrap();
        let mut request = f.request.clone();
        request.flow_id = AuthFlowId::new();
        request.selected_installation = Some(selection(&request.scope, &stale).unwrap());
        assert!(
            f.auth
                .prepare_installed_google_original(f.provider.as_ref(), request.clone(), &stale)
                .await
                .is_err(),
            "{field}"
        );
        assert!(
            f.provider
                .retained_setup_original(&request.scope, request.flow_id)
                .await
                .unwrap()
                .is_none()
        );
        assert!(
            f.auth
                .get_flow(&request.scope, request.flow_id)
                .await
                .unwrap()
                .is_none()
        );
    }
}

#[tokio::test]
async fn installed_google_removal_blocks_new_dispatch_and_keeps_late_returned_custody() {
    let f = Fixture::new().await;
    let pending = f.setup(f.request.clone()).await.unwrap();
    let mut request = f.request.clone();
    request.flow_id = AuthFlowId::new();
    let active = f.setup(request).await.unwrap();
    let prepared = Fixture::callback(&active.original);
    let OAuthCallbackAdmission::Dispatch(dispatched) = f
        .auth
        .claim_oauth_callback(&f.request.scope, prepared.clone())
        .await
        .unwrap()
    else {
        panic!("first actual callback admission");
    };
    f.remove().await;
    assert!(
        f.auth
            .claim_oauth_callback(&f.request.scope, Fixture::callback(&pending.original))
            .await
            .is_err()
    );
    let returned = f.returned(&dispatched).await;
    assert!(
        f.auth
            .complete_oauth_callback(&f.request.scope, returned)
            .await
            .is_err()
    );
    let original = f
        .auth
        .read_oauth_callback_original(&f.request.scope, &prepared.original.reference())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        original.action.outcome,
        brassclaw_auth::OAuthCallbackOutcome::Returned(_)
    ));
    assert_eq!(
        original.action.publication,
        brassclaw_auth::OAuthCallbackPublication::Pending
    );
    assert!(original.flow.credential_account_id.is_none());
    assert!(
        f.auth
            .read_account(&f.request.scope, original.action.target_account_id())
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        f.auth
            .reconcile_oauth_callback(&f.request.scope, &prepared.original.reference())
            .await
            .is_err()
    );
    assert!(matches!(
        f.auth
            .claim_oauth_callback(&f.request.scope, prepared)
            .await
            .unwrap(),
        OAuthCallbackAdmission::Original(_)
    ));
    assert_eq!(
        f.setup(f.request.clone()).await.unwrap().original,
        pending.original
    );
    let mut fresh = f.request.clone();
    fresh.flow_id = AuthFlowId::new();
    assert!(f.setup(fresh.clone()).await.is_err());
    assert!(
        f.provider
            .retained_setup_original(&fresh.scope, fresh.flow_id)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn installed_google_callback_publishes_through_the_selected_generation() {
    let f = Fixture::new().await;
    let setup = f.setup(f.request.clone()).await.unwrap();
    let prepared = Fixture::callback(&setup.original);
    let OAuthCallbackAdmission::Dispatch(dispatched) = f
        .auth
        .claim_oauth_callback(&f.request.scope, prepared.clone())
        .await
        .unwrap()
    else {
        panic!("first callback dispatch");
    };
    let published = f
        .auth
        .complete_oauth_callback(&f.request.scope, f.returned(&dispatched).await)
        .await
        .unwrap();
    assert_eq!(published.status, AuthFlowStatus::Completed);
    let account = f
        .auth
        .read_account(&f.request.scope, published.credential_account_id.unwrap())
        .await
        .unwrap()
        .unwrap()
        .0;
    // Installation selection fences publication; it grants no account ownership.
    assert_eq!(
        account.ownership,
        brassclaw_auth::CredentialOwnership::UserReusable
    );
    assert!(account.owner_extension.is_none());
    f.remove().await;
    let original = f
        .auth
        .read_oauth_callback_original(&f.request.scope, &prepared.original.reference())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(original.flow, published);
    assert_eq!(
        f.auth
            .reconcile_oauth_callback(&f.request.scope, &prepared.original.reference())
            .await
            .unwrap()
            .flow,
        published
    );
}

async fn verify_owned_google_callback_origin(managed: bool) {
    let mut f = Fixture::new().await;
    let account = f
        .auth
        .create_account(NewCredentialAccount {
            scope: f.request.scope.clone(),
            provider: AuthProviderId::new("google").unwrap(),
            label: f.request.account_label.clone(),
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
    f.request.update_binding = Some(
        brassclaw_auth::CredentialAccountUpdateBinding::from_projection(
            &account.projection().unwrap(),
        ),
    );
    f.request.update_account_snapshot = Some(account.clone());
    let setup = if managed {
        f.setup(f.request.clone()).await.unwrap()
    } else {
        // Explicit existing lower operation. The matching installed package is
        // not permission to backfill an absent original installation selection.
        f.request.selected_installation = None;
        let original = f
            .provider
            .prepare_setup_original(f.request.clone())
            .await
            .unwrap();
        f.auth.prepare_oauth_setup(original, None).await.unwrap()
    };
    let prepared = Fixture::callback(&setup.original);
    let OAuthCallbackAdmission::Dispatch(dispatched) = f
        .auth
        .claim_oauth_callback(&f.request.scope, prepared)
        .await
        .unwrap()
    else {
        panic!("first callback dispatch");
    };
    let published = f
        .auth
        .complete_oauth_callback(&f.request.scope, f.returned(&dispatched).await)
        .await
        .unwrap();
    assert_eq!(published.credential_account_id, Some(account.id));
    let client = f.native.pool.get().await.unwrap();
    let stored: serde_json::Value = client
        .query_one(
            "SELECT data FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2",
            &[
                &f.request.scope.resource.tenant_id.as_str(),
                &account.id.to_string(),
            ],
        )
        .await
        .unwrap()
        .get(0);
    if managed {
        let origin = &stored["auth_installation_origin"];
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
    } else {
        assert!(stored.get("auth_installation_origin").is_none());
        assert!(setup.original.definition.selected_installation.is_none());
    }
    let public: CredentialAccount = serde_json::from_value(stored.clone()).unwrap();
    assert_eq!(public.ownership, CredentialOwnership::ExtensionOwned);
    assert_eq!(
        public.owner_extension.as_ref(),
        Some(f.installation.extension_id())
    );
    assert!(
        serde_json::to_value(public)
            .unwrap()
            .get("auth_installation_origin")
            .is_none()
    );
    f.remove().await;
    let original = f
        .auth
        .reconcile_oauth_callback(&f.request.scope, &dispatched.action.original.reference())
        .await
        .unwrap();
    assert_eq!(original.flow, published);
    let after: serde_json::Value = client
        .query_one(
            "SELECT data FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2",
            &[
                &f.request.scope.resource.tenant_id.as_str(),
                &account.id.to_string(),
            ],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(after, stored);
}

#[tokio::test]
async fn installed_owned_google_callback_records_captured_account_origin() {
    verify_owned_google_callback_origin(true).await;
}

#[tokio::test]
async fn unselected_owned_google_original_remains_unknown_and_keeps_its_historical_result() {
    verify_owned_google_callback_origin(false).await;
}

/// Protected original metadata only: this is not natural VM continuation or
/// proof that a stale generation passes the real SecretStore's use checks.
#[cfg(feature = "skills-db")]
#[tokio::test]
async fn installed_google_task_adoption_uses_original_flow_source_and_previous_selection() {
    use crate::product_auth_runtime_credentials::captured::CapturedAccountUsage;
    use brassclaw_auth::CredentialAccountRecordSource;
    use brassclaw_host_runtime::RuntimeCredentialAccountRequest;

    async fn complete(f: &Fixture, request: GoogleSetupRequest) -> AuthFlowRecord {
        let setup = f.setup(request.clone()).await.unwrap();
        let OAuthCallbackAdmission::Dispatch(dispatched) = f
            .auth
            .claim_oauth_callback(&request.scope, Fixture::callback(&setup.original))
            .await
            .unwrap()
        else {
            panic!("one actual original callback dispatch");
        };
        f.auth
            .complete_oauth_callback(&request.scope, f.returned(&dispatched).await)
            .await
            .unwrap()
    }

    let f = Fixture::new().await;
    let scope = f.request.scope.clone();
    let usage = f
        .request
        .requirement_setup
        .as_ref()
        .unwrap()
        .requirement()
        .clone();
    f.setup(f.request.clone()).await.unwrap();
    assert!(
        CapturedAccountUsage::from_completed_original(
            f.auth.clone(),
            scope.clone(),
            f.request.flow_id,
            usage.clone(),
            None,
        )
        .await
        .is_err(),
        "pending Auth is not a completed source"
    );
    let first = complete(&f, f.request.clone()).await;
    let first_selection = f
        .auth
        .requirement_selection_for_flow(&scope, first.id, &usage)
        .await
        .unwrap()
        .unwrap();
    let first_usage = CapturedAccountUsage::from_completed_original(
        f.auth.clone(),
        scope.clone(),
        first.id,
        usage.clone(),
        None,
    )
    .await
    .unwrap();
    let brassclaw_host_api::RuntimeCredentialRequirementSource::ProductAuthAccount {
        provider, ..
    } = &usage.requirement().source
    else {
        panic!("canonical account usage");
    };
    let request = || RuntimeCredentialAccountRequest {
        scope: &scope.resource,
        requirement: Some(&usage),
        provider,
        provider_scopes: &usage.requirement().provider_scopes,
        requester_extension: usage.requester_extension(),
    };
    let original_source = first_usage.resolve(request()).await.unwrap();

    let mut next = f.request.clone();
    next.flow_id = AuthFlowId::new();
    next.requirement_setup = Some(Box::new(
        CredentialRequirementSetup::new(&scope, usage.clone(), Some(first_selection.clone()))
            .unwrap(),
    ));
    let second = complete(&f, next).await;
    assert_eq!(
        f.auth
            .requirement_selection(&scope, &usage)
            .await
            .unwrap()
            .unwrap()
            .original_flow(),
        second.id
    );
    let retained = CapturedAccountUsage::from_completed_original(
        f.auth.clone(),
        scope.clone(),
        first.id,
        usage.clone(),
        None,
    )
    .await
    .unwrap();
    assert_eq!(retained.resolve(request()).await.unwrap(), original_source);
    assert!(
        CapturedAccountUsage::from_completed_original(
            f.auth.clone(),
            scope.clone(),
            second.id,
            usage.clone(),
            None,
        )
        .await
        .is_err(),
        "another previous selection is not this task's successor"
    );
    let prior = first_selection.reference().unwrap();
    let successor = CapturedAccountUsage::from_completed_original(
        f.auth.clone(),
        scope.clone(),
        second.id,
        usage.clone(),
        Some(&prior),
    )
    .await
    .unwrap();
    let selected_source = successor.resolve(request()).await.unwrap();
    assert_ne!(selected_source.handle, original_source.handle);

    // A replacement encrypted generation does not rewrite the completed
    // flow's protected source, even when the account metadata still exists.
    f.auth
        .secret_store
        .put(
            selected_source.scope.clone(),
            selected_source.handle.clone(),
            "later replacement".into(),
        )
        .await
        .unwrap();
    assert_ne!(
        f.auth
            .secret_store
            .record_reference(&selected_source.scope, &selected_source.handle)
            .await
            .unwrap()
            .unwrap(),
        selected_source.record_reference
    );
    let unchanged = CapturedAccountUsage::from_completed_original(
        f.auth.clone(),
        scope.clone(),
        second.id,
        usage.clone(),
        Some(&prior),
    )
    .await
    .unwrap();
    assert_eq!(unchanged.resolve(request()).await.unwrap(), selected_source);
    let mut foreign = scope.clone();
    foreign.resource.user_id = UserId::new("foreign-task-owner").unwrap();
    assert!(
        CapturedAccountUsage::from_completed_original(
            f.auth.clone(),
            foreign,
            second.id,
            usage.clone(),
            Some(&prior),
        )
        .await
        .is_err()
    );
    assert!(
        CapturedAccountUsage::from_completed_original(
            f.auth.clone(),
            scope.clone(),
            AuthFlowId::new(),
            usage.clone(),
            Some(&prior),
        )
        .await
        .is_err()
    );

    // Actual old-format absence in this dedicated test database grants no
    // current-secret fallback. It is not a fabricated positive approval.
    let affected = f.native.pool.get().await.unwrap().execute(
        "UPDATE brassclaw_product_auth_flows SET data=data #- '{auth_custody,requirement_source}' WHERE tenant_id=$1 AND id=$2",
        &[&scope.resource.tenant_id.as_str(), &second.id.to_string()],
    ).await.unwrap();
    assert_eq!(affected, 1);
    assert!(
        f.auth
            .requirement_selection_for_flow(&scope, second.id, &usage)
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        CapturedAccountUsage::from_completed_original(
            f.auth.clone(),
            scope,
            second.id,
            usage,
            Some(&prior),
        )
        .await
        .is_err()
    );
}

async fn waiting_on(pool: &brassclaw_pg::PgPool, blocker: i32) -> i32 {
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        let client=pool.get().await.unwrap();
        loop {
            let rows=client.query("SELECT pid FROM pg_stat_activity WHERE datname=current_database() AND pid<>pg_backend_pid() AND $1=ANY(pg_blocking_pids(pid))", &[&blocker]).await.unwrap();
            if let [row]=rows.as_slice() { return row.get(0); }
            assert!(rows.len()<2,"unexpected private fixture waiters");
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    }).await.expect("actual PostgreSQL blocking relationship")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn installed_google_publication_holds_generation_fence_through_commit() {
    let f = Fixture::new().await;
    let setup = f.setup(f.request.clone()).await.unwrap();
    let OAuthCallbackAdmission::Dispatch(dispatched) = f
        .auth
        .claim_oauth_callback(&f.request.scope, Fixture::callback(&setup.original))
        .await
        .unwrap()
    else {
        panic!("first callback dispatch");
    };
    let returned = f.returned(&dispatched).await;
    let observer = f.native.pool.get().await.unwrap();
    let observer_pid: i32 = observer
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    observer.batch_execute("CREATE FUNCTION hold_installed_google_publication() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(1295001); RETURN NEW; END $$; CREATE TRIGGER hold_installed_google_publication BEFORE INSERT ON brassclaw_product_auth_accounts FOR EACH ROW EXECUTE FUNCTION hold_installed_google_publication(); SELECT pg_advisory_lock(1295001);").await.unwrap();
    let auth = f.auth.clone();
    let scope = f.request.scope.clone();
    let publication =
        tokio::spawn(async move { auth.complete_oauth_callback(&scope, returned).await });
    let publication_pid = waiting_on(&f.native.pool, observer_pid).await;
    let store = f.installations.clone();
    let removal_request = ExtensionRemovalRequest {
        scope: f.request.scope.resource.clone(),
        installation_id: f.installation.installation_id().clone(),
        generation: f.installation.generation().unwrap(),
    };
    let removal = tokio::spawn(async move { store.claim_removal(removal_request).await });
    waiting_on(&f.native.pool, publication_pid).await;
    assert!(!publication.is_finished() && !removal.is_finished());
    assert!(
        observer
            .query_one("SELECT pg_advisory_unlock(1295001)", &[])
            .await
            .unwrap()
            .get::<_, bool>(0)
    );
    let published = publication.await.unwrap().unwrap();
    assert_eq!(published.status, AuthFlowStatus::Completed);
    removal.await.unwrap().unwrap();
    assert!(
        f.auth
            .read_account(&f.request.scope, published.credential_account_id.unwrap())
            .await
            .unwrap()
            .is_some()
    );
    observer.batch_execute("DROP TRIGGER hold_installed_google_publication ON brassclaw_product_auth_accounts; DROP FUNCTION hold_installed_google_publication();").await.unwrap();
}

#[path = "pg_auth_callback_native_tests.rs"]
mod native_callbacks;
