//! Private refresh client/input/request values used only by the existing native
//! Auth owner. Raw bytes have no Debug or public route conversion.
use super::*;
use crate::oauth_dcr_protocol::StoredDcrClientMaterial;
use brassclaw_auth::{CredentialRefreshAction, OAuthProviderRefreshPreparation};
use brassclaw_secrets::{SecretCustodyMetadata, SecretCustodySource};
use serde::{Deserialize, Serialize};

pub(crate) enum NativeRefreshClientSelection {
    Static(OAuthClientMaterial),
    Bound(NativeRefreshClientBinding),
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum NativeRefreshClientBinding {
    Original {
        source: Box<SecretCustodyMetadata>,
        replacement: SecretHandle,
        replacement_context: serde_json::Value,
    },
    Ordinary {
        source: SecretCustodySource,
        replacement: SecretHandle,
    },
}
impl NativeRefreshClientBinding {
    pub(crate) fn source(&self) -> SecretCustodySource {
        match self {
            Self::Original { source, .. } => SecretCustodySource {
                scope: source.scope.clone(),
                handle: source.handle.clone(),
                reference: source.reference.clone(),
            },
            Self::Ordinary { source, .. } => source.clone(),
        }
    }
    pub(crate) fn replacement(&self) -> &SecretHandle {
        match self {
            Self::Original { replacement, .. } | Self::Ordinary { replacement, .. } => replacement,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NativeRefreshInput {
    #[serde(with = "super::native_callback::secret_text")]
    pub(crate) refresh_token: SecretString,
    pub(crate) client: StoredDcrClientMaterial,
    resource: Option<String>,
}
impl NativeRefreshInput {
    pub(crate) fn encode(&self) -> Result<SecretString, AuthProductError> {
        serde_json::to_string(self)
            .map(SecretString::from)
            .map_err(|_| AuthProductError::BackendUnavailable)
    }
    pub(crate) fn decode(value: &SecretString) -> Result<Self, AuthProductError> {
        serde_json::from_str(value.expose_secret()).map_err(|_| AuthProductError::BackendConflict)
    }
    fn body(&self) -> Vec<u8> {
        let mut serializer = url::form_urlencoded::Serializer::new(String::new());
        serializer
            .append_pair("grant_type", "refresh_token")
            .append_pair("refresh_token", self.refresh_token.expose_secret())
            .append_pair("client_id", &self.client.client_id);
        if let Some(resource) = &self.resource {
            serializer.append_pair("resource", resource);
        }
        if let Some(secret) = &self.client.client_secret {
            serializer.append_pair("client_secret", secret.expose_secret());
        }
        serializer.finish().into_bytes()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NativeRefreshPreparation {
    #[serde(deserialize_with = "super::native_callback::captured_system_request")]
    pub(crate) request: RuntimeHttpEgressRequest,
}
impl NativeRefreshPreparation {
    pub(crate) fn encode(&self) -> Result<SecretString, AuthProductError> {
        serde_json::to_string(self)
            .map(SecretString::from)
            .map_err(|_| AuthProductError::BackendUnavailable)
    }
    pub(crate) fn decode(value: &SecretString) -> Result<Self, AuthProductError> {
        serde_json::from_str(value.expose_secret()).map_err(|_| AuthProductError::BackendConflict)
    }
    pub(crate) fn verify(
        &self,
        action: &CredentialRefreshAction,
        input: &NativeRefreshInput,
    ) -> Result<(), AuthProductError> {
        input.client.clone().into_client_material()?;
        if self.request.runtime != RuntimeKind::System
            || self.request.scope != action.expected_account.scope.resource
            || self.request.method != NetworkMethod::Post
            || self.request.url != input.client.token_endpoint
            || self.request.body != input.body()
            || !self.request.credential_injections.is_empty()
            || self.request.save_body_to.is_some()
            || self.request.timeout_ms.is_none_or(|n| n == 0)
            || self.request.response_body_limit.is_none_or(|n| n == 0)
        {
            return Err(AuthProductError::BackendConflict);
        }
        Ok(())
    }
    pub(crate) fn tokens(
        &self,
        raw: &[u8],
        scopes: &[ProviderScope],
    ) -> Result<(OAuthTokenResponse, Vec<ProviderScope>), AuthProductError> {
        if self
            .request
            .response_body_limit
            .is_none_or(|n| raw.len() as u64 > n)
        {
            return Err(AuthProductError::BackendConflict);
        }
        let response = parse_token_response(raw).map_err(|error| match error {
            AuthProductError::TokenExchangeFailed => AuthProductError::RefreshFailed,
            other => other,
        })?;
        let scopes = scopes_for_refresh(&response, scopes);
        Ok((response, scopes))
    }
    pub(crate) fn access_deadline(
        &self,
        started_at: brassclaw_auth::Timestamp,
        tokens: &OAuthTokenResponse,
    ) -> Result<Option<brassclaw_auth::Timestamp>, AuthProductError> {
        access_deadline(started_at, tokens.expires_in_seconds)
    }
}

impl HostOAuthProviderClient {
    pub(crate) async fn select_native_refresh_client(
        &self,
        request: &OAuthProviderRefreshRequest,
        preparation: &OAuthProviderRefreshPreparation,
    ) -> Result<NativeRefreshClientSelection, AuthProductError> {
        preparation.source.verify(request)?;
        if request.provider.as_str() != self.spec.provider_id || request.scope.resource.is_system()
        {
            return Err(AuthProductError::CrossScopeDenied);
        }
        let expected = TokenDestinations::refresh(
            &self.spec,
            request.account_id,
            request.refresh_id.as_uuid(),
        )?;
        if preparation.destinations.access_secret != expected.access
            || preparation.destinations.refresh_secret != expected.refresh
        {
            return Err(AuthProductError::BackendConflict);
        }
        self.client_material
            .select_native_refresh_client(
                &request.scope.resource,
                &request.refresh_secret,
                &preparation.destinations.refresh_secret,
            )
            .await
    }

    pub(crate) fn capture_native_refresh_input(
        &self,
        refresh_token: SecretString,
        client: StoredDcrClientMaterial,
    ) -> NativeRefreshInput {
        NativeRefreshInput {
            refresh_token,
            client,
            resource: self.spec.resource.map(str::to_owned),
        }
    }

    pub(crate) async fn prepare_native_refresh(
        &self,
        action: &CredentialRefreshAction,
        input: &NativeRefreshInput,
    ) -> Result<NativeRefreshPreparation, AuthProductError> {
        if action.original.provider.as_str() != self.spec.provider_id {
            return Err(AuthProductError::BackendConflict);
        }
        let request = self
            .prepare_oauth_http_request(
                action.expected_account.scope.resource.clone(),
                &input.client.token_endpoint,
                "application/x-www-form-urlencoded",
                input.body(),
            )
            .await?;
        let prepared = NativeRefreshPreparation { request };
        prepared.verify(action, input)?;
        Ok(prepared)
    }
}
