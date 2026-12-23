//! Actual native installation/Auth/Secret transactions. Cached discovery and
//! returned issuer material are controlled inputs, never live provider evidence.
#![cfg(test)]

#[path = "oauth_dcr_unselected_installation_tests.rs"]
mod unselected;

#[path = "oauth_dcr_uninstall_tests.rs"]
mod uninstall;

use super::*;
use crate::pg_auth_product_services::PgAuthProductServices;
use brassclaw_auth::{
    AuthFlowStatus, DcrRegistrationAdmission, DcrRegistrationCompletion, DcrRegistrationOutcome,
    DcrRegistrationState,
};
use brassclaw_extensions::{
    ExtensionActivationState, ExtensionInstallation, ExtensionInstallationId,
    ExtensionInstallationStore, ExtensionManifestRef, ExtensionRemovalRequest,
    PgExtensionInstallationStore,
};
use brassclaw_host_api::{MontyExecutionLimits, UserId};
use brassclaw_secrets::PgSecretStore;

struct Fixture {
    native: crate::runtime::test_pg::native_pg::NativePostgres,
    auth: Arc<PgAuthProductServices>,
    secrets: Arc<PgSecretStore>,
    provider: Arc<OAuthDcrProvider>,
    installations: Arc<PgExtensionInstallationStore>,
    installation: ExtensionInstallation,
    request: DcrOriginalStart,
}
impl Fixture {
    async fn new() -> Self {
        let native = crate::runtime::test_pg::native_pg::NativePostgres::start().await;
        crate::pg_auth_product_services::run_auth_migrations(&native.pool)
            .await
            .unwrap();
        let scope = AuthProductScope::new(
            ResourceScope::local_default(
                UserId::new("installed-dcr-owner").unwrap(),
                InvocationId::new(),
            )
            .unwrap(),
            brassclaw_auth::AuthSurface::Web,
        );
        let catalog =
            crate::available_extensions::AvailableExtensionCatalog::from_first_party_assets()
                .unwrap();
        let available = catalog
            .search("")
            .find(|e| e.package.id.as_str() == "notion")
            .unwrap();
        let (manifest, hash) = crate::extension_lifecycle::prepare_manifest(available).unwrap();
        let requirement = available.summary().unwrap().credential_requirements[0]
            .runtime_requirement
            .clone()
            .unwrap();
        let installation = ExtensionInstallation::new(
            ExtensionInstallationId::new("installed-dcr-fixture").unwrap(),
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
                "installed-dcr-fixture-encryption-key".into(),
                "installed-dcr-fixture",
            )
            .unwrap(),
        );
        let auth = Arc::new(PgAuthProductServices::new(
            native.pool.clone(),
            secrets.clone(),
        ));
        let services = brassclaw_host_runtime::BuiltinObligationServices::new(
            Arc::new(brassclaw_events::InMemoryAuditSink::new()),
            secrets.clone(),
            Arc::new(brassclaw_resources::InMemoryResourceGovernor::new()),
        );
        let settings =
            Arc::new(crate::host_primitive_settings::AcknowledgedPrimitiveSettings::new());
        settings
            .prepare_bootstrap(brassclaw_host_runtime::HostPrimitiveSettings {
                revision: 1,
                limits: MontyExecutionLimits::default(),
            })
            .unwrap();
        let mut provider = OAuthDcrProvider::new(
            tests::test_config(),
            Arc::new(
                services.host_http_egress(brassclaw_network::PolicyNetworkHttpEgress::new(
                    brassclaw_network::ReqwestNetworkTransport::default(),
                )),
            ),
            secrets.clone(),
            Arc::new(services.obligation_handler()),
        )
        .unwrap()
        .with_primitive_settings_source(Some(settings));
        provider.native_auth_owner = Some(auth.clone());
        *provider.metadata_cache.write().await = Some(CachedAuthorizationServerMetadata {
            metadata: AuthorizationServerMetadata {
                authorization_endpoint: "https://127.0.0.1:9/authorize".into(),
                token_endpoint: "https://127.0.0.1:9/token".into(),
                registration_endpoint: "https://127.0.0.1:9/register".into(),
            },
            stored_at: Instant::now(),
            ttl_secs: 120,
        });
        let setup =
            brassclaw_auth::CredentialRequirementSetup::new(&scope, requirement, None).unwrap();
        let request = DcrOriginalStart {
            selected_installation: Some(
                crate::pg_auth_product_services::oauth_installation::selection(
                    &scope,
                    &installation,
                )
                .unwrap(),
            ),
            requirement_setup: Some(Box::new(setup)),
            scope,
            flow_id: AuthFlowId::new(),
            account_label: CredentialAccountLabel::new("installed DCR fixture").unwrap(),
            provider_scopes: vec![],
            continuation: AuthContinuationRef::SetupOnly,
            update_binding: None,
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
            secrets,
            provider: Arc::new(provider),
            installations,
            installation,
            request,
        }
    }
    async fn prepare(
        &self,
        request: &DcrOriginalStart,
    ) -> Result<DcrRegistrationState, AuthProductError> {
        self.auth
            .prepare_installed_dcr_original(self.provider.as_ref(), request, &self.installation)
            .await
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
    async fn returned(&self, state: DcrRegistrationState) -> DcrRegistrationState {
        self.returned_with_body(
            state,
            br#"{"client_id":"controlled-installed-dcr-client"}"#.to_vec(),
        )
        .await
    }
    async fn returned_with_body(
        &self,
        state: DcrRegistrationState,
        body: Vec<u8>,
    ) -> DcrRegistrationState {
        let DcrRegistrationAdmission::Dispatch(dispatched) = self
            .auth
            .claim_dcr_registration(&state.action.original)
            .await
            .unwrap()
        else {
            panic!("first actual registration claim");
        };
        let original = &dispatched.action.original;
        let response = private_material::DcrResponseRecord::capture(
            brassclaw_host_api::RuntimeHttpEgressResponse {
                status: 201,
                headers: vec![],
                request_bytes: 0,
                response_bytes: body.len() as u64,
                body,
                saved_body: None,
                redaction_applied: false,
            },
        )
        .encode()
        .unwrap();
        let reference = self
            .provider
            .retain_dcr_original(
                &original.scope.resource,
                original
                    .artifact_handle(brassclaw_auth::DcrArtifactSlot::RegistrationResponse)
                    .unwrap(),
                response,
                dispatched.action.response_context(201).unwrap(),
            )
            .await
            .unwrap();
        let submitted_at = dispatched.action.submitted_at().unwrap();
        self.auth
            .record_dcr_registration(
                &original.scope.clone(),
                DcrRegistrationCompletion {
                    dispatched: dispatched.action,
                    outcome: DcrRegistrationOutcome::Returned {
                        submitted_at,
                        status: 201,
                        response: reference,
                    },
                },
            )
            .await
            .unwrap()
    }
    async fn finish(
        &self,
        state: DcrRegistrationState,
    ) -> Result<brassclaw_auth::AuthFlowRecord, AuthProductError> {
        let original = &state.action.original;
        let raw = self
            .provider
            .read_dcr_material(original, original.preparation.clone(), "preparation-read")
            .await?;
        let preparation = private_material::DcrPreparationRecord::decode(&raw)?;
        let manager: Arc<dyn AuthFlowManager> = self.auth.clone();
        self.provider
            .finish_original_registration(&manager, state, &preparation)
            .await
    }
    async fn assert_outputs_absent(&self, original: &brassclaw_auth::DcrRegistrationOriginal) {
        for slot in [
            brassclaw_auth::DcrArtifactSlot::PkceOriginal,
            brassclaw_auth::DcrArtifactSlot::Pkce,
            brassclaw_auth::DcrArtifactSlot::ClientOriginal,
            brassclaw_auth::DcrArtifactSlot::Client,
        ] {
            assert!(
                self.secrets
                    .custody(
                        &original.scope.resource,
                        &original.artifact_handle(slot).unwrap()
                    )
                    .await
                    .unwrap()
                    .is_none()
            );
        }
    }
}

#[tokio::test]
async fn installed_dcr_first_private_and_flow_rollback_together_and_converge() {
    let f = Fixture::new().await;
    let foreign: Arc<dyn AuthFlowManager> =
        Arc::new(brassclaw_auth::InMemoryAuthProductServices::new());
    assert!(matches!(
        f.provider
            .start_installed_registration(&foreign, f.request.clone(), &f.installation)
            .await,
        Err(AuthProductError::BackendConflict)
    ));
    assert!(
        f.auth
            .get_flow(&f.request.scope, f.request.flow_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        f.provider
            .read_preparation_original(&f.request)
            .await
            .unwrap()
            .is_none()
    );
    let sql = f.native.pool.get().await.unwrap();
    sql.batch_execute("CREATE FUNCTION reject_installed_dcr_first() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.data->'auth_custody'->'dcr_registration'->'original' IS NOT NULL THEN RAISE EXCEPTION 'controlled final DCR flow failure'; END IF; RETURN NEW; END $$; CREATE TRIGGER reject_installed_dcr_first BEFORE UPDATE ON brassclaw_product_auth_flows FOR EACH ROW EXECUTE FUNCTION reject_installed_dcr_first();").await.unwrap();
    assert!(f.prepare(&f.request).await.is_err());
    assert!(
        f.auth
            .get_flow(&f.request.scope, f.request.flow_id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        f.provider
            .read_preparation_original(&f.request)
            .await
            .unwrap()
            .is_none()
    );
    sql.batch_execute("DROP TRIGGER reject_installed_dcr_first ON brassclaw_product_auth_flows; DROP FUNCTION reject_installed_dcr_first();").await.unwrap();
    drop(sql);
    let second = PgAuthProductServices::new(f.native.pool.clone(), f.secrets.clone());
    let (a, b) = tokio::join!(
        f.prepare(&f.request),
        second.prepare_installed_dcr_original(f.provider.as_ref(), &f.request, &f.installation)
    );
    let a = a.unwrap();
    assert_eq!(a, b.unwrap());
    assert_eq!(
        a.action.original.preparation_context()["format"],
        "dcr-registration-preparation/3"
    );
    assert_eq!(
        a.action.original.selected_installation,
        f.request.selected_installation
    );
    let mut stale = f.request.clone();
    stale.flow_id = AuthFlowId::new();
    stale.selected_installation.as_mut().unwrap().generation = uuid::Uuid::new_v4();
    assert!(f.prepare(&stale).await.is_err());
    assert!(
        f.provider
            .read_preparation_original(&stale)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn installed_dcr_removal_blocks_new_registration_and_preserves_returned_original() {
    let f = Fixture::new().await;
    let first = f.prepare(&f.request).await.unwrap();
    let mut other = f.request.clone();
    other.flow_id = AuthFlowId::new();
    let pending = f.prepare(&other).await.unwrap();
    let DcrRegistrationAdmission::Dispatch(dispatched) = f
        .auth
        .claim_dcr_registration(&first.action.original)
        .await
        .unwrap()
    else {
        panic!("first DCR claim");
    };
    f.remove().await;
    assert!(
        f.auth
            .claim_dcr_registration(&pending.action.original)
            .await
            .is_err()
    );
    let original = &dispatched.action.original;
    let response = f
        .provider
        .retain_dcr_original(
            &original.scope.resource,
            original
                .artifact_handle(brassclaw_auth::DcrArtifactSlot::RegistrationResponse)
                .unwrap(),
            SecretString::from("controlled late issuer response"),
            dispatched.action.response_context(201).unwrap(),
        )
        .await
        .unwrap();
    let submitted_at = dispatched.action.submitted_at().unwrap();
    let returned = f
        .auth
        .record_dcr_registration(
            &original.scope.clone(),
            DcrRegistrationCompletion {
                dispatched: dispatched.action,
                outcome: DcrRegistrationOutcome::Returned {
                    submitted_at,
                    status: 201,
                    response: response.clone(),
                },
            },
        )
        .await
        .unwrap();
    assert!(matches!(
        returned.action.outcome,
        DcrRegistrationOutcome::Returned { .. }
    ));
    assert!(matches!(
        f.auth
            .claim_dcr_registration(&returned.action.original)
            .await
            .unwrap(),
        DcrRegistrationAdmission::Original(_)
    ));
    assert!(
        f.auth
            .publish_installed_dcr_outputs(
                &returned.action,
                brassclaw_auth::OAuthAuthorizationUrl::new(
                    "https://127.0.0.1:9/authorize?client_id=controlled"
                )
                .unwrap(),
                SecretString::from("unused after removal"),
                SecretString::from("unused after removal")
            )
            .await
            .is_err()
    );
    assert!(
        f.secrets
            .custody(&returned.flow.scope.resource, &response.handle)
            .await
            .unwrap()
            .is_some()
    );
    f.assert_outputs_absent(&returned.action.original).await;
    assert_eq!(f.prepare(&f.request).await.unwrap(), returned);
    let mut fresh = f.request.clone();
    fresh.flow_id = AuthFlowId::new();
    assert!(f.prepare(&fresh).await.is_err());
    assert!(
        f.provider
            .read_preparation_original(&fresh)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn installed_dcr_outputs_and_challenge_rollback_together_and_original_survives_removal() {
    let f = Fixture::new().await;
    let returned = f.returned(f.prepare(&f.request).await.unwrap()).await;
    let sql = f.native.pool.get().await.unwrap();
    sql.batch_execute("CREATE FUNCTION reject_installed_dcr_ready() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.data->'auth_custody'->'dcr_registration'->'publication'->>'kind'='ready' THEN RAISE EXCEPTION 'controlled DCR Ready failure after output writes'; END IF; RETURN NEW; END $$; CREATE TRIGGER reject_installed_dcr_ready BEFORE UPDATE ON brassclaw_product_auth_flows FOR EACH ROW EXECUTE FUNCTION reject_installed_dcr_ready();").await.unwrap();
    assert!(f.finish(returned.clone()).await.is_err());
    f.assert_outputs_absent(&returned.action.original).await;
    assert_eq!(
        f.auth
            .read_dcr_registration(&f.request.scope, f.request.flow_id)
            .await
            .unwrap()
            .unwrap(),
        returned
    );
    sql.batch_execute("DROP TRIGGER reject_installed_dcr_ready ON brassclaw_product_auth_flows; DROP FUNCTION reject_installed_dcr_ready();").await.unwrap();
    drop(sql);
    let flow = f.finish(returned.clone()).await.unwrap();
    assert_eq!(flow.status, AuthFlowStatus::AwaitingUser);
    let ready = f
        .auth
        .read_dcr_registration(&f.request.scope, f.request.flow_id)
        .await
        .unwrap()
        .unwrap();
    let brassclaw_auth::DcrChallengePublication::Ready(challenge) = &ready.action.publication
    else {
        panic!("actual Ready challenge");
    };
    crate::auth_dcr_custody::outputs(f.secrets.as_ref(), &ready.action, challenge)
        .await
        .unwrap();
    f.remove().await;
    assert_eq!(f.finish(ready.clone()).await.unwrap(), flow);
    let prepared = brassclaw_auth::OAuthCallbackPrepared {
        original: brassclaw_auth::OAuthCallbackOriginal {
            scope: f.request.scope.clone(),
            flow_id: f.request.flow_id,
            provider: ready.action.original.provider.clone(),
            account_label: ready.action.original.account_label.clone(),
            requested_scopes: vec![],
            opaque_state_hash: ready.action.original.opaque_state_hash.clone(),
            pkce_verifier_hash: ready.action.original.pkce_verifier_hash.clone(),
            authorization_code_hash: brassclaw_auth::AuthorizationCodeHash::new("d".repeat(64))
                .unwrap(),
        },
        destinations: brassclaw_auth::OAuthTokenDestinations {
            access_secret: SecretHandle::new("installed-dcr-access").unwrap(),
            refresh_secret: SecretHandle::new("installed-dcr-refresh").unwrap(),
        },
    };
    assert!(
        f.auth
            .claim_oauth_callback(&f.request.scope, prepared)
            .await
            .is_err()
    );
}

async fn waiting_on(pool: &brassclaw_pg::PgPool, blocker: i32) -> i32 {
    tokio::time::timeout(Duration::from_secs(10),async { let client=pool.get().await.unwrap();loop { let rows=client.query("SELECT pid FROM pg_stat_activity WHERE datname=current_database() AND pid<>pg_backend_pid() AND $1=ANY(pg_blocking_pids(pid))",&[&blocker]).await.unwrap();if let [row]=rows.as_slice(){return row.get(0);}assert!(rows.len()<2);tokio::time::sleep(Duration::from_millis(5)).await; } }).await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn installed_dcr_challenge_publication_holds_generation_fence_through_commit() {
    let f = Fixture::new().await;
    let returned = f.returned(f.prepare(&f.request).await.unwrap()).await;
    let observer = f.native.pool.get().await.unwrap();
    let observer_pid: i32 = observer
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    observer.batch_execute("CREATE FUNCTION hold_installed_dcr_ready() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.data->'auth_custody'->'dcr_registration'->'publication'->>'kind'='ready' THEN PERFORM pg_advisory_xact_lock(1311001); END IF; RETURN NEW; END $$; CREATE TRIGGER hold_installed_dcr_ready BEFORE UPDATE ON brassclaw_product_auth_flows FOR EACH ROW EXECUTE FUNCTION hold_installed_dcr_ready(); SELECT pg_advisory_lock(1311001);").await.unwrap();
    let provider = f.provider.clone();
    let manager: Arc<dyn AuthFlowManager> = f.auth.clone();
    let state = returned.clone();
    let publication = tokio::spawn(async move {
        let raw = provider
            .read_dcr_material(
                &state.action.original,
                state.action.original.preparation.clone(),
                "preparation-read",
            )
            .await
            .unwrap();
        let preparation = private_material::DcrPreparationRecord::decode(&raw).unwrap();
        provider
            .finish_original_registration(&manager, state, &preparation)
            .await
    });
    let publication_pid = waiting_on(&f.native.pool, observer_pid).await;
    let store = f.installations.clone();
    let request = ExtensionRemovalRequest {
        scope: f.request.scope.resource.clone(),
        installation_id: f.installation.installation_id().clone(),
        generation: f.installation.generation().unwrap(),
    };
    let removal = tokio::spawn(async move { store.claim_removal(request).await });
    waiting_on(&f.native.pool, publication_pid).await;
    assert!(!publication.is_finished() && !removal.is_finished());
    assert!(
        observer
            .query_one("SELECT pg_advisory_unlock(1311001)", &[])
            .await
            .unwrap()
            .get::<_, bool>(0)
    );
    assert_eq!(
        publication.await.unwrap().unwrap().status,
        AuthFlowStatus::AwaitingUser
    );
    removal.await.unwrap().unwrap();
    let ready = f
        .auth
        .read_dcr_registration(&f.request.scope, f.request.flow_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(f.finish(ready.clone()).await.unwrap(), ready.flow);
    observer.batch_execute("DROP TRIGGER hold_installed_dcr_ready ON brassclaw_product_auth_flows; DROP FUNCTION hold_installed_dcr_ready();").await.unwrap();
}

fn callback(
    original: &brassclaw_auth::DcrRegistrationOriginal,
) -> brassclaw_auth::OAuthCallbackPrepared {
    brassclaw_auth::OAuthCallbackPrepared {
        original: brassclaw_auth::OAuthCallbackOriginal {
            scope: original.scope.clone(),
            flow_id: original.flow_id,
            provider: original.provider.clone(),
            account_label: original.account_label.clone(),
            requested_scopes: original.requested_scopes.clone(),
            opaque_state_hash: original.opaque_state_hash.clone(),
            pkce_verifier_hash: original.pkce_verifier_hash.clone(),
            authorization_code_hash: brassclaw_auth::AuthorizationCodeHash::new("d".repeat(64))
                .unwrap(),
        },
        destinations: brassclaw_auth::OAuthTokenDestinations {
            access_secret: SecretHandle::new(format!("installed-dcr-access-{}", original.flow_id))
                .unwrap(),
            refresh_secret: SecretHandle::new(format!(
                "installed-dcr-refresh-{}",
                original.flow_id
            ))
            .unwrap(),
        },
    }
}
async fn callback_returned(
    f: &Fixture,
    dispatched: &brassclaw_auth::OAuthCallbackState,
) -> brassclaw_auth::OAuthCallbackInput {
    let original = &dispatched.action.original;
    f.secrets
        .put(
            original.scope.resource.clone(),
            dispatched.action.destinations.access_secret.clone(),
            SecretString::from("controlled returned DCR callback access"),
        )
        .await
        .unwrap();
    brassclaw_auth::OAuthCallbackInput {
        dispatched: Some(dispatched.action.clone()),
        flow_id: original.flow_id,
        opaque_state_hash: original.opaque_state_hash.clone(),
        outcome: brassclaw_auth::ProviderCallbackOutcome::Authorized {
            exchange: Box::new(brassclaw_auth::OAuthProviderExchange {
                provider: original.provider.clone(),
                account_label: original.account_label.clone(),
                authorization_code_hash: original.authorization_code_hash.clone(),
                pkce_verifier_hash: original.pkce_verifier_hash.clone(),
                access_secret: dispatched.action.destinations.access_secret.clone(),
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

#[tokio::test]
async fn installed_dcr_callback_keeps_completed_account_and_fences_late_publication() {
    let f = Fixture::new().await;
    let ready = f.returned(f.prepare(&f.request).await.unwrap()).await;
    f.finish(ready.clone()).await.unwrap();
    let prepared = callback(&ready.action.original);
    let brassclaw_auth::OAuthCallbackAdmission::Dispatch(dispatched) = f
        .auth
        .claim_oauth_callback(&f.request.scope, prepared.clone())
        .await
        .unwrap()
    else {
        panic!("first callback claim");
    };
    let published = f
        .auth
        .complete_oauth_callback(&f.request.scope, callback_returned(&f, &dispatched).await)
        .await
        .unwrap();
    assert_eq!(published.status, AuthFlowStatus::Completed);
    let account = brassclaw_auth::CredentialAccountService::get_account(
        f.auth.as_ref(),
        brassclaw_auth::CredentialAccountLookupRequest::new(
            f.request.scope.clone(),
            published.credential_account_id.unwrap(),
        ),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(
        account.ownership,
        brassclaw_auth::CredentialOwnership::UserReusable
    );
    assert!(account.owner_extension.is_none());
    let mut next = f.request.clone();
    next.flow_id = AuthFlowId::new();
    let requirement = next
        .requirement_setup
        .as_ref()
        .unwrap()
        .requirement()
        .clone();
    let previous = brassclaw_auth::CredentialAccountRecordSource::requirement_selection(
        f.auth.as_ref(),
        &next.scope,
        &requirement,
    )
    .await
    .unwrap()
    .unwrap();
    next.requirement_setup = Some(Box::new(
        brassclaw_auth::CredentialRequirementSetup::new(&next.scope, requirement, Some(previous))
            .unwrap(),
    ));
    let late = f.returned(f.prepare(&next).await.unwrap()).await;
    f.finish(late.clone()).await.unwrap();
    let late_prepared = callback(&late.action.original);
    let brassclaw_auth::OAuthCallbackAdmission::Dispatch(late_dispatched) = f
        .auth
        .claim_oauth_callback(&next.scope, late_prepared.clone())
        .await
        .unwrap()
    else {
        panic!("first late callback claim");
    };
    f.remove().await;
    assert_eq!(
        f.auth
            .complete_oauth_callback(&next.scope, callback_returned(&f, &late_dispatched).await)
            .await,
        Err(AuthProductError::BackendUnavailable),
    );
    let actual = f
        .auth
        .read_oauth_callback_original(&next.scope, &late_prepared.original.reference())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        actual.action.outcome,
        brassclaw_auth::OAuthCallbackOutcome::Returned(_)
    ));
    assert_eq!(
        actual.action.publication,
        brassclaw_auth::OAuthCallbackPublication::Pending
    );
    assert!(
        brassclaw_auth::CredentialAccountService::get_account(
            f.auth.as_ref(),
            brassclaw_auth::CredentialAccountLookupRequest::new(
                next.scope.clone(),
                actual.action.target_account_id()
            )
        )
        .await
        .unwrap()
        .is_none()
    );
    assert!(matches!(
        f.auth
            .claim_oauth_callback(&next.scope, late_prepared)
            .await
            .unwrap(),
        brassclaw_auth::OAuthCallbackAdmission::Original(_)
    ));
    assert_eq!(
        f.auth
            .reconcile_oauth_callback(&f.request.scope, &prepared.original.reference())
            .await
            .unwrap()
            .flow,
        published
    );
}

#[path = "oauth_dcr_native_callback_tests.rs"]
mod native_callbacks;
