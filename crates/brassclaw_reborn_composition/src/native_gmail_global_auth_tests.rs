#![cfg(test)]

//! Closed retained usage on the actual instance VM. The native callback owner
//! receives controlled issuer output. The positive case uses actual loopback
//! issuer/Gmail HTTP through this factory's private host services and Reqwest
//! cache. No live Google success, ordinary activation or public routing is claimed.
//! A live policy block after Auth must still prevent the sole Tool dispatch.
use super::*;
use crate::{
    extension_lifecycle::ExtensionActivationMode, global_recipe_ports::InternalRecipeSource,
};
use async_trait::async_trait;
use brassclaw_auth::{
    AuthFlowId, AuthFlowManager, AuthProductScope, AuthSurface, OAuthCallbackAdmission,
    OAuthCallbackInput, OAuthCallbackOriginal, OAuthCallbackPrepared, OAuthProviderExchange,
    OAuthTokenDestinations, ProviderCallbackOutcome,
};
use brassclaw_engine::{
    executor::{
        retained_recipe::{RetainedProgram, RetainedRecipeExecution, RetainedToolPort},
        retained_source::InspectedRetainedProgram,
    },
    memory::{
        retained_instruction::{WorkflowClass, compile_retained_recipe},
        retained_tools::{RetainedToolProgram, prepare_retained_tool_program},
    },
};
use brassclaw_host_api::{InvocationId, ResourceScope, checked_timestamp_from_system_time};
use brassclaw_monty_host::service::{PortFailure, TaskEntry, TaskInput, TaskOutcome};
use brassclaw_product_workflow::{
    LifecyclePackageKind, LifecyclePackageRef, MontyMemoryMode,
    instance_tools::{InstanceToolSettings, UpdateInstanceToolSetting},
};
use brassclaw_skills::{
    component_revision::ComponentRevisionDraft, revision_store::PgComponentRevisionStore,
};
use brassclaw_turns::{
    SanitizedFailure, TurnSpawnTreeStateStore, TurnStatus,
    runner::{CompleteRunRequest, FailRunRequest, HeartbeatRequest, TurnRunTransitionPort},
};
use serde_json::{Value, json};
use std::time::{Duration, SystemTime};
use uuid::Uuid;

#[path = "native_gmail_http_fixture.rs"]
mod http_fixture;

#[derive(Debug)]
struct RefuseModel;
#[async_trait]
impl brassclaw_loop_support::HostManagedModelGateway for RefuseModel {
    async fn stream_model(
        &self,
        _: brassclaw_loop_support::HostManagedModelRequest,
    ) -> Result<
        brassclaw_loop_support::HostManagedModelResponse,
        brassclaw_loop_support::HostManagedModelError,
    > {
        panic!("the native Gmail Auth wait/control must make no model exchange")
    }
}

struct Source {
    reference: String,
    inspected: Arc<InspectedRetainedProgram>,
    tools: Arc<dyn RetainedToolPort>,
    inputs: Value,
    control_receipt: Option<String>,
    native_receipt_nonce: Option<String>,
}
#[async_trait]
impl crate::global_recipe_ports::InternalRecipeSource for Source {
    fn name(&self) -> &str {
        "development-native-gmail-auth"
    }
    fn reference(&self) -> &str {
        &self.reference
    }
    fn requires_step_observations(&self) -> bool {
        true
    }
    async fn select(&self) -> Result<crate::global_recipe_ports::SelectedMontyRecipe, PortFailure> {
        Ok(crate::global_recipe_ports::SelectedMontyRecipe {
            normal_match: None,
            inspected: self.inspected.clone(),
            inputs: Some(self.inputs.clone().into()),
            tools: Some(self.tools.clone()),
        })
    }
    async fn verify_receipt(
        &self,
        receipt: &str,
        selected: &InspectedRetainedProgram,
        execution: &RetainedRecipeExecution,
    ) -> Result<(), PortFailure> {
        if let Some(nonce) = &self.native_receipt_nonce {
            let answers = execution.host_answers();
            let actual_answer = matches!(answers,
                [(step, brassclaw_monty_host::process::PortAnswer::Return { value })]
                if step == "0:2" && value["status"] == 200
                    && value["body"]["messages"][0]["id"] == nonce.as_str());
            if receipt != "200"
                || !std::ptr::eq(selected, self.inspected.as_ref())
                || !execution.is_complete()
                || execution.transport_failure().is_some()
                || execution.observation_order() != Some(&["0:2".to_owned()][..])
                || !actual_answer
                || execution
                    .observations()
                    .values()
                    .any(|o| !o.settled() || o.observation_error().is_some())
            {
                return Err(PortFailure::new("native_gmail_auth_http_receipt_invalid").unwrap());
            }
            return Ok(());
        }
        if self.control_receipt.as_deref() != Some(receipt)
            || !std::ptr::eq(selected, self.inspected.as_ref())
            || !execution.is_complete()
            || execution.transport_failure().is_some()
            || !execution.host_answers().is_empty()
            || execution.observation_order() != Some(&["0:1".to_owned()][..])
        {
            return Err(PortFailure::new("native_gmail_auth_control_invalid").unwrap());
        }
        Ok(())
    }
}

/// Stage exact private drafts and compile their real retained instructions.
/// These test subjects never enter the ordinary routing catalogue or approval
/// records. The Gmail subject has one existing primitive/usage; control is pure.
async fn candidate_program(
    pool: Arc<brassclaw_pg::PgPool>,
    native: Option<brassclaw_host_runtime::NativeImplementationRef>,
) -> (Arc<RetainedToolProgram>, Option<Uuid>) {
    let recipe = Uuid::new_v4();
    let code = Uuid::new_v4();
    let text = json!({"type":"string","required":true,"checks":[]});
    let input_name = if native.is_some() { "query" } else { "receipt" };
    let inputs = json!({input_name:text});
    let exports = json!({"run":{"symbol":"run_usage","parameters":["inputs"],"mapping":true}});
    let content = if native.is_some() {
        "def run_usage(inputs):\n    response = host.gmail_list_messages(query=inputs['query'])\n    return str(response['status'])"
    } else {
        "def run_usage(inputs):\n    return inputs['receipt']"
    };
    let mut documents = vec![(
        code,
        22,
        json!({"content":content,"input_contract":inputs,
        "result_contract":{"type":"string","checks":[]},"preload":{"format":"python-preload/2",
        "exports":exports,"private_functions":{},"constants":[],"imports":[],"dependencies":[],"default_export":"run"}}),
        Vec::new(),
        Value::Null,
    )];
    let mut dependencies = vec![code];
    let mut steps = Vec::new();
    let mut tool_id = None;
    if let Some(identity) = native {
        let tool = Uuid::new_v4();
        let binding = Uuid::new_v4();
        let skill = Uuid::new_v4();
        tool_id = Some(tool);
        let result = json!({"type":"string","checks":[]});
        let failure = json!({"action":"stop","max_attempts":1,"idempotency":"not_assumed","idempotency_evidence_ref":null,"retryable_outcomes":[]});
        let association=json!({"format":"skill-association/1","skill_uuid":skill,"python_code_uuid":code,
            "tool_skill_uuid":binding,"tool_uuid":tool,"callable":"host.gmail_list_messages",
            "inputs":inputs,"arguments":{"query":"query"},"code_arguments":{},"result":result,"failure":failure}).to_string();
        documents.extend([
            (tool,0,json!({"capability_id":"gmail.list_messages","callable":"host.gmail_list_messages",
                "input_contract":inputs,"implementation":{"identity":identity}}),Vec::new(),Value::Null),
            (binding,13,json!({"binding":{"format":"tool-skill-binding/1","tool_uuid":tool,
                "callable":"host.gmail_list_messages","capability_id":"gmail.list_messages"}}),vec![tool],Value::Null),
            (skill,1,json!({"body":"Issue one Gmail message-list query and return the actual HTTP status as text; never refresh or repeat the request.",
                "interface":{"format":"skill-interface/1","python_code_uuid":code,"exports":exports,
                "inputs":inputs,"result":result,"failure":failure,"dependencies":[],"private_symbols":[]}}),vec![tool,binding,code],json!(association)),
        ]);
        dependencies.extend([tool, binding, skill]);
        steps.push(json!({"stepnumber":1,"knowledge":"rust","goal":"Bind one Gmail primitive","content":"",
            "type":"component","include":[binding],"tool_bindings":[{"tool_id":tool,"tool_name":"gmail_list_messages","params":{},"error_policy":{"policy":"fail"}}]}));
    }
    let step = if native.is_some() { 2 } else { 1 };
    steps.push(json!({"stepnumber":step,"knowledge":"orchestrator","goal":"Invoke the exact pinned function","content":"","type":"component","include":[code]}));
    documents.push((recipe,21,json!({"variants":[{"variant_key":"native-gmail-auth-review","step_link":"0:1-0:E",
        "intent_examples":["private native review %"],"variable_patterns":[{"name":input_name,"pattern":null,"description":null}]}],
        "step_descriptions":[{"desc_idx":0,"label":"Closed native Auth review","yaml_source":"","steps":steps}],
        "input_layouts":{"native-gmail-auth-review":{"format":"recipe-input-layout/1","task_inputs":inputs,
        "steps":{format!("0:{step}"):{input_name:{"kind":"task_input","reference":format!("{{{{vars.{input_name}}}}}")}}}}}}),dependencies,Value::Null));
    let store = PgComponentRevisionStore::new(pool.clone());
    let mut refs = Vec::new();
    for (uuid, class_code, document, dependencies, association) in documents {
        let draft=ComponentRevisionDraft::from_json(&json!({"format":"component-revision/1","uuid":uuid,
            "class_code":class_code,"document":document,"dependencies":dependencies,"association":association}).to_string()).unwrap();
        refs.push(store.stage(&draft, 0).await.unwrap());
    }
    if let Some(tool) = tool_id {
        pool.get()
            .await
            .unwrap()
            .execute(
                "INSERT INTO brassclaw_instance_tool_settings(tool_id) VALUES($1)",
                &[&tool],
            )
            .await
            .unwrap();
    }
    let snapshot = Arc::new(
        store
            .read_exact(
                &[recipe],
                &refs,
                brassclaw_skills::revision_store::SnapshotReadLimits::legacy_graph(),
            )
            .await
            .unwrap(),
    );
    (
        Arc::new(
            prepare_retained_tool_program(
                compile_retained_recipe(
                    snapshot,
                    recipe,
                    "native-gmail-auth-review",
                    WorkflowClass::Deterministic,
                )
                .unwrap(),
            )
            .unwrap(),
        ),
        tool_id,
    )
}

async fn candidate_source(
    runtime: &crate::RebornRuntime,
    admitted: &crate::bootstrap_validation::Admitted,
    program: Arc<RetainedToolProgram>,
    inputs: Value,
    control_receipt: Option<String>,
) -> Arc<Source> {
    let owner = runtime.installed_catalogue.clone();
    admitted.admission.bind_task_models(None).unwrap();
    let limits = runtime.acknowledged_monty_execution_limits().await.unwrap();
    let inspected = Arc::new(
        InspectedRetainedProgram::inspect_with_limits(
            RetainedProgram::Tools(program.clone()),
            &brassclaw_monty_host::process::installed_worker().unwrap(),
            brassclaw_monty_host::utility::UtilityLimits::from_execution(limits).unwrap(),
        )
        .await
        .unwrap(),
    );
    let credentials = crate::task_tool_credentials::CapturedToolCredentials::capture(
        &admitted.host,
        owner.kernel.as_ref(),
        owner.tool_credential_sources.get().cloned(),
        owner.tool_auth.get(),
        std::slice::from_ref(&inspected),
    )
    .await
    .unwrap();
    let tools = owner
        .bind_selected_program(SelectedProgramBinding {
            host: admitted.host.clone(),
            admission: admitted.admission.clone(),
            program,
            credentials,
            model_prefix: None,
            model_responses: None,
        })
        .unwrap();
    Arc::new(Source {
        reference: format!("candidate:native-gmail-auth:{}", Uuid::new_v4()),
        inspected,
        tools,
        inputs,
        control_receipt,
        native_receipt_nonce: None,
    })
}

fn input(admitted: &crate::bootstrap_validation::Admitted, source: &Source) -> TaskInput {
    TaskInput {
        entry: TaskEntry::InternalRecipe {
            name: source.name().into(),
        },
        conversation_id: admitted.input["conversation_id"].as_str().unwrap().into(),
        message_id: admitted.input["message_id"].as_str().unwrap().into(),
        turn_id: admitted.input["turn_id"].as_str().unwrap().into(),
        run_id: admitted.input["run_id"].as_str().unwrap().into(),
        user_input: source.reference.clone(),
        history: vec![],
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_gmail_auth_wait_retains_the_instance_vm_and_rechecks_policy_after_callback() {
    exercise_native_gmail_auth(false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_gmail_auth_wait_completes_actual_issuer_and_gmail_http_on_the_same_instance_vm() {
    exercise_native_gmail_auth(true).await;
}

async fn exercise_native_gmail_auth(allow_dispatch: bool) {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    rig.configure_runtime_memory(MontyMemoryMode::Manual).await;
    let http = http_fixture::Fixture::start().await;
    let home = tempfile::tempdir().unwrap();
    let setup_input = || {
        let mut input = rig
            .build_input(crate::bootstrap_validation::INSTALLATION_ACTOR, home.path())
            .with_tenant_id(crate::bootstrap_validation::NAMESPACE)
            .with_runtime_policy(crate::local_dev_runtime_policy().unwrap())
            .with_google_oauth_backend(
                crate::OAuthClientConfig::new(
                    "native-gmail-global-auth",
                    "https://app.example/api/reborn/product-auth/oauth/google/callback",
                    None,
                )
                .unwrap(),
            );
        input.http_network_fixture = Some(http.relocate());
        input
    };
    // Install through the real lifecycle owner before constructing this VM's
    // immutable kernel snapshot. This does not claim hot-install adoption.
    {
        let setup = crate::build_reborn_services(setup_input()).await.unwrap();
        let management = setup
            .local_runtime
            .as_ref()
            .unwrap()
            .extension_management
            .as_ref()
            .unwrap();
        let gmail = LifecyclePackageRef::new(LifecyclePackageKind::Extension, "gmail").unwrap();
        management.install(gmail.clone()).await.unwrap();
        management
            .activate(gmail, ExtensionActivationMode::Static)
            .await
            .unwrap();
    }
    let admitted = Arc::new(
        crate::bootstrap_validation::reserve_child_review_parent(
            rig.pool.clone(),
            "native-gmail-global-auth",
            "native Gmail Auth wait",
        )
        .await
        .unwrap(),
    );
    let control = Arc::new(
        crate::bootstrap_validation::reserve_child_review_parent(
            rig.pool.clone(),
            "native-gmail-global-auth",
            "same VM pure control",
        )
        .await
        .unwrap(),
    );
    let (stop, mut stopping) = tokio::sync::watch::channel(false);
    let leases = [admitted.clone(), control.clone()];
    let heartbeat = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        loop {
            tokio::select! {
                changed=stopping.changed()=>if changed.is_err()||*stopping.borrow(){return;},
                ()=tokio::time::sleep(Duration::from_secs(1))=>for lease in &leases {
                    let a=lease.attempt;lease.state.heartbeat(HeartbeatRequest{run_id:a.run_id,runner_id:a.runner_id,lease_token:a.lease_token}).await.unwrap();
                },
            }
        }
    }));
    let runtime = Arc::new(
        Box::pin(crate::build_reborn_runtime(
            crate::RebornRuntimeInput::from_services(setup_input())
                .with_identity(crate::runtime_input::RebornRuntimeIdentity {
                    tenant_id: crate::bootstrap_validation::NAMESPACE.into(),
                    agent_id: "native-gmail-global-auth".into(),
                    ..crate::runtime_input::RebornRuntimeIdentity::default()
                })
                .with_model_gateway_override(Arc::new(RefuseModel))
                .with_runner_settings(crate::runtime_input::TurnRunnerSettings {
                    heartbeat_interval: Duration::from_secs(1),
                    poll_interval: Duration::from_millis(10),
                }),
        ))
        .await
        .unwrap(),
    );
    let service = runtime.global_monty_owner_for_test().client();
    let identity = service.root_identity();
    let native = runtime
        .installed_catalogue
        .kernel
        .builtin(&CapabilityId::new("gmail.list_messages").unwrap(), None)
        .unwrap();
    let (program, tool) =
        candidate_program(rig.pool.clone(), Some(native.native_identity().unwrap())).await;
    let tool = tool.unwrap();
    let mut source = candidate_source(
        &runtime,
        &admitted,
        program,
        json!({"query":"in:inbox"}),
        None,
    )
    .await;
    if allow_dispatch {
        Arc::get_mut(&mut source).unwrap().native_receipt_nonce = Some(http.nonce.clone());
    }
    let ports = Arc::new(crate::global_recipe_ports::GlobalRecipePorts::for_internal(
        admitted.host.clone(),
        admitted.admission.clone(),
        source.clone(),
        Some(runtime.global_monty_owner_for_test().ownership_check()),
        true,
        runtime.global_recipe_capacity_source_for_test(),
    ));
    let ticket = service
        .submit_when_available(input(&admitted, &source), ports.clone())
        .await
        .unwrap();
    let context = admitted.host.run_context().unwrap();
    let attempt = admitted.attempt;
    let blocked = tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let record = admitted
                .state
                .get_run_record(&context.scope, attempt.run_id)
                .await
                .unwrap()
                .unwrap();
            if record.status == TurnStatus::BlockedAuth {
                break record;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the actual VM invocation must enter its native Auth wait");
    assert_eq!(blocked.claim_count, 1);
    assert_eq!(blocked.runner_id, Some(attempt.runner_id));
    assert_eq!(blocked.lease_token, Some(attempt.lease_token));
    assert!(blocked.checkpoint_id.is_none());
    assert_eq!(service.root_identity(), identity);
    let rows=rig.pool.get().await.unwrap().query("SELECT invocation_id,attempt_count::bigint FROM brassclaw_monty_tool_invocations WHERE run_id=$1",&[&attempt.run_id.as_uuid()]).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get::<_, i64>(1), 1);
    let invocation = InvocationId::from_uuid(rows[0].get(0));
    let scope = ResourceScope {
        tenant_id: context.scope.tenant_id.clone(),
        user_id: context.actor.as_ref().unwrap().user_id.clone(),
        agent_id: context.scope.agent_id.clone(),
        project_id: context.scope.project_id.clone(),
        thread_id: Some(context.thread_id.clone()),
        invocation_id: invocation,
    };
    let auth_scope = AuthProductScope::new(scope.clone(), AuthSurface::Api);
    let auth = runtime.services().product_auth.as_ref().unwrap().clone();
    let owner = auth.native_codex_owner().unwrap();
    let secrets = runtime.services().secret_store();
    assert!(secrets.leases_for_scope(&scope).await.unwrap().is_empty());
    let flow_id = AuthFlowId::from_uuid(invocation.as_uuid());
    let original = owner
        .read_oauth_setup(&auth_scope, flow_id)
        .await
        .unwrap()
        .unwrap()
        .original;
    assert_eq!(
        original
            .definition
            .requested_scopes
            .iter()
            .map(|s| s.as_str())
            .collect::<Vec<_>>(),
        vec![brassclaw_auth::GOOGLE_GMAIL_READONLY_SCOPE]
    );
    // A real operator-policy update while waiting is effective before dispatch.
    let settings = crate::instance_tool_settings::PgInstanceToolSettings::new(rig.pool.clone());
    let policy = settings
        .list()
        .await
        .unwrap()
        .into_iter()
        .find(|r| r.tool_id == tool)
        .unwrap();
    assert!(policy.enabled);
    if !allow_dispatch {
        settings
            .update(
                tool,
                &UpdateInstanceToolSetting {
                    expected_revision: policy.revision,
                    enabled: false,
                    limits: policy.limits,
                },
            )
            .await
            .unwrap();
    }
    let callback = if allow_dispatch {
        http.complete_callback(&auth, &auth_scope, &original).await
    } else {
        let d = &original.definition;
        let prepared = OAuthCallbackPrepared {
            original: OAuthCallbackOriginal {
                scope: auth_scope.clone(),
                flow_id,
                provider: d.provider.clone(),
                account_label: d.account_label.clone(),
                requested_scopes: d.requested_scopes.clone(),
                opaque_state_hash: d.opaque_state_hash.clone(),
                pkce_verifier_hash: d.pkce_verifier_hash.clone(),
                authorization_code_hash: brassclaw_auth::AuthorizationCodeHash::new("f".repeat(64))
                    .unwrap(),
            },
            destinations: OAuthTokenDestinations {
                access_secret: brassclaw_host_api::SecretHandle::new(format!(
                    "gmail-global-access-{flow_id}"
                ))
                .unwrap(),
                refresh_secret: brassclaw_host_api::SecretHandle::new(format!(
                    "gmail-global-refresh-{flow_id}"
                ))
                .unwrap(),
            },
        };
        let OAuthCallbackAdmission::Dispatch(dispatched) = owner
            .claim_oauth_callback(&auth_scope, prepared)
            .await
            .unwrap()
        else {
            panic!("one actual callback original")
        };
        let callback = dispatched.action.original.clone();
        let access = dispatched.action.destinations.access_secret.clone();
        secrets
            .put(
                auth_scope.resource.clone(),
                access.clone(),
                "controlled native issuer boundary output".into(),
            )
            .await
            .unwrap();
        owner
            .complete_oauth_callback(
                &auth_scope,
                OAuthCallbackInput {
                    dispatched: Some(dispatched.action),
                    flow_id,
                    opaque_state_hash: callback.opaque_state_hash.clone(),
                    outcome: ProviderCallbackOutcome::Authorized {
                        exchange: Box::new(OAuthProviderExchange {
                            provider: callback.provider.clone(),
                            account_label: callback.account_label.clone(),
                            authorization_code_hash: callback.authorization_code_hash.clone(),
                            pkce_verifier_hash: callback.pkce_verifier_hash.clone(),
                            access_secret: access,
                            access_expires_at: checked_timestamp_from_system_time(
                                SystemTime::now()
                                    .checked_add(Duration::from_secs(3600))
                                    .unwrap(),
                            ),
                            refresh_secret: None,
                            scopes: callback.requested_scopes.clone(),
                            account_id: None,
                        }),
                    },
                },
            )
            .await
            .unwrap();
        callback
    };
    assert!(
        auth.resume_oauth_callback_original(&callback.reference())
            .await
            .unwrap()
            .is_some()
    );
    let receipt = tokio::time::timeout(Duration::from_secs(30), ticket.wait())
        .await
        .unwrap()
        .unwrap();
    if allow_dispatch {
        assert!(
            matches!(&receipt.outcome, TaskOutcome::InternalCompleted { receipt_ref } if receipt_ref == "200"),
            "unexpected native Gmail completion: {:?}",
            receipt.outcome
        );
    } else {
        assert!(
            matches!(receipt.outcome, TaskOutcome::Failed { .. }),
            "{:?}",
            receipt.outcome
        );
    }
    assert!(receipt.withheld.is_empty());
    assert_eq!(service.root_identity(), identity);
    let rows=rig.pool.get().await.unwrap().query("SELECT attempt_count::bigint,phase,answer_bytes FROM brassclaw_monty_tool_invocations WHERE run_id=$1",&[&attempt.run_id.as_uuid()]).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get::<_, i64>(0), 1);
    assert_eq!(rows[0].get::<_, &str>(1), "answered");
    let answer: Value = serde_json::from_str(rows[0].get(2)).unwrap();
    if allow_dispatch {
        assert_eq!(answer["kind"], "return");
        assert_eq!(answer["value"]["status"], 200);
        assert_eq!(answer["value"]["body"]["messages"][0]["id"], http.nonce);
    } else {
        assert_eq!(
            answer,
            json!({"kind":"terminal_error","reason_kind":"retained_tool_authorization"})
        );
    }
    let resumed = admitted
        .state
        .get_run_record(&context.scope, attempt.run_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(resumed.status, TurnStatus::Running);
    assert_eq!(resumed.claim_count, 1);
    assert!(resumed.gate_ref.is_none() && resumed.checkpoint_id.is_none());
    assert!(!resumed.native_auth_wait.unwrap().is_waiting());
    assert!(secrets.leases_for_scope(&scope).await.unwrap().is_empty());
    let report = ports.settlement_report(&receipt).await.unwrap();
    assert_eq!(report["model_exchange_count"], 0);
    if allow_dispatch {
        admitted.admission.settle(json!({"status":"completed","internal_receipt":"200",
            "result_ref":crate::monty_result_reference::result_reference(attempt.run_id,"200").unwrap(),"execution":report})).await.unwrap();
    } else {
        admitted.admission.settle(json!({"status":"failed","reason_kind":"retained_tool_authorization","execution":report})).await.unwrap();
    }
    http.assert_calls(allow_dispatch);
    let cache = runtime
        .services()
        .http_client_cache_control
        .as_ref()
        .unwrap()
        .status()
        .unwrap();
    assert_eq!(
        cache.retained_entries > 0,
        allow_dispatch,
        "the attached cache must belong to actual fixture HTTP, never an unused replacement transport"
    );
    let control_receipt = format!("native-gmail-control:{}", identity.vm_id());
    let (control_program, none) = candidate_program(rig.pool.clone(), None).await;
    assert!(none.is_none());
    let control_source = candidate_source(
        &runtime,
        &control,
        control_program,
        json!({"receipt":control_receipt}),
        Some(control_receipt.clone()),
    )
    .await;
    let control_ports = Arc::new(crate::global_recipe_ports::GlobalRecipePorts::for_internal(
        control.host.clone(),
        control.admission.clone(),
        control_source.clone(),
        Some(runtime.global_monty_owner_for_test().ownership_check()),
        true,
        runtime.global_recipe_capacity_source_for_test(),
    ));
    let finished = tokio::time::timeout(Duration::from_secs(30), async {
        service
            .submit_when_available(input(&control, &control_source), control_ports.clone())
            .await
            .unwrap()
            .wait()
            .await
            .unwrap()
    })
    .await
    .unwrap();
    assert!(
        matches!(&finished.outcome,TaskOutcome::InternalCompleted {receipt_ref} if receipt_ref.as_str()==control_receipt.as_str())
    );
    assert!(finished.withheld.is_empty());
    assert_eq!(service.root_identity(), identity);
    let control_report = control_ports.settlement_report(&finished).await.unwrap();
    assert_eq!(control_report["model_exchange_count"], 0);
    control.admission.settle(json!({"status":"completed","internal_receipt":control_receipt,
        "result_ref":crate::monty_result_reference::result_reference(control.attempt.run_id,&control_receipt).unwrap(),"execution":control_report})).await.unwrap();
    stop.send(true).unwrap();
    heartbeat.await.unwrap();
    if allow_dispatch {
        admitted
            .state
            .complete_run(CompleteRunRequest {
                run_id: attempt.run_id,
                runner_id: attempt.runner_id,
                lease_token: attempt.lease_token,
            })
            .await
            .unwrap();
    } else {
        admitted
            .state
            .fail_run(FailRunRequest {
                run_id: attempt.run_id,
                runner_id: attempt.runner_id,
                lease_token: attempt.lease_token,
                failure: SanitizedFailure::new("retained_tool_authorization").unwrap(),
            })
            .await
            .unwrap();
    }
    let a = control.attempt;
    control
        .state
        .complete_run(CompleteRunRequest {
            run_id: a.run_id,
            runner_id: a.runner_id,
            lease_token: a.lease_token,
        })
        .await
        .unwrap();
    drop(control_ports);
    drop(control_source);
    drop(ports);
    drop(source);
    drop(auth);
    Arc::try_unwrap(runtime)
        .ok()
        .unwrap()
        .shutdown()
        .await
        .unwrap();
    http.finish().await;
}
