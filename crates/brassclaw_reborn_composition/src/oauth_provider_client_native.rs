//! Private preparation for the existing native callback owner. These types
//! contain secret bytes and are encoded only inside encrypted originals.
//! They intentionally implement neither Debug nor a public route conversion.
use super::*;
use brassclaw_secrets::SecretCustodyMetadata;
use serde::{Deserialize, Serialize};

pub(crate) struct NativeCallbackClientMaterial {
    pub(crate) material: OAuthClientMaterial,
    pub(crate) refresh_binding: Option<NativeCallbackRefreshBinding>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum NativeCallbackRefreshBinding {
    Original {
        handle: SecretHandle,
        #[serde(with = "secret_text")]
        material: SecretString,
        context: serde_json::Value,
        source: SecretCustodyMetadata,
    },
    Ordinary {
        handle: SecretHandle,
        #[serde(with = "secret_text")]
        material: SecretString,
        source: SecretCustodyMetadata,
    },
}
impl NativeCallbackRefreshBinding {
    pub(crate) fn source(&self) -> &SecretCustodyMetadata {
        match self {
            Self::Original { source, .. } | Self::Ordinary { source, .. } => source,
        }
    }
    pub(crate) fn handle(&self) -> &SecretHandle {
        match self {
            Self::Original { handle, .. } | Self::Ordinary { handle, .. } => handle,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NativeCallbackPreparation {
    pub(crate) destinations: brassclaw_auth::OAuthTokenDestinations,
    #[serde(deserialize_with = "captured_system_request")]
    pub(crate) request: RuntimeHttpEgressRequest,
    pub(crate) require_provider_scope: bool,
    pub(crate) refresh_binding: Option<NativeCallbackRefreshBinding>,
}

/// Decode only the native owner's authenticated preparation Original. Public
/// request deserialization deliberately rejects privileged runtime classes;
/// this private stored shape accepts exactly the factory's System request.
/// The caller verifies the Original before decoding, then verifies its intent
/// and passes the request through the existing host authorization/preflight.
pub(super) fn captured_system_request<'de, D>(
    deserializer: D,
) -> Result<RuntimeHttpEgressRequest, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum CapturedRuntime {
        System,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct CapturedRequest {
        runtime: CapturedRuntime,
        scope: ResourceScope,
        capability_id: CapabilityId,
        method: NetworkMethod,
        url: String,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
        network_policy: NetworkPolicy,
        credential_injections: Vec<RuntimeCredentialInjection>,
        response_body_limit: Option<u64>,
        save_body_to: Option<brassclaw_host_api::RuntimeHttpSaveTarget>,
        timeout_ms: Option<u32>,
    }
    let captured = CapturedRequest::deserialize(deserializer)?;
    let CapturedRuntime::System = captured.runtime;
    Ok(RuntimeHttpEgressRequest {
        runtime: RuntimeKind::System,
        scope: captured.scope,
        capability_id: captured.capability_id,
        method: captured.method,
        url: captured.url,
        headers: captured.headers,
        body: captured.body,
        network_policy: captured.network_policy,
        credential_injections: captured.credential_injections,
        response_body_limit: captured.response_body_limit,
        save_body_to: captured.save_body_to,
        timeout_ms: captured.timeout_ms,
    })
}

impl NativeCallbackPreparation {
    pub(crate) fn encode(&self) -> Result<SecretString, AuthProductError> {
        serde_json::to_string(self)
            .map(SecretString::from)
            .map_err(|_| AuthProductError::BackendUnavailable)
    }
    pub(crate) fn decode(value: &SecretString) -> Result<Self, AuthProductError> {
        serde_json::from_str(value.expose_secret()).map_err(|_| AuthProductError::BackendConflict)
    }
    pub(crate) fn verify_original(
        &self,
        original: &brassclaw_auth::OAuthCallbackOriginal,
    ) -> Result<(), AuthProductError> {
        if self.request.runtime != RuntimeKind::System
            || self.request.scope != original.scope.resource
            || self.request.method != NetworkMethod::Post
            || !self.request.credential_injections.is_empty()
            || self.request.save_body_to.is_some()
            || self
                .request
                .response_body_limit
                .is_none_or(|limit| limit == 0)
            || self.request.timeout_ms.is_none_or(|timeout| timeout == 0)
        {
            return Err(AuthProductError::BackendConflict);
        }
        let mut fields = std::collections::BTreeMap::new();
        for (key, value) in url::form_urlencoded::parse(&self.request.body) {
            if fields
                .insert(key.into_owned(), value.into_owned())
                .is_some()
            {
                return Err(AuthProductError::BackendConflict);
            }
        }
        if fields.get("grant_type").map(String::as_str) != Some("authorization_code") {
            return Err(AuthProductError::BackendConflict);
        }
        let code = brassclaw_auth::OAuthAuthorizationCode::new(SecretString::from(
            fields
                .get("code")
                .ok_or(AuthProductError::BackendConflict)?
                .clone(),
        ))?;
        let verifier = brassclaw_auth::PkceVerifierSecret::new(SecretString::from(
            fields
                .get("code_verifier")
                .ok_or(AuthProductError::BackendConflict)?
                .clone(),
        ))?;
        if !brassclaw_auth::authorization_code_hash(&code)?
            .constant_time_eq(&original.authorization_code_hash)
            || !brassclaw_auth::pkce_verifier_hash(&verifier)?
                .constant_time_eq(&original.pkce_verifier_hash)
        {
            return Err(AuthProductError::BackendConflict);
        }
        if let Some(binding) = &self.refresh_binding {
            let material = match binding {
                NativeCallbackRefreshBinding::Original { material, .. }
                | NativeCallbackRefreshBinding::Ordinary { material, .. } => material,
            };
            let client: crate::oauth_dcr_protocol::StoredDcrClientMaterial =
                serde_json::from_str(material.expose_secret())
                    .map_err(|_| AuthProductError::BackendConflict)?;
            if self.request.url != client.token_endpoint
                || fields.get("client_id") != Some(&client.client_id)
                || fields.get("redirect_uri") != Some(&client.redirect_uri)
                || fields.get("client_secret").map(String::as_str)
                    != client
                        .client_secret
                        .as_ref()
                        .map(|secret| secret.expose_secret())
            {
                return Err(AuthProductError::BackendConflict);
            }
        }
        Ok(())
    }

    pub(crate) fn tokens(
        &self,
        body: &[u8],
        requested: &[ProviderScope],
    ) -> Result<(OAuthTokenResponse, Vec<ProviderScope>), AuthProductError> {
        if self
            .request
            .response_body_limit
            .is_none_or(|limit| body.len() as u64 > limit)
        {
            return Err(AuthProductError::BackendConflict);
        }
        let tokens = parse_token_response(body)?;
        let scopes = if tokens.scopes.is_empty() {
            if self.require_provider_scope {
                return Err(AuthProductError::TokenExchangeFailed);
            }
            requested.to_vec()
        } else {
            tokens.scopes.clone()
        };
        if !requested.iter().all(|required| scopes.contains(required)) {
            return Err(AuthProductError::TokenExchangeFailed);
        }
        Ok((tokens, scopes))
    }
    pub(crate) fn access_deadline(
        &self,
        request_started_at: brassclaw_auth::Timestamp,
        tokens: &OAuthTokenResponse,
    ) -> Result<Option<brassclaw_auth::Timestamp>, AuthProductError> {
        access_deadline(request_started_at, tokens.expires_in_seconds)
    }
}

impl HostOAuthProviderClient {
    pub(crate) async fn prepare_native_callback(
        &self,
        context: &OAuthProviderExchangeContext,
        request: &OAuthProviderCallbackRequest,
    ) -> Result<NativeCallbackPreparation, AuthProductError> {
        let destinations = self.prepare_callback(context, request).await?;
        let selected = self
            .client_material
            .prepare_native_callback_material(
                &context.scope.resource,
                context.flow_id,
                &destinations.refresh_secret,
            )
            .await?;
        let material = selected.material;
        let body = authorization_code_body(
            &self.spec,
            material.client_id.as_str(),
            material.redirect_uri.as_str(),
            material.client_secret.as_ref(),
            request.authorization_code.expose_secret(),
            request.pkce_verifier.expose_secret(),
        );
        let http = self
            .prepare_oauth_http_request(
                context.scope.resource.clone(),
                &material.token_endpoint,
                "application/x-www-form-urlencoded",
                body,
            )
            .await?;
        Ok(NativeCallbackPreparation {
            destinations,
            request: http,
            require_provider_scope: self.spec.exchange_scope_policy
                == ExchangeScopePolicy::RequireProviderScope,
            refresh_binding: selected.refresh_binding,
        })
    }
}

pub(super) mod secret_text {
    use secrecy::{ExposeSecret, SecretString};
    use serde::Deserialize;
    pub(in crate::oauth_provider_client) fn serialize<S: serde::Serializer>(
        value: &SecretString,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(value.expose_secret())
    }
    pub(in crate::oauth_provider_client) fn deserialize<'de, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<SecretString, D::Error> {
        String::deserialize(deserializer).map(SecretString::from)
    }
}
