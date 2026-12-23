//! Existing native DCR setup feeding actual callback HTTP and joint publication.
#![cfg(test)]
use super::*;
use brassclaw_network::{NetworkHttpEgress, NetworkHttpTransport};
use std::sync::atomic::{AtomicUsize, Ordering};

struct DcrLoopback(String);
#[async_trait::async_trait]
impl NetworkHttpEgress for DcrLoopback {
    async fn execute(
        &self,
        request: brassclaw_network::NetworkHttpRequest,
    ) -> Result<brassclaw_network::NetworkHttpResponse, brassclaw_network::NetworkHttpError> {
        assert_eq!(request.url, "https://127.0.0.1:9/token");
        let fields: std::collections::BTreeMap<_, _> = url::form_urlencoded::parse(&request.body)
            .into_owned()
            .collect();
        assert_eq!(
            fields.get("client_id").unwrap(),
            "controlled-installed-dcr-client"
        );
        assert_eq!(fields.get("code").unwrap(), "actual-dcr-callback-code");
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
struct NoContinuation;
#[async_trait::async_trait]
impl crate::RebornAuthContinuationDispatcher for NoContinuation {
    async fn dispatch_auth_continuation(
        &self,
        _: brassclaw_auth::AuthContinuationEvent,
    ) -> Result<(), AuthProductError> {
        Ok(())
    }
}
#[path = "oauth_dcr_native_refresh_tests.rs"]
mod refresh;

struct DcrCallbackFixture {
    f: Fixture,
    facade: crate::RebornProductAuthServices,
    result: crate::RebornOAuthCallbackResponse,
    count: Arc<AtomicUsize>,
    stop: tokio_util::sync::CancellationToken,
    server: tokio_util::task::AbortOnDropHandle<()>,
}
impl DcrCallbackFixture {
    async fn finish(self) {
        self.stop.cancel();
        self.server.await.unwrap();
    }
}
async fn native_dcr_callback_fixture() -> DcrCallbackFixture {
    native_dcr_callback_fixture_with_ownership(None).await
}
async fn native_dcr_callback_fixture_with_ownership(
    ownership: Option<brassclaw_auth::CredentialOwnership>,
) -> DcrCallbackFixture {
    let mut f = Fixture::new().await;
    if let Some(ownership) = ownership {
        use brassclaw_auth::CredentialAccountService;
        let account = f
            .auth
            .create_account(brassclaw_auth::NewCredentialAccount {
                scope: f.request.scope.clone(),
                provider: brassclaw_auth::AuthProviderId::new(f.provider.spec.provider_id).unwrap(),
                label: f.request.account_label.clone(),
                status: brassclaw_auth::CredentialAccountStatus::Missing,
                ownership,
                owner_extension: (ownership == brassclaw_auth::CredentialOwnership::ExtensionOwned)
                    .then(|| f.installation.extension_id().clone()),
                granted_extensions: if ownership
                    == brassclaw_auth::CredentialOwnership::ExtensionOwned
                {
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
    let first = f.prepare(&f.request).await.unwrap();
    let returned = f.returned(first).await;
    f.finish(returned).await.unwrap();
    let ready = f
        .auth
        .read_dcr_registration(&f.request.scope, f.request.flow_id)
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        &ready.action.publication,
        brassclaw_auth::DcrChallengePublication::Ready(_)
    ));
    let count = Arc::new(AtomicUsize::new(0));
    let calls = count.clone();
    let app = axum::Router::new().route("/token", axum::routing::post(move || {
        let calls = calls.clone(); async move {
            calls.fetch_add(1, Ordering::SeqCst);
            axum::Json(serde_json::json!({"access_token":"actual-dcr-private-access", "refresh_token":"actual-dcr-private-refresh", "expires_in":3600}))
        }
    }));
    let (address, stop, server) = crate::test_loopback_http::spawn(app).await;
    let host = brassclaw_host_runtime::HostRuntimeServices::new(
        Arc::new(brassclaw_extensions::ExtensionRegistry::new()),
        Arc::new(brassclaw_filesystem::InMemoryBackend::new()),
        Arc::new(brassclaw_resources::InMemoryResourceGovernor::new()),
        Arc::new(brassclaw_authorization::GrantAuthorizer::new()),
        brassclaw_processes::ProcessServices::in_memory(),
        brassclaw_host_runtime::CapabilitySurfaceVersion::new("native-dcr-callback").unwrap(),
    )
    .with_secret_store(f.secrets.clone())
    .try_with_host_http_egress(DcrLoopback(format!("http://{address}/token")))
    .unwrap();
    let composed = crate::product_auth_providers::compose_provider_client(
        vec![],
        vec![crate::input::OAuthDcrProviderBackendConfig {
            config: tests::test_config(),
        }],
        f.secrets.clone(),
        host.product_auth_provider_runtime_ports().unwrap(),
        None,
    )
    .unwrap();
    let code =
        brassclaw_auth::OAuthAuthorizationCode::new("actual-dcr-callback-code".into()).unwrap();
    let verifier = brassclaw_auth::PkceVerifierSecret::new(
        f.provider
            .pkce_verifier_for_flow(&f.request.scope, f.request.flow_id)
            .await
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    let request = brassclaw_auth::OAuthProviderCallbackRequest {
        provider: ready.action.original.provider.clone(),
        account_label: ready.action.original.account_label.clone(),
        authorization_code_hash: brassclaw_auth::authorization_code_hash(&code).unwrap(),
        authorization_code: code,
        pkce_verifier_hash: brassclaw_auth::pkce_verifier_hash(&verifier).unwrap(),
        pkce_verifier: verifier,
        scopes: ready.action.original.requested_scopes.clone(),
    };
    let facade = crate::RebornProductAuthServicePorts::from_shared_with_provider(
        f.auth.clone(),
        composed.client.unwrap(),
    )
    .into_services(Arc::new(NoContinuation))
    .with_native_auth_owner(f.auth.clone())
    .unwrap()
    .with_dcr_oauth_registry(composed.dcr_registry.unwrap())
    .with_native_oauth_client(composed.native_client)
    .unwrap();
    let result = facade
        .handle_oauth_callback(crate::RebornOAuthCallbackRequest {
            scope: f.request.scope.clone(),
            flow_id: f.request.flow_id,
            opaque_state_hash: ready.action.original.opaque_state_hash.clone(),
            outcome: crate::RebornOAuthCallbackOutcome::Authorized {
                provider_request: request,
            },
        })
        .await
        .unwrap();
    assert_eq!(result.status, AuthFlowStatus::Completed);
    let row = f
        .native
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT data FROM brassclaw_product_auth_flows WHERE tenant_id=$1 AND id=$2",
            &[
                &f.request.scope.resource.tenant_id.as_str(),
                &f.request.flow_id.to_string(),
            ],
        )
        .await
        .unwrap();
    let doc: crate::auth_flow_custody::StoredAuthFlow = serde_json::from_value(row.get(0)).unwrap();
    let native = doc.native_callback.as_ref().unwrap();
    let outputs = native
        .projection
        .as_ref()
        .unwrap()
        .outputs
        .as_ref()
        .unwrap();
    for source in [
        Some(&outputs.access),
        outputs.refresh.as_ref(),
        outputs.refresh_client.as_ref(),
    ]
    .into_iter()
    .flatten()
    {
        assert_eq!(
            f.secrets
                .record_reference(&source.scope, &source.handle)
                .await
                .unwrap()
                .as_ref(),
            Some(&source.reference)
        );
    }
    assert!(outputs.refresh_client.is_some());
    let resumed = facade
        .resume_oauth_callback_original(&native.dispatched.original.reference())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(resumed.credential_account_id, result.credential_account_id);
    assert_eq!(count.load(Ordering::SeqCst), 1);
    DcrCallbackFixture {
        f,
        facade,
        result,
        count,
        stop,
        server,
    }
}

#[tokio::test]
async fn native_dcr_callback_keeps_exact_retained_client_with_atomic_actual_output_generations() {
    native_dcr_callback_fixture().await.finish().await;
}
