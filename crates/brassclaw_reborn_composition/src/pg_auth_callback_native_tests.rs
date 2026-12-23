//! Real native facade + PostgreSQL + host HTTP custody with a loopback issuer.
//! Only DNS/issuer location is controlled; no live Google acceptance is claimed.
#![cfg(test)]
use super::*;
use brassclaw_auth::{AuthProviderClient, OAuthAuthorizationCode, PkceVerifierSecret};
use brassclaw_network::{
    NetworkHttpEgress, NetworkHttpError, NetworkHttpRequest, NetworkHttpResponse, NetworkUsage,
};
use brassclaw_pg::test_support::{AckBoundary, AckCutRule, AckCutTransport};
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::sync::Notify;

#[path = "pg_auth_refresh_native_tests.rs"]
mod refresh;

#[path = "pg_auth_callback_native_uninstall_tests.rs"]
mod uninstall;

struct IssuerState {
    calls: AtomicUsize,
    entered: Notify,
    release: Notify,
    hold: bool,
    body: Vec<u8>,
}
struct LoopbackNetwork {
    endpoint: String,
    lose_return: bool,
}
#[async_trait::async_trait]
impl NetworkHttpEgress for LoopbackNetwork {
    async fn execute(
        &self,
        request: NetworkHttpRequest,
    ) -> Result<NetworkHttpResponse, NetworkHttpError> {
        assert_eq!(request.url, brassclaw_auth::GOOGLE_TOKEN_ENDPOINT);
        assert_eq!(request.method, brassclaw_host_api::NetworkMethod::Post);
        assert!(request.policy.deny_private_ip_ranges);
        assert!(request.timeout_ms.is_some_and(|n| n > 0));
        let fields: std::collections::BTreeMap<_, _> = url::form_urlencoded::parse(&request.body)
            .into_owned()
            .collect();
        assert_eq!(fields.get("grant_type").unwrap(), "authorization_code");
        assert_eq!(fields.get("client_id").unwrap(), "installed-google-client");
        assert_eq!(
            fields.get("client_secret").unwrap(),
            "installed-private-client"
        );
        assert_eq!(fields.get("code").unwrap(), "native-callback-private-code");
        let request_bytes = request.body.len() as u64;
        let error = || NetworkHttpError::Transport {
            reason: "controlled lost issuer return".into(),
            request_bytes,
            response_bytes: 0,
        };
        let response = reqwest::Client::new()
            .post(&self.endpoint)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(request.body.clone())
            .send()
            .await
            .map_err(|_| error())?;
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_str().unwrap().to_string()))
            .collect();
        let body = response.bytes().await.map_err(|_| error())?.to_vec();
        assert!(body.len() as u64 <= request.response_body_limit.unwrap());
        if self.lose_return {
            return Err(error());
        }
        Ok(NetworkHttpResponse {
            status,
            headers,
            usage: NetworkUsage {
                request_bytes,
                response_bytes: body.len() as u64,
                resolved_ip: Some("127.0.0.1".parse().unwrap()),
            },
            body,
        })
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
struct CallbackFixture {
    f: Fixture,
    facade: crate::RebornProductAuthServices,
    client: Arc<dyn AuthProviderClient>,
    original: OAuthSetupOriginal,
    verifier: secrecy::SecretString,
    issuer: Arc<IssuerState>,
    stop: tokio_util::sync::CancellationToken,
    server: tokio_util::task::AbortOnDropHandle<()>,
    cut: Option<AckCutTransport>,
}
impl CallbackFixture {
    async fn new(hold: bool, lose_return: bool, malformed: bool) -> Self {
        Self::new_with_commit_cut(hold, lose_return, malformed, false).await
    }
    async fn new_with_commit_cut(
        hold: bool,
        lose_return: bool,
        malformed: bool,
        cut_commit: bool,
    ) -> Self {
        Self::new_inner(hold, lose_return, malformed, cut_commit, false).await
    }
    async fn new_inner(
        hold: bool,
        lose_return: bool,
        malformed: bool,
        cut_commit: bool,
        bind_owned: bool,
    ) -> Self {
        let mut f = Fixture::new().await;
        if bind_owned {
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
            f.request.update_account_snapshot = Some(account);
        }
        let cut = if cut_commit {
            let proxy = AckCutTransport::start(
                secrecy::ExposeSecret::expose_secret(&f.native.url),
                vec![AckCutRule::after_bind(
                    1,
                    vec![b"\"projection\":{".to_vec()],
                    vec![],
                    AckBoundary::Commit,
                )],
            )
            .await
            .unwrap();
            proxy.pool.resize(1);
            f.auth = Arc::new(PgAuthProductServices::new(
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
        let setup = f.setup(f.request.clone()).await.unwrap();
        let scopes = f
            .request
            .requested_scopes
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let issuer = Arc::new(IssuerState {
            calls: AtomicUsize::new(0),
            entered: Notify::new(),
            release: Notify::new(),
            hold,
            body: if malformed {
                b"issuer-non-json-private-reply".to_vec()
            } else {
                serde_json::to_vec(&serde_json::json!({"access_token":"native-callback-private-access", "refresh_token":"native-callback-private-refresh", "expires_in":3600, "scope":scopes})).unwrap()
            },
        });
        let state = issuer.clone();
        let app = axum::Router::new().route(
            "/token",
            axum::routing::post(move || {
                let state = state.clone();
                async move {
                    state.calls.fetch_add(1, Ordering::SeqCst);
                    state.entered.notify_one();
                    if state.hold {
                        state.release.notified().await;
                    }
                    (
                        [
                            ("content-type", "application/json"),
                            ("set-cookie", "private-issuer-cookie"),
                        ],
                        state.body.clone(),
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
            brassclaw_host_runtime::CapabilitySurfaceVersion::new("native-callback-integration")
                .unwrap(),
        )
        .with_secret_store(f.auth.secret_store.clone())
        .try_with_host_http_egress(LoopbackNetwork {
            endpoint: format!("http://{address}/token"),
            lose_return,
        })
        .unwrap();
        let composed = crate::product_auth_providers::compose_provider_client(
            vec![crate::input::OAuthProviderBackendConfig {
                spec: crate::google_oauth::google_provider_spec(),
                client: crate::OAuthClientConfig::new(
                    "installed-google-client",
                    "https://app.example/api/reborn/product-auth/oauth/google/callback",
                    Some("installed-private-client".into()),
                )
                .unwrap(),
            }],
            vec![],
            f.auth.secret_store.clone(),
            host.product_auth_provider_runtime_ports().unwrap(),
            None,
        )
        .unwrap();
        let flow_owner: Arc<dyn AuthFlowManager> = f.auth.clone();
        let verifier = composed
            .gate_registry
            .as_ref()
            .unwrap()
            .pkce_verifier_for_flow(
                &flow_owner,
                &f.request.scope,
                &setup.original.definition.provider,
                f.request.flow_id,
            )
            .await
            .unwrap()
            .unwrap();
        let client = composed.client.unwrap();
        let facade = crate::RebornProductAuthServicePorts::from_shared_with_provider(
            f.auth.clone(),
            client.clone(),
        )
        .into_services(Arc::new(NoContinuation))
        .with_native_auth_owner(f.auth.clone())
        .unwrap()
        .with_oauth_gate_registry(composed.gate_registry.unwrap())
        .with_native_oauth_client(composed.native_client)
        .unwrap();
        Self {
            f,
            facade,
            client,
            original: setup.original,
            verifier,
            issuer,
            stop,
            server,
            cut,
        }
    }
    fn provider_request(&self) -> brassclaw_auth::OAuthProviderCallbackRequest {
        let code = OAuthAuthorizationCode::new("native-callback-private-code".into()).unwrap();
        let verifier = PkceVerifierSecret::new(self.verifier.clone()).unwrap();
        brassclaw_auth::OAuthProviderCallbackRequest {
            provider: self.original.definition.provider.clone(),
            account_label: self.original.definition.account_label.clone(),
            authorization_code_hash: brassclaw_auth::authorization_code_hash(&code).unwrap(),
            authorization_code: code,
            pkce_verifier_hash: brassclaw_auth::pkce_verifier_hash(&verifier).unwrap(),
            pkce_verifier: verifier,
            scopes: self.original.definition.requested_scopes.clone(),
        }
    }
    fn request(&self) -> crate::RebornOAuthCallbackRequest {
        crate::RebornOAuthCallbackRequest {
            scope: self.f.request.scope.clone(),
            flow_id: self.f.request.flow_id,
            opaque_state_hash: self.original.definition.opaque_state_hash.clone(),
            outcome: crate::RebornOAuthCallbackOutcome::Authorized {
                provider_request: self.provider_request(),
            },
        }
    }
    async fn document(&self) -> crate::auth_flow_custody::StoredAuthFlow {
        self.f
            .auth
            .read_flow_document(&self.f.request.scope, self.f.request.flow_id)
            .await
            .unwrap()
            .unwrap()
            .0
    }
    async fn finish(self) {
        self.stop.cancel();
        self.server.await.unwrap();
        if let Some(cut) = self.cut {
            cut.shutdown().await.unwrap();
        }
    }
}

#[tokio::test]
async fn native_callback_facade_seals_actual_generations_and_retries_without_issuer_or_current_client()
 {
    let c = CallbackFixture::new(false, false, false).await;
    let result = c.facade.handle_oauth_callback(c.request()).await.unwrap();
    assert_eq!(result.status, AuthFlowStatus::Completed);
    let doc = c.document().await;
    let native = doc.native_callback.as_ref().unwrap();
    let outputs = native
        .projection
        .as_ref()
        .unwrap()
        .outputs
        .as_ref()
        .unwrap();
    for source in [Some(&outputs.access), outputs.refresh.as_ref()]
        .into_iter()
        .flatten()
    {
        assert_eq!(
            c.f.auth
                .secret_store
                .record_reference(&source.scope, &source.handle)
                .await
                .unwrap()
                .as_ref(),
            Some(&source.reference)
        );
    }
    assert!(outputs.access_expires_at.is_some());
    assert!(outputs.refresh_client.is_some());
    assert!(doc.auth_custody.requirement_source.is_some());
    let text = serde_json::to_string(&doc).unwrap();
    for raw in [
        "native-callback-private-code",
        "native-callback-private-access",
        "native-callback-private-refresh",
        "installed-private-client",
        "private-issuer-cookie",
    ] {
        assert!(!text.contains(raw));
    }
    let reference = native.dispatched.original.reference();
    let reopened = c.facade.clone().with_provider_client(Arc::new(
        crate::product_auth_durable::UnavailableAuthProviderClient,
    ));
    assert_eq!(
        reopened
            .resume_oauth_callback_original(&reference)
            .await
            .unwrap()
            .unwrap()
            .credential_account_id,
        result.credential_account_id
    );
    assert_eq!(c.issuer.calls.load(Ordering::SeqCst), 1);
    c.finish().await;
}

#[tokio::test]
async fn native_callback_lost_http_return_never_reposts_or_claims_no_effect() {
    let c = CallbackFixture::new(false, true, false).await;
    assert!(c.facade.handle_oauth_callback(c.request()).await.is_err());
    let first = c.document().await;
    let n = first.native_callback.as_ref().unwrap();
    assert!(n.transport.is_some() && n.response.is_none() && n.projection.is_none());
    assert!(matches!(
        first.auth_custody.oauth_callback.as_ref().unwrap().outcome,
        brassclaw_auth::OAuthCallbackOutcome::Submitted
    ));
    assert!(c.facade.handle_oauth_callback(c.request()).await.is_err());
    assert_eq!(c.issuer.calls.load(Ordering::SeqCst), 1);
    assert_eq!(c.document().await, first);
    c.finish().await;
}

#[tokio::test]
async fn native_callback_malformed_issuer_reply_retains_unknown_and_never_uses_legacy_failure_writer()
 {
    let c = CallbackFixture::new(false, false, true).await;
    assert!(c.facade.handle_oauth_callback(c.request()).await.is_err());
    let doc = c.document().await;
    let n = doc.native_callback.as_ref().unwrap();
    assert!(n.response.is_some());
    assert!(n.projection.as_ref().unwrap().outputs.is_none());
    let action = doc.auth_custody.oauth_callback.as_ref().unwrap();
    assert!(matches!(
        action.outcome,
        brassclaw_auth::OAuthCallbackOutcome::Unknown(_)
    ));
    assert!(action.published_account.is_none());
    assert!(c.facade.handle_oauth_callback(c.request()).await.is_err());
    assert_eq!(c.issuer.calls.load(Ordering::SeqCst), 1);
    c.finish().await;
}

#[tokio::test]
async fn native_callback_preoccupied_output_blocks_actual_issuer_and_preserves_other_writer() {
    let c = CallbackFixture::new(false, false, false).await;
    let destinations = c
        .client
        .prepare_callback(
            &brassclaw_auth::OAuthProviderExchangeContext {
                scope: c.f.request.scope.clone(),
                flow_id: c.f.request.flow_id,
            },
            &c.provider_request(),
        )
        .await
        .unwrap();
    c.f.auth
        .secret_store
        .put(
            c.f.request.scope.resource.clone(),
            destinations.access_secret.clone(),
            "independent-existing-writer".into(),
        )
        .await
        .unwrap();
    let before =
        c.f.auth
            .secret_store
            .record_reference(&c.f.request.scope.resource, &destinations.access_secret)
            .await
            .unwrap();
    assert!(c.facade.handle_oauth_callback(c.request()).await.is_err());
    assert_eq!(c.issuer.calls.load(Ordering::SeqCst), 0);
    assert_eq!(
        c.f.auth
            .secret_store
            .record_reference(&c.f.request.scope.resource, &destinations.access_secret)
            .await
            .unwrap(),
        before
    );
    assert!(c.facade.handle_oauth_callback(c.request()).await.is_err());
    assert_eq!(c.issuer.calls.load(Ordering::SeqCst), 0);
    c.finish().await;
}

#[tokio::test]
async fn native_callback_cancellation_keeps_late_reply_and_issued_generations_without_publishing() {
    let c = CallbackFixture::new(true, false, false).await;
    let (result, ()) = tokio::join!(c.facade.handle_oauth_callback(c.request()), async {
        tokio::time::timeout(
            std::time::Duration::from_secs(10),
            c.issuer.entered.notified(),
        )
        .await
        .unwrap();
        c.f.auth
            .cancel_flow(&c.f.request.scope, c.f.request.flow_id)
            .await
            .unwrap();
        c.issuer.release.notify_one();
    });
    assert!(result.is_err());
    let doc = c.document().await;
    assert_eq!(doc.flow.status, AuthFlowStatus::Canceled);
    let n = doc.native_callback.as_ref().unwrap();
    assert!(n.response.is_some() && n.projection.as_ref().unwrap().outputs.is_some());
    assert!(
        doc.auth_custody
            .oauth_callback
            .as_ref()
            .unwrap()
            .published_account
            .is_none()
    );
    assert_eq!(c.issuer.calls.load(Ordering::SeqCst), 1);
    c.finish().await;
}

#[tokio::test]
async fn native_callback_removing_keeps_actual_late_reply_without_new_output_or_replay() {
    let c = CallbackFixture::new(true, false, false).await;
    let (result, ()) = tokio::join!(c.facade.handle_oauth_callback(c.request()), async {
        tokio::time::timeout(
            std::time::Duration::from_secs(10),
            c.issuer.entered.notified(),
        )
        .await
        .unwrap();
        c.f.remove().await;
        c.issuer.release.notify_one();
    });
    assert!(result.is_err());
    let doc = c.document().await;
    let n = doc.native_callback.as_ref().unwrap();
    assert!(n.response.is_some() && n.projection.is_none());
    assert!(c.facade.handle_oauth_callback(c.request()).await.is_err());
    assert_eq!(c.issuer.calls.load(Ordering::SeqCst), 1);
    c.finish().await;
}

#[tokio::test]
async fn native_callback_failed_joint_publication_recovers_captured_reply_without_second_post() {
    let c = CallbackFixture::new(false, false, false).await;
    let sql = c.f.native.pool.get().await.unwrap();
    sql.batch_execute("CREATE FUNCTION reject_native_callback_publication() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.data->'native_callback' ? 'projection' AND NEW.data->'native_callback'->'projection' != 'null'::jsonb THEN RAISE EXCEPTION 'controlled callback publication rollback'; END IF; RETURN NEW; END $$; CREATE TRIGGER reject_native_callback_publication BEFORE UPDATE ON brassclaw_product_auth_flows FOR EACH ROW EXECUTE FUNCTION reject_native_callback_publication();").await.unwrap();
    assert!(c.facade.handle_oauth_callback(c.request()).await.is_err());
    let doc = c.document().await;
    let n = doc.native_callback.as_ref().unwrap();
    assert!(n.response.is_some() && n.projection.is_none());
    assert!(
        c.f.auth
            .secret_store
            .record_reference(
                &c.f.request.scope.resource,
                &n.dispatched.destinations.access_secret
            )
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        c.f.auth
            .read_account(&c.f.request.scope, n.dispatched.target_account_id())
            .await
            .unwrap()
            .is_none()
    );
    sql.batch_execute("DROP TRIGGER reject_native_callback_publication ON brassclaw_product_auth_flows; DROP FUNCTION reject_native_callback_publication();").await.unwrap();
    drop(sql);
    assert_eq!(
        c.facade
            .handle_oauth_callback(c.request())
            .await
            .unwrap()
            .status,
        AuthFlowStatus::Completed
    );
    assert_eq!(c.issuer.calls.load(Ordering::SeqCst), 1);
    c.finish().await;
}

#[tokio::test]
async fn native_callback_suppressed_phase_writes_are_not_acknowledged_and_never_replay_dispatch() {
    for phase in ["input", "preparation", "transport", "response"] {
        let c = CallbackFixture::new(false, false, false).await;
        let sql = c.f.native.pool.get().await.unwrap();
        let condition = if phase == "input" {
            "NEW.data ? 'native_callback'".to_string()
        } else {
            format!(
                "NEW.data->'native_callback'->'{phase}' IS NOT NULL AND NEW.data->'native_callback'->'{phase}' != 'null'::jsonb"
            )
        };
        sql.batch_execute(&format!("CREATE FUNCTION suppress_native_callback_phase() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF {condition} THEN RETURN NULL; END IF; RETURN NEW; END $$; CREATE TRIGGER suppress_native_callback_phase BEFORE UPDATE ON brassclaw_product_auth_flows FOR EACH ROW EXECUTE FUNCTION suppress_native_callback_phase();")).await.unwrap();
        assert!(
            c.facade.handle_oauth_callback(c.request()).await.is_err(),
            "{phase}"
        );
        let before = c.document().await;
        assert_eq!(
            c.issuer.calls.load(Ordering::SeqCst),
            usize::from(phase == "response"),
            "{phase}"
        );
        sql.batch_execute("DROP TRIGGER suppress_native_callback_phase ON brassclaw_product_auth_flows; DROP FUNCTION suppress_native_callback_phase();").await.unwrap();
        drop(sql);
        if phase == "input" {
            assert!(before.native_callback.is_none());
            // No acknowledged claim and no effect: this is a genuinely new
            // admission after rollback, not a replay of a claimed dispatch.
            assert!(c.facade.handle_oauth_callback(c.request()).await.is_ok());
            assert_eq!(c.issuer.calls.load(Ordering::SeqCst), 1);
        } else {
            assert!(c.facade.handle_oauth_callback(c.request()).await.is_err());
            assert_eq!(c.document().await, before);
            assert_eq!(
                c.issuer.calls.load(Ordering::SeqCst),
                usize::from(phase == "response")
            );
        }
        c.finish().await;
    }
}

#[tokio::test]
async fn native_callback_plaintext_origin_rewrite_cannot_rebind_sealed_publication() {
    let c = CallbackFixture::new(false, false, false).await;
    c.facade.handle_oauth_callback(c.request()).await.unwrap();
    let doc = c.document().await;
    let reference = doc
        .native_callback
        .as_ref()
        .unwrap()
        .dispatched
        .original
        .reference();
    let mut rewritten = serde_json::to_value(&doc).unwrap();
    let replacement = serde_json::json!(
        doc.flow
            .expires_at
            .checked_add(time::SignedDuration::minutes(1))
            .unwrap()
    );
    rewritten["expires_at"] = replacement.clone();
    rewritten["native_callback"]["origin"]["flow"]["expires_at"] = replacement;
    let sql = c.f.native.pool.get().await.unwrap();
    sql.execute(
        "UPDATE brassclaw_product_auth_flows SET data=$2 WHERE id=$1",
        &[&c.f.request.flow_id.to_string(), &rewritten],
    )
    .await
    .unwrap();
    drop(sql);
    assert!(
        c.facade
            .resume_oauth_callback_original(&reference)
            .await
            .is_err()
    );
    assert_eq!(c.issuer.calls.load(Ordering::SeqCst), 1);
    c.finish().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_callback_actual_lost_publication_commit_ack_recovers_sealed_result_without_repost()
{
    let c = CallbackFixture::new_with_commit_cut(false, false, false, true).await;
    c.cut.as_ref().unwrap().arm(1).unwrap();
    let result = c.facade.handle_oauth_callback(c.request()).await.unwrap();
    assert_eq!(c.cut.as_ref().unwrap().cut_count(), 1);
    assert_eq!(result.status, AuthFlowStatus::Completed);
    let doc = c.document().await;
    let n = doc.native_callback.as_ref().unwrap();
    assert!(n.projection.as_ref().unwrap().outputs.is_some());
    assert_eq!(
        c.facade
            .resume_oauth_callback_original(&n.dispatched.original.reference())
            .await
            .unwrap()
            .unwrap()
            .credential_account_id,
        result.credential_account_id
    );
    assert_eq!(c.issuer.calls.load(Ordering::SeqCst), 1);
    c.finish().await;
}

#[tokio::test]
async fn native_callback_owned_publication_retains_actual_installation_and_original_account() {
    let c = CallbackFixture::new_inner(false, false, false, false, true).await;
    let target = c.f.request.update_account_snapshot.as_ref().unwrap().id;
    let result = c.facade.handle_oauth_callback(c.request()).await.unwrap();
    assert_eq!(result.credential_account_id, Some(target));
    let (account, _) =
        c.f.auth
            .read_account(&c.f.request.scope, target)
            .await
            .unwrap()
            .unwrap();
    assert_eq!(account.ownership, CredentialOwnership::ExtensionOwned);
    assert_eq!(
        account.owner_extension.as_ref(),
        Some(c.f.installation.extension_id())
    );
    let row =
        c.f.native
            .pool
            .get()
            .await
            .unwrap()
            .query_one(
                "SELECT data FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2",
                &[
                    &c.f.request.scope.resource.tenant_id.as_str(),
                    &target.to_string(),
                ],
            )
            .await
            .unwrap();
    let data: serde_json::Value = row.get(0);
    assert_eq!(
        data["auth_installation_origin"]["generation"],
        serde_json::json!(c.f.installation.generation().unwrap().as_uuid())
    );
    let doc = c.document().await;
    let n = doc.native_callback.as_ref().unwrap();
    assert!(n.projection.as_ref().unwrap().outputs.is_some());
    c.f.remove().await;
    let retained = c
        .facade
        .resume_oauth_callback_original(&n.dispatched.original.reference())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(retained.credential_account_id, Some(target));
    assert_eq!(c.issuer.calls.load(Ordering::SeqCst), 1);
    c.finish().await;
}
