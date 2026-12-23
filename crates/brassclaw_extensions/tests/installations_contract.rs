use brassclaw_extensions::{
    ExtensionActivationState, ExtensionHealthMessage, ExtensionHealthSnapshot,
    ExtensionHealthStatus, ExtensionInstallation, ExtensionInstallationError,
    ExtensionInstallationId, ExtensionInstallationStore, ExtensionManifestRecord,
    ExtensionManifestRef, InMemoryExtensionInstallationStore, MANIFEST_SCHEMA_VERSION,
    ManifestHash, ManifestSource, ManifestV2Error,
};
use brassclaw_host_api::{ExtensionId, HostPortCatalog};

fn extension_id(value: &str) -> ExtensionId {
    ExtensionId::new(value).unwrap()
}

fn installation_id(value: &str) -> ExtensionInstallationId {
    ExtensionInstallationId::new(value).unwrap()
}

fn manifest_hash(value: &str) -> ManifestHash {
    ManifestHash::new(value).unwrap()
}

fn raw_legacy_capability_manifest() -> String {
    format!(
        r#"
schema_version = "{schema}"
id = "acme-tools"
name = "Acme Tools"
version = "0.1.0"
description = "test"
trust = "third_party"

[runtime]
kind = "mcp"
transport = "stdio"
command = "wasm-load"

[[capabilities]]
id = "acme-tools.echo"
description = "Echoes input"
default_permission = "allow"
visibility = "model"
input_schema_ref = "schemas/acme/echo.input.v1.json"
output_schema_ref = "schemas/acme/echo.output.v1.json"
prompt_doc_ref = "prompts/acme/echo.md"
"#,
        schema = MANIFEST_SCHEMA_VERSION,
    )
}

fn manifest(hash: &str) -> ExtensionManifestRecord {
    ExtensionManifestRecord::from_toml(
        raw_legacy_capability_manifest(),
        ManifestSource::HostBundled,
        &HostPortCatalog::empty(),
        Some(manifest_hash(hash)),
    )
    .unwrap()
}

fn installation(hash: &str) -> ExtensionInstallation {
    ExtensionInstallation::new(
        installation_id("acme-tools-prod"),
        extension_id("acme-tools"),
        ExtensionActivationState::Installed,
        ExtensionManifestRef::new(extension_id("acme-tools"), Some(manifest_hash(hash))),
        vec![],
        brassclaw_host_api::checked_timestamp_from_system_time(std::time::SystemTime::now())
            .unwrap(),
    )
    .unwrap()
}

fn installation_with_manifest_hash(hash: Option<&str>) -> ExtensionInstallation {
    ExtensionInstallation::new(
        installation_id("acme-tools-prod"),
        extension_id("acme-tools"),
        ExtensionActivationState::Installed,
        ExtensionManifestRef::new(extension_id("acme-tools"), hash.map(manifest_hash)),
        vec![],
        brassclaw_host_api::checked_timestamp_from_system_time(std::time::SystemTime::now())
            .unwrap(),
    )
    .unwrap()
}

#[test]
fn installed_legacy_top_level_capabilities_are_rejected() {
    let err = ExtensionManifestRecord::from_toml(
        raw_legacy_capability_manifest(),
        ManifestSource::InstalledLocal,
        &HostPortCatalog::empty(),
        Some(manifest_hash("sha256:abc")),
    )
    .unwrap_err();

    assert!(matches!(
        err,
        ExtensionInstallationError::Manifest(
            ManifestV2Error::LegacyTopLevelCapabilitiesForInstalledSource {
                manifest_source: ManifestSource::InstalledLocal
            }
        )
    ));
}

#[tokio::test]
async fn upsert_installation_rejects_unknown_manifest() {
    let store = InMemoryExtensionInstallationStore::default();

    let err =
        store
            .upsert_installation(
                ExtensionInstallation::new(
                    installation_id("missing-prod"),
                    extension_id("missing-tools"),
                    ExtensionActivationState::Installed,
                    ExtensionManifestRef::new(
                        extension_id("missing-tools"),
                        Some(manifest_hash("sha256:missing")),
                    ),
                    vec![],
                    brassclaw_host_api::checked_timestamp_from_system_time(
                        std::time::SystemTime::now(),
                    )
                    .unwrap(),
                )
                .unwrap(),
            )
            .await
            .unwrap_err();

    assert!(matches!(
        err,
        ExtensionInstallationError::UnknownManifest { .. }
    ));
}

#[tokio::test]
async fn upsert_manifest_rejects_manifest_hash_change_for_existing_installation() {
    let store = InMemoryExtensionInstallationStore::default();
    store.upsert_manifest(manifest("sha256:old")).await.unwrap();
    store
        .upsert_installation(installation("sha256:old"))
        .await
        .unwrap();

    let err = store
        .upsert_manifest(manifest("sha256:new"))
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        ExtensionInstallationError::ManifestHashMismatch { .. }
    ));
}

#[tokio::test]
async fn upsert_manifest_and_installation_replaces_coherent_manifest_hash_pair() {
    let store = InMemoryExtensionInstallationStore::default();
    store.upsert_manifest(manifest("sha256:old")).await.unwrap();
    let original = installation("sha256:old");
    store.upsert_installation(original.clone()).await.unwrap();

    store
        .upsert_manifest_and_installation(
            manifest("sha256:new"),
            original
                .with_manifest_ref(
                    ExtensionManifestRef::new(
                        extension_id("acme-tools"),
                        Some(manifest_hash("sha256:new")),
                    ),
                    brassclaw_host_api::checked_timestamp_from_system_time(
                        std::time::SystemTime::now(),
                    )
                    .unwrap(),
                )
                .unwrap(),
        )
        .await
        .unwrap();

    let manifest = store
        .get_manifest(&extension_id("acme-tools"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(manifest.manifest_hash(), Some(&manifest_hash("sha256:new")));
    let installation = store
        .get_installation(&installation_id("acme-tools-prod"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        installation.manifest_ref().manifest_hash(),
        Some(&manifest_hash("sha256:new"))
    );
    assert_eq!(installation.generation(), original.generation());
}

#[tokio::test]
async fn upsert_manifest_and_installation_rejects_mismatched_manifest_hash_pair() {
    let store = InMemoryExtensionInstallationStore::default();

    let err = store
        .upsert_manifest_and_installation(manifest("sha256:new"), installation("sha256:old"))
        .await
        .unwrap_err();

    assert!(matches!(
        err,
        ExtensionInstallationError::ManifestHashMismatch { .. }
    ));
    assert!(
        store
            .get_manifest(&extension_id("acme-tools"))
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        store
            .get_installation(&installation_id("acme-tools-prod"))
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn missing_installation_mutations_return_not_found() {
    let store = InMemoryExtensionInstallationStore::default();
    let missing = installation_id("missing-prod");

    let activation_err = store
        .set_activation_state(&missing, ExtensionActivationState::Enabled)
        .await
        .unwrap_err();
    assert!(matches!(
        activation_err,
        ExtensionInstallationError::InstallationNotFound { .. }
    ));

    let health_err = store
        .update_health(&missing, ExtensionHealthSnapshot::healthy().unwrap())
        .await
        .unwrap_err();
    assert!(matches!(
        health_err,
        ExtensionInstallationError::InstallationNotFound { .. }
    ));
}

#[tokio::test]
async fn manifest_hash_presence_mismatch_is_rejected() {
    let store = InMemoryExtensionInstallationStore::default();
    store.upsert_manifest(manifest("sha256:abc")).await.unwrap();

    let missing_ref_hash = store
        .upsert_installation(installation_with_manifest_hash(None))
        .await
        .unwrap_err();
    assert!(matches!(
        missing_ref_hash,
        ExtensionInstallationError::ManifestHashMismatch { .. }
    ));

    let store = InMemoryExtensionInstallationStore::default();
    let manifest_without_hash = ExtensionManifestRecord::from_toml(
        raw_legacy_capability_manifest(),
        ManifestSource::HostBundled,
        &HostPortCatalog::empty(),
        None,
    )
    .unwrap();
    store.upsert_manifest(manifest_without_hash).await.unwrap();

    let unexpected_ref_hash = store
        .upsert_installation(installation_with_manifest_hash(Some("sha256:abc")))
        .await
        .unwrap_err();
    assert!(matches!(
        unexpected_ref_hash,
        ExtensionInstallationError::ManifestHashMismatch { .. }
    ));
}

#[test]
fn extension_health_message_redacts_public_renderings() {
    let message = ExtensionHealthMessage::new("provider stack trace with /host/path secret-token");
    let snapshot = ExtensionHealthSnapshot::new(
        ExtensionHealthStatus::Degraded,
        Some(message),
        "2026-01-01T00:00:00Z"
            .parse::<brassclaw_host_api::Timestamp>()
            .unwrap(),
    );

    assert_eq!(
        format!("{:?}", snapshot.message().unwrap()),
        ExtensionHealthMessage::placeholder()
    );
    assert_eq!(
        snapshot.message().unwrap().to_string(),
        ExtensionHealthMessage::placeholder()
    );
    let json = serde_json::to_string(&snapshot).unwrap();
    assert!(json.contains(ExtensionHealthMessage::placeholder()));
    assert!(!json.contains("secret-token"));
    assert!(!json.contains("/host/path"));
}

#[test]
fn extension_health_message_round_trip_stays_redacted() {
    let json = r#"
{
  "status": "degraded",
  "message": "provider stack trace with /host/path secret-token",
  "checked_at": "2026-01-01T00:00:00Z"
}
"#;

    let snapshot: ExtensionHealthSnapshot = serde_json::from_str(json).unwrap();
    assert_eq!(
        snapshot.message().unwrap().to_string(),
        ExtensionHealthMessage::placeholder()
    );

    let serialized = serde_json::to_string(&snapshot).unwrap();
    assert!(serialized.contains(ExtensionHealthMessage::placeholder()));
    assert!(!serialized.contains("secret-token"));
    assert!(!serialized.contains("/host/path"));
}

#[test]
fn extension_installation_identifiers_reject_empty_and_control_chars() {
    assert!(matches!(
        ManifestHash::new(""),
        Err(ExtensionInstallationError::InvalidValue { .. })
    ));
    assert!(matches!(
        ExtensionInstallationId::new("install\nbad"),
        Err(ExtensionInstallationError::InvalidValue { .. })
    ));
    assert!(matches!(
        brassclaw_extensions::ExtensionCredentialHandle::new("credential\rbad"),
        Err(ExtensionInstallationError::InvalidValue { .. })
    ));

    assert!(serde_json::from_str::<ManifestHash>("\"\"").is_err());
    assert!(serde_json::from_str::<ExtensionInstallationId>(r#""install\nbad""#).is_err());
    assert!(
        serde_json::from_str::<brassclaw_extensions::ExtensionCredentialHandle>(
            r#""credential\rbad""#
        )
        .is_err()
    );
}

#[test]
fn new_installation_uses_updated_at_for_initial_health_timestamp() {
    let updated_at = "2026-01-01T00:00:00Z"
        .parse::<brassclaw_host_api::Timestamp>()
        .unwrap();

    let installation = ExtensionInstallation::new(
        installation_id("acme-tools-prod"),
        extension_id("acme-tools"),
        ExtensionActivationState::Installed,
        ExtensionManifestRef::new(
            extension_id("acme-tools"),
            Some(manifest_hash("sha256:abc")),
        ),
        vec![],
        updated_at,
    )
    .unwrap();

    assert_eq!(installation.health().checked_at(), updated_at);
}

#[tokio::test]
async fn installation_generation_survives_updates_and_rejects_stale_reinstallation() {
    let store = InMemoryExtensionInstallationStore::default();
    let original = installation("sha256:abc");
    let replacement = installation("sha256:abc");
    assert_ne!(original.generation(), replacement.generation());
    store.upsert_manifest(manifest("sha256:abc")).await.unwrap();
    store.upsert_installation(original.clone()).await.unwrap();
    assert!(
        store
            .upsert_installation(replacement.clone())
            .await
            .is_err()
    );
    assert!(
        store
            .upsert_manifest_and_installation(manifest("sha256:abc"), replacement.clone())
            .await
            .is_err()
    );
    store
        .set_activation_state(
            original.installation_id(),
            ExtensionActivationState::Enabled,
        )
        .await
        .unwrap();
    assert_eq!(
        store
            .get_installation(original.installation_id())
            .await
            .unwrap()
            .unwrap()
            .generation(),
        original.generation()
    );
    store
        .delete_installation(original.installation_id())
        .await
        .unwrap();
    store
        .upsert_manifest_and_installation(manifest("sha256:abc"), replacement.clone())
        .await
        .unwrap();
    assert!(store.upsert_installation(original.clone()).await.is_err());
    assert_eq!(
        store
            .get_installation(replacement.installation_id())
            .await
            .unwrap(),
        Some(replacement.clone())
    );
    store
        .delete_installation(replacement.installation_id())
        .await
        .unwrap();
    assert!(store.upsert_installation(original.clone()).await.is_err());
    assert!(
        store
            .upsert_manifest_and_installation(manifest("sha256:abc"), original)
            .await
            .is_err()
    );
    // The last incarnation can still be restored by existing lifecycle
    // compensation, without reviving an earlier removed incarnation.
    store
        .upsert_manifest_and_installation(manifest("sha256:abc"), replacement.clone())
        .await
        .unwrap();
    assert_eq!(
        store
            .get_installation(replacement.installation_id())
            .await
            .unwrap(),
        Some(replacement)
    );
}

#[tokio::test]
async fn legacy_installation_is_bound_once_by_store_and_nil_generation_is_rejected() {
    let mut wire = serde_json::to_value(installation("sha256:abc")).unwrap();
    wire.as_object_mut().unwrap().remove("generation");
    let legacy: ExtensionInstallation = serde_json::from_value(wire.clone()).unwrap();
    assert!(legacy.generation().is_none());
    let store = InMemoryExtensionInstallationStore::default();
    store.upsert_manifest(manifest("sha256:abc")).await.unwrap();
    store.upsert_installation(legacy.clone()).await.unwrap();
    let bound = store
        .get_installation(legacy.installation_id())
        .await
        .unwrap()
        .unwrap();
    assert!(bound.generation().is_some());
    assert_eq!(
        store
            .get_installation(legacy.installation_id())
            .await
            .unwrap(),
        Some(bound.clone())
    );
    // An unbound delayed import cannot replace the selected incarnation.
    assert!(store.upsert_installation(legacy).await.is_err());
    assert_eq!(
        serde_json::from_value::<ExtensionInstallation>(serde_json::to_value(&bound).unwrap())
            .unwrap(),
        bound
    );
    wire["generation"] = serde_json::json!(uuid::Uuid::nil());
    assert!(serde_json::from_value::<ExtensionInstallation>(wire).is_err());
}

#[tokio::test]
async fn unsupported_durable_removal_refuses_without_disabling_or_deleting() {
    use brassclaw_extensions::{ExtensionRemovalProgress, ExtensionRemovalRequest};
    use brassclaw_host_api::{InvocationId, ResourceScope, UserId};
    let store = std::sync::Arc::new(InMemoryExtensionInstallationStore::default());
    let original = installation("sha256:abc");
    store.upsert_manifest(manifest("sha256:abc")).await.unwrap();
    store.upsert_installation(original.clone()).await.unwrap();
    let scope = ResourceScope::local_default(
        UserId::new("removal-operator").unwrap(),
        InvocationId::new(),
    )
    .unwrap();
    assert!(
        store
            .claim_removal(ExtensionRemovalRequest {
                scope: scope.clone(),
                installation_id: original.installation_id().clone(),
                generation: original.generation().unwrap(),
            })
            .await
            .is_err()
    );
    assert!(
        store
            .advance_removal(
                scope,
                uuid::Uuid::new_v4(),
                1,
                ExtensionRemovalProgress::Finish,
            )
            .await
            .is_err()
    );
    assert_eq!(
        store
            .get_installation(original.installation_id())
            .await
            .unwrap(),
        Some(original)
    );
}

#[tokio::test]
async fn enabled_installations_sort_by_updated_at_desc_then_id() {
    let older = "2026-01-01T00:00:00Z"
        .parse::<brassclaw_host_api::Timestamp>()
        .unwrap();
    let newer = "2026-01-02T00:00:00Z"
        .parse::<brassclaw_host_api::Timestamp>()
        .unwrap();
    let store = InMemoryExtensionInstallationStore::default();
    store.upsert_manifest(manifest("sha256:abc")).await.unwrap();

    for (id, updated_at) in [
        ("acme-tools-b", older),
        ("acme-tools-c", newer),
        ("acme-tools-a", older),
    ] {
        store
            .upsert_installation(
                ExtensionInstallation::new(
                    installation_id(id),
                    extension_id("acme-tools"),
                    ExtensionActivationState::Enabled,
                    ExtensionManifestRef::new(
                        extension_id("acme-tools"),
                        Some(manifest_hash("sha256:abc")),
                    ),
                    vec![],
                    updated_at,
                )
                .unwrap(),
            )
            .await
            .unwrap();
    }

    let ids: Vec<_> = store
        .list_enabled_installations()
        .await
        .unwrap()
        .into_iter()
        .map(|installation| installation.installation_id().as_str().to_owned())
        .collect();
    assert_eq!(ids, ["acme-tools-c", "acme-tools-a", "acme-tools-b"]);
}
