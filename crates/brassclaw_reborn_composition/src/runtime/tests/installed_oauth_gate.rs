//! Actual blocked native runs and the factory's installation/Auth owners.
//! The issuer transport is controlled; this does not establish a natural VM
//! Auth wait/resume or a live provider exchange.
#![cfg(test)]

use super::*;
use crate::auth::RebornProductAuthServices;
use crate::auth_prompt::{AuthChallengeProvider, AuthChallengeView};
use brassclaw_auth::{AuthFlowOwnerScope, AuthFlowRecord, AuthProductError, TurnGateAuthFlowQuery};
use brassclaw_extensions::{
    ExtensionInstallationId, ExtensionInstallationStore, ExtensionRemovalRequest,
    PgExtensionInstallationStore,
};
use brassclaw_host_api::{
    AgentId, AuthDispatchBoundary, NetworkMethod, RuntimeCredentialAuthRequirement,
    RuntimeCredentialRequirementSource, TenantId, ThreadId,
};
use brassclaw_product_workflow::{
    LifecyclePackageKind, LifecyclePackageRef, WebUiAuthenticatedCaller,
};
use brassclaw_turns::{
    TurnRunRecord, TurnSpawnTreeStateStore, TurnStatus, runner::native_auth::BlockNativeAuthRequest,
};

const TENANT: &str = "native-installed-gate-tenant";
const OWNER: &str = "native-installed-gate-owner";

async fn runtime(rig: &super::super::test_pg::PgRig, home: &std::path::Path) -> Arc<RebornRuntime> {
    Arc::new(
        build_reborn_runtime(
            RebornRuntimeInput::from_services(
                rig.build_input(OWNER, home)
                    .with_tenant_id(TENANT)
                    .with_google_oauth_backend(
                        crate::OAuthClientConfig::new(
                            "installed-gate-google-client",
                            "https://app.example/api/reborn/product-auth/oauth/google/callback",
                            Some("installed-gate-private-client".into()),
                        )
                        .unwrap(),
                    )
                    .with_notion_dcr_oauth_backend("https://app.example", "Brassclaw")
                    .unwrap()
                    .with_runtime_policy(super::local_dev_runtime_policy())
                    .with_runtime_process_binding(RebornRuntimeProcessBinding::None),
            )
            .with_identity(RebornRuntimeIdentity {
                tenant_id: TENANT.into(),
                agent_id: "native-installed-gate-agent".into(),
                source_binding_id: "native-installed-gate-source".into(),
                reply_target_binding_id: "native-installed-gate-reply".into(),
            })
            .with_runner_settings(TurnRunnerSettings {
                heartbeat_interval: Duration::from_secs(60),
                poll_interval: Duration::from_secs(60),
            })
            .with_model_gateway_override(Arc::new(UnusedModelGateway)),
        )
        .await
        .unwrap(),
    )
}

fn requirement(package: &str) -> RuntimeCredentialAuthRequirement {
    let catalog =
        crate::available_extensions::AvailableExtensionCatalog::from_first_party_assets().unwrap();
    let selected = catalog
        .search("")
        .find(|e| e.package.id.as_str() == package)
        .unwrap();
    let declaration = selected.summary().unwrap().credential_requirements[0]
        .runtime_requirement
        .clone()
        .unwrap();
    let RuntimeCredentialRequirementSource::ProductAuthAccount {
        provider,
        setup: brassclaw_host_api::RuntimeCredentialAccountSetup::OAuth { scopes },
    } = &declaration.requirement().source
    else {
        panic!("canonical OAuth usage");
    };
    RuntimeCredentialAuthRequirement {
        provider: provider.clone(),
        requester_extension: declaration.requester_extension().clone(),
        provider_scopes: scopes.clone(),
        requirement: Some(declaration.clone()),
    }
}

async fn blocked(
    runtime: &RebornRuntime,
    label: &str,
    requirement: RuntimeCredentialAuthRequirement,
) -> TurnRunRecord {
    let store = brassclaw_turns::PgTurnStateStore::new(
        runtime.services().pg_pool.as_ref().unwrap().clone(),
        TENANT,
    );
    let scope = TurnScope::new(
        TenantId::new(TENANT).unwrap(),
        Some(AgentId::new("native-installed-gate-agent").unwrap()),
        None,
        ThreadId::new(label).unwrap(),
    );
    let occurrence = InvocationId::new();
    let gate = GateRef::new(format!("gate:auth:native:{occurrence}")).unwrap();
    store
        .submit_turn(
            SubmitTurnRequest {
                scope: scope.clone(),
                actor: TurnActor::new(UserId::new(OWNER).unwrap()),
                accepted_message_ref: AcceptedMessageRef::new(format!("message-{occurrence}"))
                    .unwrap(),
                source_binding_ref: SourceBindingRef::new("native-installed-gate-source").unwrap(),
                reply_target_binding_ref: ReplyTargetBindingRef::new("native-installed-gate-reply")
                    .unwrap(),
                requested_run_profile: None,
                idempotency_key: IdempotencyKey::new(occurrence.to_string()).unwrap(),
                received_at: crate::clock::observe().unwrap(),
                requested_run_id: None,
                parent_run_id: None,
                subagent_depth: 0,
                spawn_tree_root_run_id: None,
            },
            &AllowAllTurnAdmissionPolicy,
            &InMemoryRunProfileResolver::default(),
        )
        .await
        .unwrap();
    let claim = store
        .claim_next_run(ClaimRunRequest {
            runner_id: TurnRunnerId::new(),
            lease_token: TurnLeaseToken::new(),
            scope_filter: Some(scope.clone()),
        })
        .await
        .unwrap()
        .unwrap();
    store
        .block_native_auth(BlockNativeAuthRequest {
            scope: scope.clone(),
            run_id: claim.state.run_id,
            runner_id: claim.runner_id,
            lease_token: claim.lease_token,
            gate_ref: gate.clone(),
            boundary: AuthDispatchBoundary::BeforeDispatch,
            credential_requirements: vec![requirement.clone()],
        })
        .await
        .unwrap();
    let record = store
        .get_run_record(&scope, claim.state.run_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(record.status, TurnStatus::BlockedAuth);
    assert!(record.checkpoint_id.is_none());
    assert_eq!(record.claim_count, 1);
    assert_eq!(record.credential_requirements, vec![requirement]);
    assert_eq!(record.gate_ref, Some(gate));
    record
}

async fn challenge(
    auth: &RebornProductAuthServices,
    record: &TurnRunRecord,
) -> Result<Option<AuthChallengeView>, AuthProductError> {
    auth.challenge_for_gate(
        &record.scope,
        &UserId::new(OWNER).unwrap(),
        record.run_id,
        record.gate_ref.as_ref().unwrap().as_str(),
        &record.credential_requirements,
    )
    .await
}

async fn flow(auth: &RebornProductAuthServices, record: &TurnRunRecord) -> AuthFlowRecord {
    auth.flow_record_source()
        .unwrap()
        .flow_for_turn_gate(TurnGateAuthFlowQuery {
            owner: AuthFlowOwnerScope {
                tenant_id: record.scope.tenant_id.clone(),
                user_id: UserId::new(OWNER).unwrap(),
                agent_id: record.scope.agent_id.clone(),
                project_id: record.scope.project_id.clone(),
                thread_id: record.scope.thread_id.clone(),
            },
            turn_run_ref: TurnRunRef::new(record.run_id.to_string()).unwrap(),
            gate_ref: AuthGateRef::new(record.gate_ref.as_ref().unwrap().as_str()).unwrap(),
            include_terminal: true,
        })
        .await
        .unwrap()
        .unwrap()
}

async fn counts(rig: &super::super::test_pg::PgRig) -> (i64, i64) {
    let row = rig.pool.get().await.unwrap().query_one(
        "SELECT (SELECT count(*) FROM brassclaw_product_auth_flows),(SELECT count(*) FROM brassclaw_secrets)", &[],
    ).await.unwrap();
    (row.get(0), row.get(1))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_installed_oauth_gates_capture_exact_usage_and_preserve_originals_after_removal() {
    let rig = super::super::test_pg::pg_rig().await;
    let _guard = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let runtime = runtime(&rig, home.path()).await;
    let bundle = crate::webui::build_webui_services(runtime.clone(), None)
        .await
        .unwrap();
    let egress = Arc::new(crate::oauth_dcr::RecordingDcrSetupEgress::new());
    let auth = runtime
        .services()
        .product_auth
        .as_ref()
        .unwrap()
        .with_dcr_egress_for_test(egress.clone())
        .unwrap();
    let caller = WebUiAuthenticatedCaller::new(
        TenantId::new(TENANT).unwrap(),
        UserId::new(OWNER).unwrap(),
        Some(AgentId::new("native-installed-gate-agent").unwrap()),
        None,
    );
    let installations = PgExtensionInstallationStore::new(rig.pool.clone(), TENANT);
    for package in ["google-calendar", "notion"] {
        let usage = requirement(package);
        let record = blocked(&runtime, &format!("gate-{package}"), usage.clone()).await;
        let before = counts(&rig).await;
        assert!(matches!(
            challenge(&auth, &record).await,
            Err(AuthProductError::BackendUnavailable)
        ));
        assert_eq!(counts(&rig).await, before);
        assert!(egress.requests().is_empty());
        bundle
            .api
            .install_extension(
                caller.clone(),
                LifecyclePackageRef::new(LifecyclePackageKind::Extension, package).unwrap(),
            )
            .await
            .unwrap();
        let mut missing = usage.clone();
        missing.requirement = None;
        let incomplete = blocked(&runtime, &format!("incomplete-{package}"), missing).await;
        let before = counts(&rig).await;
        assert!(matches!(
            challenge(&auth, &incomplete).await,
            Err(AuthProductError::BackendUnavailable)
        ));
        assert_eq!(counts(&rig).await, before);
        let first = challenge(&auth, &record).await.unwrap().unwrap();
        let stored = flow(&auth, &record).await;
        assert_eq!(
            stored.continuation,
            AuthContinuationRef::TurnGateResume {
                turn_run_ref: TurnRunRef::new(record.run_id.to_string()).unwrap(),
                gate_ref: AuthGateRef::new(record.gate_ref.as_ref().unwrap().as_str()).unwrap(),
            }
        );
        let manager = auth.flow_manager();
        let (pin, setup) = if package == "google-calendar" {
            let original = manager
                .read_oauth_setup(&stored.scope, stored.id)
                .await
                .unwrap()
                .unwrap()
                .original;
            (
                original.definition.selected_installation.unwrap(),
                original.definition.requirement_setup.unwrap(),
            )
        } else {
            let original = manager
                .read_dcr_registration(&stored.scope, stored.id)
                .await
                .unwrap()
                .unwrap()
                .action
                .original;
            (
                original.selected_installation.unwrap(),
                original.requirement_setup.unwrap(),
            )
        };
        assert_eq!(Some(setup.requirement()), usage.requirement.as_ref());
        let installation = installations
            .get_installation(&ExtensionInstallationId::new(package).unwrap())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(pin.tenant_id.as_str(), TENANT);
        assert_eq!(pin.installation_id, package);
        assert_eq!(pin.generation, installation.generation().unwrap().as_uuid());
        assert_eq!(
            pin.manifest_hash,
            installation
                .manifest_ref()
                .manifest_hash()
                .unwrap()
                .as_str()
        );
        installations
            .claim_removal(ExtensionRemovalRequest {
                scope: stored.scope.resource.clone(),
                installation_id: installation.installation_id().clone(),
                generation: installation.generation().unwrap(),
            })
            .await
            .unwrap();
        let replay = challenge(&auth, &record).await.unwrap().unwrap();
        assert_eq!(replay.authorization_url, first.authorization_url);
        assert_eq!(replay.expires_at, first.expires_at);
        assert_eq!(
            serde_json::to_value(flow(&auth, &record).await).unwrap(),
            serde_json::to_value(&stored).unwrap()
        );
        let mut wrong = record.clone();
        wrong.credential_requirements[0].requester_extension =
            brassclaw_host_api::ExtensionId::new("wrong-requester").unwrap();
        assert!(matches!(
            challenge(&auth, &wrong).await,
            Err(AuthProductError::BackendConflict)
        ));
        let fresh = blocked(&runtime, &format!("removed-{package}"), usage).await;
        let before = counts(&rig).await;
        assert!(matches!(
            challenge(&auth, &fresh).await,
            Err(AuthProductError::BackendUnavailable)
        ));
        assert_eq!(counts(&rig).await, before);
    }
    assert_eq!(
        egress
            .requests()
            .iter()
            .filter(|(method, _)| *method == NetworkMethod::Post)
            .count(),
        1
    );
    drop(auth);
    drop(bundle);
    Arc::try_unwrap(runtime)
        .ok()
        .unwrap()
        .shutdown()
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_installed_oauth_gate_first_writes_rollback_and_converge_without_duplicate_post() {
    let rig = super::super::test_pg::pg_rig().await;
    let _guard = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let runtime = runtime(&rig, home.path()).await;
    let bundle = crate::webui::build_webui_services(runtime.clone(), None)
        .await
        .unwrap();
    let egress = Arc::new(crate::oauth_dcr::RecordingDcrSetupEgress::new());
    let auth = runtime
        .services()
        .product_auth
        .as_ref()
        .unwrap()
        .with_dcr_egress_for_test(egress.clone())
        .unwrap();
    let caller = WebUiAuthenticatedCaller::new(
        TenantId::new(TENANT).unwrap(),
        UserId::new(OWNER).unwrap(),
        Some(AgentId::new("native-installed-gate-agent").unwrap()),
        None,
    );
    let sql = rig.pool.get().await.unwrap();
    for package in ["google-calendar", "notion"] {
        bundle
            .api
            .install_extension(
                caller.clone(),
                LifecyclePackageRef::new(LifecyclePackageKind::Extension, package).unwrap(),
            )
            .await
            .unwrap();
        let record = blocked(
            &runtime,
            &format!("rollback-{package}"),
            requirement(package),
        )
        .await;
        sql.batch_execute("CREATE FUNCTION reject_native_gate_original() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.data->'auth_custody' ? 'oauth_setup' OR NEW.data->'auth_custody' ? 'dcr_registration' THEN RAISE EXCEPTION 'controlled gate failure after private write'; END IF; RETURN NEW; END $$; CREATE TRIGGER reject_native_gate_original BEFORE UPDATE ON brassclaw_product_auth_flows FOR EACH ROW EXECUTE FUNCTION reject_native_gate_original();").await.unwrap();
        let before = counts(&rig).await;
        assert!(challenge(&auth, &record).await.is_err());
        assert_eq!(counts(&rig).await, before);
        assert!(
            egress
                .requests()
                .iter()
                .all(|(method, _)| *method != NetworkMethod::Post)
        );
        sql.batch_execute("DROP TRIGGER reject_native_gate_original ON brassclaw_product_auth_flows; DROP FUNCTION reject_native_gate_original();").await.unwrap();
        let (a, b) = tokio::join!(challenge(&auth, &record), challenge(&auth, &record));
        assert!(a.is_ok() || b.is_ok());
        for outcome in [a, b] {
            if let Err(error) = outcome {
                assert!(
                    package == "notion" && error == AuthProductError::BackendUnavailable,
                    "only an in-flight DCR original may still lack its challenge"
                );
            }
        }
        let first = challenge(&auth, &record).await.unwrap().unwrap();
        let stored = flow(&auth, &record).await;
        let replay = challenge(&auth, &record).await.unwrap().unwrap();
        assert_eq!(first.authorization_url, replay.authorization_url);
        assert_eq!(
            serde_json::to_value(flow(&auth, &record).await).unwrap(),
            serde_json::to_value(stored).unwrap()
        );
    }
    assert_eq!(
        egress
            .requests()
            .iter()
            .filter(|(method, _)| *method == NetworkMethod::Post)
            .count(),
        1
    );
    drop(sql);
    drop(auth);
    drop(bundle);
    Arc::try_unwrap(runtime)
        .ok()
        .unwrap()
        .shutdown()
        .await
        .unwrap();
}
