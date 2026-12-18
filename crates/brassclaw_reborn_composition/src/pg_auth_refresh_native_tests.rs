//! Actual shared account-service calls, dedicated PostgreSQL and the real host
//! Original HTTP pipeline. Only the issuer location and timing are controlled.
#![cfg(test)]

use super::*;
use brassclaw_auth::{
    CredentialAccountLookupRequest, CredentialRefreshOutcomeKind, CredentialRefreshRequest,
};
use brassclaw_network::{NetworkHttpTransport, NetworkTransportRequest};
use brassclaw_secrets::SecretStore;
use std::sync::atomic::{AtomicBool, AtomicU16};

#[derive(Debug, Default)]
struct PreparationGate {
    hold: AtomicBool,
    entered: Notify,
    release: Notify,
}
#[async_trait::async_trait]
impl brassclaw_host_runtime::HostPrimitiveSettingsSource for PreparationGate {
    async fn snapshot(
        &self,
    ) -> Result<
        brassclaw_host_runtime::HostPrimitiveSettings,
        brassclaw_host_runtime::FirstPartyCapabilityError,
    > {
        if self.hold.swap(false, Ordering::SeqCst) {
            self.entered.notify_one();
            self.release.notified().await;
        }
        Ok(brassclaw_host_runtime::HostPrimitiveSettings {
            revision: 1,
            limits: brassclaw_host_api::MontyExecutionLimits::default(),
        })
    }
}
struct RefreshIssuer {
    calls: AtomicUsize,
    entered: Notify,
    release: Notify,
    hold: AtomicBool,
    lose_return: AtomicBool,
    status: AtomicU16,
    body: std::sync::Mutex<Vec<u8>>,
    expected_token: std::sync::Mutex<String>,
    token_endpoint: &'static str,
    client_id: &'static str,
    client_secret: Option<&'static str>,
    resource: Option<&'static str>,
}
struct RefreshLoopback {
    endpoint: String,
    state: Arc<RefreshIssuer>,
}
#[async_trait::async_trait]
impl NetworkHttpEgress for RefreshLoopback {
    async fn execute(
        &self,
        request: NetworkHttpRequest,
    ) -> Result<NetworkHttpResponse, NetworkHttpError> {
        assert_eq!(request.url, self.state.token_endpoint);
        assert_eq!(request.method, brassclaw_host_api::NetworkMethod::Post);
        assert!(request.policy.deny_private_ip_ranges);
        let fields: std::collections::BTreeMap<_, _> = url::form_urlencoded::parse(&request.body)
            .into_owned()
            .collect();
        assert_eq!(fields.get("grant_type").unwrap(), "refresh_token");
        assert_eq!(
            fields.get("refresh_token").unwrap(),
            &*self.state.expected_token.lock().unwrap()
        );
        assert_eq!(fields.get("client_id").unwrap(), self.state.client_id);
        assert_eq!(
            fields.get("client_secret").map(String::as_str),
            self.state.client_secret
        );
        assert_eq!(
            fields.get("resource").map(String::as_str),
            self.state.resource
        );
        let response = brassclaw_network::ReqwestNetworkTransport::default()
            .execute(NetworkTransportRequest {
                method: request.method,
                url: self.endpoint.clone(),
                headers: request.headers.clone(),
                body: request.body.clone(),
                resolved_ips: vec!["127.0.0.1".parse().unwrap()],
                response_body_limit: request.response_body_limit,
                timeout_ms: request.timeout_ms,
            })
            .await?;
        if self.state.lose_return.load(Ordering::SeqCst) {
            return Err(NetworkHttpError::Transport {
                reason: "controlled lost refresh return".into(),
                request_bytes: response.usage.request_bytes,
                response_bytes: 0,
            });
        }
        Ok(response)
    }
}
struct RefreshFixture {
    callback: CallbackFixture,
    facade: crate::RebornProductAuthServices,
    request: CredentialRefreshRequest,
    initial: brassclaw_auth::CredentialAccount,
    issuer: Arc<RefreshIssuer>,
    gate: Arc<PreparationGate>,
    stop: tokio_util::sync::CancellationToken,
    server: tokio_util::task::AbortOnDropHandle<()>,
    cut: Option<AckCutTransport>,
}
impl RefreshFixture {
    async fn new(owned: bool, ack: Option<bool>) -> Self {
        let mut callback = CallbackFixture::new_inner(false, false, false, false, owned).await;
        let ready = callback
            .facade
            .handle_oauth_callback(callback.request())
            .await
            .unwrap();
        assert_eq!(callback.issuer.calls.load(Ordering::SeqCst), 1);
        let cut = if let Some(projection) = ack {
            let proxy = AckCutTransport::start(
                secrecy::ExposeSecret::expose_secret(&callback.f.native.url),
                vec![AckCutRule::after_bind(
                    1,
                    vec![
                        b"\"native_refresh\":{".to_vec(),
                        if projection {
                            b"\"projection\":{".to_vec()
                        } else {
                            b"\"projection\":null".to_vec()
                        },
                    ],
                    vec![],
                    AckBoundary::Commit,
                )],
            )
            .await
            .unwrap();
            proxy.pool.resize(1);
            callback.f.auth = Arc::new(PgAuthProductServices::new(
                proxy.pool.clone(),
                Arc::new(
                    PgSecretStore::new(
                        proxy.pool.as_ref().clone(),
                        "installed-google-fixture-encryption-key".into(),
                        "installed-google-fixture",
                    )
                    .unwrap(),
                ),
            ));
            Some(proxy)
        } else {
            None
        };
        let lookup = CredentialAccountLookupRequest::new(
            callback.f.request.scope.clone(),
            ready.credential_account_id.unwrap(),
        );
        let lookup = if owned {
            lookup.for_extension(callback.f.installation.extension_id().clone())
        } else {
            lookup
        };
        let initial = callback.f.auth.get_account(lookup).await.unwrap().unwrap();
        let mut scope = callback.f.request.scope.clone();
        scope.resource.invocation_id = brassclaw_host_api::InvocationId::new();
        let mut request =
            CredentialRefreshRequest::new(scope, initial.provider.clone(), initial.id);
        if owned {
            assert_eq!(initial.ownership, CredentialOwnership::ExtensionOwned);
            request = request.for_extension(initial.owner_extension.clone().unwrap());
        }
        let issuer=Arc::new(RefreshIssuer{calls:AtomicUsize::new(0),entered:Notify::new(),release:Notify::new(),hold:AtomicBool::new(false),lose_return:AtomicBool::new(false),status:AtomicU16::new(200),body:std::sync::Mutex::new(serde_json::to_vec(&serde_json::json!({"access_token":"native-refresh-private-access","refresh_token":"native-refresh-private-refresh","expires_in":3600})).unwrap()),expected_token:std::sync::Mutex::new("native-callback-private-refresh".into()),token_endpoint:brassclaw_auth::GOOGLE_TOKEN_ENDPOINT,client_id:"installed-google-client",client_secret:Some("installed-private-client"),resource:None});
        let state = issuer.clone();
        let app = axum::Router::new().route(
            "/token",
            axum::routing::post(move || {
                let state = state.clone();
                async move {
                    state.calls.fetch_add(1, Ordering::SeqCst);
                    state.entered.notify_one();
                    if state.hold.load(Ordering::SeqCst) {
                        state.release.notified().await;
                    }
                    (
                        axum::http::StatusCode::from_u16(state.status.load(Ordering::SeqCst))
                            .unwrap(),
                        [
                            ("content-type", "application/json"),
                            ("set-cookie", "refresh-issuer-private-cookie"),
                        ],
                        state.body.lock().unwrap().clone(),
                    )
                }
            }),
        );
        let (address, stop, server) = crate::test_loopback_http::spawn(app).await;
        let host = brassclaw_host_runtime::HostRuntimeServices::new(
            Arc::new(brassclaw_extensions::ExtensionRegistry::new()),
            Arc::new(brassclaw_filesystem::InMemoryBackend::new()),
            Arc::new(brassclaw_resources::InMemoryResourceGovernor::new()),
            Arc::new(brassclaw_authorization::GrantAuthorizer::new()),
            brassclaw_processes::ProcessServices::in_memory(),
            brassclaw_host_runtime::CapabilitySurfaceVersion::new("native-refresh-integration")
                .unwrap(),
        )
        .with_secret_store(callback.f.auth.secret_store.clone())
        .try_with_host_http_egress(RefreshLoopback {
            endpoint: format!("http://{address}/token"),
            state: issuer.clone(),
        })
        .unwrap();
        let gate = Arc::new(PreparationGate::default());
        let composed = crate::product_auth_providers::compose_provider_client(
            vec![crate::input::OAuthProviderBackendConfig {
                spec: crate::google_oauth::google_provider_spec(),
                client: crate::OAuthClientConfig::new(
                    "new-current-client",
                    "https://new.example/callback",
                    Some("new-current-secret".into()),
                )
                .unwrap(),
            }],
            vec![],
            callback.f.auth.secret_store.clone(),
            host.product_auth_provider_runtime_ports().unwrap(),
            Some(gate.clone()),
        )
        .unwrap();
        let facade = crate::RebornProductAuthServicePorts::from_shared_with_provider(
            callback.f.auth.clone(),
            composed.client.unwrap(),
        )
        .into_services(Arc::new(NoContinuation))
        .with_native_auth_owner(callback.f.auth.clone())
        .unwrap()
        .with_oauth_gate_registry(composed.gate_registry.unwrap())
        .with_native_oauth_client(composed.native_client)
        .unwrap();
        Self {
            callback,
            facade,
            request,
            initial,
            issuer,
            gate,
            stop,
            server,
            cut,
        }
    }
    async fn refresh(&self) -> Result<brassclaw_auth::CredentialRefreshReport, AuthProductError> {
        self.facade
            .credential_account_service()
            .refresh_account(self.request.clone())
            .await
    }
    async fn document(&self) -> serde_json::Value {
        let client = self.callback.f.native.pool.get().await.unwrap();
        client
            .query_one(
                "SELECT data FROM brassclaw_product_auth_refreshes WHERE tenant_id=$1 AND id=$2",
                &[
                    &self.request.scope.resource.tenant_id.as_str(),
                    &self.request.id.to_string(),
                ],
            )
            .await
            .unwrap()
            .get(0)
    }
    async fn account(&self) -> brassclaw_auth::CredentialAccount {
        let lookup =
            CredentialAccountLookupRequest::new(self.initial.scope.clone(), self.initial.id);
        let lookup = match &self.request.requester_extension {
            Some(extension) => lookup.for_extension(extension.clone()),
            None => lookup,
        };
        self.callback
            .f
            .auth
            .get_account(lookup)
            .await
            .unwrap()
            .unwrap()
    }
    async fn finish(self) {
        self.stop.cancel();
        self.server.await.unwrap();
        if let Some(cut) = self.cut {
            cut.shutdown().await.unwrap();
        }
        self.callback.finish().await;
    }
}

#[tokio::test]
async fn native_refresh_shared_port_seals_rotation_and_recovers_without_current_provider() {
    let f = RefreshFixture::new(false, None).await;
    // Ordinary public lookups keep exact scope identity. Only the attached
    // refresh owner can authenticate the next invocation at this location.
    assert!(matches!(
        f.facade
            .credential_account_service()
            .get_account(CredentialAccountLookupRequest::new(
                f.request.scope.clone(),
                f.initial.id,
            ))
            .await,
        Err(AuthProductError::CrossScopeDenied)
    ));
    let mut foreign = f.request.clone();
    foreign.scope.resource.thread_id =
        Some(brassclaw_host_api::ThreadId::new("foreign-refresh-thread").unwrap());
    assert_ne!(
        foreign.scope.resource.thread_id,
        f.initial.scope.resource.thread_id
    );
    assert!(matches!(
        f.facade
            .credential_account_service()
            .refresh_account(foreign)
            .await,
        Err(AuthProductError::CrossScopeDenied)
    ));
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 0);
    let result = f.refresh().await.unwrap();
    assert!(result.refreshed);
    assert!(matches!(
        &result.recovery.state,
        brassclaw_auth::CredentialRecoveryState::Configured { selected_account }
            if selected_account.id == f.initial.id
    ));
    let doc = f.document().await;
    let outputs = &doc["native_refresh"]["projection"]["outputs"];
    let account = f.account().await;
    assert_ne!(account.access_secret, f.initial.access_secret);
    assert_ne!(account.refresh_secret, f.initial.refresh_secret);
    let access: brassclaw_secrets::SecretCustodySource =
        serde_json::from_value(outputs["access"].clone()).unwrap();
    assert_eq!(access.scope, f.initial.scope.resource);
    assert_ne!(access.scope, f.request.scope.resource);
    assert_eq!(
        f.callback
            .f
            .auth
            .secret_store
            .record_reference(&access.scope, &access.handle)
            .await
            .unwrap()
            .as_ref(),
        Some(&access.reference)
    );
    assert!(outputs["refresh_client"].is_object());
    for raw in [
        "native-refresh-private-access",
        "native-refresh-private-refresh",
        "installed-private-client",
        "refresh-issuer-private-cookie",
    ] {
        assert!(!doc.to_string().contains(raw));
        assert!(!serde_json::to_string(&result).unwrap().contains(raw));
    }
    let unavailable = f.facade.clone().with_provider_client(Arc::new(
        crate::product_auth_durable::UnavailableAuthProviderClient,
    ));
    assert_eq!(
        unavailable
            .credential_account_service()
            .refresh_account(f.request.clone())
            .await
            .unwrap(),
        result
    );
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 1);
    f.finish().await;
}

#[tokio::test]
async fn native_refresh_no_rotation_preserves_actual_source_and_client_binding() {
    let f = RefreshFixture::new(false, None).await;
    *f.issuer.body.lock().unwrap() =
        br#"{"access_token":"native-refresh-private-access","expires_in":3600}"#.to_vec();
    assert!(f.refresh().await.unwrap().refreshed);
    let account = f.account().await;
    assert_eq!(account.refresh_secret, f.initial.refresh_secret);
    let doc = f.document().await;
    assert!(doc["native_refresh"]["projection"]["outputs"]["refresh"].is_null());
    assert!(doc["native_refresh"]["projection"]["outputs"]["refresh_client"].is_null());
    assert_eq!(account.scopes, f.initial.scopes);
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 1);
    f.finish().await;
}

#[tokio::test]
async fn native_refresh_lost_http_return_stays_unconfirmed_without_second_post() {
    let f = RefreshFixture::new(false, None).await;
    f.issuer.lose_return.store(true, Ordering::SeqCst);
    let first = f.refresh().await.unwrap();
    assert!(!first.refreshed);
    assert_eq!(
        first.original.as_ref().unwrap().outcome,
        CredentialRefreshOutcomeKind::Unconfirmed
    );
    assert_eq!(f.account().await, f.initial);
    let doc = f.document().await;
    assert!(doc["native_refresh"]["transport"].is_object());
    assert!(doc["native_refresh"]["response"].is_null());
    assert_eq!(f.refresh().await.unwrap(), first);
    assert_eq!(f.document().await, doc);
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 1);
    f.finish().await;
}

#[tokio::test]
async fn native_refresh_malformed_reply_retains_unknown_without_token_publication() {
    let f = RefreshFixture::new(false, None).await;
    *f.issuer.body.lock().unwrap() = b"actual-unusable-refresh-body".to_vec();
    let first = f.refresh().await.unwrap();
    assert!(!first.refreshed);
    assert_eq!(
        first.original.as_ref().unwrap().outcome,
        CredentialRefreshOutcomeKind::Unconfirmed
    );
    let doc = f.document().await;
    assert!(doc["native_refresh"]["response"].is_object());
    assert!(doc["native_refresh"]["projection"]["outputs"].is_null());
    assert_eq!(f.refresh().await.unwrap(), first);
    assert_eq!(f.account().await.access_secret, f.initial.access_secret);
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 1);
    f.finish().await;
}

#[tokio::test]
async fn native_refresh_lost_projection_commit_ack_recovers_actual_sealed_result() {
    let f = RefreshFixture::new(false, Some(true)).await;
    f.cut.as_ref().unwrap().arm(1).unwrap();
    let first = f.refresh().await.unwrap();
    assert!(first.refreshed);
    assert_eq!(f.cut.as_ref().unwrap().cut_count(), 1);
    assert_eq!(f.refresh().await.unwrap(), first);
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 1);
    assert!(f.document().await["native_refresh"]["projection"].is_object());
    f.finish().await;
}

#[tokio::test]
async fn native_refresh_lost_admission_commit_ack_never_dispatches_a_recovered_original() {
    let f = RefreshFixture::new(false, Some(false)).await;
    f.cut.as_ref().unwrap().arm(1).unwrap();
    assert!(f.refresh().await.is_err());
    assert_eq!(f.cut.as_ref().unwrap().cut_count(), 1);
    let original = f.refresh().await.unwrap();
    assert!(!original.refreshed);
    assert_eq!(
        original.original.unwrap().outcome,
        CredentialRefreshOutcomeKind::Unconfirmed
    );
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 0);
    assert_eq!(f.account().await, f.initial);
    f.finish().await;
}

async fn wait_entered(notify: &Notify) {
    tokio::time::timeout(std::time::Duration::from_secs(10), notify.notified())
        .await
        .unwrap();
}

#[tokio::test]
async fn native_refresh_joint_publication_rollback_recovers_raw_reply_without_current_client() {
    let f = RefreshFixture::new(false, None).await;
    let sql = f.callback.f.native.pool.get().await.unwrap();
    sql.batch_execute("CREATE FUNCTION reject_native_refresh_publication() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.data->'native_refresh'->'projection' IS NOT NULL AND NEW.data->'native_refresh'->'projection' != 'null'::jsonb THEN RAISE EXCEPTION 'controlled refresh publication rollback'; END IF; RETURN NEW; END $$; CREATE TRIGGER reject_native_refresh_publication BEFORE UPDATE ON brassclaw_product_auth_refreshes FOR EACH ROW EXECUTE FUNCTION reject_native_refresh_publication();").await.unwrap();
    assert!(f.refresh().await.is_err());
    let doc = f.document().await;
    assert!(doc["native_refresh"]["response"].is_object());
    assert!(doc["native_refresh"]["projection"].is_null());
    assert_eq!(f.account().await, f.initial);
    let action: brassclaw_auth::CredentialRefreshAction = serde_json::from_value(doc).unwrap();
    let target = &action.destinations.unwrap().access_secret;
    assert!(
        f.callback
            .f
            .auth
            .secret_store
            .record_reference(&f.initial.scope.resource, target)
            .await
            .unwrap()
            .is_none()
    );
    sql.batch_execute("DROP TRIGGER reject_native_refresh_publication ON brassclaw_product_auth_refreshes; DROP FUNCTION reject_native_refresh_publication();").await.unwrap();
    drop(sql);
    let recovered = f
        .facade
        .clone()
        .with_provider_client(Arc::new(
            crate::product_auth_durable::UnavailableAuthProviderClient,
        ))
        .credential_account_service()
        .refresh_account(f.request.clone())
        .await
        .unwrap();
    assert!(recovered.refreshed);
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 1);
    f.finish().await;
}

#[tokio::test]
async fn native_refresh_changed_token_generation_before_preflight_refuses_actual_http() {
    let f = RefreshFixture::new(false, None).await;
    f.gate.hold.store(true, Ordering::SeqCst);
    let old = f.initial.refresh_secret.as_ref().unwrap();
    let (result, foreign) = tokio::join!(f.refresh(), async {
        wait_entered(&f.gate.entered).await;
        f.callback
            .f
            .auth
            .secret_store
            .put(
                f.initial.scope.resource.clone(),
                old.clone(),
                "foreign-replacement-refresh".into(),
            )
            .await
            .unwrap();
        let reference = f
            .callback
            .f
            .auth
            .secret_store
            .record_reference(&f.initial.scope.resource, old)
            .await
            .unwrap()
            .unwrap();
        f.gate.release.notify_one();
        reference
    });
    let first = result.unwrap();
    assert!(!first.refreshed);
    assert_eq!(
        first.original.as_ref().unwrap().outcome,
        CredentialRefreshOutcomeKind::Unconfirmed
    );
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        f.callback
            .f
            .auth
            .secret_store
            .record_reference(&f.initial.scope.resource, old)
            .await
            .unwrap()
            .as_ref(),
        Some(&foreign)
    );
    assert_eq!(f.refresh().await.unwrap(), first);
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 0);
    f.finish().await;
}

#[tokio::test]
async fn native_refresh_preoccupied_actual_output_is_preserved_without_issuer_dispatch() {
    let f = RefreshFixture::new(false, None).await;
    f.gate.hold.store(true, Ordering::SeqCst);
    let (result, (target, reference)) = tokio::join!(f.refresh(), async {
        wait_entered(&f.gate.entered).await;
        let action: brassclaw_auth::CredentialRefreshAction =
            serde_json::from_value(f.document().await).unwrap();
        let target = action.destinations.unwrap().access_secret;
        f.callback
            .f
            .auth
            .secret_store
            .put(
                f.initial.scope.resource.clone(),
                target.clone(),
                "foreign-preoccupied-access".into(),
            )
            .await
            .unwrap();
        let reference = f
            .callback
            .f
            .auth
            .secret_store
            .record_reference(&f.initial.scope.resource, &target)
            .await
            .unwrap()
            .unwrap();
        f.gate.release.notify_one();
        (target, reference)
    });
    assert!(!result.unwrap().refreshed);
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        f.callback
            .f
            .auth
            .secret_store
            .record_reference(&f.initial.scope.resource, &target)
            .await
            .unwrap()
            .as_ref(),
        Some(&reference)
    );
    assert_eq!(f.account().await, f.initial);
    f.finish().await;
}

#[tokio::test]
async fn native_refresh_removing_retains_late_issuer_reply_without_new_token_outputs() {
    let f = RefreshFixture::new(true, None).await;
    let mut missing_requester = f.request.clone();
    missing_requester.requester_extension = None;
    assert!(matches!(
        f.facade
            .credential_account_service()
            .refresh_account(missing_requester)
            .await,
        Err(AuthProductError::CrossScopeDenied)
    ));
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 0);
    f.issuer.hold.store(true, Ordering::SeqCst);
    let (result, ()) = tokio::join!(f.refresh(), async {
        wait_entered(&f.issuer.entered).await;
        f.callback.f.remove().await;
        f.issuer.release.notify_one();
    });
    assert!(result.is_err());
    let doc = f.document().await;
    assert!(doc["native_refresh"]["response"].is_object());
    assert!(doc["native_refresh"]["projection"].is_null());
    let action: brassclaw_auth::CredentialRefreshAction = serde_json::from_value(doc).unwrap();
    let destinations = action.destinations.unwrap();
    for target in [&destinations.access_secret, &destinations.refresh_secret] {
        assert!(
            f.callback
                .f
                .auth
                .secret_store
                .record_reference(&f.initial.scope.resource, target)
                .await
                .unwrap()
                .is_none()
        );
    }
    assert!(f.refresh().await.is_err());
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 1);
    f.finish().await;
}

#[tokio::test]
async fn native_refresh_revoked_account_retains_issued_generations_without_republishing_account() {
    let f = RefreshFixture::new(false, None).await;
    f.issuer.hold.store(true, Ordering::SeqCst);
    let (result, ()) = tokio::join!(f.refresh(), async {
        wait_entered(&f.issuer.entered).await;
        f.callback
            .f
            .auth
            .update_status(
                &f.initial.scope,
                f.initial.id,
                CredentialAccountStatus::Revoked,
            )
            .await
            .unwrap();
        f.issuer.release.notify_one();
    });
    let first = result.unwrap();
    assert!(!first.refreshed);
    assert_eq!(
        first.original.as_ref().unwrap().publication,
        brassclaw_auth::CredentialRefreshPublication::Superseded
    );
    let account = f.account().await;
    assert_eq!(account.status, CredentialAccountStatus::Revoked);
    assert_eq!(account.access_secret, f.initial.access_secret);
    assert!(f.document().await["native_refresh"]["projection"]["outputs"].is_object());
    assert_eq!(f.refresh().await.unwrap(), first);
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 1);
    f.finish().await;
}

#[tokio::test]
async fn native_refresh_changed_plaintext_snapshot_cannot_rebind_a_sealed_publication() {
    let f = RefreshFixture::new(false, None).await;
    assert!(f.refresh().await.unwrap().refreshed);
    f.callback.f.native.pool.get().await.unwrap().execute("UPDATE brassclaw_product_auth_refreshes SET data=jsonb_set(jsonb_set(data,'{expected_account,label}','\"rewritten-snapshot\"'::jsonb),'{native_refresh,dispatched,expected_account,label}','\"rewritten-snapshot\"'::jsonb),revision=revision+1 WHERE tenant_id=$1 AND id=$2",&[&f.request.scope.resource.tenant_id.as_str(),&f.request.id.to_string()]).await.unwrap();
    assert!(f.refresh().await.is_err());
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 1);
    f.finish().await;
}

#[tokio::test]
async fn native_refresh_independent_shared_wrappers_observe_one_actual_issuer_attempt() {
    let f = RefreshFixture::new(false, None).await;
    f.issuer.hold.store(true, Ordering::SeqCst);
    let other = crate::RebornProductAuthServicePorts::from_composed(Arc::new(f.facade.clone()))
        .into_services(Arc::new(NoContinuation));
    let (first, observed) = tokio::join!(f.refresh(), async {
        wait_entered(&f.issuer.entered).await;
        let observed = other
            .credential_account_service()
            .refresh_account(f.request.clone())
            .await
            .unwrap();
        f.issuer.release.notify_one();
        observed
    });
    assert!(!observed.refreshed);
    assert_eq!(
        observed.original.unwrap().outcome,
        CredentialRefreshOutcomeKind::Unconfirmed
    );
    let first = first.unwrap();
    assert!(first.refreshed);
    assert_eq!(
        other
            .credential_account_service()
            .refresh_account(f.request.clone())
            .await
            .unwrap(),
        first
    );
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 1);
    f.finish().await;
}

#[tokio::test]
async fn native_refresh_successor_uses_the_retained_rotated_client_not_new_configuration() {
    let f = RefreshFixture::new(false, None).await;
    assert!(f.refresh().await.unwrap().refreshed);
    *f.issuer.expected_token.lock().unwrap() = "native-refresh-private-refresh".into();
    let request = CredentialRefreshRequest::new(
        f.request.scope.clone(),
        f.request.provider.clone(),
        f.initial.id,
    );
    assert!(
        f.facade
            .credential_account_service()
            .refresh_account(request.clone())
            .await
            .unwrap()
            .refreshed
    );
    assert!(
        f.facade
            .credential_account_service()
            .refresh_account(request)
            .await
            .unwrap()
            .refreshed
    );
    assert_eq!(f.issuer.calls.load(Ordering::SeqCst), 2);
    f.finish().await;
}

#[tokio::test]
async fn native_static_refresh_captures_configured_client_and_exact_account_source_once() {
    let f = Fixture::new().await;
    let access = brassclaw_host_api::SecretHandle::new("static-refresh-old-access").unwrap();
    let refresh = brassclaw_host_api::SecretHandle::new("static-refresh-old-refresh").unwrap();
    for (handle, value) in [
        (&access, "static-old-access"),
        (&refresh, "static-old-refresh"),
    ] {
        f.auth
            .secret_store
            .put(
                f.request.scope.resource.clone(),
                handle.clone(),
                value.into(),
            )
            .await
            .unwrap();
    }
    let account = f
        .auth
        .create_account(NewCredentialAccount {
            scope: f.request.scope.clone(),
            provider: AuthProviderId::new("notion").unwrap(),
            label: brassclaw_auth::CredentialAccountLabel::new("configured static fixture")
                .unwrap(),
            status: CredentialAccountStatus::Configured,
            ownership: CredentialOwnership::UserReusable,
            owner_extension: None,
            granted_extensions: vec![],
            access_secret: Some(access),
            access_expires_at: None,
            refresh_secret: Some(refresh),
            scopes: vec![brassclaw_auth::ProviderScope::new("read").unwrap()],
        })
        .await
        .unwrap();
    let spec = crate::notion_oauth::notion_provider_spec();
    let state=Arc::new(RefreshIssuer{calls:AtomicUsize::new(0),entered:Notify::new(),release:Notify::new(),hold:AtomicBool::new(false),lose_return:AtomicBool::new(false),status:AtomicU16::new(200),body:std::sync::Mutex::new(br#"{"access_token":"static-new-access","refresh_token":"static-new-refresh","expires_in":3600}"#.to_vec()),expected_token:std::sync::Mutex::new("static-old-refresh".into()),token_endpoint:spec.token_endpoint,client_id:"static-installed-client",client_secret:Some("static-installed-secret"),resource:spec.resource});
    let count = state.clone();
    let app = axum::Router::new().route(
        "/token",
        axum::routing::post(move || {
            let count = count.clone();
            async move {
                count.calls.fetch_add(1, Ordering::SeqCst);
                (
                    [("content-type", "application/json")],
                    count.body.lock().unwrap().clone(),
                )
            }
        }),
    );
    let (address, stop, server) = crate::test_loopback_http::spawn(app).await;
    let host = brassclaw_host_runtime::HostRuntimeServices::new(
        Arc::new(brassclaw_extensions::ExtensionRegistry::new()),
        Arc::new(brassclaw_filesystem::InMemoryBackend::new()),
        Arc::new(brassclaw_resources::InMemoryResourceGovernor::new()),
        Arc::new(brassclaw_authorization::GrantAuthorizer::new()),
        brassclaw_processes::ProcessServices::in_memory(),
        brassclaw_host_runtime::CapabilitySurfaceVersion::new("native-static-refresh").unwrap(),
    )
    .with_secret_store(f.auth.secret_store.clone())
    .try_with_host_http_egress(RefreshLoopback {
        endpoint: format!("http://{address}/token"),
        state: state.clone(),
    })
    .unwrap();
    let composed = crate::product_auth_providers::compose_provider_client(
        vec![crate::input::OAuthProviderBackendConfig {
            spec,
            client: crate::OAuthClientConfig::new(
                "static-installed-client",
                "https://static.example/callback",
                Some("static-installed-secret".into()),
            )
            .unwrap(),
        }],
        vec![],
        f.auth.secret_store.clone(),
        host.product_auth_provider_runtime_ports().unwrap(),
        None,
    )
    .unwrap();
    let facade = crate::RebornProductAuthServicePorts::from_shared_with_provider(
        f.auth.clone(),
        composed.client.unwrap(),
    )
    .into_services(Arc::new(NoContinuation))
    .with_native_auth_owner(f.auth.clone())
    .unwrap()
    .with_native_oauth_client(composed.native_client)
    .unwrap();
    let mut scope = f.request.scope.clone();
    scope.resource.invocation_id = brassclaw_host_api::InvocationId::new();
    let request = CredentialRefreshRequest::new(scope, account.provider, account.id);
    let first = facade
        .credential_account_service()
        .refresh_account(request.clone())
        .await
        .unwrap();
    assert!(first.refreshed);
    assert_eq!(
        facade
            .clone()
            .with_provider_client(Arc::new(
                crate::product_auth_durable::UnavailableAuthProviderClient
            ))
            .credential_account_service()
            .refresh_account(request.clone())
            .await
            .unwrap(),
        first
    );
    let data: serde_json::Value = f
        .native
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT data FROM brassclaw_product_auth_refreshes WHERE tenant_id=$1 AND id=$2",
            &[
                &request.scope.resource.tenant_id.as_str(),
                &request.id.to_string(),
            ],
        )
        .await
        .unwrap()
        .get(0);
    assert!(data["native_refresh"]["client_binding"].is_null());
    assert!(data["native_refresh"]["projection"]["outputs"]["refresh_client"].is_null());
    assert!(data["native_refresh"]["projection"]["outputs"]["refresh"].is_object());
    assert_eq!(state.calls.load(Ordering::SeqCst), 1);
    stop.cancel();
    server.await.unwrap();
}

#[path = "pg_auth_refresh_native_uninstall_tests.rs"]
mod uninstall;
