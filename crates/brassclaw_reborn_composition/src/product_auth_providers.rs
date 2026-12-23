use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use async_trait::async_trait;
use brassclaw_auth::{
    AuthProductError, AuthProviderClient, GOOGLE_PROVIDER_ID, OAuthProviderCallbackRequest,
    OAuthProviderExchange, OAuthProviderExchangeContext, OAuthProviderRefresh,
    OAuthProviderRefreshRequest,
};
use brassclaw_capabilities::CapabilityObligationHandler;
use brassclaw_host_api::RuntimeHttpEgress;
use brassclaw_host_runtime::ProductAuthProviderRuntimePorts;
use brassclaw_secrets::SecretStore;

use crate::RebornBuildError;
use crate::input::{OAuthDcrProviderBackendConfig, OAuthProviderBackendConfig};
use crate::oauth_dcr::{OAuthDcrProvider, OAuthDcrProviderRegistry};
use crate::oauth_gate::{GoogleOAuthGateProvider, GoogleOAuthGateProviderRegistry};
use crate::oauth_provider_client::HostOAuthProviderClient;

#[derive(Clone)]
pub(crate) struct OAuthProviderComposition {
    pub(crate) client: Option<Arc<dyn AuthProviderClient>>,
    #[cfg(feature = "postgres")]
    pub(crate) native_client: Option<NativeOAuthProviderClient>,
    pub(crate) dcr_registry: Option<Arc<OAuthDcrProviderRegistry>>,
    pub(crate) gate_registry: Option<Arc<GoogleOAuthGateProviderRegistry>>,
}

pub(crate) fn compose_provider_client(
    configs: Vec<OAuthProviderBackendConfig>,
    dcr_configs: Vec<OAuthDcrProviderBackendConfig>,
    secret_store: Arc<dyn SecretStore>,
    runtime_ports: ProductAuthProviderRuntimePorts,
    primitive_settings: Option<Arc<dyn brassclaw_host_runtime::HostPrimitiveSettingsSource>>,
) -> Result<OAuthProviderComposition, RebornBuildError> {
    compose_provider_client_with_runtime(
        configs,
        dcr_configs,
        secret_store,
        OAuthProviderRuntimePorts::from_product_auth_ports(runtime_ports, primitive_settings),
    )
}

fn compose_provider_client_with_runtime(
    configs: Vec<OAuthProviderBackendConfig>,
    dcr_configs: Vec<OAuthDcrProviderBackendConfig>,
    secret_store: Arc<dyn SecretStore>,
    runtime_ports: OAuthProviderRuntimePorts,
) -> Result<OAuthProviderComposition, RebornBuildError> {
    let mut clients = Vec::new();
    let mut gate_providers = Vec::new();
    for config in configs {
        let provider_id = config.spec.provider_id;
        let client = if provider_id == GOOGLE_PROVIDER_ID {
            let provider = Arc::new(
                GoogleOAuthGateProvider::new(config.client, Arc::clone(&secret_store))
                    .with_primitive_settings_source(runtime_ports.primitive_settings.clone()),
            );
            let client = HostOAuthProviderClient::new_with_client_material(
                config.spec,
                runtime_ports.runtime_http_egress(),
                Arc::clone(&secret_store),
                runtime_ports.obligation_handler(),
                provider.clone(),
            );
            gate_providers.push(provider);
            client
        } else {
            let mut client = HostOAuthProviderClient::new(
                config.spec,
                runtime_ports.runtime_http_egress(),
                Arc::clone(&secret_store),
                runtime_ports.obligation_handler(),
                config.client.client_id,
                config.client.redirect_uri,
            )
            .map_err(|error| RebornBuildError::InvalidConfig {
                reason: format!(
                    "{provider_id} OAuth provider backend could not be configured: {error}"
                ),
            })?;
            if let Some(client_secret) = config.client.client_secret {
                client = client.with_client_secret(client_secret);
            }
            Ok(client)
        }
        .map_err(|error| RebornBuildError::InvalidConfig {
            reason: format!(
                "{provider_id} OAuth provider backend could not be configured: {error}"
            ),
        })?;
        clients.push((
            provider_id,
            Arc::new(
                client.with_primitive_settings_source(runtime_ports.primitive_settings.clone()),
            ),
        ));
    }
    let mut dcr_providers = Vec::new();
    for config in dcr_configs {
        let provider_id = config.config.spec.provider_id;
        let provider = Arc::new(
            OAuthDcrProvider::new(
                config.config,
                runtime_ports.runtime_http_egress(),
                Arc::clone(&secret_store),
                runtime_ports.obligation_handler(),
            )
            .map_err(|error| RebornBuildError::InvalidConfig {
                reason: format!(
                    "{provider_id} DCR OAuth provider backend could not be configured: {error}"
                ),
            })?
            .with_primitive_settings_source(runtime_ports.primitive_settings.clone()),
        );
        let client = HostOAuthProviderClient::new_with_client_material(
            provider.spec().clone(),
            runtime_ports.runtime_http_egress(),
            Arc::clone(&secret_store),
            runtime_ports.obligation_handler(),
            provider.clone(),
        )
        .map_err(|error| RebornBuildError::InvalidConfig {
            reason: format!(
                "{provider_id} DCR OAuth provider backend could not be configured: {error}"
            ),
        })?;
        clients.push((
            provider_id,
            Arc::new(
                client.with_primitive_settings_source(runtime_ports.primitive_settings.clone()),
            ),
        ));
        dcr_providers.push(provider);
    }
    let dcr_registry =
        (!dcr_providers.is_empty()).then(|| Arc::new(OAuthDcrProviderRegistry::new(dcr_providers)));
    let gate_registry = (!gate_providers.is_empty())
        .then(|| Arc::new(GoogleOAuthGateProviderRegistry::new(gate_providers)));
    // The trait client and private native preparation view share this exact
    // existing registry. Neither view reconstructs a second provider map.
    let providers = (!clients.is_empty())
        .then(|| Arc::new(MultiplexAuthProviderClient::from_host_clients(clients)));
    let client = providers
        .clone()
        .map(|providers| providers as Arc<dyn AuthProviderClient>);
    #[cfg(feature = "postgres")]
    let native_client = match (providers, runtime_ports.native_ports) {
        (Some(providers), Some(ports)) => Some(NativeOAuthProviderClient {
            client: providers.clone(),
            providers,
            ports,
        }),
        _ => None,
    };
    Ok(OAuthProviderComposition {
        client,
        #[cfg(feature = "postgres")]
        native_client,
        dcr_registry,
        gate_registry,
    })
}

#[derive(Clone)]
struct OAuthProviderRuntimePorts {
    #[cfg(feature = "postgres")]
    native_ports: Option<ProductAuthProviderRuntimePorts>,
    runtime_http_egress: Arc<dyn RuntimeHttpEgress>,
    obligation_handler: Arc<dyn CapabilityObligationHandler>,
    primitive_settings: Option<Arc<dyn brassclaw_host_runtime::HostPrimitiveSettingsSource>>,
}

impl OAuthProviderRuntimePorts {
    fn from_product_auth_ports(
        ports: ProductAuthProviderRuntimePorts,
        primitive_settings: Option<Arc<dyn brassclaw_host_runtime::HostPrimitiveSettingsSource>>,
    ) -> Self {
        Self {
            #[cfg(feature = "postgres")]
            native_ports: Some(ports.clone()),
            runtime_http_egress: ports.runtime_http_egress(),
            obligation_handler: ports.obligation_handler(),
            primitive_settings,
        }
    }

    #[cfg(test)]
    fn new(
        runtime_http_egress: Arc<dyn RuntimeHttpEgress>,
        obligation_handler: Arc<dyn CapabilityObligationHandler>,
    ) -> Self {
        Self {
            #[cfg(feature = "postgres")]
            native_ports: None,
            runtime_http_egress,
            obligation_handler,
            primitive_settings: None,
        }
    }

    fn runtime_http_egress(&self) -> Arc<dyn RuntimeHttpEgress> {
        Arc::clone(&self.runtime_http_egress)
    }

    fn obligation_handler(&self) -> Arc<dyn CapabilityObligationHandler> {
        Arc::clone(&self.obligation_handler)
    }
}

#[cfg(test)]
fn compose_provider_clients(
    clients: Vec<(&'static str, Arc<dyn AuthProviderClient>)>,
) -> Option<Arc<dyn AuthProviderClient>> {
    if clients.is_empty() {
        return None;
    }
    Some(Arc::new(MultiplexAuthProviderClient::from_clients(clients)))
}

#[derive(Default)]
struct MultiplexAuthProviderClient {
    providers: BTreeMap<String, ProviderClient>,
}

/// One entry in the existing registry. Only actual factory Host entries have
/// private native protocol preparation; arbitrary external traits do not.
enum ProviderClient {
    Host(Arc<HostOAuthProviderClient>),
    #[cfg(test)]
    External(Arc<dyn AuthProviderClient>),
}
impl ProviderClient {
    fn auth_client(&self) -> Arc<dyn AuthProviderClient> {
        match self {
            Self::Host(client) => client.clone(),
            #[cfg(test)]
            Self::External(client) => client.clone(),
        }
    }
}

/// Closed factory binding to the same trait client, registry and actual host
/// ports. It is never a route DTO, lower-store handle or second authority.
#[cfg(feature = "postgres")]
#[derive(Clone)]
pub(crate) struct NativeOAuthProviderClient {
    client: Arc<dyn AuthProviderClient>,
    providers: Arc<MultiplexAuthProviderClient>,
    ports: ProductAuthProviderRuntimePorts,
}
#[cfg(feature = "postgres")]
impl NativeOAuthProviderClient {
    pub(crate) fn matches_client(&self, client: &Arc<dyn AuthProviderClient>) -> bool {
        Arc::ptr_eq(&self.client, client)
    }

    pub(crate) fn client_for(
        &self,
        provider: &str,
    ) -> Result<Arc<HostOAuthProviderClient>, AuthProductError> {
        match self.providers.providers.get(provider) {
            Some(ProviderClient::Host(client)) => Ok(client.clone()),
            _ => Err(AuthProductError::BackendUnavailable),
        }
    }

    pub(crate) fn original_egress(
        &self,
    ) -> Result<Arc<dyn brassclaw_host_runtime::HostHttpOriginalEgress>, AuthProductError> {
        self.ports
            .original_http_egress()
            .ok_or(AuthProductError::BackendUnavailable)
    }
}

impl MultiplexAuthProviderClient {
    fn from_host_clients(clients: Vec<(&'static str, Arc<HostOAuthProviderClient>)>) -> Self {
        Self {
            providers: clients
                .into_iter()
                .map(|(provider, client)| (provider.to_string(), ProviderClient::Host(client)))
                .collect(),
        }
    }

    #[cfg(test)]
    fn from_clients(clients: Vec<(&'static str, Arc<dyn AuthProviderClient>)>) -> Self {
        Self {
            providers: clients
                .into_iter()
                .map(|(provider, client)| (provider.to_string(), ProviderClient::External(client)))
                .collect(),
        }
    }

    fn client_for(&self, provider: &str) -> Result<Arc<dyn AuthProviderClient>, AuthProductError> {
        self.providers
            .get(provider)
            .map(ProviderClient::auth_client)
            .ok_or(AuthProductError::BackendUnavailable)
    }
}

impl fmt::Debug for MultiplexAuthProviderClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("MultiplexAuthProviderClient")
            .field("providers", &self.providers.keys().collect::<Vec<_>>())
            .finish()
    }
}

#[async_trait]
impl AuthProviderClient for MultiplexAuthProviderClient {
    async fn prepare_callback(
        &self,
        context: &brassclaw_auth::OAuthProviderExchangeContext,
        request: &brassclaw_auth::OAuthProviderCallbackRequest,
    ) -> Result<brassclaw_auth::OAuthTokenDestinations, AuthProductError> {
        self.client_for(request.provider.as_str())?
            .prepare_callback(context, request)
            .await
    }

    async fn prepare_refresh(
        &self,
        request: &OAuthProviderRefreshRequest,
    ) -> Result<brassclaw_auth::OAuthProviderRefreshPreparation, AuthProductError> {
        self.client_for(request.provider.as_str())?
            .prepare_refresh(request)
            .await
    }

    async fn exchange_callback(
        &self,
        context: OAuthProviderExchangeContext,
        request: OAuthProviderCallbackRequest,
    ) -> Result<OAuthProviderExchange, AuthProductError> {
        self.client_for(request.provider.as_str())?
            .exchange_callback(context, request)
            .await
    }

    async fn refresh_token(
        &self,
        request: OAuthProviderRefreshRequest,
        preparation: brassclaw_auth::OAuthProviderRefreshPreparation,
    ) -> Result<OAuthProviderRefresh, AuthProductError> {
        self.client_for(request.provider.as_str())?
            .refresh_token(request, preparation)
            .await
    }

    async fn cleanup_exchange(
        &self,
        context: OAuthProviderExchangeContext,
        exchange: &OAuthProviderExchange,
    ) -> Result<(), AuthProductError> {
        self.client_for(exchange.provider.as_str())?
            .cleanup_exchange(context, exchange)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::OAuthClientConfig;
    use crate::google_oauth::google_provider_spec;
    use crate::notion_oauth::{NOTION_PROVIDER_ID, notion_provider_spec};
    use crate::oauth_gate::OAuthGateChallengeRequest;
    use brassclaw_auth::{
        AuthFlowManager, AuthFlowRecordSource, AuthGateRef, AuthProductScope, AuthProviderId,
        AuthSurface, AuthorizationCodeHash, CredentialAccountLabel, CredentialAccountLookupRequest,
        CredentialAccountService, CredentialAccountStatus, CredentialOwnership,
        CredentialRefreshRequest, GOOGLE_CALENDAR_READONLY_SCOPE, InMemoryAuthProductServices,
        NewCredentialAccount, OAuthAuthorizationCode, OAuthClientId, OAuthRedirectUri,
        PkceVerifierHash, PkceVerifierSecret, ProviderBackedCredentialAccountService,
        ProviderScope,
    };
    use brassclaw_capabilities::{CapabilityObligationError, CapabilityObligationRequest};
    use brassclaw_host_api::{
        AgentId, ExtensionId, InvocationId, ResourceScope, RuntimeCredentialAccountProviderId,
        RuntimeCredentialAuthRequirement, RuntimeHttpEgressError, RuntimeHttpEgressRequest,
        RuntimeHttpEgressResponse, SecretHandle, TenantId, ThreadId, UserId,
    };
    use brassclaw_product_adapters::AuthPromptChallengeKind;
    use brassclaw_secrets::{InMemorySecretStore, SecretStore};
    use brassclaw_turns::{TurnRunId, TurnScope};
    use secrecy::SecretString;
    use std::sync::Mutex;

    #[test]
    fn compose_provider_clients_omits_mux_for_zero_clients() {
        assert!(compose_provider_clients(Vec::new()).is_none());
    }

    #[tokio::test]
    async fn compose_provider_clients_uses_mux_even_for_one_client() {
        let client = compose_provider_clients(vec![("google", Arc::new(PanicProviderClient))])
            .expect("one provider still returns mux");

        let error = client
            .exchange_callback(exchange_context(), callback_request("notion"))
            .await
            .expect_err("unknown provider must be rejected by mux before reaching client");

        assert_eq!(
            error.code(),
            brassclaw_auth::AuthErrorCode::BackendUnavailable
        );
    }

    #[tokio::test]
    async fn compose_provider_client_routes_notion_to_configured_provider_spec() {
        let egress = Arc::new(RecordingEgress::ok(
            br#"{"access_token":"notion-access","refresh_token":"notion-refresh","expires_in":3600}"#
                .to_vec(),
        ));
        let client = compose_provider_client_with_runtime(
            vec![
                OAuthProviderBackendConfig {
                    spec: google_provider_spec(),
                    client: oauth_client("google-client", "https://app.example/oauth/google"),
                },
                OAuthProviderBackendConfig {
                    spec: notion_provider_spec(),
                    client: oauth_client("notion-client", "https://app.example/oauth/notion"),
                },
            ],
            Vec::new(),
            Arc::new(InMemorySecretStore::new()),
            OAuthProviderRuntimePorts::new(egress.clone(), Arc::new(NoopObligationHandler)),
        )
        .expect("provider client composition")
        .client
        .expect("mux client");

        client
            .exchange_callback(exchange_context(), callback_request(NOTION_PROVIDER_ID))
            .await
            .expect("notion exchange should route to notion spec");

        let request = egress.single_request();
        assert_eq!(request.url, "https://mcp.notion.com/token");
        let body = form_params(&request.body);
        assert_eq!(
            body.get("client_id").map(String::as_str),
            Some("notion-client")
        );
        assert_eq!(
            body.get("resource").map(String::as_str),
            Some("https://mcp.notion.com/mcp")
        );
        assert_eq!(
            request
                .network_policy
                .allowed_targets
                .first()
                .map(|target| target.host_pattern.as_str()),
            Some("mcp.notion.com")
        );
    }

    #[tokio::test]
    async fn compose_provider_client_registers_google_oauth_gate_provider() {
        let composition = compose_provider_client_with_runtime(
            vec![OAuthProviderBackendConfig {
                spec: google_provider_spec(),
                client: oauth_client("google-client", "https://app.example/oauth/google"),
            }],
            Vec::new(),
            Arc::new(InMemorySecretStore::new()),
            OAuthProviderRuntimePorts::new(
                Arc::new(RecordingEgress::ok(Vec::new())),
                Arc::new(NoopObligationHandler),
            ),
        )
        .expect("provider composition");
        let registry = composition.gate_registry.expect("google gate registry");
        let shared = Arc::new(InMemoryAuthProductServices::new());
        let flow_manager: Arc<dyn AuthFlowManager> = shared.clone();
        let flow_source: Arc<dyn AuthFlowRecordSource> = shared;
        let scope = TurnScope::new(
            TenantId::new("tenant-a").unwrap(),
            Some(AgentId::new("agent-a").unwrap()),
            None,
            ThreadId::new("thread-a").unwrap(),
        );
        let owner_user_id = UserId::new("user-a").unwrap();
        let run_id = TurnRunId::new();
        let gate_ref = AuthGateRef::new("gate:google-auth").unwrap();
        let requirements = vec![RuntimeCredentialAuthRequirement {
            requirement: None,
            provider: RuntimeCredentialAccountProviderId::new("google").unwrap(),
            requester_extension: ExtensionId::new("google-calendar").unwrap(),
            provider_scopes: vec![GOOGLE_CALENDAR_READONLY_SCOPE.to_string()],
        }];

        let view = registry
            .challenge_for_blocked_gate(OAuthGateChallengeRequest {
                services: None,
                flow_manager: &flow_manager,
                flow_source: &flow_source,
                requirements: &requirements,
                scope: &scope,
                owner_user_id: &owner_user_id,
                run_id,
                gate_ref: &gate_ref,
            })
            .await
            .expect("gate challenge")
            .expect("google oauth challenge");

        assert_eq!(view.kind, AuthPromptChallengeKind::OAuthUrl);
        assert_eq!(view.provider.as_str(), "google");
        assert!(
            view.authorization_url
                .as_ref()
                .is_some_and(|url| url.as_str().starts_with("https://accounts.google.com/"))
        );
    }

    #[tokio::test]
    async fn composed_google_provider_refreshes_account_through_credential_service() {
        let egress = Arc::new(RecordingEgress::ok(
            br#"{"access_token":"new-google-access","refresh_token":"new-google-refresh","expires_in":3600}"#
                .to_vec(),
        ));
        let secret_store = Arc::new(InMemorySecretStore::new());
        let resource_scope = sample_scope();
        let auth_scope = AuthProductScope::new(resource_scope.clone(), AuthSurface::Callback);
        let old_access = SecretHandle::new("google-old-access").unwrap();
        let old_refresh = SecretHandle::new("google-old-refresh").unwrap();
        secret_store
            .put(
                resource_scope,
                old_refresh.clone(),
                SecretString::from("stored-google-refresh".to_string()),
            )
            .await
            .expect("seed refresh token");
        let shared = Arc::new(InMemoryAuthProductServices::new());
        let account = shared
            .create_account(NewCredentialAccount {
                scope: auth_scope.clone(),
                provider: AuthProviderId::new(GOOGLE_PROVIDER_ID).unwrap(),
                label: CredentialAccountLabel::new("work account").unwrap(),
                status: CredentialAccountStatus::Expired,
                ownership: CredentialOwnership::UserReusable,
                owner_extension: None,
                granted_extensions: Vec::new(),
                access_secret: Some(old_access.clone()),
                access_expires_at: None,
                refresh_secret: Some(old_refresh.clone()),
                scopes: vec![ProviderScope::new(GOOGLE_CALENDAR_READONLY_SCOPE).unwrap()],
            })
            .await
            .expect("expired google account");
        let composition = compose_provider_client_with_runtime(
            vec![OAuthProviderBackendConfig {
                spec: google_provider_spec(),
                client: oauth_client("google-client", "https://app.example/oauth/google"),
            }],
            Vec::new(),
            secret_store,
            OAuthProviderRuntimePorts::new(egress.clone(), Arc::new(NoopObligationHandler)),
        )
        .expect("provider composition");
        seed_google_refresh_client(&composition, &auth_scope, &old_refresh).await;
        let provider = composition.client.expect("google provider client");
        let auth =
            ProviderBackedCredentialAccountService::new(shared.clone(), shared.clone(), provider);

        let report = auth
            .refresh_account(CredentialRefreshRequest::new(
                auth_scope.clone(),
                AuthProviderId::new(GOOGLE_PROVIDER_ID).unwrap(),
                account.id,
            ))
            .await
            .expect("google refresh succeeds");

        assert!(report.refreshed);
        assert_eq!(report.account.status, CredentialAccountStatus::Configured);
        let stored = shared
            .get_account(CredentialAccountLookupRequest::new(auth_scope, account.id))
            .await
            .expect("lookup")
            .expect("refreshed account");
        assert_eq!(stored.status, CredentialAccountStatus::Configured);
        let new_access = stored
            .access_secret
            .as_ref()
            .expect("refresh must persist a new access token handle");
        let new_refresh = stored
            .refresh_secret
            .as_ref()
            .expect("refresh must persist a new refresh token handle");
        assert_ne!(new_access, &old_access);
        assert_ne!(new_refresh, &old_refresh);
        assert_eq!(
            stored.scopes,
            vec![ProviderScope::new(GOOGLE_CALENDAR_READONLY_SCOPE).unwrap()]
        );
        let request = egress.single_request();
        assert_eq!(request.url, "https://oauth2.googleapis.com/token");
        let body = form_params(&request.body);
        assert_eq!(
            body.get("grant_type").map(String::as_str),
            Some("refresh_token")
        );
        assert_eq!(
            body.get("client_id").map(String::as_str),
            Some("google-client")
        );
        assert_eq!(
            body.get("refresh_token").map(String::as_str),
            Some("stored-google-refresh")
        );

        let serialized = serde_json::to_string(&report).expect("serialize report");
        assert!(!serialized.contains("stored-google-refresh"));
        assert!(!serialized.contains("new-google-access"));
        assert!(!serialized.contains("new-google-refresh"));
    }

    #[tokio::test]
    async fn composed_google_provider_marks_refresh_failed_on_non_200_token_response() {
        let egress = Arc::new(RecordingEgress::with_status(
            400,
            br#"{"error":"invalid_grant"}"#.to_vec(),
        ));
        let secret_store = Arc::new(InMemorySecretStore::new());
        let resource_scope = sample_scope();
        let auth_scope = AuthProductScope::new(resource_scope.clone(), AuthSurface::Callback);
        let old_access = SecretHandle::new("google-old-access").unwrap();
        let old_refresh = SecretHandle::new("google-old-refresh").unwrap();
        secret_store
            .put(
                resource_scope,
                old_refresh.clone(),
                SecretString::from("stored-google-refresh".to_string()),
            )
            .await
            .expect("seed refresh token");
        let shared = Arc::new(InMemoryAuthProductServices::new());
        let account = shared
            .create_account(NewCredentialAccount {
                scope: auth_scope.clone(),
                provider: AuthProviderId::new(GOOGLE_PROVIDER_ID).unwrap(),
                label: CredentialAccountLabel::new("work account").unwrap(),
                status: CredentialAccountStatus::Expired,
                ownership: CredentialOwnership::UserReusable,
                owner_extension: None,
                granted_extensions: Vec::new(),
                access_secret: Some(old_access.clone()),
                access_expires_at: None,
                refresh_secret: Some(old_refresh.clone()),
                scopes: vec![ProviderScope::new(GOOGLE_CALENDAR_READONLY_SCOPE).unwrap()],
            })
            .await
            .expect("expired google account");
        let composition = compose_provider_client_with_runtime(
            vec![OAuthProviderBackendConfig {
                spec: google_provider_spec(),
                client: oauth_client("google-client", "https://app.example/oauth/google"),
            }],
            Vec::new(),
            secret_store,
            OAuthProviderRuntimePorts::new(egress.clone(), Arc::new(NoopObligationHandler)),
        )
        .expect("provider composition");
        seed_google_refresh_client(&composition, &auth_scope, &old_refresh).await;
        let provider = composition.client.expect("google provider client");
        let auth =
            ProviderBackedCredentialAccountService::new(shared.clone(), shared.clone(), provider);

        let report = auth
            .refresh_account(CredentialRefreshRequest::new(
                auth_scope.clone(),
                AuthProviderId::new(GOOGLE_PROVIDER_ID).unwrap(),
                account.id,
            ))
            .await
            .expect("google refresh failure is handled by the account service");

        assert!(!report.refreshed);
        assert_eq!(
            report.account.status,
            CredentialAccountStatus::RefreshFailed
        );
        let stored = shared
            .get_account(CredentialAccountLookupRequest::new(auth_scope, account.id))
            .await
            .expect("lookup")
            .expect("failed refresh account");
        assert_eq!(stored.status, CredentialAccountStatus::RefreshFailed);
        assert_eq!(stored.access_secret, Some(old_access));
        assert_eq!(stored.refresh_secret, Some(old_refresh));
        assert_eq!(
            stored.scopes,
            vec![ProviderScope::new(GOOGLE_CALENDAR_READONLY_SCOPE).unwrap()]
        );
        let request = egress.single_request();
        assert_eq!(request.url, "https://oauth2.googleapis.com/token");
        let body = form_params(&request.body);
        assert_eq!(
            body.get("grant_type").map(String::as_str),
            Some("refresh_token")
        );
        assert_eq!(
            body.get("client_id").map(String::as_str),
            Some("google-client")
        );
        assert_eq!(
            body.get("refresh_token").map(String::as_str),
            Some("stored-google-refresh")
        );
    }

    #[tokio::test]
    async fn google_refresh_without_original_client_requires_reauthorization_without_http() {
        let egress = Arc::new(RecordingEgress::ok(Vec::new()));
        let secrets = Arc::new(InMemorySecretStore::new());
        let scope = AuthProductScope::new(sample_scope(), AuthSurface::Callback);
        let refresh = SecretHandle::new("legacy-google-refresh-without-client").unwrap();
        secrets
            .put(
                scope.resource.clone(),
                refresh.clone(),
                SecretString::from("controlled-legacy-refresh"),
            )
            .await
            .unwrap();
        let shared = Arc::new(InMemoryAuthProductServices::new());
        let account = shared
            .create_account(NewCredentialAccount {
                scope: scope.clone(),
                provider: AuthProviderId::new(GOOGLE_PROVIDER_ID).unwrap(),
                label: CredentialAccountLabel::new("legacy Google account").unwrap(),
                status: CredentialAccountStatus::Expired,
                ownership: CredentialOwnership::UserReusable,
                owner_extension: None,
                granted_extensions: vec![],
                access_secret: Some(SecretHandle::new("legacy-google-access").unwrap()),
                access_expires_at: None,
                refresh_secret: Some(refresh.clone()),
                scopes: vec![ProviderScope::new(GOOGLE_CALENDAR_READONLY_SCOPE).unwrap()],
            })
            .await
            .unwrap();
        let composition = compose_provider_client_with_runtime(
            vec![OAuthProviderBackendConfig {
                spec: google_provider_spec(),
                client: oauth_client(
                    "current-unrelated-client",
                    "https://app.example/current-callback",
                ),
            }],
            vec![],
            secrets,
            OAuthProviderRuntimePorts::new(egress.clone(), Arc::new(NoopObligationHandler)),
        )
        .unwrap();
        let service = ProviderBackedCredentialAccountService::new(
            shared.clone(),
            shared.clone(),
            composition.client.unwrap(),
        );
        let report = service
            .refresh_account(CredentialRefreshRequest::new(
                scope.clone(),
                AuthProviderId::new(GOOGLE_PROVIDER_ID).unwrap(),
                account.id,
            ))
            .await
            .unwrap();
        assert!(!report.refreshed);
        assert_eq!(
            report.account.status,
            CredentialAccountStatus::RefreshFailed
        );
        let retained = shared
            .get_account(CredentialAccountLookupRequest::new(scope, account.id))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(retained.refresh_secret, Some(refresh));
        assert_eq!(retained.access_secret, account.access_secret);
        assert!(
            egress.requests.lock().unwrap().is_empty(),
            "current client is never substituted for missing history"
        );
    }

    /// These refresh-transport fixtures represent a previously captured client.
    /// An old token without this custody must never borrow today's config.
    async fn seed_google_refresh_client(
        composition: &OAuthProviderComposition,
        scope: &AuthProductScope,
        refresh: &SecretHandle,
    ) {
        use crate::oauth_gate::GoogleSetupRequest;
        use crate::oauth_provider_client::OAuthClientMaterialSource;
        use crate::oauth_provider_client::OAuthSetupDeadline;
        let provider = composition
            .gate_registry
            .as_ref()
            .unwrap()
            .google_provider()
            .unwrap();
        let original = provider
            .prepare_setup_original(GoogleSetupRequest {
                scope: scope.clone(),
                flow_id: brassclaw_auth::AuthFlowId::new(),
                account_label: CredentialAccountLabel::new("prior transport fixture").unwrap(),
                requested_scopes: vec![ProviderScope::new(GOOGLE_CALENDAR_READONLY_SCOPE).unwrap()],
                continuation: brassclaw_auth::AuthContinuationRef::SetupOnly,
                requirement_setup: None,
                update_binding: None,
                update_account_snapshot: None,
                selected_installation: None,
                deadline: OAuthSetupDeadline::Exact(
                    crate::clock::observe()
                        .unwrap()
                        .checked_add(time::SignedDuration::minutes(5))
                        .unwrap(),
                ),
            })
            .await
            .unwrap();
        provider
            .bind_refresh_material(&scope.resource, original.definition.flow_id, refresh)
            .await
            .unwrap();
    }

    fn oauth_client(client_id: &str, redirect_uri: &str) -> OAuthClientConfig {
        OAuthClientConfig {
            client_id: OAuthClientId::new(client_id).unwrap(),
            client_secret: None,
            redirect_uri: OAuthRedirectUri::new(redirect_uri).unwrap(),
            hosted_domain_hint: None,
        }
    }

    fn exchange_context() -> OAuthProviderExchangeContext {
        OAuthProviderExchangeContext {
            scope: AuthProductScope::new(sample_scope(), AuthSurface::Callback),
            flow_id: brassclaw_auth::AuthFlowId::new(),
        }
    }

    fn callback_request(provider: &str) -> OAuthProviderCallbackRequest {
        OAuthProviderCallbackRequest {
            provider: AuthProviderId::new(provider).unwrap(),
            account_label: CredentialAccountLabel::new("work account").unwrap(),
            authorization_code: OAuthAuthorizationCode::new(SecretString::from(
                "raw-auth-code".to_string(),
            ))
            .unwrap(),
            authorization_code_hash: AuthorizationCodeHash::new(
                brassclaw_common::hashing::sha256_hex(b"raw-auth-code"),
            )
            .unwrap(),
            pkce_verifier: PkceVerifierSecret::new(SecretString::from(
                "raw-pkce-verifier".to_string(),
            ))
            .unwrap(),
            pkce_verifier_hash: PkceVerifierHash::new(brassclaw_common::hashing::sha256_hex(
                b"raw-pkce-verifier",
            ))
            .unwrap(),
            scopes: vec![ProviderScope::new("workspace").unwrap()],
        }
    }

    fn sample_scope() -> ResourceScope {
        ResourceScope {
            tenant_id: TenantId::new("tenant-a").unwrap(),
            user_id: UserId::new("user-a").unwrap(),
            agent_id: None,
            project_id: None,
            thread_id: None,
            invocation_id: InvocationId::new(),
        }
    }

    fn form_params(body: &[u8]) -> std::collections::BTreeMap<String, String> {
        url::form_urlencoded::parse(body).into_owned().collect()
    }

    #[derive(Debug)]
    struct PanicProviderClient;

    #[async_trait]
    impl AuthProviderClient for PanicProviderClient {
        async fn prepare_callback(
            &self,
            _context: &brassclaw_auth::OAuthProviderExchangeContext,
            _request: &brassclaw_auth::OAuthProviderCallbackRequest,
        ) -> Result<brassclaw_auth::OAuthTokenDestinations, AuthProductError> {
            panic!("mux must reject unknown provider before preparation")
        }

        async fn prepare_refresh(
            &self,
            _request: &OAuthProviderRefreshRequest,
        ) -> Result<brassclaw_auth::OAuthProviderRefreshPreparation, AuthProductError> {
            panic!("mux should reject unknown provider before invoking configured client")
        }

        async fn exchange_callback(
            &self,
            _context: OAuthProviderExchangeContext,
            _request: OAuthProviderCallbackRequest,
        ) -> Result<OAuthProviderExchange, AuthProductError> {
            panic!("mux should reject unknown provider before invoking single configured client");
        }

        async fn refresh_token(
            &self,
            _request: OAuthProviderRefreshRequest,
            _preparation: brassclaw_auth::OAuthProviderRefreshPreparation,
        ) -> Result<OAuthProviderRefresh, AuthProductError> {
            panic!("not used");
        }
    }

    #[derive(Debug)]
    struct RecordingEgress {
        status: u16,
        response_body: Vec<u8>,
        requests: Mutex<Vec<RuntimeHttpEgressRequest>>,
    }

    impl RecordingEgress {
        fn ok(response_body: Vec<u8>) -> Self {
            Self::with_status(200, response_body)
        }

        fn with_status(status: u16, response_body: Vec<u8>) -> Self {
            Self {
                status,
                response_body,
                requests: Mutex::new(Vec::new()),
            }
        }

        fn single_request(&self) -> RuntimeHttpEgressRequest {
            let requests = self.requests.lock().unwrap();
            assert_eq!(requests.len(), 1);
            requests[0].clone()
        }
    }

    #[async_trait]
    impl RuntimeHttpEgress for RecordingEgress {
        async fn execute(
            &self,
            request: RuntimeHttpEgressRequest,
        ) -> Result<RuntimeHttpEgressResponse, RuntimeHttpEgressError> {
            self.requests.lock().unwrap().push(request);
            Ok(RuntimeHttpEgressResponse {
                status: self.status,
                headers: vec![("content-type".to_string(), "application/json".to_string())],
                body: self.response_body.clone(),
                saved_body: None,
                request_bytes: 0,
                response_bytes: 0,
                redaction_applied: true,
            })
        }
    }

    #[derive(Debug)]
    struct NoopObligationHandler;

    #[async_trait]
    impl CapabilityObligationHandler for NoopObligationHandler {
        async fn satisfy(
            &self,
            _request: CapabilityObligationRequest<'_>,
        ) -> Result<(), CapabilityObligationError> {
            Ok(())
        }
    }
}
