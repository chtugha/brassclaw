//! Actual retained registration/kernel negatives; no provider or Auth substitute.
use super::*;
use brassclaw_authorization::{
    InstanceToolAuthorizer, InstanceToolRule, LiveStableToolPolicy, StableToolPolicySnapshot,
    ToolExecutionRules,
};
use brassclaw_host_runtime::{
    FirstPartyCapabilityRegistry, NativeVerificationLimits, linked_gmail_extension_package,
    register_native_gmail_first_party_handlers,
};
use std::collections::HashMap;

#[tokio::test]
async fn retained_gmail_registration_obeys_live_policy_and_does_not_transfer_to_registry_replacement()
 {
    let id = capability_id("gmail.list_messages");
    let mut registrations = FirstPartyCapabilityRegistry::new();
    register_native_gmail_first_party_handlers(
        &mut registrations,
        MontyExecutionLimits::default().max_native_artifact_bytes,
        NativeVerificationLimits::new(1024 * 1024, Duration::from_secs(10)).unwrap(),
    )
    .await
    .unwrap();
    let expected = registrations.native_identity(&id).unwrap();
    let original_handler = Arc::new(registrations.retain_binding(&id).unwrap());
    let package = linked_gmail_extension_package().unwrap();
    let original_descriptor = package
        .capabilities
        .iter()
        .find(|c| c.id == id)
        .unwrap()
        .clone();
    let effects = vec![
        EffectKind::DispatchCapability,
        EffectKind::Network,
        EffectKind::UseSecret,
    ];
    let tool = uuid::Uuid::from_u128(6);
    let snapshot = |revision, enabled| StableToolPolicySnapshot {
        revision,
        capabilities: HashMap::from([(id.clone(), tool)]),
        tools: HashMap::from([(
            tool,
            InstanceToolRule {
                enabled,
                revision,
                execution: ToolExecutionRules {
                    allowed_effects: effects.clone(),
                    mounts: MountView::default(),
                    network: NetworkPolicy::default(),
                    secrets: vec![],
                    resource_ceiling: None,
                },
            },
        )]),
    };
    let policy = Arc::new(LiveStableToolPolicy::new(snapshot(1, true)).unwrap());
    let mut extensions = ExtensionRegistry::new();
    extensions.insert(package.clone()).unwrap();
    let trust = HostTrustPolicy::new(vec![Box::new(AdminConfig::with_entries(vec![
        AdminEntry::for_local_manifest(
            PackageId::new("gmail").unwrap(),
            "/system/extensions/gmail/manifest.toml".into(),
            package.manifest_digest,
            HostTrustAssignment::first_party(),
            effects.clone(),
            None,
        ),
    ]))])
    .unwrap();
    let services = HostRuntimeServices::new(
        Arc::new(extensions),
        Arc::new(LocalFilesystem::new()),
        Arc::new(InMemoryResourceGovernor::new()),
        Arc::new(InstanceToolAuthorizer::new(policy.clone())),
        brassclaw_processes::ProcessServices::in_memory(),
        CapabilitySurfaceVersion::new("native-gmail").unwrap(),
    )
    .with_first_party_capabilities(Arc::new(registrations.clone()))
    .with_trust_policy(Arc::new(trust))
    .with_runtime_policy(local_dev_policy());
    let selected = services.capture_first_party_capabilities().unwrap();
    let retained = selected.retain_native(&id, expected).unwrap();
    retained.verify_native_artifact().await.unwrap();
    assert_eq!(retained.descriptor(), &original_descriptor);
    let schema = jsonschema::validator_for(retained.native_input_schema().unwrap()).unwrap();
    assert!(schema.is_valid(&json!({"query":"label:inbox"})));
    assert!(!schema.is_valid(&json!({"query":17})));
    // Even the same handler copied through the ordinary extension API loses
    // native provenance. Existing retained handles keep their exact image.
    registrations.insert_handler(id.clone(), original_handler);
    assert!(registrations.native_identity(&id).is_none());
    let replaced = services.with_first_party_capabilities(Arc::new(registrations));
    assert!(
        replaced
            .capture_first_party_capabilities()
            .unwrap()
            .retain_native(&id, expected)
            .is_err()
    );
    assert_eq!(retained.native_identity(), Some(expected));
    // Capture under an allowed policy, then block before each actual call.
    // Canonical $ref schemas remain separately materialized by installation;
    // this negative needs neither a substituted filesystem nor Auth services.
    for revision in [2, 4] {
        if revision == 4 {
            policy.publish(2, snapshot(3, true)).unwrap();
        }
        policy
            .publish(revision - 1, snapshot(revision, false))
            .unwrap();
        let outcome = retained
            .invoke(RuntimeCapabilityRequest::new(
                execution_context(std::iter::empty::<&str>()),
                id.clone(),
                ResourceEstimate::default(),
                json!({}),
                trust_decision(),
            ))
            .await
            .unwrap();
        let RuntimeCapabilityOutcome::Failed(failure) = outcome else {
            panic!("expected kernel refusal before authentication/HTTP, got {outcome:?}")
        };
        assert_eq!(failure.kind, RuntimeFailureKind::Authorization);
    }
}
