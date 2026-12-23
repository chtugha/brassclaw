//! Controlled issuer and Gmail destinations for the existing native VM review.
//! The factory owns HTTP execution; this fixture returns no host/VM answers.
#![cfg(test)]

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

pub(super) struct Fixture {
    pub(super) nonce: String,
    address: std::net::SocketAddr,
    token_calls: Arc<AtomicUsize>,
    gmail_calls: Arc<AtomicUsize>,
    stop: tokio_util::sync::CancellationToken,
    server: tokio_util::task::AbortOnDropHandle<()>,
}

impl Fixture {
    pub(super) async fn start() -> Self {
        let token_calls = Arc::new(AtomicUsize::new(0));
        let gmail_calls = Arc::new(AtomicUsize::new(0));
        let nonce = Uuid::new_v4().to_string();
        let tokens = token_calls.clone();
        let messages = gmail_calls.clone();
        let message = nonce.clone();
        let app = axum::Router::new()
            .route(
                "/token",
                axum::routing::post(move |body: axum::body::Bytes| {
                    let tokens = tokens.clone();
                    async move {
                        let fields: std::collections::BTreeMap<_, _> =
                            url::form_urlencoded::parse(&body).into_owned().collect();
                        assert_eq!(fields.get("grant_type").unwrap(), "authorization_code");
                        assert_eq!(fields.get("client_id").unwrap(), "native-gmail-global-auth");
                        assert!(
                            fields
                                .get("code")
                                .is_some_and(|s| s == "controlled-factory-callback")
                        );
                        assert!(fields.get("code_verifier").is_some_and(|s| !s.is_empty()));
                        tokens.fetch_add(1, Ordering::SeqCst);
                        axum::Json(json!({"access_token":"controlled-factory-gmail-access",
                        "expires_in":3600,"token_type":"Bearer",
                        "scope":brassclaw_auth::GOOGLE_GMAIL_READONLY_SCOPE}))
                    }
                }),
            )
            .route(
                "/messages",
                axum::routing::get(move |headers: axum::http::HeaderMap| {
                    let messages = messages.clone();
                    let message = message.clone();
                    async move {
                        // This value came from the actual issuer return and the
                        // host's private Secret/injection handoff, never VM inputs.
                        assert!(
                            headers
                                .get("authorization")
                                .is_some_and(|v| v == "Bearer controlled-factory-gmail-access")
                        );
                        messages.fetch_add(1, Ordering::SeqCst);
                        axum::Json(json!({"messages":[{"id":message}],"resultSizeEstimate":1}))
                    }
                }),
            );
        let (address, stop, server) = crate::test_loopback_http::spawn(app).await;
        Self {
            nonce,
            address,
            token_calls,
            gmail_calls,
            stop,
            server,
        }
    }

    pub(super) fn relocate(&self) -> Arc<crate::input::HttpNetworkFixture> {
        let address = self.address;
        Arc::new(move |request| {
            assert!(request.policy.deny_private_ip_ranges);
            assert!(request.timeout_ms.is_some_and(|n| n > 0));
            assert!(request.response_body_limit.is_some_and(|n| n > 0));
            let path = if request.url == brassclaw_auth::GOOGLE_TOKEN_ENDPOINT {
                assert_eq!(request.method, brassclaw_host_api::NetworkMethod::Post);
                "/token"
            } else {
                let url = url::Url::parse(&request.url).unwrap();
                assert_eq!(url.scheme(), "https");
                assert_eq!(url.host_str(), Some("gmail.googleapis.com"));
                assert_eq!(url.path(), "/gmail/v1/users/me/messages");
                assert!(
                    url.query_pairs()
                        .any(|(key, value)| key == "q" && value == "in:inbox")
                );
                assert_eq!(request.method, brassclaw_host_api::NetworkMethod::Get);
                assert!(request.body.is_empty());
                "/messages"
            };
            // Only the destination changes. The host-owned real transport
            // retains method, headers, body, timeout and body-size limits.
            Ok((format!("http://{address}{path}"), vec![address.ip()]))
        })
    }

    pub(super) async fn complete_callback(
        &self,
        auth: &crate::RebornProductAuthServices,
        scope: &AuthProductScope,
        setup: &brassclaw_auth::OAuthSetupOriginal,
    ) -> OAuthCallbackOriginal {
        let d = &setup.definition;
        let code =
            brassclaw_auth::OAuthAuthorizationCode::new("controlled-factory-callback".into())
                .unwrap();
        let verifier = brassclaw_auth::PkceVerifierSecret::new(
            auth.oauth_pkce_verifier_for_flow(scope, &d.provider, d.flow_id)
                .await
                .unwrap()
                .unwrap(),
        )
        .unwrap();
        let request = brassclaw_auth::OAuthProviderCallbackRequest {
            provider: d.provider.clone(),
            account_label: d.account_label.clone(),
            authorization_code_hash: brassclaw_auth::authorization_code_hash(&code).unwrap(),
            authorization_code: code,
            pkce_verifier_hash: brassclaw_auth::pkce_verifier_hash(&verifier).unwrap(),
            pkce_verifier: verifier,
            scopes: d.requested_scopes.clone(),
        };
        let original = OAuthCallbackOriginal::from_request(
            scope.clone(),
            d.flow_id,
            d.opaque_state_hash.clone(),
            &request,
        )
        .unwrap();
        let result = Box::pin(
            auth.handle_oauth_callback(crate::RebornOAuthCallbackRequest {
                scope: scope.clone(),
                flow_id: d.flow_id,
                opaque_state_hash: d.opaque_state_hash.clone(),
                outcome: crate::RebornOAuthCallbackOutcome::Authorized {
                    provider_request: request,
                },
            }),
        )
        .await
        .unwrap();
        assert_eq!(result.status, brassclaw_auth::AuthFlowStatus::Completed);
        assert!(result.credential_account_id.is_some());
        original
    }

    pub(super) fn assert_calls(&self, allowed: bool) {
        assert_eq!(
            self.token_calls.load(Ordering::SeqCst),
            usize::from(allowed)
        );
        assert_eq!(
            self.gmail_calls.load(Ordering::SeqCst),
            usize::from(allowed)
        );
    }

    pub(super) async fn finish(self) {
        self.stop.cancel();
        self.server.await.unwrap();
    }
}
