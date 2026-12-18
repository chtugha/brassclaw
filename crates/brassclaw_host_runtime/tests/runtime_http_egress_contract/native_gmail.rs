//! Actual linked Gmail handlers + production staging/injection pipeline. The
//! existing network-response fixture bounds this to adapter/pipeline acceptance;
//! it is not Google-provider, protected Auth-owner or global VM acceptance.
use super::*;
use brassclaw_host_api::RuntimeDispatchErrorKind;
use brassclaw_host_runtime::{
    FirstPartyCapabilityRegistry, FirstPartyCapabilityRequest, NativeVerificationLimits,
    linked_gmail_extension_package, register_native_gmail_first_party_handlers,
};

const MATERIAL: &str = "fixture-gmail-staged-material";

async fn registrations() -> FirstPartyCapabilityRegistry {
    let mut registry = FirstPartyCapabilityRegistry::new();
    register_native_gmail_first_party_handlers(
        &mut registry,
        brassclaw_host_api::MontyExecutionLimits::default().max_native_artifact_bytes,
        NativeVerificationLimits::new(1024 * 1024, std::time::Duration::from_secs(10)).unwrap(),
    )
    .await
    .unwrap();
    registry
}

fn wire(status: u16) -> NetworkHttpResponse {
    let body = br#"{"id":"recorded-gmail-result"}"#.to_vec();
    NetworkHttpResponse {
        status,
        headers: vec![],
        usage: NetworkUsage {
            request_bytes: 17,
            response_bytes: body.len() as u64,
            resolved_ip: None,
        },
        body,
    }
}

#[tokio::test]
async fn linked_gmail_handlers_consume_canonical_staged_slot_without_account_resolution() {
    let registry = registrations().await;
    let package = linked_gmail_extension_package().unwrap();
    assert_eq!(package.capabilities.len(), 6);
    assert_eq!(
        package.manifest_digest,
        Some(brassclaw_host_api::sha256_digest_token(
            brassclaw_first_party_extensions::GMAIL_MANIFEST.as_bytes(),
        ))
    );
    let cases = [
        (
            "gmail.list_messages",
            json!({"query":"label:inbox"}),
            NetworkMethod::Get,
            "/messages?q=label%3Ainbox",
        ),
        (
            "gmail.get_message",
            json!({"message_id":"one/two"}),
            NetworkMethod::Get,
            "/messages/one%2Ftwo?format=full",
        ),
        (
            "gmail.send_message",
            json!({"message":{"raw":"cmVjb3JkZWQ="}}),
            NetworkMethod::Post,
            "/messages/send",
        ),
        (
            "gmail.create_draft",
            json!({"draft":{"message":{"raw":"cmVjb3JkZWQ="}}}),
            NetworkMethod::Post,
            "/drafts",
        ),
        (
            "gmail.reply_to_message",
            json!({"message":{"raw":"cmVjb3JkZWQ=","threadId":"original"}}),
            NetworkMethod::Post,
            "/messages/send",
        ),
        (
            "gmail.trash_message",
            json!({"message_id":"original"}),
            NetworkMethod::Post,
            "/messages/original/trash",
        ),
    ];
    for (name, input, method, suffix) in cases {
        let id = CapabilityId::new(name).unwrap();
        assert!(registry.native_identity(&id).is_some());
        let descriptor = package.capabilities.iter().find(|c| c.id == id).unwrap();
        assert_eq!(descriptor.runtime_credentials.len(), 1);
        let slot = descriptor.runtime_credentials[0].handle.clone();
        assert_eq!(slot.as_str(), "gmail_account");
        let services = test_obligation_services();
        let scope = sample_scope();
        stage_policy(
            &services,
            &scope,
            &id,
            brassclaw_first_party_extensions::google_api_network_policy(),
        )
        .await;
        stage_secret(&services, &scope, &id, &slot, MATERIAL).await;
        let network = RecordingNetwork::ok(wire(200));
        let calls = network.requests.clone();
        let egress = Arc::new(services.host_http_egress(network));
        let binding = registry.retain_binding(&id).unwrap();
        let result = brassclaw_host_runtime::FirstPartyCapabilityHandler::dispatch(
            &binding,
            FirstPartyCapabilityRequest::request_for_test(
                id.clone(),
                scope.clone(),
                input.clone(),
                Some(egress.clone()),
            ),
        )
        .await
        .unwrap();
        assert_eq!(result.output["body"]["id"], "recorded-gmail-result");
        assert_eq!(result.usage.network_egress_bytes, 17);
        let observed = calls.lock().unwrap().clone();
        assert_eq!(observed.len(), 1);
        assert_eq!(observed[0].method, method);
        assert!(
            observed[0]
                .url
                .starts_with("https://gmail.googleapis.com/gmail/v1/users/me/")
        );
        assert!(observed[0].url.ends_with(suffix), "{}", observed[0].url);
        assert!(
            observed[0]
                .headers
                .iter()
                .any(|(n, v)| n == "authorization" && v == &format!("Bearer {MATERIAL}"))
        );
        assert!(
            !serde_json::to_string(&result.output)
                .unwrap()
                .contains(MATERIAL)
        );
        // A second invocation has no second staged slot and cannot reach the
        // network even though the persisted secret itself still exists.
        stage_policy(
            &services,
            &scope,
            &id,
            brassclaw_first_party_extensions::google_api_network_policy(),
        )
        .await;
        let error = brassclaw_host_runtime::FirstPartyCapabilityHandler::dispatch(
            &binding,
            FirstPartyCapabilityRequest::request_for_test(id, scope, input, Some(egress)),
        )
        .await
        .unwrap_err();
        assert_eq!(error.kind(), Some(RuntimeDispatchErrorKind::Client));
        assert_eq!(calls.lock().unwrap().len(), 1);
    }
}

#[tokio::test]
async fn linked_gmail_auth_response_is_terminal_and_does_not_refresh_or_repeat_http() {
    let registry = registrations().await;
    let id = CapabilityId::new("gmail.list_messages").unwrap();
    let services = test_obligation_services();
    let scope = sample_scope();
    stage_policy(
        &services,
        &scope,
        &id,
        brassclaw_first_party_extensions::google_api_network_policy(),
    )
    .await;
    stage_secret(
        &services,
        &scope,
        &id,
        &SecretHandle::new("gmail_account").unwrap(),
        MATERIAL,
    )
    .await;
    let network = RecordingNetwork::ok(wire(401));
    let calls = network.requests.clone();
    let binding = registry.retain_binding(&id).unwrap();
    let error = brassclaw_host_runtime::FirstPartyCapabilityHandler::dispatch(
        &binding,
        FirstPartyCapabilityRequest::request_for_test(
            id,
            scope,
            json!({}),
            Some(Arc::new(services.host_http_egress(network))),
        ),
    )
    .await
    .unwrap_err();
    assert_eq!(error.kind(), Some(RuntimeDispatchErrorKind::Backend));
    assert_eq!(error.usage().unwrap().network_egress_bytes, 17);
    assert!(!error.is_auth_required());
    assert_eq!(calls.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn linked_gmail_rejects_bad_inputs_and_other_capabilities_before_http() {
    let registry = registrations().await;
    for (name, input) in [
        ("gmail.get_message", json!({"message_id":17})),
        ("google-calendar.add_attendees", json!({})),
    ] {
        let id = CapabilityId::new(name).unwrap();
        let services = test_obligation_services();
        let scope = sample_scope();
        let slot = SecretHandle::new("gmail_account").unwrap();
        stage_policy(
            &services,
            &scope,
            &id,
            brassclaw_first_party_extensions::google_api_network_policy(),
        )
        .await;
        stage_secret(&services, &scope, &id, &slot, MATERIAL).await;
        let network = RecordingNetwork::ok(wire(200));
        let calls = network.requests.clone();
        let error = brassclaw_first_party_extensions::dispatch_staged_gmail(
            brassclaw_first_party_extensions::GsuiteDispatchRequest {
                capability_id: &id,
                scope: &scope,
                input: &input,
                runtime_http_egress: Arc::new(services.host_http_egress(network)),
            },
        )
        .await
        .unwrap_err();
        assert!(matches!(
            error.kind(),
            RuntimeDispatchErrorKind::InputEncode | RuntimeDispatchErrorKind::UndeclaredCapability
        ));
        assert!(calls.lock().unwrap().is_empty());
        if name.starts_with("google-calendar") {
            assert!(registry.native_identity(&id).is_none());
        }
    }
}
