//! Installed Gmail's actual per-usage OAuth setup and activation on native owners.
//! Only issuer HTTP replies are controlled; this does not claim live Google use.
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use async_trait::async_trait;
use axum::{
    body::{Body, to_bytes},
    http::{HeaderValue, Method, Request, StatusCode, header},
};
use brassclaw_auth::{
    AuthProductScope, AuthSurface, CredentialAccountLabel, CredentialAccountStatus,
    CredentialOwnership, NewCredentialAccount, ProviderScope,
};
use brassclaw_capabilities::{
    CapabilityObligationError, CapabilityObligationHandler, CapabilityObligationRequest,
};
use brassclaw_host_api::{
    InvocationId, ResourceScope, RuntimeHttpEgress, RuntimeHttpEgressError,
    RuntimeHttpEgressRequest, RuntimeHttpEgressResponse, SecretHandle, UserId,
};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::{
    GoogleOAuthRouteConfig, OAuthClientConfig, WebuiAuthenticator, WebuiServeConfig,
    build_webui_services, webui_v2_app,
};

const BEARER: &str = "native-gmail-oauth-fixture";
const CALLBACK: &str = "https://app.example/api/reborn/product-auth/oauth/google/callback";

struct FixtureBearer(UserId);
#[async_trait]
impl WebuiAuthenticator for FixtureBearer {
    async fn authenticate(&self, token: &str) -> Option<UserId> {
        (token == BEARER).then(|| self.0.clone())
    }
}

struct FixtureObligations;
#[async_trait]
impl CapabilityObligationHandler for FixtureObligations {
    async fn satisfy(
        &self,
        _: CapabilityObligationRequest<'_>,
    ) -> Result<(), CapabilityObligationError> {
        Ok(())
    }
}

#[derive(Default)]
struct ControlledIssuer {
    scopes: Mutex<Vec<String>>,
    calls: AtomicUsize,
}
#[async_trait]
impl RuntimeHttpEgress for ControlledIssuer {
    async fn execute(
        &self,
        request: RuntimeHttpEgressRequest,
    ) -> Result<RuntimeHttpEgressResponse, RuntimeHttpEgressError> {
        assert_eq!(request.url, brassclaw_auth::GOOGLE_TOKEN_ENDPOINT);
        let fields: std::collections::BTreeMap<_, _> = url::form_urlencoded::parse(&request.body)
            .into_owned()
            .collect();
        assert_eq!(fields.get("grant_type").unwrap(), "authorization_code");
        assert_eq!(fields.get("client_id").unwrap(), "native-gmail-client");
        assert_eq!(fields.get("redirect_uri").unwrap(), CALLBACK);
        assert!(!fields.get("code_verifier").unwrap().is_empty());
        self.calls.fetch_add(1, Ordering::SeqCst);
        let index: usize = fields
            .get("code")
            .unwrap()
            .strip_prefix("controlled-gmail-code-")
            .unwrap()
            .parse()
            .unwrap();
        let scopes = self.scopes.lock().unwrap();
        let body = serde_json::to_vec(&json!({
            "access_token":format!("controlled-gmail-access-{index}"),
            "refresh_token":format!("controlled-gmail-refresh-{index}"),
            "expires_in":3600, "scope":scopes[index],
        }))
        .unwrap();
        let response_bytes = body.len() as u64;
        Ok(RuntimeHttpEgressResponse {
            status: 200,
            headers: vec![("content-type".into(), "application/json".into())],
            body,
            saved_body: None,
            request_bytes: request.body.len() as u64,
            response_bytes,
            redaction_applied: true,
        })
    }
}

async fn request(app: &axum::Router, method: Method, uri: &str, body: Option<Value>) -> Value {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .extension(axum::extract::ConnectInfo(std::net::SocketAddr::from((
                    [127, 0, 0, 1],
                    42424,
                ))))
                .header(header::AUTHORIZATION, format!("Bearer {BEARER}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::ACCEPT, "application/json")
                .body(body.map_or_else(Body::empty, |body| Body::from(body.to_string())))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 256 * 1024).await.unwrap();
    assert_eq!(
        status,
        StatusCode::OK,
        "{uri}: {}",
        String::from_utf8_lossy(&bytes)
    );
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn webui_v2_gmail_oauth_setup_complete_allows_activation() {
    let rig = super::super::test_pg::pg_rig().await;
    let _guard = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    // The local installation store and the public Runtime must use the same
    // authenticated tenant. The shared helper only overrides Runtime identity;
    // its default build-input tenant is a different installation namespace.
    let tenant = "gmail-oauth-tenant";
    let runtime = Arc::new(
        crate::build_reborn_runtime(
            crate::RebornRuntimeInput::from_services(
                rig.build_input("gmail-oauth", home.path())
                    .with_tenant_id(tenant)
                    .with_runtime_policy(super::local_dev_runtime_policy())
                    .with_runtime_process_binding(crate::RebornRuntimeProcessBinding::None),
            )
            .with_identity(crate::RebornRuntimeIdentity {
                tenant_id: tenant.into(),
                agent_id: "gmail-oauth-agent".into(),
                source_binding_id: "gmail-oauth-source".into(),
                reply_target_binding_id: "gmail-oauth-reply".into(),
            })
            .with_runner_settings(crate::runtime_input::TurnRunnerSettings {
                heartbeat_interval: std::time::Duration::from_secs(60),
                poll_interval: std::time::Duration::from_secs(60),
            })
            .with_model_gateway_override(Arc::new(super::UnusedModelGateway)),
        )
        .await
        .unwrap(),
    );
    let secrets = runtime.services.secret_store();
    let provider = Arc::new(crate::oauth_gate::GoogleOAuthGateProvider::new(
        OAuthClientConfig::new(
            "native-gmail-client",
            CALLBACK,
            Some("controlled-gmail-client-secret".into()),
        )
        .unwrap(),
        secrets.clone(),
    ));
    let issuer = Arc::new(ControlledIssuer::default());
    let client =
        crate::oauth_provider_client::HostOAuthProviderClient::new_with_client_material(
            crate::google_oauth::google_provider_spec(),
            issuer.clone(),
            secrets.clone(),
            Arc::new(FixtureObligations),
            provider.clone(),
        )
        .unwrap()
        .with_primitive_settings_source(runtime.services.primitive_settings.clone().map(
            |settings| settings as Arc<dyn brassclaw_host_runtime::HostPrimitiveSettingsSource>,
        ));
    let native = runtime.services.product_auth.as_ref().unwrap();
    // Keep every native flow/account/secret/selection owner. Only the issuer
    // transport is controlled through its existing private composition boundary.
    let auth = Arc::new(
        (**native)
            .clone()
            .with_provider_client(Arc::new(client))
            .with_oauth_gate_registry(Arc::new(
                crate::oauth_gate::GoogleOAuthGateProviderRegistry::new(vec![provider]),
            )),
    );
    let generic_scope = AuthProductScope::new(
        ResourceScope {
            tenant_id: runtime.thread_scope.tenant_id.clone(),
            user_id: runtime.actor_user_id.clone(),
            agent_id: Some(runtime.thread_scope.agent_id.clone()),
            project_id: None,
            thread_id: None,
            invocation_id: InvocationId::new(),
        },
        AuthSurface::Callback,
    );
    let handle = SecretHandle::new("native-gmail-unselected-account").unwrap();
    secrets
        .put(
            generic_scope.resource.clone(),
            handle.clone(),
            "controlled-unselected-access".into(),
        )
        .await
        .unwrap();
    auth.credential_account_service()
        .create_account(NewCredentialAccount {
            scope: generic_scope,
            provider: brassclaw_first_party_extensions::google_provider_id().unwrap(),
            label: CredentialAccountLabel::new("work google").unwrap(),
            status: CredentialAccountStatus::Configured,
            ownership: CredentialOwnership::UserReusable,
            owner_extension: None,
            granted_extensions: vec![],
            access_secret: Some(handle),
            access_expires_at: None,
            refresh_secret: None,
            scopes: ["readonly", "send", "modify"]
                .map(|name| {
                    ProviderScope::new(format!("https://www.googleapis.com/auth/gmail.{name}"))
                        .unwrap()
                })
                .into(),
        })
        .await
        .unwrap();
    let mut bundle = build_webui_services(runtime.clone(), None).await.unwrap();
    bundle.product_auth = Some(auth);
    let config = WebuiServeConfig::new(
        runtime.thread_scope.tenant_id.clone(),
        Arc::new(FixtureBearer(runtime.actor_user_id.clone())),
        vec![HeaderValue::from_static("https://app.example")],
    )
    .with_default_agent_id(runtime.thread_scope.agent_id.clone())
    .with_google_oauth(GoogleOAuthRouteConfig::new("native-gmail-client", CALLBACK).unwrap());
    let app = webui_v2_app(bundle, config).unwrap();
    let installed = request(
        &app,
        Method::POST,
        "/api/webchat/v2/extensions/install",
        Some(json!({
            "package_ref":{"kind":"extension","id":"gmail"}
        })),
    )
    .await;
    assert_eq!(installed["success"], true);
    let setup = request(
        &app,
        Method::GET,
        "/api/webchat/v2/extensions/gmail/setup",
        None,
    )
    .await;
    let requirements = setup["secrets"].as_array().unwrap();
    assert_eq!(requirements.len(), 3);
    assert!(
        requirements
            .iter()
            .all(|secret| secret["provided"] == false),
        "A generic configured account must not implicitly select three usages"
    );
    for (index, secret) in requirements.iter().enumerate() {
        let setup = &secret["setup"];
        let scopes = setup["scopes"].as_array().unwrap();
        assert_eq!(scopes.len(), 1);
        issuer
            .scopes
            .lock()
            .unwrap()
            .push(scopes[0].as_str().unwrap().into());
        let started = request(
            &app,
            Method::POST,
            "/api/webchat/v2/extensions/gmail/setup/oauth/start",
            Some(json!({
                "action":"start", "flow_id":brassclaw_auth::AuthFlowId::new().to_string(),
                "requirement":secret["name"], "target":{"kind":"new"},
                "provider":secret["provider"], "account_label":setup["account_label"],
                "scopes":scopes, "invocation_id":setup["invocation_id"],
                "expires_at":(crate::clock::observe().unwrap().checked_add(time::SignedDuration::minutes(5)).unwrap()).to_rfc3339(),
            })),
        )
        .await;
        assert_eq!(started["status"], "awaiting_user");
        let authorization =
            url::Url::parse(started["authorization_url"].as_str().unwrap()).unwrap();
        let parameters: std::collections::BTreeMap<_, _> = authorization.query_pairs().collect();
        assert!(parameters.contains_key("code_challenge"));
        let mut callback = url::Url::parse(CALLBACK).unwrap();
        callback
            .query_pairs_mut()
            .append_pair("state", parameters.get("state").unwrap())
            .append_pair("code", &format!("controlled-gmail-code-{index}"));
        let completed = request(
            &app,
            Method::GET,
            &format!("{}?{}", callback.path(), callback.query().unwrap()),
            None,
        )
        .await;
        assert_eq!(completed["status"], "completed");
        assert!(completed["credential_account_id"].is_string());
    }
    let setup = request(
        &app,
        Method::GET,
        "/api/webchat/v2/extensions/gmail/setup",
        None,
    )
    .await;
    assert!(
        setup["secrets"]
            .as_array()
            .unwrap()
            .iter()
            .all(|secret| secret["provided"] == true)
    );
    let activated = request(
        &app,
        Method::POST,
        "/api/webchat/v2/extensions/gmail/activate",
        Some(json!({})),
    )
    .await;
    assert_eq!(activated["success"], true);
    assert_eq!(activated["activated"], true);
    assert_eq!(issuer.calls.load(Ordering::SeqCst), 3);
    drop(app);
    Arc::try_unwrap(runtime)
        .ok()
        .unwrap()
        .shutdown()
        .await
        .unwrap();
}
