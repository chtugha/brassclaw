//! Actual DCR callback publication is the provenance root for its ordinary
//! refresh-client copy. A matching handle alone is never that proof.
#![cfg(test)]

use super::*;
use brassclaw_auth::{
    CredentialAccountLookupRequest, CredentialAccountService, CredentialRefreshOutcomeKind,
    CredentialRefreshRequest,
};
use brassclaw_network::{NetworkHttpError, NetworkHttpRequest, NetworkHttpResponse};
use brassclaw_secrets::{SecretCustodySource, SecretStore};
use std::sync::atomic::AtomicBool;
use tokio::sync::Notify;

#[derive(Debug, Default)]
struct Gate {
    hold: AtomicBool,
    entered: Notify,
    release: Notify,
}
#[async_trait::async_trait]
impl brassclaw_host_runtime::HostPrimitiveSettingsSource for Gate {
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
struct DcrRefreshNetwork(String);
#[async_trait::async_trait]
impl NetworkHttpEgress for DcrRefreshNetwork {
    async fn execute(
        &self,
        request: NetworkHttpRequest,
    ) -> Result<NetworkHttpResponse, NetworkHttpError> {
        assert_eq!(request.url, "https://127.0.0.1:9/token");
        let fields: std::collections::BTreeMap<_, _> = url::form_urlencoded::parse(&request.body)
            .into_owned()
            .collect();
        assert_eq!(fields.get("grant_type").unwrap(), "refresh_token");
        assert_eq!(
            fields.get("client_id").unwrap(),
            "controlled-installed-dcr-client"
        );
        assert!(matches!(
            fields.get("refresh_token").unwrap().as_str(),
            "actual-dcr-private-refresh" | "actual-dcr-rotated-refresh"
        ));
        brassclaw_network::ReqwestNetworkTransport::default()
            .execute(brassclaw_network::NetworkTransportRequest {
                method: request.method,
                url: self.0.clone(),
                headers: request.headers.clone(),
                body: request.body.clone(),
                resolved_ips: vec!["127.0.0.1".parse().unwrap()],
                response_body_limit: request.response_body_limit,
                timeout_ms: request.timeout_ms,
            })
            .await
    }
}
struct DcrRefreshFixture {
    callback: DcrCallbackFixture,
    facade: crate::RebornProductAuthServices,
    request: CredentialRefreshRequest,
    client_source: SecretCustodySource,
    calls: Arc<AtomicUsize>,
    gate: Arc<Gate>,
    stop: tokio_util::sync::CancellationToken,
    server: tokio_util::task::AbortOnDropHandle<()>,
}
impl DcrRefreshFixture {
    async fn new() -> Self {
        Self::with_ownership(None).await
    }
    async fn with_ownership(ownership: Option<brassclaw_auth::CredentialOwnership>) -> Self {
        let callback = native_dcr_callback_fixture_with_ownership(ownership).await;
        let account = callback
            .f
            .auth
            .get_account(
                CredentialAccountLookupRequest::new(
                    callback.f.request.scope.clone(),
                    callback.result.credential_account_id.unwrap(),
                )
                .for_extension(callback.f.installation.extension_id().clone()),
            )
            .await
            .unwrap()
            .unwrap();
        let row = callback
            .f
            .native
            .pool
            .get()
            .await
            .unwrap()
            .query_one(
                "SELECT data FROM brassclaw_product_auth_flows WHERE tenant_id=$1 AND id=$2",
                &[
                    &callback.f.request.scope.resource.tenant_id.as_str(),
                    &callback.f.request.flow_id.to_string(),
                ],
            )
            .await
            .unwrap();
        let document: crate::auth_flow_custody::StoredAuthFlow =
            serde_json::from_value(row.get(0)).unwrap();
        let client_source = document
            .native_callback
            .unwrap()
            .projection
            .unwrap()
            .outputs
            .unwrap()
            .refresh_client
            .unwrap();
        let mut scope = callback.f.request.scope.clone();
        scope.resource.invocation_id = brassclaw_host_api::InvocationId::new();
        let request = CredentialRefreshRequest::new(scope, account.provider, account.id)
            .for_extension(callback.f.installation.extension_id().clone());
        let calls = Arc::new(AtomicUsize::new(0));
        let count = calls.clone();
        let app=axum::Router::new().route("/token",axum::routing::post(move || {let count=count.clone();async move {count.fetch_add(1,Ordering::SeqCst);axum::Json(serde_json::json!({"access_token":"actual-dcr-refreshed-access","refresh_token":"actual-dcr-rotated-refresh","expires_in":3600}))}}));
        let (address, stop, server) = crate::test_loopback_http::spawn(app).await;
        let host = brassclaw_host_runtime::HostRuntimeServices::new(
            Arc::new(brassclaw_extensions::ExtensionRegistry::new()),
            Arc::new(brassclaw_filesystem::InMemoryBackend::new()),
            Arc::new(brassclaw_resources::InMemoryResourceGovernor::new()),
            Arc::new(brassclaw_authorization::GrantAuthorizer::new()),
            brassclaw_processes::ProcessServices::in_memory(),
            brassclaw_host_runtime::CapabilitySurfaceVersion::new("native-dcr-refresh").unwrap(),
        )
        .with_secret_store(callback.f.secrets.clone())
        .try_with_host_http_egress(DcrRefreshNetwork(format!("http://{address}/token")))
        .unwrap();
        let gate = Arc::new(Gate::default());
        let composed = crate::product_auth_providers::compose_provider_client(
            vec![],
            vec![crate::input::OAuthDcrProviderBackendConfig {
                config: tests::test_config(),
            }],
            callback.f.secrets.clone(),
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
        .with_dcr_oauth_registry(composed.dcr_registry.unwrap())
        .with_native_oauth_client(composed.native_client)
        .unwrap();
        Self {
            callback,
            facade,
            request,
            client_source,
            calls,
            gate,
            stop,
            server,
        }
    }
    async fn refresh(&self) -> Result<brassclaw_auth::CredentialRefreshReport, AuthProductError> {
        self.facade
            .credential_account_service()
            .refresh_account(self.request.clone())
            .await
    }
    async fn replace_client(&self) -> String {
        self.callback.f.secrets.put(self.client_source.scope.clone(),self.client_source.handle.clone(),r#"{"client_id":"foreign-current-client","client_secret":null,"redirect_uri":"https://foreign.example/callback","token_endpoint":"https://foreign.example/token"}"#.into()).await.unwrap();
        self.callback
            .f
            .secrets
            .record_reference(&self.client_source.scope, &self.client_source.handle)
            .await
            .unwrap()
            .unwrap()
    }
    async fn finish(self) {
        self.stop.cancel();
        self.server.await.unwrap();
        self.callback.finish().await;
    }
}

#[tokio::test]
async fn native_dcr_refresh_authenticates_actual_callback_and_successor_client_generations() {
    let f = DcrRefreshFixture::new().await;
    let first = f.refresh().await.unwrap();
    assert!(first.refreshed);
    assert_eq!(f.refresh().await.unwrap(), first);
    let next = CredentialRefreshRequest::new(
        f.request.scope.clone(),
        f.request.provider.clone(),
        f.request.account_id,
    )
    .for_extension(f.request.requester_extension.clone().unwrap());
    assert!(
        f.facade
            .credential_account_service()
            .refresh_account(next)
            .await
            .unwrap()
            .refreshed
    );
    let unavailable = f.facade.clone().with_provider_client(Arc::new(
        crate::product_auth_durable::UnavailableAuthProviderClient,
    ));
    assert!(
        !unavailable
            .credential_account_service()
            .refresh_account(f.request.clone())
            .await
            .unwrap()
            .refreshed
    );
    assert_eq!(f.calls.load(Ordering::SeqCst), 2);
    assert_eq!(f.callback.count.load(Ordering::SeqCst), 1);
    let original = f
        .callback
        .facade
        .resume_oauth_callback_original(&{
            let row = f
                .callback
                .f
                .native
                .pool
                .get()
                .await
                .unwrap()
                .query_one(
                    "SELECT data FROM brassclaw_product_auth_flows WHERE tenant_id=$1 AND id=$2",
                    &[
                        &f.callback.f.request.scope.resource.tenant_id.as_str(),
                        &f.callback.f.request.flow_id.to_string(),
                    ],
                )
                .await
                .unwrap();
            let doc: crate::auth_flow_custody::StoredAuthFlow =
                serde_json::from_value(row.get(0)).unwrap();
            doc.native_callback.unwrap().dispatched.original.reference()
        })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(original.credential_account_id, Some(f.request.account_id));
    f.finish().await;
}

#[tokio::test]
async fn native_dcr_refresh_refuses_an_unproven_current_copy_without_adopting_its_handle() {
    let f = DcrRefreshFixture::new().await;
    let reference = f.replace_client().await;
    assert_eq!(
        f.refresh().await.unwrap_err(),
        AuthProductError::BackendConflict
    );
    assert_eq!(f.calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        f.callback
            .f
            .secrets
            .record_reference(&f.client_source.scope, &f.client_source.handle)
            .await
            .unwrap()
            .as_ref(),
        Some(&reference)
    );
    let count: i64 = f
        .callback
        .f
        .native
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT count(*) FROM brassclaw_product_auth_refreshes WHERE tenant_id=$1 AND id=$2",
            &[
                &f.request.scope.resource.tenant_id.as_str(),
                &f.request.id.to_string(),
            ],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 0);
    f.finish().await;
}

#[tokio::test]
async fn native_dcr_refresh_changed_captured_client_before_preflight_never_reaches_issuer() {
    let f = DcrRefreshFixture::new().await;
    f.gate.hold.store(true, Ordering::SeqCst);
    let (result, reference) = tokio::join!(f.refresh(), async {
        tokio::time::timeout(
            std::time::Duration::from_secs(10),
            f.gate.entered.notified(),
        )
        .await
        .unwrap();
        let reference = f.replace_client().await;
        f.gate.release.notify_one();
        reference
    });
    let first = result.unwrap();
    assert!(!first.refreshed);
    assert_eq!(
        first.original.as_ref().unwrap().outcome,
        CredentialRefreshOutcomeKind::Unconfirmed
    );
    assert_eq!(f.refresh().await.unwrap(), first);
    assert_eq!(f.calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        f.callback
            .f
            .secrets
            .record_reference(&f.client_source.scope, &f.client_source.handle)
            .await
            .unwrap()
            .as_ref(),
        Some(&reference)
    );
    f.finish().await;
}

#[path = "oauth_dcr_native_retirement_tests.rs"]
mod retirement;
