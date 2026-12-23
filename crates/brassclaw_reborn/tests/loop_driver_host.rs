use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex},
};

use async_trait::async_trait;

#[path = "common/native_pg.rs"]
mod native_pg;
use brassclaw_hooks::{
    HookId, HookLocalId, HookRegistrar, HookRegistry, HookVersion,
    dispatch::HookDispatcherBuilder,
    evaluator::PredicateEvaluator,
    manifest::{HookManifestBody, HookManifestEntry, HookManifestKind},
    ordering::HookPhase,
    points::ObserverHookContext,
    predicate::{CapabilityPredicate, HookPredicateSpec},
    registry::HookPointSpec,
    sink::{ObserverHook, ObserverSink},
};
use brassclaw_host_api::{
    AgentId, ApprovalRequestId, CapabilityDescriptor, CapabilityId, CapabilitySet, EffectKind,
    ExecutionContext, ExtensionId, MountView, PermissionMode, ProcessId, ProjectId,
    ResourceEstimate, ResourceUsage, RuntimeKind, SecretHandle, TenantId, ThreadId, TrustClass,
    UserId,
};
use brassclaw_host_runtime::{
    CancelRuntimeWorkOutcome, CancelRuntimeWorkRequest, CapabilitySurfacePolicy, HostRuntime,
    HostRuntimeError, HostRuntimeHealth, HostRuntimeStatus, RuntimeApprovalGate, RuntimeAuthGate,
    RuntimeBlockedReason, RuntimeCapabilityCompleted, RuntimeCapabilityFailure,
    RuntimeCapabilityOutcome, RuntimeCapabilityRequest, RuntimeCapabilityResumeRequest,
    RuntimeCapabilityUnknown, RuntimeFailureKind, RuntimeGateId, RuntimeProcessHandle,
    RuntimeResourceGate, RuntimeStatusRequest, SurfaceKind, VisibleCapability,
    VisibleCapabilityAccess,
};
use brassclaw_loop_support::{
    CapabilityAllowSet, CapabilityResolveError, CapabilityResultWrite,
    CapabilitySurfaceProfileResolver, EmptyLoopCapabilityPort, HostIdentityContextBuildError,
    HostIdentityContextCandidate, HostIdentityContextSource, HostIdentityMessageContent,
    HostInputBatch, HostInputEnvelope, HostInputQueue, HostInputQueueError, HostManagedModelError,
    HostManagedModelErrorKind, HostManagedModelGateway, HostManagedModelMessageRole,
    HostManagedModelRequest, HostManagedModelResponse, HostRuntimeLoopCapabilityPort,
    IdentityApplicability, IdentityFileName, JsonSpawnSubagentInputCodec,
    LoopCapabilityInputResolver, LoopCapabilityPortFactory, LoopCapabilityResultWriter,
    ProductLiveCancellationProbe, RunCancellationFactory, RunCancellationHandle,
    identity_message_ref,
};
use brassclaw_reborn::driver_registry::{DriverRequirements, LoopDriverRegistryKey};
use brassclaw_reborn::loop_driver_host::{
    RebornLoopDriverHost, RebornLoopDriverHostFactory, RebornLoopDriverHostRequest,
    TextOnlyLoopHostConfig,
};
use brassclaw_reborn::loop_exit_applier::{
    BlockedEvidenceRequest, CompletionEvidenceRequest, FailureEvidenceRequest,
    FinalCheckpointEvidenceRequest, LoopExitApplier, LoopExitEvidencePort,
    ThreadCheckpointLoopExitEvidencePort,
};
use brassclaw_reborn::model_routes::{
    ModelRoute, ModelRoutePolicy, ModelRouteResolver, ModelSelectionMode, ModelSlot,
    StaticModelRouteResolver,
};
use brassclaw_reborn::planned_driver_factory::{
    SUBAGENT_PLANNED_PROFILE_ID, default_planned_run_profile_resolver,
};
use brassclaw_reborn::runtime::{
    DefaultPlannedRuntimeConfig, DefaultPlannedRuntimeParts, build_default_planned_runtime,
    build_product_live_planned_runtime,
};
use brassclaw_reborn::subagent::{
    flavors::StaticSubagentDefinitionResolver, gate_resolution::BoundedSubagentGateResolutionStore,
    goal_store::InMemoryBoundedSubagentGoalStore,
};
use brassclaw_reborn::text_loop_driver::TextOnlyModelReplyDriver;
use brassclaw_reborn::turn_runner::{
    HostFactory, TurnRunnerWakeReceiver, TurnRunnerWorker, TurnRunnerWorkerConfig,
};
use brassclaw_threads::{
    AcceptInboundMessageRequest, EnsureThreadRequest, InMemorySessionThreadService, MessageContent,
    MessageKind, MessageStatus, SessionThreadService, SummaryModelContextPolicy,
    ThreadHistoryRequest, ThreadMessageId, ThreadScope,
};
use brassclaw_trust::{AuthorityCeiling, EffectiveTrustClass, TrustDecision, TrustProvenance};
use brassclaw_turns::run_profile::MontyTurnDriverPort;
use brassclaw_turns::{
    AcceptedMessageRef, AgentLoopDriver, AgentLoopDriverDescriptor, AgentLoopDriverError,
    AgentLoopDriverResumeRequest, AgentLoopDriverRunRequest, CancelRunRequest, CancelRunResponse,
    CheckpointStateStore, DefaultTurnCoordinator, EventCursor, GetCheckpointStateRequest,
    GetLoopCheckpointRequest, GetRunStateRequest, IdempotencyKey, InMemoryCheckpointStateStore,
    InMemoryLoopCheckpointStore, InMemoryRunProfileResolver, InMemoryTurnEventSink,
    InMemoryTurnStateStore, InMemoryTurnStateStoreLimits, LoopBlocked, LoopBlockedKind,
    LoopCheckpointRecord, LoopCheckpointStore, LoopCompleted, LoopCompletionKind, LoopExit,
    LoopExitId, LoopGateRef, LoopMessageRef, LoopResultRef, PutCheckpointStateRequest,
    PutLoopCheckpointRequest, ReplyTargetBindingRef, ResumeTurnRequest, RunProfileId,
    RunProfileRequest, RunProfileResolutionRequest, RunProfileResolver, RunProfileVersion,
    SourceBindingRef, SubmitTurnRequest, SubmitTurnResponse, TurnActor, TurnAdmissionPolicy,
    TurnCoordinator, TurnError, TurnId, TurnLeaseToken, TurnRunId, TurnRunState, TurnRunnerId,
    TurnScope, TurnStateStore, TurnStatus,
    run_profile::{
        AgentLoopDriverHost, AgentLoopHostError, AgentLoopHostErrorKind, AssistantReply,
        BatchPolicyKind, CapabilityDeniedReasonKind, CapabilityDescriptorView,
        CapabilityFailureKind, CapabilityInputRef, CapabilityInvocation, CapabilityOutcome,
        CapabilitySurfaceVersion, CompactionInitiator, FinalizeAssistantMessage,
        InMemoryLoopHostMilestoneSink, InstructionSafetyContext, LoopCancelReasonKind,
        LoopCancellationPort, LoopCapabilityPort, LoopCheckpointKind, LoopCheckpointPort,
        LoopCheckpointRequest, LoopCheckpointStateRef, LoopCompactionError, LoopCompactionMode,
        LoopCompactionOutcome, LoopCompactionPort, LoopCompactionRequest, LoopContextRequest,
        LoopDriverId, LoopDriverNoteKind, LoopGateKind, LoopHostMilestone, LoopHostMilestoneKind,
        LoopInlineMessage, LoopInlineMessageRole, LoopInput, LoopInputAckToken, LoopInputCursor,
        LoopInputCursorToken, LoopInputPort, LoopModelBudgetAccountant, LoopModelGatewayError,
        LoopModelPort, LoopModelRequest, LoopModelRouteSnapshot, LoopProgressEvent,
        LoopPromptBundleRequest, LoopPromptPort, LoopRunContext, LoopSafeSummary, ModelWorkKind,
        ModelWorkOutcome, ModelWorkRequest, NoOpBudgetAccountant, NoOpPolicyGuard,
        ParentLoopOutput, PersonalContextPolicy, PromptMode, StageCheckpointPayloadRequest,
        SystemInferenceTaskId, VisibleCapabilityRequest, VisibleCapabilitySurface,
    },
    runner::{ClaimRunRequest, ClaimedTurnRun, TurnRunTransitionPort},
};
use serde_json::{Value, json};

fn driver_requirements_for(
    descriptor: &AgentLoopDriverDescriptor,
    requirements: DriverRequirements,
) -> HashMap<LoopDriverRegistryKey, DriverRequirements> {
    HashMap::from([(
        LoopDriverRegistryKey::from_descriptor(descriptor).unwrap(),
        requirements,
    )])
}

fn turn_state_store_dyn(store: &Arc<InMemoryTurnStateStore>) -> Arc<dyn TurnStateStore> {
    Arc::clone(store) as Arc<dyn TurnStateStore>
}

fn test_safety_context() -> InstructionSafetyContext {
    // These host fixtures bypass composition boot; initialize its required
    // prompt from the exact canonical seed rather than weakening host readiness.
    brassclaw_reborn::loop_driver_host::init_compaction_summarizer(
        include_str!("../../brassclaw_loop_support/prompts/compaction_summarizer_fresh.md")
            .to_owned(),
    );
    InstructionSafetyContext::new("policy:test", "test safety context")
        .expect("test safety context")
}

const SYNTHETIC_CAPABILITY_INFO_ID: &str = "brassclaw.loop.capability_info";
/// A profile version that does not match any configured profile — used to
/// trigger profile-mismatch rejection tests.
const MISMATCHED_PROFILE_VERSION: u64 = 999;
/// Number of capability invocations used in batch-replay tests.
const BATCH_INVOCATION_COUNT: usize = 130;

fn only_runtime_surface_descriptor<'a>(
    surface: &'a VisibleCapabilitySurface,
    expected_id: &CapabilityId,
) -> &'a CapabilityDescriptorView {
    let runtime_descriptors = surface
        .descriptors
        .iter()
        .filter(|descriptor| descriptor.capability_id.as_str() != SYNTHETIC_CAPABILITY_INFO_ID)
        .collect::<Vec<_>>();
    assert_eq!(runtime_descriptors.len(), 1);
    let descriptor = runtime_descriptors[0];
    assert_eq!(&descriptor.capability_id, expected_id);
    descriptor
}

#[tokio::test]
async fn text_only_host_factory_builds_complete_agent_loop_driver_host() {
    let fixture = HostFixture::new("thread-host-complete", "hello reborn").await;
    let host = fixture.build_host().await;
    let host_dyn: &(dyn AgentLoopDriverHost + Send + Sync) = &host;

    assert_eq!(host_dyn.run_context().run_id, fixture.context.run_id);

    let context = host_dyn
        .load_loop_context(LoopContextRequest {
            after: None,
            limit: 8,
            mode: brassclaw_turns::run_profile::PromptMode::TextOnly,
        })
        .await
        .unwrap();
    assert_eq!(context.messages.len(), 1);

    let input = host_dyn
        .poll_inputs(LoopInputCursor::origin_for_run(&fixture.context), 8)
        .await
        .unwrap();
    assert!(input.inputs.is_empty());
    host_dyn
        .ack_inputs(input.input_acks.into_iter().map(|ack| ack.token).collect())
        .await
        .unwrap();

    let surface = host_dyn
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();
    assert!(surface.descriptors.is_empty());

    let prompt_bundle = host_dyn
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: Some(surface.version.clone()),
            checkpoint_state_ref: None,
            max_messages: Some(8),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();
    assert_eq!(prompt_bundle.messages.len(), 2);
    assert!(prompt_bundle.instruction_fingerprint.is_some());

    let model_response = host_dyn
        .stream_model(LoopModelRequest {
            work_id: Some(brassclaw_turns::run_profile::ModelWorkId::new()),
            dispatch_policy: Default::default(),
            messages: prompt_bundle.messages,
            surface_version: Some(surface.version.clone()),
            model_preference: None,
            capability_view: None,
            resolved_messages: None,
        })
        .await
        .unwrap();
    let ParentLoopOutput::AssistantReply(reply) = model_response.output else {
        panic!("expected assistant reply");
    };

    let reply_ref = host_dyn
        .finalize_assistant_message(FinalizeAssistantMessage { reply })
        .await
        .unwrap();
    assert!(reply_ref.as_str().starts_with("msg:"));

    let checkpoint_state = fixture
        .stage_checkpoint_state(
            LoopCheckpointKind::BeforeModel,
            b"RAW_CHECKPOINT_PAYLOAD sk-secret",
        )
        .await;
    let checkpoint_id = host_dyn
        .checkpoint(LoopCheckpointRequest {
            kind: LoopCheckpointKind::BeforeModel,
            state_ref: checkpoint_state.state_ref.clone(),
            gate_ref: None,
        })
        .await
        .unwrap();
    let _ = checkpoint_id;

    host_dyn
        .emit_loop_progress(
            LoopProgressEvent::driver_note(LoopDriverNoteKind::Planning, "safe driver note")
                .unwrap(),
        )
        .await
        .unwrap();

    let history = fixture
        .thread_service
        .list_thread_history(ThreadHistoryRequest {
            scope: fixture.thread_scope.clone(),
            thread_id: fixture.thread_id.clone(),
        })
        .await
        .unwrap();
    let assistant = history
        .messages
        .iter()
        .find(|message| message.kind == MessageKind::Assistant)
        .expect("assistant reply should be persisted");
    assert_eq!(assistant.status, MessageStatus::Finalized);
    assert_eq!(assistant.content.as_deref(), Some("model says hi"));

    assert_eq!(fixture.gateway.requests().len(), 1);
    let request_messages = &fixture.gateway.requests()[0].messages;
    assert!(request_messages.iter().any(|message| {
        message
            .content
            .contains("No instruction safety scanner is configured")
    }));
    assert!(
        request_messages
            .iter()
            .any(|message| message.content == "hello reborn")
    );

    let milestone_names = fixture.milestone_names();
    assert_eq!(
        milestone_names,
        vec![
            "prompt_bundle_built",
            "model_started",
            "model_completed",
            "assistant_reply_finalized",
            "checkpoint_created",
            "driver_note",
        ]
    );
    assert_public_milestones_hide_raw_payloads(&fixture.milestones());
}

#[tokio::test]
async fn monty_task_host_preserves_opaque_identity_prompt_authority_and_reply_scope() {
    use brassclaw_reborn::monty_task_host::MontyTaskHost;
    use brassclaw_turns::run_profile::{MontyTaskAttempt, MontyTaskHandoff};

    let fixture = HostFixture::new("reborn-conv-monty-opaque", "exact admitted question").await;
    let host = Arc::new(fixture.build_host().await);
    let task = MontyTaskHost::new(
        MontyTaskHandoff::new(
            AgentLoopDriverRunRequest {
                turn_id: fixture.context.turn_id,
                run_id: fixture.context.run_id,
                resolved_run_profile: fixture.context.resolved_run_profile.clone(),
            },
            MontyTaskAttempt {
                run_id: fixture.context.run_id,
                runner_id: fixture.claimed.runner_id,
                lease_token: fixture.claimed.lease_token,
            },
            host,
        )
        .unwrap(),
    );
    assert_eq!(task.run_context(), Some(&fixture.context));
    assert_eq!(
        task.request().expect("actual chat fixture").run_id,
        fixture.claimed.state.run_id
    );
    assert_eq!(task.attempt().lease_token, fixture.claimed.lease_token);
    let surface: VisibleCapabilitySurface = serde_json::from_value(
        task.dispatch_port("visible_capabilities", json!({}))
            .await
            .unwrap(),
    )
    .unwrap();
    let bundle: brassclaw_turns::run_profile::LoopPromptBundle = serde_json::from_value(
        task.dispatch_port(
            "build_prompt_bundle",
            serde_json::to_value(LoopPromptBundleRequest {
                mode: PromptMode::TextOnly,
                context_cursor: None,
                surface_version: Some(surface.version.clone()),
                checkpoint_state_ref: None,
                max_messages: None,
                inline_messages: Vec::new(),
                capability_view: None,
                recipe_hint: None,
            })
            .unwrap(),
        )
        .await
        .unwrap(),
    )
    .unwrap();
    assert!(bundle.bundle_ref.is_for_run(&fixture.context));
    let response: brassclaw_turns::run_profile::LoopModelResponse = serde_json::from_value(
        task.dispatch_port(
            "stream_model",
            serde_json::to_value(LoopModelRequest {
                // The Python port cannot choose the host's operation identity.
                work_id: None,
                dispatch_policy: Default::default(),
                messages: bundle.messages,
                surface_version: bundle.surface_version,
                ..LoopModelRequest::default()
            })
            .unwrap(),
        )
        .await
        .unwrap(),
    )
    .unwrap();
    let requests = fixture.gateway.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].run_id, fixture.context.run_id);
    assert_eq!(requests[0].turn_id, fixture.context.turn_id);
    assert!(requests[0].messages.iter().any(|message| {
        message.role == HostManagedModelMessageRole::System
            && message
                .content
                .contains("No instruction safety scanner is configured")
    }));
    assert!(requests[0].messages.iter().any(|message| {
        message.role == HostManagedModelMessageRole::User
            && message.content == "exact admitted question"
    }));
    let ParentLoopOutput::AssistantReply(reply) = response.output else {
        panic!("expected the gateway's assistant reply");
    };
    let reply_ref: LoopMessageRef = serde_json::from_value(
        task.dispatch_port("post_reply", json!({"answer": reply.content}))
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(task.finalized_reply_ref(), Some(reply_ref.clone()));
    assert_eq!(
        task.published_reply_content(&reply_ref).unwrap(),
        "model says hi"
    );
    let foreign = LoopMessageRef::new("msg:another-task".to_string()).unwrap();
    assert_eq!(
        task.published_reply_content(&foreign).unwrap_err().kind,
        AgentLoopHostErrorKind::ScopeMismatch
    );
    task.fence_handle()
        .fence_and_wait(task.attempt(), std::time::Duration::ZERO)
        .await
        .unwrap();
    assert_eq!(
        task.published_reply_content(&reply_ref).unwrap_err().kind,
        AgentLoopHostErrorKind::Cancelled
    );
    // Fencing prevents task uptake but retains the real completed publication.
    assert_eq!(task.finalized_reply_ref(), Some(reply_ref));
    let history = fixture
        .thread_service
        .list_thread_history(ThreadHistoryRequest {
            scope: fixture.thread_scope.clone(),
            thread_id: fixture.thread_id.clone(),
        })
        .await
        .unwrap();
    let assistant = history
        .messages
        .iter()
        .find(|message| message.kind == MessageKind::Assistant)
        .unwrap();
    assert_eq!(assistant.status, MessageStatus::Finalized);
    assert_eq!(assistant.content.as_deref(), Some("model says hi"));
}

#[tokio::test]
async fn monty_task_host_materializes_complete_recipe_input_and_fences_preparation() {
    use brassclaw_reborn::monty_task_host::MontyTaskHost;
    use brassclaw_turns::run_profile::{
        LoopInlineMessageRole, LoopPromptMessageSetId, MontyTaskAttempt, MontyTaskHandoff,
        PreparedLoopPromptMessage, PreparedLoopPromptRequest,
    };
    let fixture = HostFixture::new("prepared-recipe-input", "must not replace explicit data").await;
    let task = MontyTaskHost::new(
        MontyTaskHandoff::new(
            AgentLoopDriverRunRequest {
                turn_id: fixture.context.turn_id,
                run_id: fixture.context.run_id,
                resolved_run_profile: fixture.context.resolved_run_profile.clone(),
            },
            MontyTaskAttempt {
                run_id: fixture.context.run_id,
                runner_id: fixture.claimed.runner_id,
                lease_token: fixture.claimed.lease_token,
            },
            Arc::new(fixture.build_host().await),
        )
        .unwrap(),
    );
    let surface = task.visible_capabilities().await.unwrap();
    let exact = "Typed task data\n\n```python\nx = 'ä🙂'\n```".repeat(3000);
    let request = PreparedLoopPromptRequest {
        message_set_id: LoopPromptMessageSetId::new(),
        metadata: LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: Some(surface.version),
            checkpoint_state_ref: None,
            max_messages: None,
            capability_view: None,
            inline_messages: vec![],
            recipe_hint: None,
        },
        messages: vec![PreparedLoopPromptMessage {
            role: LoopInlineMessageRole::User,
            content: exact.clone(),
        }],
    };
    let bundle = task
        .build_prepared_prompt_bundle(request.clone())
        .await
        .unwrap();
    assert!(bundle.bundle_ref.is_for_run(&fixture.context));
    assert!(
        fixture.gateway.requests().is_empty(),
        "materialization performs no model call"
    );
    task.stream_model(LoopModelRequest {
        dispatch_policy: Default::default(),
        messages: bundle.messages,
        surface_version: bundle.surface_version,
        ..LoopModelRequest::default()
    })
    .await
    .unwrap();
    // This recording gateway observes the actual host resolver's inputs; it is
    // transport-contract evidence, not a live provider/selected usage acceptance.
    let sent = fixture.gateway.requests();
    assert_eq!(sent.len(), 1);
    assert!(
        sent[0]
            .messages
            .iter()
            .any(|m| m.role == HostManagedModelMessageRole::User && m.content == exact)
    );
    assert!(
        !sent[0]
            .messages
            .iter()
            .any(|m| m.content == "must not replace explicit data")
    );
    assert_eq!(sent[0].run_id, fixture.context.run_id);
    assert_eq!(sent[0].turn_id, fixture.context.turn_id);
    task.fence_handle()
        .fence_and_wait(task.attempt(), std::time::Duration::ZERO)
        .await
        .unwrap();
    assert_eq!(
        task.build_prepared_prompt_bundle(request)
            .await
            .unwrap_err()
            .kind,
        AgentLoopHostErrorKind::Cancelled
    );
    assert_eq!(fixture.gateway.requests().len(), 1);
    assert_public_milestones_hide_raw_payloads(&fixture.milestones());
}

#[tokio::test]
async fn monty_task_host_retains_tool_requests_and_rejects_prompt_bypass_and_foreign_refs() {
    use brassclaw_reborn::monty_task_host::MontyTaskHost;
    use brassclaw_turns::run_profile::{MontyTaskAttempt, MontyTaskHandoff};

    let fixture = HostFixture::new("reborn-conv-monty-tools", "request tools").await;
    fixture.gateway.respond_with_capability_calls();
    let task = MontyTaskHost::new(
        MontyTaskHandoff::new(
            AgentLoopDriverRunRequest {
                turn_id: fixture.context.turn_id,
                run_id: fixture.context.run_id,
                resolved_run_profile: fixture.context.resolved_run_profile.clone(),
            },
            MontyTaskAttempt {
                run_id: fixture.context.run_id,
                runner_id: fixture.claimed.runner_id,
                lease_token: fixture.claimed.lease_token,
            },
            Arc::new(fixture.build_host().await),
        )
        .unwrap(),
    );
    let request = LoopPromptBundleRequest {
        mode: PromptMode::TextOnly,
        context_cursor: None,
        surface_version: None,
        checkpoint_state_ref: None,
        max_messages: None,
        inline_messages: Vec::new(),
        capability_view: None,
        recipe_hint: None,
    };
    let mut forged_recipe = request.clone();
    forged_recipe.recipe_hint = Some(json!({"orchestrator_content": "unapproved component"}));
    let error = task.build_prompt_bundle(forged_recipe).await.unwrap_err();
    assert_eq!(error.kind, AgentLoopHostErrorKind::InvalidInvocation);
    assert!(fixture.gateway.requests().is_empty());
    let bundle = task.build_prompt_bundle(request.clone()).await.unwrap();
    let model_request = LoopModelRequest {
        dispatch_policy: Default::default(),
        messages: bundle.messages,
        surface_version: bundle.surface_version,
        ..LoopModelRequest::default()
    };
    let mut bypass = model_request.clone();
    bypass.resolved_messages = Some(vec![("system".into(), "unapproved override".into())]);
    let error = task.stream_model(bypass).await.unwrap_err();
    assert_eq!(error.kind, AgentLoopHostErrorKind::InvalidInvocation);
    assert!(fixture.gateway.requests().is_empty());

    let other = HostFixture::new("reborn-conv-monty-other", "other conversation").await;
    let foreign = other
        .build_host()
        .await
        .build_prompt_bundle(request.clone())
        .await
        .unwrap();
    assert!(
        task.stream_model(LoopModelRequest {
            dispatch_policy: Default::default(),
            messages: foreign.messages,
            surface_version: foreign.surface_version,
            ..LoopModelRequest::default()
        })
        .await
        .is_err()
    );
    assert!(fixture.gateway.requests().is_empty());

    // Prompt grants are single-use, including rejected model requests. Issue
    // a new host-built bundle after the cross-run request was rejected.
    let bundle = task.build_prompt_bundle(request).await.unwrap();
    let response: brassclaw_turns::run_profile::LoopModelResponse = serde_json::from_value(
        task.dispatch_port(
            "stream_model",
            serde_json::to_value(LoopModelRequest {
                // The Python port cannot choose the host's operation identity.
                work_id: None,
                dispatch_policy: Default::default(),
                messages: bundle.messages,
                surface_version: bundle.surface_version,
                ..LoopModelRequest::default()
            })
            .unwrap(),
        )
        .await
        .unwrap(),
    )
    .unwrap();
    let ParentLoopOutput::CapabilityCalls(calls) = response.output else {
        panic!("Monty must receive structured tool requests");
    };
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].capability_id.as_str(), "demo.echo");
    assert_eq!(calls[0].input_ref.as_str(), "input:opaque-tool-call");
    assert_eq!(fixture.gateway.requests().len(), 1);
    // The empty production capability port denies dispatch. The adapter must
    // neither manufacture a tool success nor bypass its kernel-facing port.
    let outcome = task
        .dispatch_port(
            "invoke_capability",
            serde_json::to_value(CapabilityInvocation {
                surface_version: calls[0].surface_version.clone(),
                capability_id: calls[0].capability_id.clone(),
                input_ref: calls[0].input_ref.clone(),
            })
            .unwrap(),
        )
        .await
        .unwrap_err();
    assert_eq!(outcome.kind, AgentLoopHostErrorKind::InvalidInvocation);
    assert_eq!(
        outcome.safe_summary,
        "no capabilities are available to this loop"
    );
}

#[tokio::test]
async fn monty_task_host_fences_only_the_addressed_attempt_before_provider_or_reply_dispatch() {
    use brassclaw_reborn::monty_task_host::MontyTaskHost;
    use brassclaw_turns::run_profile::{MontyTaskAttempt, MontyTaskHandoff};

    let fixture = HostFixture::new("reborn-conv-monty-fence", "admitted input").await;
    let task = MontyTaskHost::new(
        MontyTaskHandoff::new(
            AgentLoopDriverRunRequest {
                turn_id: fixture.context.turn_id,
                run_id: fixture.context.run_id,
                resolved_run_profile: fixture.context.resolved_run_profile.clone(),
            },
            MontyTaskAttempt {
                run_id: fixture.context.run_id,
                runner_id: fixture.claimed.runner_id,
                lease_token: fixture.claimed.lease_token,
            },
            Arc::new(fixture.build_host().await),
        )
        .unwrap(),
    );
    let fence = task.fence_handle();
    let wrong = MontyTaskAttempt {
        lease_token: TurnLeaseToken::new(),
        ..task.attempt()
    };
    assert_eq!(
        fence
            .fence_and_wait(wrong, std::time::Duration::ZERO)
            .await
            .unwrap_err()
            .kind,
        AgentLoopHostErrorKind::InvalidInvocation
    );
    let prompt = task
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            max_messages: Some(8),
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: None,
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();
    let receipt = fence
        .fence_and_wait(task.attempt(), std::time::Duration::ZERO)
        .await
        .unwrap();
    assert!(receipt.calls_settled());
    assert_eq!(
        task.visible_capabilities().await.unwrap_err().kind,
        AgentLoopHostErrorKind::Cancelled
    );
    let request = LoopModelRequest {
        dispatch_policy: Default::default(),
        messages: prompt.messages,
        ..LoopModelRequest::default()
    };
    assert_eq!(
        task.stream_model(request).await.unwrap_err().kind,
        AgentLoopHostErrorKind::Cancelled
    );
    assert_eq!(
        task.finalize_assistant_message(FinalizeAssistantMessage {
            reply: AssistantReply {
                content: "late reply".into()
            }
        })
        .await
        .unwrap_err()
        .kind,
        AgentLoopHostErrorKind::Cancelled
    );
    assert!(fixture.gateway.requests().is_empty());
    let history = fixture
        .thread_service
        .list_thread_history(ThreadHistoryRequest {
            scope: fixture.thread_scope.clone(),
            thread_id: fixture.thread_id.clone(),
        })
        .await
        .unwrap();
    assert_eq!(history.messages.len(), 1);
}

#[tokio::test]
async fn monty_task_host_tracks_more_than_64_calls_and_retains_every_late_result() {
    use brassclaw_reborn::monty_task_host::{MontyTaskHost, WithheldTaskPortValue};
    use brassclaw_turns::run_profile::{MontyTaskAttempt, MontyTaskHandoff};

    const CALLS: u32 = 65;
    let fixture = HostFixture::new("opaque-many-host-calls", "admitted input").await;
    let barrier = Arc::new(GatewayResponseBarrier {
        entered: tokio::sync::Semaphore::new(0),
        release: tokio::sync::Semaphore::new(0),
    });
    *fixture.gateway.barrier.lock().unwrap() = Some(barrier.clone());
    let task = Arc::new(MontyTaskHost::new(
        MontyTaskHandoff::new(
            AgentLoopDriverRunRequest {
                turn_id: fixture.context.turn_id,
                run_id: fixture.context.run_id,
                resolved_run_profile: fixture.context.resolved_run_profile.clone(),
            },
            MontyTaskAttempt {
                run_id: fixture.context.run_id,
                runner_id: fixture.claimed.runner_id,
                lease_token: fixture.claimed.lease_token,
            },
            Arc::new(fixture.build_host().await),
        )
        .unwrap(),
    ));
    let fence = task.fence_handle();
    let results = tokio::time::timeout(std::time::Duration::from_secs(30), async {
        let mut calls = tokio::task::JoinSet::new();
        for _ in 0..CALLS {
            let prompt = task
                .build_prompt_bundle(LoopPromptBundleRequest {
                    mode: PromptMode::TextOnly,
                    max_messages: None,
                    context_cursor: None,
                    surface_version: None,
                    checkpoint_state_ref: None,
                    inline_messages: Vec::new(),
                    capability_view: None,
                    recipe_hint: None,
                })
                .await
                .unwrap();
            let owner = task.clone();
            calls.spawn(async move {
                owner
                    .stream_model(LoopModelRequest {
                        messages: prompt.messages,
                        surface_version: prompt.surface_version,
                        ..LoopModelRequest::default()
                    })
                    .await
            });
            // Consume each single-use prompt before issuing the next one.
            // Only the already admitted provider waits overlap.
            barrier.entered.acquire().await.unwrap().forget();
        }
        assert_eq!(fixture.gateway.requests().len(), CALLS as usize);
        let receipt = fence
            .fence_and_wait(task.attempt(), std::time::Duration::ZERO)
            .await
            .unwrap();
        assert_eq!(receipt.pending_calls, CALLS as usize);
        assert!(!receipt.calls_settled());
        barrier.release.add_permits(CALLS as usize);
        let mut results = Vec::new();
        while let Some(result) = calls.join_next().await {
            results.push(result.unwrap());
        }
        results
    })
    .await
    .expect("all original host calls must reach the gateway and settle");
    assert_eq!(results.len(), CALLS as usize);
    for result in results {
        assert_eq!(result.unwrap_err().kind, AgentLoopHostErrorKind::Cancelled);
    }
    let retained = task.take_withheld_results();
    assert_eq!(retained.len(), CALLS as usize);
    let mut identities = std::collections::BTreeSet::new();
    for result in retained {
        assert!(identities.insert(result.call_id));
        let WithheldTaskPortValue::ModelResponse(response) = result.value else {
            panic!("retain the actual original model response");
        };
        let ParentLoopOutput::AssistantReply(reply) = response.output else {
            panic!("retain the original structured answer");
        };
        assert_eq!(reply.content, "model says hi");
    }
    assert!(!task.has_withheld_results());
    assert!(
        fence
            .fence_and_wait(task.attempt(), std::time::Duration::ZERO)
            .await
            .unwrap()
            .calls_settled()
    );
    assert_eq!(
        task.visible_capabilities().await.unwrap_err().kind,
        AgentLoopHostErrorKind::Cancelled
    );
}

#[tokio::test]
async fn monty_task_host_rejects_model_and_reply_operations_after_durable_cancellation() {
    use brassclaw_reborn::monty_task_host::MontyTaskHost;
    use brassclaw_turns::run_profile::{MontyTaskAttempt, MontyTaskHandoff};

    let fixture = HostFixture::new("reborn-conv-monty-cancelled", "cancel this input").await;
    fixture.turn_state_store.state.lock().unwrap().status = TurnStatus::CancelRequested;
    let task = MontyTaskHost::new(
        MontyTaskHandoff::new(
            AgentLoopDriverRunRequest {
                turn_id: fixture.context.turn_id,
                run_id: fixture.context.run_id,
                resolved_run_profile: fixture.context.resolved_run_profile.clone(),
            },
            MontyTaskAttempt {
                run_id: fixture.context.run_id,
                runner_id: fixture.claimed.runner_id,
                lease_token: fixture.claimed.lease_token,
            },
            Arc::new(fixture.build_host().await),
        )
        .unwrap(),
    );
    let error = task
        .stream_model(LoopModelRequest::default())
        .await
        .unwrap_err();
    assert_eq!(error.kind, AgentLoopHostErrorKind::Cancelled);
    let error = task
        .finalize_assistant_message(FinalizeAssistantMessage {
            reply: AssistantReply {
                content: "late reply".into(),
            },
        })
        .await
        .unwrap_err();
    assert_eq!(error.kind, AgentLoopHostErrorKind::Cancelled);
    assert!(fixture.gateway.requests().is_empty());
    let history = fixture
        .thread_service
        .list_thread_history(ThreadHistoryRequest {
            scope: fixture.thread_scope.clone(),
            thread_id: fixture.thread_id.clone(),
        })
        .await
        .unwrap();
    assert!(
        history
            .messages
            .iter()
            .all(|message| message.kind != MessageKind::Assistant)
    );
}

#[tokio::test]
async fn text_only_host_factory_sanitizes_gateway_error_summaries() {
    let fixture = HostFixture::new(
        "thread-host-model-error-redaction",
        "RAW_PROMPT_TEXT_SENTINEL user text",
    )
    .await;
    fixture
        .gateway
        .set_response(Err(HostManagedModelError::safe(
            HostManagedModelErrorKind::PolicyDenied,
            "RAW_PROVIDER_SECRET invalid api key sk-provider-secret /host/path tool_input",
        )));
    let host = fixture.build_host().await;
    let prompt_bundle = host
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: None,
            max_messages: Some(8),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();

    let error = host
        .stream_model(LoopModelRequest {
            work_id: Some(brassclaw_turns::run_profile::ModelWorkId::new()),
            dispatch_policy: Default::default(),
            messages: prompt_bundle.messages,
            surface_version: None,
            model_preference: None,
            capability_view: None,
            resolved_messages: None,
        })
        .await
        .unwrap_err();

    assert_eq!(error.kind, AgentLoopHostErrorKind::PolicyDenied);
    assert_eq!(error.safe_summary, "model profile is not permitted");
    let wire = format!(
        "{}{:?}{}",
        serde_json::to_string(&error).unwrap(),
        error,
        serde_json::to_string(&fixture.milestones()).unwrap()
    );
    for forbidden in [
        "RAW_PROVIDER_SECRET",
        "RAW_PROMPT_TEXT_SENTINEL",
        "invalid api key",
        "sk-provider-secret",
        "/host/path",
        "tool_input",
    ] {
        assert!(!wire.contains(forbidden), "model error leaked {forbidden}");
    }
}

#[tokio::test]
async fn text_only_host_factory_invokes_model_budget_accountant() {
    let fixture = HostFixture::new("thread-host-model-accounting", "hello accounting").await;
    let accountant = Arc::new(RecordingBudgetAccountant::default());
    let factory = fixture
        .factory()
        .with_model_budget_accountant(accountant.clone());
    let host = factory
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap();
    let prompt_bundle = host
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: None,
            max_messages: Some(8),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();

    host.stream_model(LoopModelRequest {
        work_id: Some(brassclaw_turns::run_profile::ModelWorkId::new()),
        dispatch_policy: Default::default(),
        messages: prompt_bundle.messages,
        surface_version: None,
        model_preference: None,
        capability_view: None,
        resolved_messages: None,
    })
    .await
    .unwrap();

    assert!(accountant.was_pre_called());
    assert!(accountant.was_post_called());
    assert!(!accountant.post_saw_failure());
    assert_eq!(fixture.gateway.requests().len(), 1);
}

#[tokio::test]
async fn compaction_system_inference_budget_denial_skips_model_gateway_dispatch() {
    let fixture = HostFixture::new("thread-host-compaction-accounting", "hello compaction").await;
    let accountant = Arc::new(RejectingSystemInferenceBudgetAccountant::default());
    let factory = fixture
        .factory()
        .with_model_budget_accountant(accountant.clone());
    let host = factory
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap();

    let error = host
        .compact_loop_context(LoopCompactionRequest {
            task_id: SystemInferenceTaskId::new(),
            thread_id: fixture.thread_id.clone(),
            last_compacted_through_seq: None,
            drop_through_seq: 1,
            preserve_tail_tokens: 8_000,
            mode: LoopCompactionMode::Fresh,
            deadline_ms: 1_000,
        })
        .await
        .expect_err("budget denial should reject compaction inference");

    assert!(matches!(error, LoopCompactionError::InferenceFailed { .. }));
    assert!(accountant.was_pre_called());
    assert!(
        fixture.gateway.requests().is_empty(),
        "system inference budget denial must happen before provider dispatch"
    );
}

#[tokio::test]
async fn compact_loop_context_dispatches_system_inference_and_persists_summary() {
    let fixture = HostFixture::new(
        "thread-host-compaction-success",
        "visible text for compaction",
    )
    .await;
    fixture
        .gateway
        .set_response(Ok(HostManagedModelResponse::assistant_reply(
            "<compact & keep>",
        )));
    let host = fixture.build_host().await;

    let response = host
        .compact_loop_context(LoopCompactionRequest {
            task_id: SystemInferenceTaskId::new(),
            thread_id: fixture.thread_id.clone(),
            last_compacted_through_seq: None,
            drop_through_seq: 1,
            preserve_tail_tokens: 8_000,
            mode: LoopCompactionMode::Fresh,
            deadline_ms: 1_000,
        })
        .await
        .expect("host compaction should succeed through the gateway-backed inference path");

    let requests = fixture.gateway.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].messages.len(), 2);
    assert_eq!(
        requests[0].messages[0].role,
        HostManagedModelMessageRole::System
    );
    assert_eq!(
        requests[0].messages[1].role,
        HostManagedModelMessageRole::User
    );
    assert!(requests[0].surface_version.is_none());
    assert!(
        requests[0].messages[1]
            .content
            .contains("visible text for compaction")
    );

    let history = fixture
        .thread_service
        .list_thread_history(ThreadHistoryRequest {
            scope: fixture.thread_scope.clone(),
            thread_id: fixture.thread_id.clone(),
        })
        .await
        .unwrap();
    let summary = history
        .summary_artifacts
        .first()
        .expect("host compaction should persist a summary artifact");
    let LoopCompactionOutcome::Compacted(response) = response else {
        panic!("host compaction should produce a persisted summary artifact");
    };
    assert_eq!(
        response.summary_artifact_id.as_str(),
        summary.summary_id.to_string()
    );
    assert!(
        summary
            .content
            .starts_with("This message is a generated session summary.")
    );
    assert!(
        summary
            .content
            .contains("<summary>&lt;compact &amp; keep&gt;</summary>")
    );
    assert_eq!(
        summary.model_context_policy,
        Some(SummaryModelContextPolicy::ReplaceRangeWhenSelected)
    );
}

#[tokio::test]
async fn progress_port_routes_loop_progress_milestones() {
    let fixture = HostFixture::new("thread-progress-route", "hello progress").await;
    let host = fixture.build_host().await;
    let host_dyn: &(dyn AgentLoopDriverHost + Send + Sync) = &host;

    host_dyn
        .emit_loop_progress(LoopProgressEvent::IterationStarted { iteration: 2 })
        .await
        .unwrap();
    host_dyn
        .emit_loop_progress(LoopProgressEvent::CapabilityBatchStarted {
            iteration: 2,
            call_count: 3,
            policy: BatchPolicyKind::Parallel,
        })
        .await
        .unwrap();
    host_dyn
        .emit_loop_progress(LoopProgressEvent::CapabilityBatchCompleted {
            iteration: 2,
            result_count: 1,
            denied_count: 1,
            gated_count: 1,
            failed_count: 0,
        })
        .await
        .unwrap();
    host_dyn
        .emit_loop_progress(LoopProgressEvent::GateBlocked {
            iteration: 2,
            gate_kind: LoopGateKind::Approval,
        })
        .await
        .unwrap();

    let milestones = fixture.milestones();
    assert!(matches!(
        milestones[0].kind,
        LoopHostMilestoneKind::IterationStarted { iteration: 2 }
    ));
    assert!(matches!(
        milestones[1].kind,
        LoopHostMilestoneKind::CapabilityBatchStarted {
            iteration: 2,
            call_count: 3,
            policy: BatchPolicyKind::Parallel,
        }
    ));
    assert!(matches!(
        milestones[2].kind,
        LoopHostMilestoneKind::CapabilityBatchCompleted {
            iteration: 2,
            result_count: 1,
            denied_count: 1,
            gated_count: 1,
            failed_count: 0,
        }
    ));
    assert!(matches!(
        milestones[3].kind,
        LoopHostMilestoneKind::GateBlocked {
            iteration: 2,
            gate_kind: LoopGateKind::Approval,
        }
    ));
    assert!(milestones.iter().all(|milestone| {
        milestone.scope == fixture.context.scope
            && milestone.turn_id == fixture.context.turn_id
            && milestone.run_id == fixture.context.run_id
    }));
}

#[tokio::test]
async fn progress_port_routes_compaction_progress_milestones() {
    let fixture = HostFixture::new("thread-progress-compaction", "hello progress").await;
    let host = fixture.build_host().await;
    let host_dyn: &(dyn AgentLoopDriverHost + Send + Sync) = &host;
    let started_task = SystemInferenceTaskId::new();
    let completed_task = SystemInferenceTaskId::new();
    let failed_task = SystemInferenceTaskId::new();

    host_dyn
        .emit_loop_progress(LoopProgressEvent::CompactionStarted {
            task_id: started_task,
            initiator: CompactionInitiator::Auto,
        })
        .await
        .unwrap();
    host_dyn
        .emit_loop_progress(LoopProgressEvent::CompactionCompleted {
            task_id: completed_task,
            compression_ratio_ppm: 250_000,
        })
        .await
        .unwrap();
    host_dyn
        .emit_loop_progress(LoopProgressEvent::CompactionFailed {
            task_id: failed_task,
            reason_kind: LoopSafeSummary::new("security rejected").unwrap(),
        })
        .await
        .unwrap();

    let milestones = fixture.milestones();
    assert!(matches!(
        milestones[0].kind,
        LoopHostMilestoneKind::CompactionStarted {
            task_id,
            initiator: CompactionInitiator::Auto,
        } if task_id == started_task
    ));
    assert!(matches!(
        milestones[1].kind,
        LoopHostMilestoneKind::CompactionCompleted {
            task_id,
            compression_ratio_ppm: 250_000,
        } if task_id == completed_task
    ));
    assert!(matches!(
        &milestones[2].kind,
        LoopHostMilestoneKind::CompactionFailed {
            task_id,
            reason_kind,
        } if *task_id == failed_task && reason_kind.as_str() == "security rejected"
    ));
    assert!(milestones.iter().all(|milestone| {
        milestone.scope == fixture.context.scope
            && milestone.turn_id == fixture.context.turn_id
            && milestone.run_id == fixture.context.run_id
    }));
}

#[tokio::test]
async fn progress_port_checkpoint_written_does_not_double_emit() {
    let fixture = HostFixture::new("thread-progress-checkpoint", "hello progress").await;
    let host = fixture.build_host().await;
    let host_dyn: &(dyn AgentLoopDriverHost + Send + Sync) = &host;

    host_dyn
        .emit_loop_progress(LoopProgressEvent::CheckpointWritten {
            iteration: 0,
            kind: LoopCheckpointKind::BeforeModel,
        })
        .await
        .unwrap();

    assert!(fixture.milestones().is_empty());
}

#[tokio::test]
async fn progress_port_prompt_bundle_built_does_not_double_emit() {
    let fixture = HostFixture::new("thread-progress-prompt", "hello progress").await;
    let host = fixture.build_host().await;
    let host_dyn: &(dyn AgentLoopDriverHost + Send + Sync) = &host;

    let prompt_bundle = host_dyn
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: None,
            max_messages: Some(8),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();
    host_dyn
        .emit_loop_progress(LoopProgressEvent::PromptBundleBuilt {
            iteration: 0,
            bundle_ref: prompt_bundle.bundle_ref,
            mode: PromptMode::TextOnly,
            surface_version: prompt_bundle.surface_version,
            message_count: prompt_bundle.messages.len() as u32,
            identity_message_count: prompt_bundle.identity_message_count,
            instruction_snippet_count: prompt_bundle.instruction_snippet_count,
        })
        .await
        .unwrap();

    assert_eq!(fixture.milestone_names(), vec!["prompt_bundle_built"]);
}

#[tokio::test]
async fn progress_event_serde_roundtrip_all_variants() {
    let fixture = HostFixture::new("thread-progress-serde", "hello progress").await;
    let context = fixture.context.clone();
    let bundle_ref = brassclaw_turns::run_profile::LoopPromptBundleRef::for_run(&context, "bundle")
        .expect("bundle ref");
    let surface_version = CapabilitySurfaceVersion::new("surface:v1").expect("surface version");
    let task_id = SystemInferenceTaskId::new();

    let events = vec![
        LoopProgressEvent::driver_note(LoopDriverNoteKind::Planning, "safe note").unwrap(),
        LoopProgressEvent::IterationStarted { iteration: 1 },
        LoopProgressEvent::PromptBundleBuilt {
            iteration: 1,
            bundle_ref,
            mode: PromptMode::TextOnly,
            surface_version: Some(surface_version),
            message_count: 4,
            identity_message_count: 1,
            instruction_snippet_count: 2,
        },
        LoopProgressEvent::CapabilityBatchStarted {
            iteration: 1,
            call_count: 2,
            policy: BatchPolicyKind::Sequential,
        },
        LoopProgressEvent::CapabilityBatchCompleted {
            iteration: 1,
            result_count: 1,
            denied_count: 0,
            gated_count: 1,
            failed_count: 0,
        },
        LoopProgressEvent::GateBlocked {
            iteration: 1,
            gate_kind: LoopGateKind::ResourceWait,
        },
        LoopProgressEvent::CheckpointWritten {
            iteration: 1,
            kind: LoopCheckpointKind::Final,
        },
        LoopProgressEvent::CompactionStarted {
            task_id,
            initiator: CompactionInitiator::Auto,
        },
        LoopProgressEvent::CompactionCompleted {
            task_id,
            compression_ratio_ppm: 250_000,
        },
        LoopProgressEvent::CompactionFailed {
            task_id,
            reason_kind: LoopSafeSummary::new("inference failed").unwrap(),
        },
        LoopProgressEvent::CompactionLeakDetected {
            task_id,
            reason_kind: LoopSafeSummary::new("leak detected").unwrap(),
        },
        LoopProgressEvent::GoalRefreshStarted { task_id },
        LoopProgressEvent::GoalRefreshCompleted { task_id },
        LoopProgressEvent::GoalRefreshFailed {
            task_id,
            reason_kind: LoopSafeSummary::new("goal failed").unwrap(),
        },
        LoopProgressEvent::GoalRefreshLeakDetected {
            task_id,
            reason_kind: LoopSafeSummary::new("goal leak detected").unwrap(),
        },
    ];

    for event in events {
        let value = serde_json::to_value(&event).expect("serialize");
        let restored: LoopProgressEvent = serde_json::from_value(value).expect("deserialize");
        assert_eq!(restored, event);
    }
}

#[tokio::test]
async fn text_only_model_reply_driver_runs_prompt_model_transcript_path() {
    let mut fixture = HostFixture::new(
        "thread-driver-happy",
        "RAW_PROMPT_TEXT_SENTINEL sk-prompt-secret /host/path tool_input",
    )
    .await;
    let driver = TextOnlyModelReplyDriver::default();
    assign_driver_to_fixture(&mut fixture, driver.descriptor());
    let host = fixture.build_host().await;

    let exit = driver
        .run(driver_request(&fixture.context), &host)
        .await
        .unwrap();

    let LoopExit::Completed(completed) = exit else {
        panic!("expected completed final reply exit");
    };
    assert_eq!(completed.completion_kind, LoopCompletionKind::FinalReply);
    assert_eq!(completed.result_refs, Vec::new());
    assert_eq!(completed.reply_message_refs.len(), 1);
    let reply_ref = completed.reply_message_refs[0].clone();

    let history = fixture
        .thread_service
        .list_thread_history(ThreadHistoryRequest {
            scope: fixture.thread_scope.clone(),
            thread_id: fixture.thread_id.clone(),
        })
        .await
        .unwrap();
    let assistant = history
        .messages
        .iter()
        .find(|message| message.kind == MessageKind::Assistant)
        .expect("driver must persist assistant reply through transcript port");
    assert_eq!(assistant.status, MessageStatus::Finalized);
    assert_eq!(assistant.content.as_deref(), Some("model says hi"));
    assert_eq!(reply_ref.as_str(), format!("msg:{}", assistant.message_id));

    let requests = fixture.gateway.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].messages.len(), 2);
    assert!(requests[0].messages.iter().any(|message| {
        message.content == "RAW_PROMPT_TEXT_SENTINEL sk-prompt-secret /host/path tool_input"
    }));
    assert_eq!(
        fixture.milestone_names(),
        vec![
            "prompt_bundle_built",
            "model_started",
            "model_completed",
            "assistant_reply_finalized",
        ]
    );
    assert_public_milestones_hide_raw_payloads(&fixture.milestones());
    assert_driver_public_outputs_hide_raw_payloads(&completed);
}

#[tokio::test]
async fn text_only_model_reply_driver_redacts_credential_marker_reply_text() {
    let mut fixture = HostFixture::new("thread-driver-marker-reply", "hello config").await;
    fixture.gateway.set_response(Ok(HostManagedModelResponse {
        safe_text_deltas: vec!["Use OPENAI_API_KEY in the environment".to_string()],
        safe_reasoning_deltas: Vec::new(),
        output: ParentLoopOutput::AssistantReply(AssistantReply {
            content: "Use OPENAI_API_KEY in the environment".to_string(),
        }),
        usage: None,
    }));
    let driver = TextOnlyModelReplyDriver::default();
    assign_driver_to_fixture(&mut fixture, driver.descriptor());
    let host = fixture.build_host().await;

    driver
        .run(driver_request(&fixture.context), &host)
        .await
        .unwrap();

    let history = fixture
        .thread_service
        .list_thread_history(ThreadHistoryRequest {
            scope: fixture.thread_scope.clone(),
            thread_id: fixture.thread_id.clone(),
        })
        .await
        .unwrap();
    let assistant = history
        .messages
        .iter()
        .find(|message| message.kind == MessageKind::Assistant)
        .expect("driver must persist assistant reply through transcript port");
    assert_eq!(assistant.status, MessageStatus::Finalized);
    assert_eq!(
        assistant.content.as_deref(),
        Some("Use [redacted] in the environment")
    );
}

#[tokio::test]
async fn text_only_model_reply_driver_sanitizes_model_failures_and_skips_transcript_write() {
    let mut fixture = HostFixture::new(
        "thread-driver-model-error",
        "RAW_PROMPT_TEXT_SENTINEL sk-prompt-secret /host/path tool_input",
    )
    .await;
    fixture.gateway.fail_with_model_error(
        HostManagedModelErrorKind::PolicyDenied,
        "RAW_PROVIDER_ERROR invalid api key sk-provider-secret /host/path tool_input",
    );
    let driver = TextOnlyModelReplyDriver::default();
    assign_driver_to_fixture(&mut fixture, driver.descriptor());
    let host = fixture.build_host().await;

    let error = driver
        .run(driver_request(&fixture.context), &host)
        .await
        .unwrap_err();

    assert!(matches!(
        error,
        AgentLoopDriverError::Failed { ref reason_kind } if reason_kind == "model_error"
    ));
    assert_driver_error_hides_raw_payloads(&error);
    assert_no_assistant_message(&fixture).await;
    assert_eq!(
        fixture.milestone_names(),
        vec!["prompt_bundle_built", "model_started", "model_failed"]
    );
    assert_public_milestones_hide_raw_payloads(&fixture.milestones());
}

#[tokio::test]
async fn text_only_model_reply_driver_rejects_capability_calls_without_dispatching_tools() {
    let mut fixture = HostFixture::new("thread-driver-capability-call", "hello needs tool").await;
    fixture.gateway.respond_with_capability_calls();
    let driver = TextOnlyModelReplyDriver::default();
    assign_driver_to_fixture(&mut fixture, driver.descriptor());
    let host = fixture.build_host().await;

    let error = driver
        .run(driver_request(&fixture.context), &host)
        .await
        .unwrap_err();

    assert!(matches!(
        error,
        AgentLoopDriverError::Failed { ref reason_kind } if reason_kind == "invalid_model_output"
    ));
    assert_driver_error_hides_raw_payloads(&error);
    assert_no_assistant_message(&fixture).await;
    assert_eq!(
        fixture.milestone_names(),
        vec!["prompt_bundle_built", "model_started", "model_completed"]
    );
}

#[tokio::test]
async fn text_only_model_reply_driver_rejects_profiles_not_assigned_to_driver() {
    let fixture = HostFixture::new("thread-driver-profile-mismatch", "hello mismatch").await;
    let host = fixture.build_host().await;
    let driver = TextOnlyModelReplyDriver::default();

    let error = driver
        .run(driver_request(&fixture.context), &host)
        .await
        .unwrap_err();

    assert!(matches!(error, AgentLoopDriverError::InvalidRequest { .. }));
    assert!(fixture.gateway.requests().is_empty());
    assert!(fixture.milestones().is_empty());
    assert_driver_error_hides_raw_payloads(&error);
}

#[tokio::test]
async fn text_only_host_factory_includes_safety_context_in_prompt_bundle() {
    let fixture = HostFixture::new("thread-host-safety-context", "hello safety").await;
    let factory = RebornLoopDriverHostFactory::new(
        Arc::clone(&fixture.thread_service),
        fixture.thread_scope.clone(),
        Arc::clone(&fixture.gateway),
        fixture.checkpoint_state_store.clone(),
        fixture.turn_state_store.clone(),
        fixture.loop_checkpoint_store.clone(),
        fixture.milestone_sink.clone(),
        TextOnlyLoopHostConfig {
            max_messages: 8,
            require_model_route_snapshot: false,
        },
        InstructionSafetyContext::new("safety:prompt-write", "prompt write safety enforced")
            .unwrap(),
    );
    let host = factory
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap();
    let host_dyn: &(dyn AgentLoopDriverHost + Send + Sync) = &host;

    let prompt_bundle = host_dyn
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: None,
            max_messages: Some(8),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();
    host_dyn
        .stream_model(LoopModelRequest {
            work_id: Some(brassclaw_turns::run_profile::ModelWorkId::new()),
            dispatch_policy: Default::default(),
            messages: prompt_bundle.messages,
            surface_version: None,
            model_preference: None,
            capability_view: None,
            resolved_messages: None,
        })
        .await
        .unwrap();

    let requests = fixture.gateway.requests();
    assert_eq!(requests.len(), 1);
    assert!(
        requests[0]
            .messages
            .iter()
            .any(|message| message.content == "prompt write safety enforced")
    );
    assert!(
        requests[0]
            .messages
            .iter()
            .all(|message| !message.content.contains("No instruction safety scanner"))
    );
}

#[tokio::test]
async fn text_only_host_factory_uses_explicit_local_noop_safety_context() {
    let fixture = HostFixture::new("thread-host-default-safety-context", "hello safety").await;
    let host = fixture
        .factory()
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap();
    let host_dyn: &(dyn AgentLoopDriverHost + Send + Sync) = &host;

    let prompt_bundle = host_dyn
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: None,
            max_messages: Some(8),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();
    host_dyn
        .stream_model(LoopModelRequest {
            work_id: Some(brassclaw_turns::run_profile::ModelWorkId::new()),
            dispatch_policy: Default::default(),
            messages: prompt_bundle.messages,
            surface_version: None,
            model_preference: None,
            capability_view: None,
            resolved_messages: None,
        })
        .await
        .unwrap();

    let requests = fixture.gateway.requests();
    assert_eq!(requests.len(), 1);
    assert!(
        requests[0]
            .messages
            .iter()
            .any(|message| message.content.contains("No instruction safety scanner"))
    );
}

#[tokio::test]
async fn turn_runner_worker_completes_queued_run_after_turn_store_reopen() {
    let fixture = HostFixture::new_unsubmitted(
        "thread-runner-restart-e2e",
        "hello after turn store restart",
    )
    .await;
    let original_turn_store = InMemoryTurnStateStore::default();
    let resolver = InMemoryRunProfileResolver::default();
    let resolved = resolver
        .resolve_run_profile(RunProfileResolutionRequest::interactive_default())
        .await
        .unwrap();
    let descriptor = resolved.loop_driver.clone();
    let run_id = queue_fixture_turn(
        &fixture,
        &original_turn_store,
        &resolver,
        "idem-runner-restart-e2e",
    )
    .await;
    let snapshot = original_turn_store.persistence_snapshot();
    drop(original_turn_store);

    let reopened_turn_store = Arc::new(
        InMemoryTurnStateStore::from_persistence_snapshot(
            snapshot,
            InMemoryTurnStateStoreLimits::default(),
        )
        .unwrap(),
    );
    let monty = WrappingMontyDriver::new(Arc::new(TextOnlyFinalReplyDriver { descriptor }));

    let (_wake_sender, wake_receiver) = TurnRunnerWakeReceiver::new();
    let worker = TurnRunnerWorker::new(
        TurnRunnerWorkerConfig {
            heartbeat_interval: std::time::Duration::from_millis(20),
            poll_interval: std::time::Duration::from_millis(10),
            scope_filter: Some(fixture.context.scope.clone()),
            max_driver_wall_time: None,
        },
        reopened_turn_store.clone(),
        loop_exit_applier_for_fixture(&fixture, reopened_turn_store.clone()),
        Arc::new(fixture.factory_with_loop_checkpoint_store(reopened_turn_store.clone())),
        wake_receiver,
    )
    .with_monty_driver(monty);

    let cancel = tokio_util::sync::CancellationToken::new();
    let cancel_clone = cancel.clone();
    let handle = tokio::spawn(async move { worker.run(cancel_clone).await });

    let completed_state = wait_for_run_status(
        reopened_turn_store.as_ref(),
        &fixture.context.scope,
        run_id,
        TurnStatus::Completed,
        "reopened turn store worker should complete queued run",
    )
    .await;
    cancel.cancel();
    handle.await.unwrap();

    assert_eq!(completed_state.run_id, run_id);
    assert!(completed_state.failure.is_none());
    let requests = fixture.gateway.requests();
    assert_eq!(
        requests.len(),
        1,
        "restart path must not duplicate model calls"
    );
    assert_eq!(requests[0].run_id, run_id);
    assert!(
        requests[0]
            .messages
            .iter()
            .any(|message| message.content == "hello after turn store restart"),
        "restart prompt should include original user content: {:?}",
        requests[0].messages
    );
    let expected_run_id = run_id.to_string();
    let history = fixture
        .thread_service
        .list_thread_history(ThreadHistoryRequest {
            scope: fixture.thread_scope.clone(),
            thread_id: fixture.thread_id.clone(),
        })
        .await
        .unwrap();
    assert!(history.messages.iter().any(|message| {
        message.kind == MessageKind::Assistant
            && message.status == MessageStatus::Finalized
            && message.content.as_deref() == Some("model says hi")
            && message.turn_run_id.as_deref() == Some(expected_run_id.as_str())
    }));
}

#[tokio::test]
async fn turn_runner_worker_drives_full_text_only_model_transcript_completion_after_missed_wake() {
    let fixture = HostFixture::new_unsubmitted("thread-runner-e2e", "hello full runner").await;
    let turn_store = Arc::new(InMemoryTurnStateStore::default());
    let resolver = InMemoryRunProfileResolver::default();
    let resolved = resolver
        .resolve_run_profile(RunProfileResolutionRequest::interactive_default())
        .await
        .unwrap();
    let descriptor = resolved.loop_driver.clone();

    let run_id =
        queue_fixture_turn(&fixture, turn_store.as_ref(), &resolver, "idem-runner-e2e").await;

    let monty = WrappingMontyDriver::new(Arc::new(TextOnlyFinalReplyDriver { descriptor }));

    let (_wake_sender, wake_receiver) = TurnRunnerWakeReceiver::new();
    let worker = TurnRunnerWorker::new(
        TurnRunnerWorkerConfig {
            heartbeat_interval: std::time::Duration::from_millis(20),
            poll_interval: std::time::Duration::from_millis(10),
            scope_filter: Some(fixture.context.scope.clone()),
            max_driver_wall_time: None,
        },
        turn_store.clone(),
        loop_exit_applier_for_fixture(&fixture, turn_store.clone()),
        Arc::new(fixture.factory_with_loop_checkpoint_store(turn_store.clone())),
        wake_receiver,
    )
    .with_monty_driver(monty);

    let cancel = tokio_util::sync::CancellationToken::new();
    let cancel_clone = cancel.clone();
    let handle = tokio::spawn(async move { worker.run(cancel_clone).await });

    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let state = turn_store
            .get_run_state(GetRunStateRequest {
                scope: fixture.context.scope.clone(),
                run_id,
            })
            .await
            .unwrap();
        if state.status == TurnStatus::Completed {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "worker should complete queued run via fallback polling after missed wake"
        );
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    cancel.cancel();
    handle.await.unwrap();

    let final_state = turn_store
        .get_run_state(GetRunStateRequest {
            scope: fixture.context.scope.clone(),
            run_id,
        })
        .await
        .unwrap();
    assert_eq!(final_state.status, TurnStatus::Completed);

    let history = fixture
        .thread_service
        .list_thread_history(ThreadHistoryRequest {
            scope: fixture.thread_scope.clone(),
            thread_id: fixture.thread_id.clone(),
        })
        .await
        .unwrap();
    assert!(history.messages.iter().any(|message| {
        message.kind == MessageKind::Assistant
            && message.status == MessageStatus::Finalized
            && message.content.as_deref() == Some("model says hi")
    }));
    assert_eq!(fixture.gateway.requests().len(), 1);
    assert!(
        fixture.gateway.requests()[0]
            .messages
            .iter()
            .any(|message| message.content == "hello full runner"),
        "runner prompt should include original user content: {:?}",
        fixture.gateway.requests()[0].messages
    );
    assert_eq!(
        fixture.milestone_names(),
        vec![
            "prompt_bundle_built",
            "model_started",
            "model_completed",
            "assistant_reply_finalized",
        ]
    );
}
#[tokio::test]
async fn turn_runner_rejects_driver_fabricated_approval_block_without_durable_gate_evidence() {
    let fixture = HostFixture::new_unsubmitted(
        "thread-runner-approval-fail-closed-e2e",
        "hello approval fail closed",
    )
    .await;
    let turn_store = Arc::new(InMemoryTurnStateStore::default());
    let resolver = InMemoryRunProfileResolver::default();
    let resolved = resolver
        .resolve_run_profile(RunProfileResolutionRequest::interactive_default())
        .await
        .unwrap();
    let descriptor = resolved.loop_driver.clone();
    let run_id = queue_fixture_turn(
        &fixture,
        turn_store.as_ref(),
        &resolver,
        "idem-approval-fail-closed",
    )
    .await;

    let monty =
        WrappingMontyDriver::new(Arc::new(ApprovalBlockThenFinalReplyDriver { descriptor }));

    let (_wake_sender, wake_receiver) = TurnRunnerWakeReceiver::new();
    let worker = TurnRunnerWorker::new(
        TurnRunnerWorkerConfig {
            heartbeat_interval: std::time::Duration::from_millis(20),
            poll_interval: std::time::Duration::from_millis(10),
            scope_filter: Some(fixture.context.scope.clone()),
            max_driver_wall_time: None,
        },
        turn_store.clone(),
        loop_exit_applier_for_fixture(&fixture, turn_store.clone()),
        Arc::new(fixture.factory_with_loop_checkpoint_store(turn_store.clone())),
        wake_receiver,
    )
    .with_monty_driver(monty);

    let cancel = tokio_util::sync::CancellationToken::new();
    let cancel_clone = cancel.clone();
    let handle = tokio::spawn(async move { worker.run(cancel_clone).await });

    let failed_state = wait_for_run_status(
        turn_store.as_ref(),
        &fixture.context.scope,
        run_id,
        TurnStatus::Failed,
        "production-like evidence must reject fabricated approval block",
    )
    .await;
    cancel.cancel();
    handle.await.unwrap();

    assert_eq!(failed_state.run_id, run_id);
    assert_eq!(failed_state.gate_ref, None);
    assert_eq!(
        failed_state.failure.expect("failure").category(),
        "driver_protocol_violation"
    );
    assert!(fixture.gateway.requests().is_empty());
    let history = fixture
        .thread_service
        .list_thread_history(ThreadHistoryRequest {
            scope: fixture.thread_scope.clone(),
            thread_id: fixture.thread_id.clone(),
        })
        .await
        .unwrap();
    assert!(
        !history
            .messages
            .iter()
            .any(|message| message.kind == MessageKind::Assistant),
        "fail-closed blocked evidence path must not finalize assistant replies"
    );
}

#[tokio::test]
async fn turn_runner_blocks_on_approval_then_coordinator_resume_completes_same_run() {
    let fixture =
        HostFixture::new_unsubmitted("thread-runner-approval-resume-e2e", "hello approval resume")
            .await;
    let turn_store = Arc::new(InMemoryTurnStateStore::default());
    let resolver = InMemoryRunProfileResolver::default();
    let resolved = resolver
        .resolve_run_profile(RunProfileResolutionRequest::interactive_default())
        .await
        .unwrap();
    let descriptor = resolved.loop_driver.clone();
    let run_id = queue_fixture_turn(
        &fixture,
        turn_store.as_ref(),
        &resolver,
        "idem-approval-resume",
    )
    .await;

    let monty =
        WrappingMontyDriver::new(Arc::new(ApprovalBlockThenFinalReplyDriver { descriptor }));

    let (_wake_sender, wake_receiver) = TurnRunnerWakeReceiver::new();
    let worker = TurnRunnerWorker::new(
        TurnRunnerWorkerConfig {
            heartbeat_interval: std::time::Duration::from_millis(20),
            poll_interval: std::time::Duration::from_millis(10),
            scope_filter: Some(fixture.context.scope.clone()),
            max_driver_wall_time: None,
        },
        turn_store.clone(),
        Arc::new(LoopExitApplier::new(
            turn_store.clone(),
            Arc::new(AlwaysVerifiedLoopExitEvidence),
        )),
        Arc::new(fixture.factory_with_loop_checkpoint_store(turn_store.clone())),
        wake_receiver,
    )
    .with_monty_driver(monty);

    let cancel = tokio_util::sync::CancellationToken::new();
    let cancel_clone = cancel.clone();
    let handle = tokio::spawn(async move { worker.run(cancel_clone).await });

    let blocked_state = wait_for_run_status(
        turn_store.as_ref(),
        &fixture.context.scope,
        run_id,
        TurnStatus::BlockedApproval,
        "runner should block run on approval gate",
    )
    .await;
    let checkpoint_id = blocked_state
        .checkpoint_id
        .expect("blocked run must retain checkpoint for resume");
    let gate_ref = blocked_state
        .gate_ref
        .clone()
        .expect("blocked run must retain approval gate ref");

    let coordinator = DefaultTurnCoordinator::new(turn_store.clone());
    let resume = coordinator
        .resume_turn(ResumeTurnRequest {
            scope: fixture.context.scope.clone(),
            actor: TurnActor::new(UserId::new("user-text-host").unwrap()),
            run_id,
            gate_resolution_ref: gate_ref.clone(),
            precondition: brassclaw_turns::ResumeTurnPrecondition::AnyBlockedGate,
            source_binding_ref: SourceBindingRef::new("source-web-resumed").unwrap(),
            reply_target_binding_ref: ReplyTargetBindingRef::new("reply-web-resumed").unwrap(),
            idempotency_key: IdempotencyKey::new("resume-approval-once").unwrap(),
        })
        .await
        .unwrap();
    assert_eq!(resume.run_id, run_id);
    assert_eq!(resume.status, TurnStatus::Queued);
    assert_eq!(
        turn_store
            .events()
            .last()
            .expect("resume should emit lifecycle event")
            .kind,
        brassclaw_turns::TurnEventKind::Resumed,
        "coordinator resume must resolve the matching gate before the run can be queued"
    );

    let completed_state = wait_for_run_status(
        turn_store.as_ref(),
        &fixture.context.scope,
        run_id,
        TurnStatus::Completed,
        "resumed approval-blocked run should complete through driver resume",
    )
    .await;
    cancel.cancel();
    handle.await.unwrap();

    assert_eq!(completed_state.run_id, run_id);
    assert_eq!(completed_state.checkpoint_id, Some(checkpoint_id));
    assert_eq!(completed_state.gate_ref, None);
    let expected_run_id = run_id.to_string();
    let history = fixture
        .thread_service
        .list_thread_history(ThreadHistoryRequest {
            scope: fixture.thread_scope.clone(),
            thread_id: fixture.thread_id.clone(),
        })
        .await
        .unwrap();
    assert!(history.messages.iter().any(|message| {
        message.kind == MessageKind::Assistant
            && message.status == MessageStatus::Finalized
            && message.content.as_deref() == Some("model says hi")
            && message.turn_run_id.as_deref() == Some(expected_run_id.as_str())
    }));
    assert_eq!(fixture.gateway.requests().len(), 1);
    assert!(
        fixture.gateway.requests()[0]
            .messages
            .iter()
            .any(|message| message.content == "hello approval resume"),
        "approval resume prompt should include original user content: {:?}",
        fixture.gateway.requests()[0].messages
    );
    let milestone_names = fixture.milestone_names();
    assert!(milestone_names.contains(&"prompt_bundle_built"));
    assert!(milestone_names.contains(&"assistant_reply_finalized"));
}

#[tokio::test]
async fn text_only_host_e2e_keeps_persisted_model_route_through_full_flow() {
    let fixture = HostFixture::new("thread-host-route-e2e", "hello routed e2e").await;
    let persisted_route = LoopModelRouteSnapshot::new(
        "openrouter",
        "anthropic/claude-sonnet-4",
        "config:v1",
        "auth:v1",
    );
    let stale_current_route = ModelRoute::new("nearai", "qwen3-coder").unwrap();
    let resolver = Arc::new(
        StaticModelRouteResolver::new(ModelRoutePolicy::new(
            ModelSelectionMode::DeveloperAnyConfigured,
        ))
        .with_route(ModelSlot::Default, stale_current_route),
    );
    let mut claimed = fixture.claimed.clone();
    claimed.state.resolved_model_route = Some(persisted_route.clone());
    let context = fixture
        .context
        .clone()
        .with_resolved_model_route(persisted_route.clone());
    let host = fixture
        .factory()
        .with_model_route_resolver(resolver)
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: claimed,
            loop_run_context: context,
        })
        .await
        .unwrap();
    let host_dyn: &(dyn AgentLoopDriverHost + Send + Sync) = &host;

    let prompt_bundle = host_dyn
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: None,
            max_messages: Some(8),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();
    let model_response = host_dyn
        .stream_model(LoopModelRequest {
            work_id: Some(brassclaw_turns::run_profile::ModelWorkId::new()),
            dispatch_policy: Default::default(),
            messages: prompt_bundle.messages,
            surface_version: None,
            model_preference: None,
            capability_view: None,
            resolved_messages: None,
        })
        .await
        .unwrap();
    let ParentLoopOutput::AssistantReply(reply) = model_response.output else {
        panic!("expected assistant reply");
    };
    let reply_ref = host_dyn
        .finalize_assistant_message(FinalizeAssistantMessage { reply })
        .await
        .unwrap();
    let checkpoint_state = fixture
        .stage_checkpoint_state(
            LoopCheckpointKind::BeforeModel,
            b"durable route e2e checkpoint",
        )
        .await;
    let checkpoint_id = host_dyn
        .checkpoint(LoopCheckpointRequest {
            kind: LoopCheckpointKind::BeforeModel,
            state_ref: checkpoint_state.state_ref.clone(),
            gate_ref: None,
        })
        .await
        .unwrap();

    let requests = fixture.gateway.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].resolved_model_route, Some(persisted_route));
    assert!(
        requests[0]
            .messages
            .iter()
            .any(|message| message.content == "hello routed e2e")
    );
    assert!(reply_ref.as_str().starts_with("msg:"));
    assert!(
        fixture
            .loop_checkpoint_store
            .get_loop_checkpoint(GetLoopCheckpointRequest {
                scope: fixture.context.scope.clone(),
                turn_id: fixture.context.turn_id,
                run_id: fixture.context.run_id,
                checkpoint_id,
            })
            .await
            .unwrap()
            .is_some()
    );
    assert_eq!(
        fixture.milestone_names(),
        vec![
            "prompt_bundle_built",
            "model_started",
            "model_completed",
            "assistant_reply_finalized",
            "checkpoint_created",
        ]
    );
}

#[tokio::test]
async fn turn_runner_worker_fails_when_real_host_factory_rejects_claimed_scope() {
    let fixture = HostFixture::new_unsubmitted("thread-runner-host-edge", "hello edge").await;
    let turn_store = Arc::new(InMemoryTurnStateStore::default());
    let resolver = InMemoryRunProfileResolver::default();
    let resolved = resolver
        .resolve_run_profile(RunProfileResolutionRequest::interactive_default())
        .await
        .unwrap();
    let descriptor = resolved.loop_driver.clone();
    let run_id =
        queue_fixture_turn(&fixture, turn_store.as_ref(), &resolver, "idem-runner-edge").await;

    let monty = WrappingMontyDriver::new(Arc::new(TextOnlyFinalReplyDriver { descriptor }));

    let wrong_thread_scope = ThreadScope {
        tenant_id: TenantId::new("tenant-other").unwrap(),
        ..fixture.thread_scope.clone()
    };
    let rejecting_factory = RebornLoopDriverHostFactory::new(
        Arc::clone(&fixture.thread_service),
        wrong_thread_scope,
        Arc::clone(&fixture.gateway),
        fixture.checkpoint_state_store.clone(),
        turn_store.clone(),
        turn_store.clone(),
        fixture.milestone_sink.clone(),
        TextOnlyLoopHostConfig {
            max_messages: 8,
            require_model_route_snapshot: false,
        },
        InstructionSafetyContext::local_development_noop(),
    );

    let (_wake_sender, wake_receiver) = TurnRunnerWakeReceiver::new();
    let worker = TurnRunnerWorker::new(
        TurnRunnerWorkerConfig {
            heartbeat_interval: std::time::Duration::from_millis(20),
            poll_interval: std::time::Duration::from_millis(10),
            scope_filter: Some(fixture.context.scope.clone()),
            max_driver_wall_time: None,
        },
        turn_store.clone(),
        loop_exit_applier_for_fixture(&fixture, turn_store.clone()),
        Arc::new(rejecting_factory),
        wake_receiver,
    )
    .with_monty_driver(monty);

    let cancel = tokio_util::sync::CancellationToken::new();
    let cancel_clone = cancel.clone();
    let handle = tokio::spawn(async move { worker.run(cancel_clone).await });

    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let state = turn_store
            .get_run_state(GetRunStateRequest {
                scope: fixture.context.scope.clone(),
                run_id,
            })
            .await
            .unwrap();
        if state.status == TurnStatus::Failed {
            assert!(state.failure.is_some());
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "host factory scope rejection should fail the run"
        );
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    cancel.cancel();
    handle.await.unwrap();

    assert!(fixture.gateway.requests().is_empty());
    let history = fixture
        .thread_service
        .list_thread_history(ThreadHistoryRequest {
            scope: fixture.thread_scope.clone(),
            thread_id: fixture.thread_id.clone(),
        })
        .await
        .unwrap();
    assert!(
        !history
            .messages
            .iter()
            .any(|message| message.kind == MessageKind::Assistant)
    );
}

#[tokio::test]
async fn text_only_host_factory_implements_turn_runner_host_factory() {
    let fixture = HostFixture::new("thread-host-turn-runner-factory", "hello runner").await;
    let factory = fixture.factory();

    let host = factory.create_host(&fixture.claimed).await.unwrap();

    assert_eq!(host.run_context().run_id, fixture.context.run_id);
    let context = host
        .load_loop_context(LoopContextRequest {
            after: None,
            limit: 8,
            mode: brassclaw_turns::run_profile::PromptMode::TextOnly,
        })
        .await
        .unwrap();
    assert_eq!(context.messages.len(), 1);
}

#[tokio::test]
async fn text_only_host_factory_create_host_uses_claimed_model_route_snapshot() {
    let fixture = HostFixture::new("thread-host-claimed-model-route", "hello routed host").await;
    let persisted_snapshot = LoopModelRouteSnapshot::new(
        "openrouter",
        "anthropic/claude-sonnet-4",
        "config:v1",
        "auth:v1",
    );
    let mut claimed = fixture.claimed.clone();
    claimed.state.resolved_model_route = Some(persisted_snapshot.clone());
    let resolver = Arc::new(
        StaticModelRouteResolver::new(ModelRoutePolicy::new(
            ModelSelectionMode::DeveloperAnyConfigured,
        ))
        .with_route(
            ModelSlot::Default,
            ModelRoute::new("openrouter", "anthropic/claude-sonnet-4").unwrap(),
        ),
    );

    let host = fixture
        .factory()
        .with_model_route_resolver(resolver)
        .create_host(&claimed)
        .await
        .unwrap();

    assert_eq!(
        host.run_context().resolved_model_route,
        Some(persisted_snapshot)
    );
}

#[tokio::test]
async fn planned_host_factory_create_host_uses_profiled_capabilities() {
    let fixture = HostFixture::new("thread-host-planned-profiled-capabilities", "hello").await;
    let allowed_id = CapabilityId::new("demo.allowed").unwrap();
    let denied_id = CapabilityId::new("demo.denied").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(allowed_id.as_str()),
        capability_descriptor(denied_id.as_str()),
    ])));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let capability_factory = Arc::new(TestHostRuntimeCapabilityFactory {
        runtime: runtime.clone(),
        visible_request: host_runtime_visible_request(&fixture, ["demo"]),
        io: io.clone(),
        milestone_sink: fixture.milestone_sink.clone(),
    });
    let surface_resolver = Arc::new(StaticCapabilitySurfaceProfileResolver::new(
        CapabilityAllowSet::allowlist([allowed_id.clone()]),
    ));
    let planned = default_planned_run_profile_resolver()
        .expect("planned default profile resolver")
        .resolve_run_profile(RunProfileResolutionRequest::interactive_default())
        .await
        .unwrap();
    let mut claimed = fixture.claimed.clone();
    claimed.state.resolved_run_profile_id = planned.persisted_profile_id();
    claimed.state.resolved_run_profile_version = planned.profile_version;
    claimed.resolved_run_profile = planned;

    let host = fixture
        .factory()
        .with_driver_requirements(driver_requirements_for(
            &claimed.resolved_run_profile.loop_driver,
            DriverRequirements::all_required(),
        ))
        .with_profiled_capability_port_factory(capability_factory, surface_resolver)
        .create_host(&claimed)
        .await
        .unwrap();

    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();
    let _descriptor = only_runtime_surface_descriptor(&surface, &allowed_id);

    let outcome = host
        .invoke_capability(CapabilityInvocation {
            surface_version: surface.version,
            capability_id: denied_id,
            input_ref: CapabilityInputRef::new("input:denied-from-planned-host").unwrap(),
        })
        .await
        .unwrap();

    assert!(matches!(
        outcome,
        CapabilityOutcome::Denied(denied)
            if denied.reason_kind.as_str() == "surface_profile_denied"
    ));
    assert!(runtime.invocations().is_empty());
}

#[tokio::test]
async fn planned_host_factory_create_host_requires_profiled_capabilities() {
    let fixture = HostFixture::new("thread-host-planned-missing-capabilities", "hello").await;
    let planned = default_planned_run_profile_resolver()
        .expect("planned default profile resolver")
        .resolve_run_profile(RunProfileResolutionRequest::interactive_default())
        .await
        .unwrap();
    let mut claimed = fixture.claimed.clone();
    claimed.state.resolved_run_profile_id = planned.persisted_profile_id();
    claimed.state.resolved_run_profile_version = planned.profile_version;
    claimed.resolved_run_profile = planned;

    let error = match fixture
        .factory()
        .with_driver_requirements(driver_requirements_for(
            &claimed.resolved_run_profile.loop_driver,
            DriverRequirements::all_required(),
        ))
        .create_host(&claimed)
        .await
    {
        Ok(_) => panic!("planned hosts must fail closed without profiled capabilities"),
        Err(error) => error,
    };

    assert!(error.reason.contains("profiled capability port factory"));
    assert!(error.reason.contains("capability-required driver host"));
    assert!(!error.reason.contains("planned driver host"));
}

#[tokio::test]
async fn subagent_planned_host_factory_create_host_requires_prompt_composer() {
    let fixture = HostFixture::new("thread-host-subagent-missing-composer", "hello").await;
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([])));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let capability_factory = Arc::new(TestHostRuntimeCapabilityFactory {
        runtime,
        visible_request: host_runtime_visible_request(&fixture, []),
        io: io.clone(),
        milestone_sink: fixture.milestone_sink.clone(),
    });
    let surface_resolver = Arc::new(StaticCapabilitySurfaceProfileResolver::new(
        CapabilityAllowSet::All,
    ));
    let planned = default_planned_run_profile_resolver()
        .expect("planned default profile resolver")
        .resolve_run_profile(
            RunProfileResolutionRequest::interactive_default().with_requested_run_profile(
                RunProfileRequest::new(SUBAGENT_PLANNED_PROFILE_ID).unwrap(),
            ),
        )
        .await
        .unwrap();
    let mut claimed = fixture.claimed.clone();
    claimed.state.resolved_run_profile_id = planned.persisted_profile_id();
    claimed.state.resolved_run_profile_version = planned.profile_version;
    claimed.resolved_run_profile = planned;

    let error = match fixture
        .factory()
        .with_driver_requirements(driver_requirements_for(
            &claimed.resolved_run_profile.loop_driver,
            DriverRequirements::all_required(),
        ))
        .with_profiled_capability_port_factory(capability_factory, surface_resolver)
        .create_host(&claimed)
        .await
    {
        Ok(_) => panic!("subagent hosts must fail closed without prompt composer"),
        Err(error) => error,
    };

    assert!(
        error
            .reason
            .contains("subagent prompt composer is required")
    );
}

#[tokio::test]
async fn planned_host_factory_fails_closed_when_driver_requirements_are_missing() {
    let fixture = HostFixture::new("thread-host-planned-missing-requirements", "hello").await;
    let planned = default_planned_run_profile_resolver()
        .expect("planned default profile resolver")
        .resolve_run_profile(RunProfileResolutionRequest::interactive_default())
        .await
        .unwrap();
    let mut claimed = fixture.claimed.clone();
    claimed.state.resolved_run_profile_id = planned.persisted_profile_id();
    claimed.state.resolved_run_profile_version = planned.profile_version;
    claimed.resolved_run_profile = planned;

    let error = match fixture.factory().create_host(&claimed).await {
        Ok(_) => panic!("non-text-only hosts must fail closed without driver requirements"),
        Err(error) => error,
    };

    assert_eq!(
        error.reason,
        "loop driver requirements metadata is unavailable; cannot determine capability requirements"
    );
}

#[tokio::test]
async fn planned_host_factory_sanitizes_capability_profile_resolver_errors() {
    let fixture = HostFixture::new("thread-host-planned-profile-resolver-error", "hello").await;
    let allowed_id = CapabilityId::new("demo.allowed").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(allowed_id.as_str()),
    ])));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let capability_factory = Arc::new(TestHostRuntimeCapabilityFactory {
        runtime,
        visible_request: host_runtime_visible_request(&fixture, ["demo"]),
        io: io.clone(),
        milestone_sink: fixture.milestone_sink.clone(),
    });
    let surface_resolver = Arc::new(FailingCapabilitySurfaceProfileResolver::internal(
        "RAW_SECRET_TOKEN /tmp/private/trace",
    ));
    let planned = default_planned_run_profile_resolver()
        .expect("planned default profile resolver")
        .resolve_run_profile(RunProfileResolutionRequest::interactive_default())
        .await
        .unwrap();
    let mut claimed = fixture.claimed.clone();
    claimed.state.resolved_run_profile_id = planned.persisted_profile_id();
    claimed.state.resolved_run_profile_version = planned.profile_version;
    claimed.resolved_run_profile = planned;

    let error = match fixture
        .factory()
        .with_driver_requirements(driver_requirements_for(
            &claimed.resolved_run_profile.loop_driver,
            DriverRequirements::all_required(),
        ))
        .with_profiled_capability_port_factory(capability_factory, surface_resolver)
        .create_host(&claimed)
        .await
    {
        Ok(_) => panic!("resolver failures must reject host creation"),
        Err(error) => error,
    };

    assert_eq!(
        error.reason,
        "invalid loop driver host request: capability surface profile could not be resolved"
    );
    assert!(!error.reason.contains("RAW_SECRET_TOKEN"));
    assert!(!error.reason.contains("/tmp/private"));
}

#[tokio::test]
async fn profiled_capability_surface_resolver_errors_are_sanitized() {
    let fixture = HostFixture::new("thread-planned-host-sanitized-surface", "hello").await;
    let planned = default_planned_run_profile_resolver()
        .expect("planned default profile resolver")
        .resolve_run_profile(RunProfileResolutionRequest::interactive_default())
        .await
        .unwrap();
    let mut claimed = fixture.claimed.clone();
    claimed.state.resolved_run_profile_id = planned.persisted_profile_id();
    claimed.state.resolved_run_profile_version = planned.profile_version;
    claimed.resolved_run_profile = planned;
    let loop_run_context = LoopRunContext::new(
        fixture.context.scope.clone(),
        fixture.context.turn_id,
        fixture.context.run_id,
        claimed.resolved_run_profile.clone(),
    );
    let request = RebornLoopDriverHostRequest {
        claimed_run: claimed,
        loop_run_context,
    };

    let error = fixture
        .factory()
        .build_text_only_host_with_profiled_capabilities(
            request,
            Arc::new(EmptyLoopCapabilityPort),
            Arc::new(FailingCapabilitySurfaceProfileResolver::internal(
                "raw resolver failure sk-secret /host/path tool_input",
            )),
        )
        .await
        .expect_err("resolver failure should fail host construction");
    let reason = error.to_string();

    assert!(
        reason.contains("capability surface profile could not be resolved"),
        "reason: {reason}"
    );
    assert!(!reason.contains("sk-secret"), "reason: {reason}");
    assert!(!reason.contains("/host/path"), "reason: {reason}");
    assert!(!reason.contains("tool_input"), "reason: {reason}");
}

#[tokio::test]
async fn default_planned_runtime_composes_no_profile_coordinator_and_profiled_host_factory() {
    let fixture = HostFixture::new_unsubmitted("thread-runtime-planned-default", "hello").await;
    let turn_store = Arc::new(InMemoryTurnStateStore::default());
    let allowed_id = CapabilityId::new("demo.allowed").unwrap();
    let denied_id = CapabilityId::new("demo.denied").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(allowed_id.as_str()),
        capability_descriptor(denied_id.as_str()),
    ])));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let capability_factory = Arc::new(TestHostRuntimeCapabilityFactory {
        runtime: runtime.clone(),
        visible_request: host_runtime_visible_request(&fixture, ["demo"]),
        io: io.clone(),
        milestone_sink: fixture.milestone_sink.clone(),
    });
    let surface_resolver = Arc::new(StaticCapabilitySurfaceProfileResolver::new(
        CapabilityAllowSet::allowlist([allowed_id.clone()]),
    ));
    let evidence = Arc::new(ThreadCheckpointLoopExitEvidencePort::new(
        fixture.thread_service.clone(),
        turn_store.clone(),
        turn_store.clone(),
    ));
    let event_sink = Arc::new(InMemoryTurnEventSink::default());
    let composition = build_default_planned_runtime(DefaultPlannedRuntimeParts {
        turn_state: turn_store.clone(),
        thread_service: fixture.thread_service.clone() as Arc<dyn SessionThreadService>,
        thread_scope: fixture.thread_scope.clone(),
        model_gateway: fixture.gateway.clone(),
        checkpoint_state_store: fixture.checkpoint_state_store.clone(),
        loop_checkpoint_store: turn_store.clone(),
        milestone_sink: fixture.milestone_sink.clone(),
        capability_factory,
        capability_surface_resolver: surface_resolver,
        capability_result_writer: io.clone(),
        subagent_goal_store: Arc::new(InMemoryBoundedSubagentGoalStore::new()),
        subagent_gate_store: Arc::new(BoundedSubagentGateResolutionStore::new()),
        subagent_definition_resolver: Arc::new(StaticSubagentDefinitionResolver),
        subagent_spawn_input_codec: Arc::new(JsonSpawnSubagentInputCodec::new(io.clone())),
        subagent_spawn_limits: brassclaw_loop_support::SubagentSpawnLimits::default(),
        loop_exit_evidence: evidence,
        config: DefaultPlannedRuntimeConfig {
            worker: TurnRunnerWorkerConfig {
                heartbeat_interval: std::time::Duration::from_millis(20),
                poll_interval: std::time::Duration::from_millis(10),
                scope_filter: Some(fixture.context.scope.clone()),
                max_driver_wall_time: None,
            },
            ..DefaultPlannedRuntimeConfig::default()
        },
        model_route_resolver: None,
        cancellation_factory: None,
        input_queue: None,
        identity_context_source: Arc::new(StaticIdentityContextSource::new(Vec::new())),
        model_policy_guard: None,
        token_budget_mode: None,
        model_budget_accountant: None,
        safety_context: None,
        hook_dispatcher_builder_factory: None,
        hook_security_audit_sink: None,
        turn_event_sink: Some(event_sink.clone()),
        recipe_lookup: None,
        retrieval_lookup: None,
        orchestrator_lookup: None,
        message_text_resolver: None,
        interceptor_store: None,
        #[cfg(feature = "root-llm-provider")]
        sempai_gateway: None,
        #[cfg(feature = "root-llm-provider")]
        interceptor_mode: None,
        #[cfg(feature = "root-llm-provider")]
        proposal_sink: None,
        #[cfg(feature = "root-llm-provider")]
        system_bundle_source: None,
        monty_driver: None,
    })
    .unwrap();

    let SubmitTurnResponse::Accepted { run_id, status, .. } = composition
        .coordinator
        .submit_turn(SubmitTurnRequest {
            scope: fixture.context.scope.clone(),
            actor: TurnActor::new(UserId::new("user-text-host").unwrap()),
            accepted_message_ref: AcceptedMessageRef::new(format!(
                "msg:{}",
                fixture.accepted_message_id
            ))
            .unwrap(),
            source_binding_ref: SourceBindingRef::new("source-web").unwrap(),
            reply_target_binding_ref: ReplyTargetBindingRef::new("reply-web").unwrap(),
            requested_run_profile: None,
            idempotency_key: IdempotencyKey::new("idem-runtime-planned").unwrap(),
            received_at: brassclaw_host_api::checked_timestamp_from_system_time(
                std::time::SystemTime::now(),
            )
            .expect("test timestamp"),
            requested_run_id: None,
            parent_run_id: None,
            subagent_depth: 0,
            spawn_tree_root_run_id: None,
        })
        .await
        .unwrap();
    assert_eq!(status, TurnStatus::Queued);
    let events = event_sink.events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].run_id, run_id);
    assert_eq!(events[0].status, TurnStatus::Queued);

    let claimed = turn_store
        .claim_next_run(ClaimRunRequest {
            runner_id: composition.worker.runner_id(),
            lease_token: TurnLeaseToken::new(),
            scope_filter: Some(fixture.context.scope.clone()),
        })
        .await
        .unwrap()
        .expect("submitted planned run should be claimable");
    assert_eq!(claimed.state.run_id, run_id);
    assert_eq!(
        claimed.resolved_run_profile.profile_id.as_str(),
        "reborn-planned-default"
    );

    let host = composition
        .host_factory
        .create_host(&claimed)
        .await
        .unwrap();
    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();
    let _descriptor = only_runtime_surface_descriptor(&surface, &allowed_id);

    let outcome = host
        .invoke_capability(CapabilityInvocation {
            surface_version: surface.version,
            capability_id: denied_id,
            input_ref: CapabilityInputRef::new("input:runtime-denied").unwrap(),
        })
        .await
        .unwrap();
    assert!(matches!(
        outcome,
        CapabilityOutcome::Denied(denied)
            if denied.reason_kind.as_str() == "surface_profile_denied"
    ));
    assert!(runtime.invocations().is_empty());
    // The actual coordinator owns the completion observer through its
    // lifecycle bus. Its resume back-reference must not form an Arc cycle
    // retaining the coordinator and its stores after composition shutdown.
    let coordinator = Arc::downgrade(&composition.coordinator);
    drop(host);
    drop(composition);
    assert!(
        coordinator.upgrade().is_none(),
        "runtime completion callbacks must release the coordinator and stores"
    );
}

// ─── Hook framework activation (#3934) e2e through build_default_planned_runtime ──
//
// These tests drive the *production* composition function
// `build_default_planned_runtime` with a per-run hook dispatcher builder
// factory shaped exactly like the one `brassclaw_reborn_composition::hooks`
// produces (first-party builtin no-op observer + extension-declared `Installed`
// hooks via `HookRegistrar::install`). They then build a host through the
// composed `host_factory` and invoke a capability, proving the hook gate fires
// (or doesn't) through the real runtime composition rather than a test-only
// factory wiring.

/// Canonical identity path for the test-local no-op observer used by the
/// host-plumbing doubles below.
///
/// This is a TEST-LOCAL host-plumbing double path, NOT aligned with any
/// production type. `NoOpObserverHook` was removed from the production
/// first-party catalog in `1e618d076`: `install_first_party_hooks` now ships
/// an empty catalog, so there is no production type at
/// `brassclaw_reborn_composition::hooks::NoOpObserverHook`. The only surviving
/// `NoOpObserverHook` is the composition crate's test-only one at
/// `brassclaw_reborn_composition::hooks::tests::NoOpObserverHook`. This constant
/// just needs a stable, distinct builtin identity for the host-plumbing doubles
/// (see the note at the `first_party_only_hook_factory` definition below); the
/// path string is opaque and need not match any real type.
const E2E_NOOP_OBSERVER_PATH: &str = "brassclaw_reborn::tests::loop_driver_host::E2eNoOpObserver";

#[derive(Debug, Default)]
struct E2eNoOpObserver;

#[async_trait]
impl ObserverHook for E2eNoOpObserver {
    async fn observe(&self, _ctx: &ObserverHookContext, _sink: &mut dyn ObserverSink) {}
}

/// Build a host factory→runtime via `build_default_planned_runtime` with an
/// optional hook dispatcher builder factory, then return the composed host
/// (built from a freshly-claimed run) plus the recording runtime so the test
/// can assert whether the inner port was reached.
async fn build_runtime_host_with_optional_hooks(
    thread_label: &str,
    allowed_id: &CapabilityId,
    hook_factory: Option<brassclaw_reborn::loop_driver_host::HookDispatcherBuilderFactory>,
) -> (
    Box<dyn AgentLoopDriverHost + Send + Sync>,
    Arc<RecordingHostRuntime>,
    Arc<InMemoryCapabilityIo>,
    CapabilitySurfaceVersion,
) {
    let fixture = HostFixture::new_unsubmitted(thread_label, "hello").await;
    let turn_store = Arc::new(InMemoryTurnStateStore::default());
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(allowed_id.as_str()),
    ])));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let capability_factory = Arc::new(TestHostRuntimeCapabilityFactory {
        runtime: runtime.clone(),
        visible_request: host_runtime_visible_request(&fixture, ["demo"]),
        io: io.clone(),
        milestone_sink: fixture.milestone_sink.clone(),
    });
    let surface_resolver = Arc::new(StaticCapabilitySurfaceProfileResolver::new(
        CapabilityAllowSet::allowlist([allowed_id.clone()]),
    ));
    let evidence = Arc::new(ThreadCheckpointLoopExitEvidencePort::new(
        fixture.thread_service.clone(),
        turn_store.clone(),
        turn_store.clone(),
    ));
    let composition = build_default_planned_runtime(DefaultPlannedRuntimeParts {
        turn_state: turn_store.clone(),
        thread_service: fixture.thread_service.clone(),
        thread_scope: fixture.thread_scope.clone(),
        model_gateway: fixture.gateway.clone(),
        checkpoint_state_store: fixture.checkpoint_state_store.clone(),
        loop_checkpoint_store: turn_store.clone(),
        milestone_sink: fixture.milestone_sink.clone(),
        capability_factory,
        capability_surface_resolver: surface_resolver,
        capability_result_writer: io.clone(),
        subagent_goal_store: Arc::new(InMemoryBoundedSubagentGoalStore::new()),
        subagent_gate_store: Arc::new(BoundedSubagentGateResolutionStore::new()),
        subagent_definition_resolver: Arc::new(StaticSubagentDefinitionResolver),
        subagent_spawn_input_codec: Arc::new(JsonSpawnSubagentInputCodec::new(io.clone())),
        subagent_spawn_limits: brassclaw_loop_support::SubagentSpawnLimits::default(),
        loop_exit_evidence: evidence,
        config: DefaultPlannedRuntimeConfig::default(),
        model_route_resolver: None,
        // A ready cancellation factory so `create_host` doesn't need the run
        // present in the (otherwise unused) in-memory turn-state store. The
        // hook wiring under test is independent of cancellation.
        cancellation_factory: Some(Arc::new(ReadyRunCancellationFactory::default())),
        input_queue: None,
        identity_context_source: Arc::new(StaticIdentityContextSource::new(Vec::new())),
        model_policy_guard: None,
        token_budget_mode: None,
        model_budget_accountant: None,
        safety_context: None,
        hook_security_audit_sink: None,
        turn_event_sink: None,
        hook_dispatcher_builder_factory: hook_factory,
        recipe_lookup: None,
        retrieval_lookup: None,
        orchestrator_lookup: None,
        message_text_resolver: None,
        interceptor_store: None,
        #[cfg(feature = "root-llm-provider")]
        sempai_gateway: None,
        #[cfg(feature = "root-llm-provider")]
        interceptor_mode: None,
        #[cfg(feature = "root-llm-provider")]
        proposal_sink: None,
        #[cfg(feature = "root-llm-provider")]
        system_bundle_source: None,
        monty_driver: None,
    })
    .unwrap();

    // Align the claimed run with the planned profile that
    // `build_default_planned_runtime` registers, so the planned driver's
    // capability surface resolves (otherwise the host reports no capabilities).
    let planned = default_planned_run_profile_resolver()
        .expect("planned default profile resolver")
        .resolve_run_profile(RunProfileResolutionRequest::interactive_default())
        .await
        .unwrap();
    let mut claimed = fixture.claimed.clone();
    claimed.state.resolved_run_profile_id = planned.persisted_profile_id();
    claimed.state.resolved_run_profile_version = planned.profile_version;
    claimed.resolved_run_profile = planned;

    let host = composition
        .host_factory
        .create_host(&claimed)
        .await
        .unwrap();
    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();
    (host, runtime, io, surface.version)
}

// NOTE (review item #6): the two builder factories below are HAND-BUILT test
// doubles that exercise the `brassclaw_reborn` host-factory PLUMBING — i.e. that
// a dispatcher minted by a builder factory is wired through
// `HookedLoopCapabilityPort` and that a deny short-circuits the inner runtime
// port. They are deliberately NOT a substitute for activation coverage: they do
// not prove the production composition root wires the canonical registry/config.
// That activation coverage now lives where it belongs — driving the REAL
// `build_hook_dispatcher_builder_factory` and `build_reborn_runtime` — in
// `brassclaw_reborn_composition::hooks` and
// `brassclaw_reborn_composition::runtime` tests. Keep this split: host plumbing
// is tested here; composition activation is tested in the composition crate.

/// First-party-only builder factory: installs just the no-op observer, mirroring
/// the composition's first-party-only state. Host-plumbing double only — see the
/// note above.
fn first_party_only_hook_factory()
-> brassclaw_reborn::loop_driver_host::HookDispatcherBuilderFactory {
    Arc::new(|| {
        let hook_id = HookId::for_builtin(E2E_NOOP_OBSERVER_PATH, HookVersion::ONE);
        Ok(HookDispatcherBuilder::new(HookRegistry::new())
            .install_builtin_observer(
                hook_id,
                HookPhase::Telemetry,
                HookPointSpec::AfterCapability,
                Box::new(E2eNoOpObserver),
            )
            .expect("install first-party no-op observer"))
    })
}

/// Builder factory matching the composition loader: first-party no-op observer
/// plus an extension-declared `Installed`-tier deny hook (projected from a
/// manifest entry through `HookRegistrar::install`, exactly as the composition
/// does). Denies `deny_target`.
fn extension_deny_hook_factory(
    extension: &str,
    deny_target: &str,
) -> brassclaw_reborn::loop_driver_host::HookDispatcherBuilderFactory {
    let extension = extension.to_string();
    let deny_target = deny_target.to_string();
    Arc::new(move || {
        let evaluator = Arc::new(PredicateEvaluator::new());
        let registrar = HookRegistrar::new(evaluator);
        let mut builder = first_party_only_hook_factory()().expect("first-party builder");
        let entry = HookManifestEntry::new(
            HookLocalId::new("deny-cap").expect("valid hook local id"),
            HookManifestKind::BeforeCapability,
            HookManifestBody::Predicate {
                spec: HookPredicateSpec::DenyCapability {
                    when: CapabilityPredicate::NameEquals {
                        name: deny_target.clone(),
                    },
                    reason: "e2e extension deny".to_string(),
                },
            },
        );
        let ext_id =
            brassclaw_host_api::ExtensionId::new(extension.clone()).expect("valid extension id");
        let entries = vec![entry];
        let (next, _ids) = registrar
            .install(ext_id, "0.1.0", &entries, builder)
            .expect("install extension deny hook");
        builder = next;
        Ok(builder)
    })
}

/// Flag OFF (no factory): a capability the surface allows reaches the inner
/// host runtime port unaffected. This is the exact pre-hooks behavior — the
/// hard rollout-safety contract.
#[tokio::test]
async fn hooks_flag_off_capability_invocation_is_unaffected() {
    let allowed_id = CapabilityId::new("demo.allowed").unwrap();
    let (host, runtime, io, surface_version) =
        build_runtime_host_with_optional_hooks("thread-hooks-off", &allowed_id, None).await;

    let input_ref = CapabilityInputRef::new("input:hooks-off").unwrap();
    io.put_input(input_ref.clone(), json!({ "message": "off" }));
    runtime.push_outcome(RuntimeCapabilityOutcome::Completed(Box::new(
        RuntimeCapabilityCompleted {
            capability_id: allowed_id.clone(),
            output: json!({ "ok": true }),
            usage: ResourceUsage::default(),
            display_preview: None,
        },
    )));
    let outcome = host
        .invoke_capability(CapabilityInvocation {
            surface_version,
            capability_id: allowed_id.clone(),
            input_ref,
        })
        .await
        .unwrap();
    assert!(
        matches!(outcome, CapabilityOutcome::Completed(_)),
        "flag OFF: allowed capability must complete unaffected, got {outcome:?}"
    );
    assert_eq!(
        runtime.invocations().len(),
        1,
        "flag OFF: the inner host runtime port must be reached"
    );
}

/// Flag ON, first-party-only (no-op observer): an allowed capability still
/// completes and reaches the inner port — the no-op observer ships dark.
#[tokio::test]
async fn hooks_flag_on_first_party_only_does_not_change_outcome() {
    let allowed_id = CapabilityId::new("demo.allowed").unwrap();
    let (host, runtime, io, surface_version) = build_runtime_host_with_optional_hooks(
        "thread-hooks-on-noop",
        &allowed_id,
        Some(first_party_only_hook_factory()),
    )
    .await;

    let input_ref = CapabilityInputRef::new("input:hooks-noop").unwrap();
    io.put_input(input_ref.clone(), json!({ "message": "noop" }));
    runtime.push_outcome(RuntimeCapabilityOutcome::Completed(Box::new(
        RuntimeCapabilityCompleted {
            capability_id: allowed_id.clone(),
            output: json!({ "ok": true }),
            usage: ResourceUsage::default(),
            display_preview: None,
        },
    )));
    let outcome = host
        .invoke_capability(CapabilityInvocation {
            surface_version,
            capability_id: allowed_id.clone(),
            input_ref,
        })
        .await
        .unwrap();
    assert!(
        matches!(outcome, CapabilityOutcome::Completed(_)),
        "first-party no-op observer must not change the outcome, got {outcome:?}"
    );
    assert_eq!(runtime.invocations().len(), 1, "inner port must be reached");
}

/// Flag ON, extension-declared deny hook (Installed tier, projected from a
/// manifest entry exactly as the composition loader does): the capability is
/// denied through the composed runtime and the inner host runtime port is
/// never reached.
#[tokio::test]
async fn hooks_flag_on_extension_deny_hook_denies_through_composed_runtime() {
    let allowed_id = CapabilityId::new("demo.allowed").unwrap();
    let (host, runtime, _io, surface_version) = build_runtime_host_with_optional_hooks(
        "thread-hooks-on-deny",
        &allowed_id,
        // The hook's owning extension must match the capability provider
        // ("demo") so the default OwnCapabilities scope keeps the hook in
        // scope for `demo.allowed`.
        Some(extension_deny_hook_factory("demo", "demo.allowed")),
    )
    .await;

    // No input staged and no outcome pushed: the hook must deny before the
    // capability port resolves input or reaches the inner runtime.
    let outcome = host
        .invoke_capability(CapabilityInvocation {
            surface_version,
            capability_id: allowed_id.clone(),
            input_ref: CapabilityInputRef::new("input:hooks-deny").unwrap(),
        })
        .await
        .unwrap();
    assert!(
        matches!(outcome, CapabilityOutcome::Denied(_)),
        "extension deny hook must deny through the composed runtime, got {outcome:?}"
    );
    assert!(
        runtime.invocations().is_empty(),
        "hook deny must short-circuit before the inner host runtime port"
    );
}

/// Per-tenant isolation: tenant A composes a runtime with a deny hook;
/// tenant B composes a runtime with no hooks. The same capability is denied
/// for A but completes for B — proving one tenant's hooks never apply to
/// another. Each `build_default_planned_runtime` call is its own tenant scope
/// (the composition builds one runtime per identity).
#[tokio::test]
async fn hooks_are_isolated_per_tenant_runtime() {
    let allowed_id = CapabilityId::new("demo.allowed").unwrap();

    // Tenant A: deny hook active.
    let (host_a, runtime_a, _io_a, surface_a) = build_runtime_host_with_optional_hooks(
        "thread-tenant-a",
        &allowed_id,
        Some(extension_deny_hook_factory("demo", "demo.allowed")),
    )
    .await;
    let outcome_a = host_a
        .invoke_capability(CapabilityInvocation {
            surface_version: surface_a,
            capability_id: allowed_id.clone(),
            input_ref: CapabilityInputRef::new("input:tenant-a").unwrap(),
        })
        .await
        .unwrap();
    assert!(
        matches!(outcome_a, CapabilityOutcome::Denied(_)),
        "tenant A's deny hook must fire"
    );
    assert!(runtime_a.invocations().is_empty());

    // Tenant B: no hooks composed. Same capability completes.
    let (host_b, runtime_b, io_b, surface_b) =
        build_runtime_host_with_optional_hooks("thread-tenant-b", &allowed_id, None).await;
    let input_ref_b = CapabilityInputRef::new("input:tenant-b").unwrap();
    io_b.put_input(input_ref_b.clone(), json!({ "message": "b" }));
    runtime_b.push_outcome(RuntimeCapabilityOutcome::Completed(Box::new(
        RuntimeCapabilityCompleted {
            capability_id: allowed_id.clone(),
            output: json!({ "ok": true }),
            usage: ResourceUsage::default(),
            display_preview: None,
        },
    )));
    let outcome_b = host_b
        .invoke_capability(CapabilityInvocation {
            surface_version: surface_b,
            capability_id: allowed_id.clone(),
            input_ref: input_ref_b,
        })
        .await
        .unwrap();
    assert!(
        matches!(outcome_b, CapabilityOutcome::Completed(_)),
        "tenant B has no hooks; tenant A's deny must not leak across runtimes, got {outcome_b:?}"
    );
    assert_eq!(runtime_b.invocations().len(), 1);
}

// Identity source is now required by the `DefaultPlannedRuntimeParts` type
// signature, so the previous fail-closed runtime gate is enforced at compile
// time. The dynamic gate test has been retired alongside the dead
// `is_none()` check; the "builds when all required adapters are present" test
// below still proves the happy-path readiness contract.

#[tokio::test]
async fn product_live_runtime_builds_when_all_required_adapters_are_present() {
    let fixture = HostFixture::new_unsubmitted("thread-product-live-ready", "hello").await;
    let turn_store = Arc::new(InMemoryTurnStateStore::default());
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor("demo.allowed"),
    ])));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let capability_factory = Arc::new(TestHostRuntimeCapabilityFactory {
        runtime,
        visible_request: host_runtime_visible_request(&fixture, ["demo"]),
        io: io.clone(),
        milestone_sink: fixture.milestone_sink.clone(),
    });
    let model_route_resolver: Arc<dyn ModelRouteResolver> = Arc::new(
        StaticModelRouteResolver::new(ModelRoutePolicy::new(
            ModelSelectionMode::DeveloperAnyConfigured,
        ))
        .with_route(
            ModelSlot::Default,
            ModelRoute::new("nearai", "qwen3-coder").unwrap(),
        ),
    );

    let composition = build_product_live_planned_runtime(DefaultPlannedRuntimeParts {
        turn_state: turn_store.clone(),
        thread_service: fixture.thread_service.clone() as Arc<dyn SessionThreadService>,
        thread_scope: fixture.thread_scope.clone(),
        model_gateway: fixture.gateway.clone(),
        checkpoint_state_store: fixture.checkpoint_state_store.clone(),
        loop_checkpoint_store: turn_store.clone(),
        milestone_sink: fixture.milestone_sink.clone(),
        capability_factory,
        capability_surface_resolver: Arc::new(StaticCapabilitySurfaceProfileResolver::new(
            CapabilityAllowSet::allowlist([CapabilityId::new("demo.allowed").unwrap()]),
        )),
        capability_result_writer: io.clone(),
        subagent_goal_store: Arc::new(InMemoryBoundedSubagentGoalStore::new()),
        subagent_gate_store: Arc::new(BoundedSubagentGateResolutionStore::new()),
        subagent_definition_resolver: Arc::new(StaticSubagentDefinitionResolver),
        subagent_spawn_input_codec: Arc::new(JsonSpawnSubagentInputCodec::new(io.clone())),
        subagent_spawn_limits: brassclaw_loop_support::SubagentSpawnLimits::default(),
        loop_exit_evidence: Arc::new(ThreadCheckpointLoopExitEvidencePort::new(
            fixture.thread_service.clone(),
            turn_state_store_dyn(&turn_store),
            turn_store,
        )),
        config: DefaultPlannedRuntimeConfig::default(),
        model_route_resolver: Some(model_route_resolver),
        cancellation_factory: Some(Arc::new(ReadyRunCancellationFactory::default())),
        input_queue: Some(Arc::new(EmptyHostInputQueue)),
        identity_context_source: Arc::new(EmptyIdentityContextSource),
        model_policy_guard: Some(Arc::new(NoOpPolicyGuard)),
        token_budget_mode: None,
        model_budget_accountant: Some(Arc::new(NoOpBudgetAccountant)),
        safety_context: Some(test_safety_context()),
        hook_dispatcher_builder_factory: None,
        hook_security_audit_sink: None,
        turn_event_sink: None,
        recipe_lookup: None,
        retrieval_lookup: None,
        orchestrator_lookup: None,
        message_text_resolver: None,
        interceptor_store: None,
        #[cfg(feature = "root-llm-provider")]
        sempai_gateway: None,
        #[cfg(feature = "root-llm-provider")]
        interceptor_mode: None,
        #[cfg(feature = "root-llm-provider")]
        proposal_sink: None,
        #[cfg(feature = "root-llm-provider")]
        system_bundle_source: None,
        monty_driver: None,
    })
    .expect("all product-live adapters should satisfy readiness");

    let resolved = composition
        .run_profile_resolver
        .resolve_run_profile(RunProfileResolutionRequest::interactive_default())
        .await
        .unwrap();
    assert_eq!(resolved.profile_id.as_str(), "reborn-planned-default");

    let host = composition
        .host_factory
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap();
    let host_dyn: &(dyn AgentLoopDriverHost + Send + Sync) = &host;
    let prompt_bundle = host_dyn
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: None,
            max_messages: Some(8),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();
    host_dyn
        .stream_model(LoopModelRequest {
            work_id: Some(brassclaw_turns::run_profile::ModelWorkId::new()),
            dispatch_policy: Default::default(),
            messages: prompt_bundle.messages,
            surface_version: None,
            model_preference: None,
            capability_view: None,
            resolved_messages: None,
        })
        .await
        .unwrap();
    let requests = fixture.gateway.requests();
    assert_eq!(requests.len(), 1);
    assert!(
        requests[0]
            .messages
            .iter()
            .any(|message| message.content == "test safety context")
    );
}

/// Build a fully-populated `DefaultPlannedRuntimeParts` for product-live
/// readiness gate tests. Callers below override individual fields with `None`
/// to assert the fail-closed branch fires.
async fn product_live_parts_for_gate_test(
    thread_label: &'static str,
) -> DefaultPlannedRuntimeParts<InMemoryTurnStateStore, RecordingGateway> {
    let fixture = HostFixture::new_unsubmitted(thread_label, "hello").await;
    let turn_store = Arc::new(InMemoryTurnStateStore::default());
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor("demo.allowed"),
    ])));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let capability_factory = Arc::new(TestHostRuntimeCapabilityFactory {
        runtime,
        visible_request: host_runtime_visible_request(&fixture, ["demo"]),
        io: io.clone(),
        milestone_sink: fixture.milestone_sink.clone(),
    });
    let model_route_resolver: Arc<dyn ModelRouteResolver> = Arc::new(
        StaticModelRouteResolver::new(ModelRoutePolicy::new(
            ModelSelectionMode::DeveloperAnyConfigured,
        ))
        .with_route(
            ModelSlot::Default,
            ModelRoute::new("nearai", "qwen3-coder").unwrap(),
        ),
    );
    DefaultPlannedRuntimeParts {
        turn_state: turn_store.clone(),
        thread_service: fixture.thread_service.clone() as Arc<dyn SessionThreadService>,
        thread_scope: fixture.thread_scope.clone(),
        model_gateway: fixture.gateway.clone(),
        checkpoint_state_store: fixture.checkpoint_state_store.clone(),
        loop_checkpoint_store: turn_store.clone(),
        milestone_sink: fixture.milestone_sink.clone(),
        capability_factory,
        capability_surface_resolver: Arc::new(StaticCapabilitySurfaceProfileResolver::new(
            CapabilityAllowSet::allowlist([CapabilityId::new("demo.allowed").unwrap()]),
        )),
        capability_result_writer: io.clone(),
        subagent_goal_store: Arc::new(InMemoryBoundedSubagentGoalStore::new()),
        subagent_gate_store: Arc::new(BoundedSubagentGateResolutionStore::new()),
        subagent_definition_resolver: Arc::new(StaticSubagentDefinitionResolver),
        subagent_spawn_input_codec: Arc::new(JsonSpawnSubagentInputCodec::new(io.clone())),
        subagent_spawn_limits: brassclaw_loop_support::SubagentSpawnLimits::default(),
        loop_exit_evidence: Arc::new(ThreadCheckpointLoopExitEvidencePort::new(
            fixture.thread_service.clone(),
            turn_state_store_dyn(&turn_store),
            turn_store,
        )),
        config: DefaultPlannedRuntimeConfig::default(),
        model_route_resolver: Some(model_route_resolver),
        cancellation_factory: Some(Arc::new(ReadyRunCancellationFactory::default())),
        input_queue: Some(Arc::new(EmptyHostInputQueue)),
        identity_context_source: Arc::new(EmptyIdentityContextSource),
        model_policy_guard: Some(Arc::new(NoOpPolicyGuard)),
        token_budget_mode: None,
        model_budget_accountant: Some(Arc::new(NoOpBudgetAccountant)),
        safety_context: Some(test_safety_context()),
        hook_dispatcher_builder_factory: None,
        hook_security_audit_sink: None,
        turn_event_sink: None,
        recipe_lookup: None,
        retrieval_lookup: None,
        orchestrator_lookup: None,
        message_text_resolver: None,
        interceptor_store: None,
        #[cfg(feature = "root-llm-provider")]
        sempai_gateway: None,
        #[cfg(feature = "root-llm-provider")]
        interceptor_mode: None,
        #[cfg(feature = "root-llm-provider")]
        proposal_sink: None,
        #[cfg(feature = "root-llm-provider")]
        system_bundle_source: None,
        monty_driver: None,
    }
}

#[tokio::test]
async fn product_live_runtime_fails_closed_without_model_policy_guard() {
    let mut parts = product_live_parts_for_gate_test("thread-gate-policy-guard").await;
    parts.model_policy_guard = None;
    let error = build_product_live_planned_runtime(parts)
        .err()
        .expect("missing model_policy_guard must fail closed");
    assert!(
        error.to_string().contains("model_policy_guard"),
        "error should name the missing component: {error}"
    );
}

#[tokio::test]
async fn product_live_runtime_fails_closed_without_model_budget_accountant() {
    let mut parts = product_live_parts_for_gate_test("thread-gate-budget-accountant").await;
    parts.model_budget_accountant = None;
    let error = build_product_live_planned_runtime(parts)
        .err()
        .expect("missing model_budget_accountant must fail closed");
    assert!(
        error.to_string().contains("model_budget_accountant"),
        "error should name the missing component: {error}"
    );
}

#[tokio::test]
async fn product_live_runtime_fails_closed_without_safety_context() {
    let mut parts = product_live_parts_for_gate_test("thread-gate-safety-context").await;
    parts.safety_context = None;
    let error = build_product_live_planned_runtime(parts)
        .err()
        .expect("missing safety_context must fail closed");
    assert!(
        error.to_string().contains("safety_context"),
        "error should name the missing component: {error}"
    );
}

#[tokio::test]
async fn text_only_host_factory_threads_model_route_snapshot_to_gateway() {
    let fixture = HostFixture::new("thread-host-model-route", "hello routed host").await;
    let route = ModelRoute::new("nearai", "qwen3-coder").unwrap();
    let resolver = Arc::new(
        StaticModelRouteResolver::new(ModelRoutePolicy::new(
            ModelSelectionMode::DeveloperAnyConfigured,
        ))
        .with_route(ModelSlot::Default, route),
    );
    let host = fixture
        .factory()
        .with_model_route_resolver(resolver)
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap();
    let host_dyn: &(dyn AgentLoopDriverHost + Send + Sync) = &host;
    let snapshot = host_dyn
        .run_context()
        .resolved_model_route
        .clone()
        .expect("factory should attach model route snapshot");

    host_dyn
        .stream_model(LoopModelRequest {
            work_id: Some(brassclaw_turns::run_profile::ModelWorkId::new()),
            dispatch_policy: Default::default(),
            messages: host_dyn
                .build_prompt_bundle(LoopPromptBundleRequest {
                    mode: PromptMode::TextOnly,
                    context_cursor: None,
                    surface_version: None,
                    checkpoint_state_ref: None,
                    max_messages: Some(8),
                    inline_messages: Vec::new(),
                    capability_view: None,
                    recipe_hint: None,
                })
                .await
                .unwrap()
                .messages,
            surface_version: None,
            model_preference: None,
            capability_view: None,
            resolved_messages: None,
        })
        .await
        .unwrap();

    let requests = fixture.gateway.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].resolved_model_route, Some(snapshot));
}

#[tokio::test]
async fn text_only_host_factory_reuses_existing_model_route_snapshot_without_reresolving() {
    let fixture = HostFixture::new("thread-host-model-route-reuse", "hello routed host").await;
    let persisted_route = ModelRoute::new("openrouter", "anthropic/claude-sonnet-4").unwrap();
    let replacement_route = ModelRoute::new("nearai", "qwen3-coder").unwrap();
    let resolver = Arc::new(
        StaticModelRouteResolver::new(
            ModelRoutePolicy::new(ModelSelectionMode::ManagedOnly)
                .with_approved_route(persisted_route.clone()),
        )
        .with_route(ModelSlot::Default, replacement_route),
    );
    let persisted_snapshot = LoopModelRouteSnapshot::new(
        "openrouter",
        "anthropic/claude-sonnet-4",
        "config:v1",
        "auth:v1",
    );
    let context = fixture
        .context
        .clone()
        .with_resolved_model_route(persisted_snapshot.clone());
    let mut claimed = fixture.claimed.clone();
    claimed.state.resolved_model_route = Some(persisted_snapshot.clone());

    let host = fixture
        .factory()
        .with_model_route_resolver(resolver)
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: claimed,
            loop_run_context: context,
        })
        .await
        .unwrap();

    let host_dyn: &(dyn AgentLoopDriverHost + Send + Sync) = &host;
    assert_eq!(
        host_dyn.run_context().resolved_model_route,
        Some(persisted_snapshot)
    );
}

#[tokio::test]
async fn text_only_host_factory_rejects_persisted_model_route_snapshot_without_resolver() {
    let fixture =
        HostFixture::new("thread-host-model-route-no-resolver", "hello routed host").await;
    let persisted_snapshot = LoopModelRouteSnapshot::new(
        "openrouter",
        "anthropic/claude-sonnet-4",
        "config:v1",
        "auth:v1",
    );
    let context = fixture
        .context
        .clone()
        .with_resolved_model_route(persisted_snapshot.clone());
    let mut claimed = fixture.claimed.clone();
    claimed.state.resolved_model_route = Some(persisted_snapshot);

    let error = fixture
        .factory()
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: claimed,
            loop_run_context: context,
        })
        .await
        .unwrap_err();

    assert!(
        error
            .to_string()
            .contains("model route resolver is required")
    );
}

#[tokio::test]
async fn text_only_host_factory_rejects_persisted_model_route_snapshot_denied_by_policy() {
    let fixture = HostFixture::new("thread-host-model-route-denied", "hello routed host").await;
    let allowed_route = ModelRoute::new("nearai", "qwen3-coder").unwrap();
    let resolver = Arc::new(
        StaticModelRouteResolver::new(
            ModelRoutePolicy::new(ModelSelectionMode::ManagedOnly)
                .with_approved_route(allowed_route.clone()),
        )
        .with_route(ModelSlot::Default, allowed_route),
    );
    let denied_snapshot = LoopModelRouteSnapshot::new(
        "openrouter",
        "anthropic/claude-sonnet-4",
        "config:v1",
        "auth:v1",
    );
    let context = fixture
        .context
        .clone()
        .with_resolved_model_route(denied_snapshot.clone());
    let mut claimed = fixture.claimed.clone();
    claimed.state.resolved_model_route = Some(denied_snapshot);

    let error = fixture
        .factory()
        .with_model_route_resolver(resolver)
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: claimed,
            loop_run_context: context,
        })
        .await
        .unwrap_err();

    assert!(error.to_string().contains("model route resolution failed"));
}

#[tokio::test]
async fn text_only_host_factory_rejects_unpersisted_context_model_route_snapshot() {
    let fixture = HostFixture::new("thread-host-model-route-injected", "hello routed host").await;
    let context = fixture
        .context
        .clone()
        .with_resolved_model_route(LoopModelRouteSnapshot::new(
            "openrouter",
            "anthropic/claude-sonnet-4",
            "config:v1",
            "auth:v1",
        ));

    let error = fixture
        .factory()
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: context,
        })
        .await
        .unwrap_err();

    assert!(error.to_string().contains("was not persisted"));
}

#[tokio::test]
async fn text_only_host_factory_rejects_mismatched_persisted_model_route_snapshot() {
    let fixture = HostFixture::new("thread-host-model-route-mismatch", "hello routed host").await;
    let context = fixture
        .context
        .clone()
        .with_resolved_model_route(LoopModelRouteSnapshot::new(
            "openrouter",
            "anthropic/claude-sonnet-4",
            "config:v1",
            "auth:v1",
        ));
    let mut claimed = fixture.claimed.clone();
    claimed.state.resolved_model_route = Some(LoopModelRouteSnapshot::new(
        "nearai",
        "qwen3-coder",
        "config:v1",
        "auth:v1",
    ));

    let error = fixture
        .factory()
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: claimed,
            loop_run_context: context,
        })
        .await
        .unwrap_err();

    assert!(error.to_string().contains("does not match claimed run"));
}

#[tokio::test]
async fn text_only_host_factory_rejects_invalid_persisted_model_route_snapshot() {
    let fixture = HostFixture::new("thread-host-model-route-invalid", "hello routed host").await;
    let invalid_snapshot = LoopModelRouteSnapshot::new(
        "openrouter",
        "anthropic/secret-model",
        "config:v1",
        "auth:v1",
    );
    let context = fixture
        .context
        .clone()
        .with_resolved_model_route(invalid_snapshot.clone());
    let mut claimed = fixture.claimed.clone();
    claimed.state.resolved_model_route = Some(invalid_snapshot);

    let error = fixture
        .factory()
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: claimed,
            loop_run_context: context,
        })
        .await
        .unwrap_err();

    assert!(error.to_string().contains("forbidden marker"));
}

#[tokio::test]
async fn text_only_host_factory_fails_fast_when_model_route_snapshot_required_without_resolver() {
    let fixture = HostFixture::new("thread-host-model-route-required", "hello routed host").await;
    let error = fixture
        .factory_with_config(TextOnlyLoopHostConfig {
            max_messages: 8,
            require_model_route_snapshot: true,
        })
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap_err();

    assert!(
        error
            .to_string()
            .contains("model route resolver is required")
    );
}

#[tokio::test]
async fn text_only_host_e2e_flow_persists_checkpoint_mapping_in_turn_state_store() {
    let fixture = HostFixture::new("thread-host-turn-state-e2e", "hello durable host").await;
    let turn_state_store = Arc::new(InMemoryTurnStateStore::default());
    let host = fixture
        .factory_with_loop_checkpoint_store(turn_state_store.clone())
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap();
    let host_dyn: &(dyn AgentLoopDriverHost + Send + Sync) = &host;

    let surface = host_dyn
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();
    let surface_version = surface.version.clone();
    let prompt_bundle = host_dyn
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: Some(surface_version.clone()),
            checkpoint_state_ref: None,
            max_messages: Some(8),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();
    let model_response = host_dyn
        .stream_model(LoopModelRequest {
            work_id: Some(brassclaw_turns::run_profile::ModelWorkId::new()),
            dispatch_policy: Default::default(),
            messages: prompt_bundle.messages,
            surface_version: Some(surface_version.clone()),
            model_preference: None,
            capability_view: None,
            resolved_messages: None,
        })
        .await
        .unwrap();
    let ParentLoopOutput::AssistantReply(reply) = model_response.output else {
        panic!("expected assistant reply");
    };
    host_dyn
        .finalize_assistant_message(FinalizeAssistantMessage { reply })
        .await
        .unwrap();
    let gateway_requests = fixture.gateway.requests();
    assert_eq!(gateway_requests.len(), 1);
    assert_eq!(gateway_requests[0].run_id, fixture.context.run_id);
    assert_eq!(gateway_requests[0].turn_id, fixture.context.turn_id);
    assert_eq!(
        gateway_requests[0].surface_version.as_ref(),
        Some(&surface_version)
    );

    let checkpoint_state = fixture
        .stage_checkpoint_state(LoopCheckpointKind::BeforeBlock, b"durable resume bytes")
        .await;
    let checkpoint_id = host_dyn
        .checkpoint(LoopCheckpointRequest {
            kind: LoopCheckpointKind::BeforeBlock,
            state_ref: checkpoint_state.state_ref.clone(),
            gate_ref: None,
        })
        .await
        .unwrap();

    let snapshot = turn_state_store.persistence_snapshot();
    assert_eq!(snapshot.loop_checkpoints.len(), 1);
    let reopened = InMemoryTurnStateStore::from_persistence_snapshot(
        snapshot,
        InMemoryTurnStateStoreLimits::default(),
    )
    .unwrap();
    let checkpoint_record = reopened
        .get_loop_checkpoint(GetLoopCheckpointRequest {
            scope: fixture.context.scope.clone(),
            turn_id: fixture.context.turn_id,
            run_id: fixture.context.run_id,
            checkpoint_id,
        })
        .await
        .unwrap()
        .expect("checkpoint id should survive turn-state reload");
    assert_eq!(checkpoint_record.state_ref, checkpoint_state.state_ref);

    let history = fixture
        .thread_service
        .list_thread_history(ThreadHistoryRequest {
            scope: fixture.thread_scope.clone(),
            thread_id: fixture.thread_id.clone(),
        })
        .await
        .unwrap();
    assert!(history.messages.iter().any(|message| {
        message.kind == MessageKind::Assistant
            && message.status == MessageStatus::Finalized
            && message.content.as_deref() == Some("model says hi")
    }));
}

#[tokio::test]
async fn text_only_host_prompt_accepts_empty_surface_version() {
    let fixture = HostFixture::new("thread-host-prompt-surface", "hello reborn").await;
    let host = fixture.build_host().await;
    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();

    let prompt_bundle = host
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: Some(surface.version),
            checkpoint_state_ref: None,
            max_messages: Some(8),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();

    assert_eq!(prompt_bundle.messages.len(), 2);
}

#[tokio::test]
async fn text_only_host_prompt_rejects_stale_surface_version() {
    let fixture = HostFixture::new("thread-host-prompt-stale", "hello reborn").await;
    let host = fixture.build_host().await;

    let error = host
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: Some(CapabilitySurfaceVersion::new("stale:v1").unwrap()),
            checkpoint_state_ref: None,
            max_messages: Some(8),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap_err();

    assert_eq!(error.kind, AgentLoopHostErrorKind::StaleSurface);
}

#[tokio::test]
async fn text_only_host_prompt_rejects_codeact_mode_and_zero_budget() {
    let fixture = HostFixture::new("thread-host-prompt-mode", "hello reborn").await;
    let host = fixture.build_host().await;

    let codeact = host
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::CodeAct,
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: None,
            max_messages: Some(8),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap_err();
    assert_eq!(codeact.kind, AgentLoopHostErrorKind::PolicyDenied);

    let zero_budget = host
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: None,
            max_messages: Some(0),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap_err();
    assert_eq!(zero_budget.kind, AgentLoopHostErrorKind::BudgetExceeded);
}

#[tokio::test]
async fn text_only_host_prompt_materializes_inline_messages() {
    let fixture = HostFixture::new("thread-host-prompt-inline", "hello reborn").await;
    let host = fixture.build_host().await;

    let prompt_bundle = host
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: None,
            max_messages: Some(8),
            capability_view: None,
            inline_messages: vec![LoopInlineMessage {
                role: LoopInlineMessageRole::User,
                safe_body: LoopSafeSummary::new("safe inline nudge").unwrap(),
            }],
            recipe_hint: None,
        })
        .await
        .unwrap();

    // Inline messages come after identity/context messages in the bundle.
    // Find by prefix rather than assuming index 0.
    let inline_msg = prompt_bundle
        .messages
        .iter()
        .find(|m| m.content_ref.as_str().starts_with("msg:inline.user."))
        .expect("bundle should contain an inline user message");
    assert_eq!(inline_msg.role, "user");
    assert!(fixture.gateway.requests().is_empty());
}

#[tokio::test]
async fn text_only_host_prompt_rejects_foreign_context_and_checkpoint_refs() {
    let fixture = HostFixture::new("thread-host-prompt-scope-refs", "hello reborn").await;
    let host = fixture.build_host().await;
    let other_context = LoopRunContext::new(
        fixture.context.scope.clone(),
        fixture.context.turn_id,
        TurnRunId::new(),
        fixture.context.resolved_run_profile.clone(),
    );

    let foreign_cursor = host
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: Some(LoopInputCursor::from_host_token(
                &other_context,
                LoopInputCursorToken::new("input-cursor:foreign-prompt").unwrap(),
            )),
            surface_version: None,
            checkpoint_state_ref: None,
            max_messages: Some(8),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap_err();
    assert_eq!(foreign_cursor.kind, AgentLoopHostErrorKind::ScopeMismatch);

    let foreign_checkpoint = host
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: Some(LoopCheckpointStateRef::new("checkpoint:foreign").unwrap()),
            max_messages: Some(8),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap_err();
    assert_eq!(
        foreign_checkpoint.kind,
        AgentLoopHostErrorKind::ScopeMismatch
    );

    let malformed_checkpoint = host
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: Some(
                LoopCheckpointStateRef::new(format!("checkpoint:{}:bad!", fixture.context.run_id))
                    .unwrap(),
            ),
            max_messages: Some(8),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap_err();
    assert_eq!(
        malformed_checkpoint.kind,
        AgentLoopHostErrorKind::InvalidInvocation
    );
}

#[tokio::test]
async fn text_only_host_factory_rejects_scope_mismatch() {
    let fixture = HostFixture::new("thread-host-scope", "hello").await;
    let mut wrong_context = fixture.context.clone();
    wrong_context.run_id = TurnRunId::new();

    let error = fixture
        .factory()
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: wrong_context,
        })
        .await
        .unwrap_err();

    assert!(error.to_string().contains("claimed run"));
}

#[tokio::test]
async fn text_only_host_factory_rejects_non_running_claimed_run() {
    let fixture = HostFixture::new("thread-host-non-running", "hello").await;
    let mut claimed = fixture.claimed.clone();
    claimed.state.status = TurnStatus::Queued;

    let error = fixture
        .factory()
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: claimed,
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap_err();

    assert!(error.to_string().contains("must be running"));
}

#[tokio::test]
async fn text_only_host_factory_threads_identity_source_to_prompt_and_model() {
    let fixture = HostFixture::new("thread-host-identity", "hello reborn").await;
    let source = Arc::new(StaticIdentityContextSource::new(vec![trusted_identity(
        "AGENTS.md",
        "factory identity content",
        IdentityApplicability::Always,
    )]));
    let host = fixture
        .factory()
        .with_identity_context_source(source)
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap();
    let host_dyn: &(dyn AgentLoopDriverHost + Send + Sync) = &host;

    let surface = host_dyn
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();
    let prompt_bundle = host_dyn
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: Some(surface.version.clone()),
            checkpoint_state_ref: None,
            max_messages: Some(8),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();

    assert_eq!(prompt_bundle.messages[0].role, "system");
    assert!(
        prompt_bundle.messages[0]
            .content_ref
            .as_str()
            .starts_with("msg:identity.agents.md.")
    );

    host_dyn
        .stream_model(LoopModelRequest {
            work_id: Some(brassclaw_turns::run_profile::ModelWorkId::new()),
            dispatch_policy: Default::default(),
            messages: prompt_bundle.messages,
            surface_version: Some(surface.version),
            model_preference: None,
            capability_view: None,
            resolved_messages: None,
        })
        .await
        .unwrap();

    let requests = fixture.gateway.requests();
    assert!(
        requests[0]
            .messages
            .iter()
            .any(|message| message.content == "factory identity content")
    );
}

#[tokio::test]
async fn text_only_host_factory_excludes_personal_identity_when_profile_excludes_it() {
    let fixture = HostFixture::new("thread-host-personal-excluded", "hello reborn").await;
    assert_eq!(
        fixture.context.resolved_run_profile.personal_context_policy,
        PersonalContextPolicy::Excluded
    );
    let source = Arc::new(StaticIdentityContextSource::new(vec![trusted_identity(
        "USER.md",
        "private user profile",
        IdentityApplicability::OnPersonalContextAllowed,
    )]));
    let host = fixture
        .factory()
        .with_identity_context_source(source)
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap();
    let host_dyn: &(dyn AgentLoopDriverHost + Send + Sync) = &host;

    let prompt_bundle = host_dyn
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: None,
            max_messages: Some(8),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();

    assert_eq!(prompt_bundle.identity_message_count, 0);
    assert!(
        prompt_bundle
            .messages
            .iter()
            .all(|message| !message.content_ref.as_str().starts_with("msg:identity."))
    );
}

#[tokio::test]
async fn text_only_host_default_cancellation_factory_observes_durable_cancel_request() {
    let fixture = HostFixture::new("thread-host-default-cancel", "hello").await;
    let mut durable_state = fixture.claimed.state.clone();
    durable_state.status = TurnStatus::CancelRequested;
    let factory = RebornLoopDriverHostFactory::new(
        Arc::clone(&fixture.thread_service),
        fixture.thread_scope.clone(),
        Arc::clone(&fixture.gateway),
        fixture.checkpoint_state_store.clone(),
        Arc::new(StaticTurnStateStore::new(durable_state)),
        fixture.loop_checkpoint_store.clone(),
        fixture.milestone_sink.clone(),
        TextOnlyLoopHostConfig {
            max_messages: 8,
            require_model_route_snapshot: false,
        },
        InstructionSafetyContext::local_development_noop(),
    );

    assert!(factory.cancellation_observation_kind().is_live_capable());
    let host = factory
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap();

    let signal = host.observe_cancellation().expect("cancel signal");
    assert_eq!(signal.reason_kind, LoopCancelReasonKind::UserRequested);
}

#[tokio::test]
async fn text_only_host_factory_rejects_thread_scope_mismatch() {
    let fixture = HostFixture::new("thread-host-thread-scope-mismatch", "hello").await;
    let wrong_scope = ThreadScope {
        tenant_id: TenantId::new("tenant-other").unwrap(),
        ..fixture.thread_scope.clone()
    };
    let factory = RebornLoopDriverHostFactory::new(
        Arc::clone(&fixture.thread_service),
        wrong_scope,
        Arc::clone(&fixture.gateway),
        fixture.checkpoint_state_store.clone(),
        fixture.turn_state_store.clone(),
        fixture.loop_checkpoint_store.clone(),
        fixture.milestone_sink.clone(),
        TextOnlyLoopHostConfig {
            max_messages: 8,
            require_model_route_snapshot: false,
        },
        InstructionSafetyContext::local_development_noop(),
    );

    let error = factory
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap_err();

    assert!(error.to_string().contains("thread scope"));
}

#[tokio::test]
async fn text_only_host_factory_rejects_agentless_turn_scope() {
    let fixture = HostFixture::new("thread-host-agentless-scope", "hello").await;
    let mut context = fixture.context.clone();
    context.scope.agent_id = None;
    let mut claimed = fixture.claimed.clone();
    claimed.state.scope = context.scope.clone();

    let error = fixture
        .factory()
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: claimed,
            loop_run_context: context,
        })
        .await
        .unwrap_err();

    assert!(error.to_string().contains("agent-scoped thread"));
}

#[tokio::test]
async fn text_only_host_factory_rejects_persisted_profile_identity_mismatch() {
    let fixture = HostFixture::new("thread-host-profile-mismatch", "hello").await;
    let mut claimed = fixture.claimed.clone();
    claimed.state.resolved_run_profile_version = RunProfileVersion::new(MISMATCHED_PROFILE_VERSION);

    let error = fixture
        .factory()
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: claimed,
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap_err();

    assert!(error.to_string().contains("profile identity"));
}

#[tokio::test]
async fn text_only_host_factory_rejects_loop_driver_identity_mismatch() {
    let fixture = HostFixture::new("thread-host-driver-mismatch", "hello").await;
    let mut wrong_context = fixture.context.clone();
    wrong_context.loop_driver_id = LoopDriverId::new("other_loop_driver").unwrap();

    let error = fixture
        .factory()
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: wrong_context,
        })
        .await
        .unwrap_err();

    assert!(error.to_string().contains("driver identity"));
}

#[tokio::test]
async fn no_extra_loop_input_port_rejects_foreign_cursor() {
    let fixture = HostFixture::new("thread-host-input", "hello").await;
    let host = fixture.build_host().await;
    let other_context = LoopRunContext::new(
        fixture.context.scope.clone(),
        fixture.context.turn_id,
        TurnRunId::new(),
        fixture.context.resolved_run_profile.clone(),
    );

    let error = host
        .poll_inputs(
            LoopInputCursor::from_host_token(
                &other_context,
                LoopInputCursorToken::new("input-cursor:foreign").unwrap(),
            ),
            8,
        )
        .await
        .unwrap_err();

    assert_eq!(error.kind, AgentLoopHostErrorKind::ScopeMismatch);
}

#[tokio::test]
async fn no_extra_loop_input_port_accepts_empty_ack_batch() {
    let fixture = HostFixture::new("thread-host-input-ack", "hello").await;
    let host = fixture.build_host().await;

    host.ack_inputs(Vec::new()).await.unwrap();
}

#[tokio::test]
async fn no_extra_loop_input_port_rejects_unissued_ack_token() {
    let fixture = HostFixture::new("thread-host-input-ack-forged", "hello").await;
    let host = fixture.build_host().await;

    let error = host
        .ack_inputs(vec![LoopInputAckToken::new("input-ack:forged").unwrap()])
        .await
        .unwrap_err();

    assert_eq!(error.kind, AgentLoopHostErrorKind::InvalidInvocation);
}

/// Regression test for the `with_input_queue` factory composition path.
///
/// Proves that `RebornLoopDriverHostFactory::with_input_queue` actually wires the
/// provided `HostInputQueue` into the host's `LoopInputPort` — i.e. the factory
/// does not silently drop the queue. If the wiring were ever broken, `poll_inputs`
/// would return an empty batch (the `NoExtraLoopInputPort` default) instead of
/// delivering the steering message.
#[tokio::test]
async fn input_queue_wired_through_factory_drains_steering_message() {
    let fixture = HostFixture::new("thread-host-input-queue-factory", "hello input queue").await;

    let steering_ref = LoopMessageRef::new("msg:steering-factory-test").unwrap();
    let queue = Arc::new(SingleMessageQueue::new(LoopInput::Steering {
        message_ref: steering_ref.clone(),
    }));

    let host = fixture
        .factory()
        .with_input_queue(queue as Arc<dyn HostInputQueue>)
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap();

    let batch = host
        .poll_inputs(LoopInputCursor::origin_for_run(&fixture.context), 8)
        .await
        .unwrap();

    assert_eq!(
        batch.inputs,
        vec![LoopInput::Steering {
            message_ref: steering_ref
        }],
        "factory should wire input_queue into the host's LoopInputPort"
    );
    assert_eq!(batch.input_acks.len(), 1, "one ack token should be issued");
}

/// A minimal in-memory `HostInputQueue` that serves exactly one input item,
/// then returns empty batches.
struct SingleMessageQueue {
    input: Mutex<Option<LoopInput>>,
}

impl SingleMessageQueue {
    fn new(input: LoopInput) -> Self {
        Self {
            input: Mutex::new(Some(input)),
        }
    }
}

#[async_trait]
impl HostInputQueue for SingleMessageQueue {
    async fn next_after(
        &self,
        _run_id: TurnRunId,
        after: brassclaw_turns::run_profile::LoopInputCursorToken,
        _limit: usize,
    ) -> Result<HostInputBatch, HostInputQueueError> {
        let pending = self.input.lock().expect("queue lock").take();
        match pending {
            Some(input) => {
                let cursor =
                    brassclaw_turns::run_profile::LoopInputCursorToken::new("input-cursor:1")
                        .unwrap();
                let ack_token =
                    brassclaw_turns::run_profile::LoopInputAckToken::new("input-ack:1").unwrap();
                Ok(HostInputBatch {
                    inputs: vec![HostInputEnvelope {
                        input,
                        cursor: cursor.clone(),
                        ack_token,
                    }],
                    next_cursor: cursor,
                })
            }
            None => Ok(HostInputBatch {
                inputs: Vec::new(),
                next_cursor: after,
            }),
        }
    }

    async fn ack_consumed(
        &self,
        _run_id: TurnRunId,
        _tokens: Vec<brassclaw_turns::run_profile::LoopInputAckToken>,
    ) -> Result<(), HostInputQueueError> {
        Ok(())
    }
}

#[tokio::test]
async fn text_only_host_checkpoint_port_persists_ref_without_public_payload() {
    let fixture = HostFixture::new("thread-host-checkpoint", "hello").await;
    let host = fixture.build_host().await;
    let checkpoint_state = fixture
        .stage_checkpoint_state(
            LoopCheckpointKind::BeforeSideEffect,
            b"RAW_CHECKPOINT_PAYLOAD sk-secret /host/path tool_input",
        )
        .await;

    let checkpoint_id = host
        .checkpoint(LoopCheckpointRequest {
            kind: LoopCheckpointKind::BeforeSideEffect,
            state_ref: checkpoint_state.state_ref.clone(),
            gate_ref: None,
        })
        .await
        .unwrap();
    let checkpoint_record = fixture
        .loop_checkpoint_store
        .get_loop_checkpoint(GetLoopCheckpointRequest {
            scope: fixture.context.scope.clone(),
            turn_id: fixture.context.turn_id,
            run_id: fixture.context.run_id,
            checkpoint_id,
        })
        .await
        .unwrap()
        .expect("returned checkpoint id should resolve to staged state ref");
    assert_eq!(checkpoint_record.state_ref, checkpoint_state.state_ref);
    assert!(
        fixture
            .checkpoint_state_store
            .get_checkpoint_state(GetCheckpointStateRequest {
                scope: fixture.context.scope.clone(),
                turn_id: fixture.context.turn_id,
                run_id: fixture.context.run_id,
                state_ref: checkpoint_record.state_ref,
                schema_id: fixture.context.checkpoint_schema_id.clone(),
                schema_version: fixture.context.checkpoint_schema_version,
                kind: LoopCheckpointKind::BeforeSideEffect,
            })
            .await
            .unwrap()
            .is_some()
    );

    let wire = format!(
        "{}{}",
        serde_json::to_string(&checkpoint_id).unwrap(),
        serde_json::to_string(&fixture.milestones()).unwrap()
    );
    for forbidden in [
        "RAW_CHECKPOINT_PAYLOAD",
        "sk-secret",
        "/host/path",
        "tool_input",
    ] {
        assert!(
            !wire.contains(forbidden),
            "public checkpoint wire leaked {forbidden}"
        );
    }
}

#[tokio::test]
async fn text_only_host_checkpoint_port_rejects_foreign_state_ref() {
    let fixture = HostFixture::new("thread-host-checkpoint-foreign", "hello").await;
    let host = fixture.build_host().await;
    let foreign = HostFixture::new("thread-host-checkpoint-other", "hello").await;
    let foreign_state = foreign
        .stage_checkpoint_state(LoopCheckpointKind::BeforeModel, b"foreign state")
        .await;

    let error = host
        .checkpoint(LoopCheckpointRequest {
            kind: LoopCheckpointKind::BeforeModel,
            state_ref: foreign_state.state_ref,
            gate_ref: None,
        })
        .await
        .unwrap_err();

    assert_eq!(error.kind, AgentLoopHostErrorKind::CheckpointRejected);
}

#[tokio::test]
async fn text_only_host_checkpoint_port_rejects_kind_mismatch() {
    let fixture = HostFixture::new("thread-host-checkpoint-kind", "hello").await;
    let host = fixture.build_host().await;
    let state = fixture
        .stage_checkpoint_state(LoopCheckpointKind::BeforeModel, b"model checkpoint")
        .await;

    let error = host
        .checkpoint(LoopCheckpointRequest {
            kind: LoopCheckpointKind::BeforeSideEffect,
            state_ref: state.state_ref,
            gate_ref: None,
        })
        .await
        .unwrap_err();

    assert_eq!(error.kind, AgentLoopHostErrorKind::CheckpointRejected);
}

#[tokio::test]
async fn text_only_host_checkpoint_port_maps_store_failures_to_unavailable() {
    let fixture = HostFixture::new("thread-host-checkpoint-store-error", "hello").await;
    let factory = fixture.factory_with_loop_checkpoint_store(Arc::new(FailingLoopCheckpointStore));
    let host = factory
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap();
    let state = fixture
        .stage_checkpoint_state(LoopCheckpointKind::BeforeBlock, b"state before store error")
        .await;

    let error = host
        .checkpoint(LoopCheckpointRequest {
            kind: LoopCheckpointKind::BeforeBlock,
            state_ref: state.state_ref,
            gate_ref: None,
        })
        .await
        .unwrap_err();

    assert_eq!(error.kind, AgentLoopHostErrorKind::Unavailable);
}

#[tokio::test]
async fn text_only_host_stage_checkpoint_payload_returns_ref_usable_by_checkpoint() {
    let fixture = HostFixture::new("thread-host-stage-payload", "hello").await;
    let host = fixture.build_host().await;
    let host_dyn: &(dyn AgentLoopDriverHost + Send + Sync) = &host;

    // Two-step write: stage payload bytes, then write metadata referencing
    // the returned state ref. The kind must round-trip through both calls or
    // the read-side will reject the staged payload on resume.
    let state_ref = host_dyn
        .stage_checkpoint_payload(StageCheckpointPayloadRequest {
            kind: LoopCheckpointKind::BeforeSideEffect,
            schema_id: fixture.context.checkpoint_schema_id.as_str().to_string(),
            payload: b"durable resume bytes".to_vec(),
        })
        .await
        .expect("stage_checkpoint_payload should succeed for matching schema_id");

    // The returned ref must be run-scoped: `checkpoint:{run_id}:{token}`.
    assert!(
        state_ref.is_for_run(&fixture.context),
        "stage_checkpoint_payload must return a run-scoped LoopCheckpointStateRef"
    );

    let checkpoint_id = host_dyn
        .checkpoint(LoopCheckpointRequest {
            kind: LoopCheckpointKind::BeforeSideEffect,
            state_ref: state_ref.clone(),
            gate_ref: None,
        })
        .await
        .expect("checkpoint should accept the staged state_ref");

    let stored = fixture
        .loop_checkpoint_store
        .get_loop_checkpoint(GetLoopCheckpointRequest {
            scope: fixture.context.scope.clone(),
            turn_id: fixture.context.turn_id,
            run_id: fixture.context.run_id,
            checkpoint_id,
        })
        .await
        .unwrap()
        .expect("checkpoint id should resolve to the staged state ref");
    assert_eq!(stored.state_ref, state_ref);
    assert_eq!(stored.kind, LoopCheckpointKind::BeforeSideEffect);

    // The underlying state store indexes by the un-scoped `checkpoint:{token}`
    // key (generated by `new_state_ref`). Reconstruct it for the direct store
    // lookup: strip `checkpoint:{run_id}:` to get the token, then prefix with
    // `checkpoint:`.
    let run_scoped_prefix = format!("checkpoint:{}:", fixture.context.run_id);
    let token = state_ref
        .as_str()
        .strip_prefix(&run_scoped_prefix)
        .expect("state_ref should start with the run-scoped prefix");
    let store_ref = LoopCheckpointStateRef::new(format!("checkpoint:{token}"))
        .expect("store key must be a valid LoopCheckpointStateRef");

    // The read-side `get_checkpoint_state` authenticates `(state_ref, kind)`
    // together, so a kind mismatch must reject the staged payload.
    let with_correct_kind = fixture
        .checkpoint_state_store
        .get_checkpoint_state(GetCheckpointStateRequest {
            scope: fixture.context.scope.clone(),
            turn_id: fixture.context.turn_id,
            run_id: fixture.context.run_id,
            state_ref: store_ref.clone(),
            schema_id: fixture.context.checkpoint_schema_id.clone(),
            schema_version: fixture.context.checkpoint_schema_version,
            kind: LoopCheckpointKind::BeforeSideEffect,
        })
        .await
        .unwrap();
    assert!(with_correct_kind.is_some());

    let with_wrong_kind = fixture
        .checkpoint_state_store
        .get_checkpoint_state(GetCheckpointStateRequest {
            scope: fixture.context.scope.clone(),
            turn_id: fixture.context.turn_id,
            run_id: fixture.context.run_id,
            state_ref: store_ref,
            schema_id: fixture.context.checkpoint_schema_id.clone(),
            schema_version: fixture.context.checkpoint_schema_version,
            kind: LoopCheckpointKind::BeforeModel,
        })
        .await
        .unwrap();
    assert!(with_wrong_kind.is_none());
}

#[tokio::test]
async fn text_only_host_stage_checkpoint_payload_rejects_foreign_schema_id() {
    let fixture = HostFixture::new("thread-host-stage-foreign-schema", "hello").await;
    let host = fixture.build_host().await;
    let host_dyn: &(dyn AgentLoopDriverHost + Send + Sync) = &host;

    let error = host_dyn
        .stage_checkpoint_payload(StageCheckpointPayloadRequest {
            kind: LoopCheckpointKind::BeforeModel,
            schema_id: "some_other_schema_v1".to_string(),
            payload: b"payload bytes".to_vec(),
        })
        .await
        .expect_err("staging with a foreign schema_id must be rejected");
    assert_eq!(error.kind, AgentLoopHostErrorKind::CheckpointRejected);
}

#[tokio::test]
async fn text_only_host_prompt_bundle_includes_surface_metadata_and_still_streams_model() {
    let fixture = HostFixture::new("thread-host-surface-prompt", "hello").await;
    let capability_id = CapabilityId::new("demo.echo").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(capability_id.as_str()),
    ])));
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime,
        fixture.context.clone(),
        host_runtime_visible_request(&fixture, ["demo"]),
        Arc::new(InMemoryCapabilityIo::default()),
        Arc::new(InMemoryCapabilityIo::default()),
        fixture.milestone_sink.clone(),
    );
    let host = fixture
        .factory()
        .build_text_only_host_with_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
        )
        .await
        .unwrap();

    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();
    let prompt_bundle = host
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: Some(surface.version.clone()),
            checkpoint_state_ref: None,
            max_messages: Some(8),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();

    assert!(prompt_bundle.instruction_fingerprint.is_some());
    assert_eq!(prompt_bundle.surface_version, Some(surface.version.clone()));
    assert_eq!(prompt_bundle.messages.len(), 3);

    host.stream_model(LoopModelRequest {
        work_id: Some(brassclaw_turns::run_profile::ModelWorkId::new()),
        dispatch_policy: Default::default(),
        messages: prompt_bundle.messages,
        surface_version: Some(surface.version),
        model_preference: None,
        capability_view: None,
        resolved_messages: None,
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn text_only_host_routes_capability_invocation_through_host_runtime() {
    let fixture = HostFixture::new("thread-host-runtime-capability", "hello").await;
    let capability_id = CapabilityId::new("demo.echo").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(capability_id.as_str()),
    ])));
    runtime.push_outcome(RuntimeCapabilityOutcome::Completed(Box::new(
        RuntimeCapabilityCompleted {
            capability_id: capability_id.clone(),
            output: json!({"echoed": true}),
            display_preview: None,
            usage: ResourceUsage::default(),
        },
    )));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let input_ref = CapabilityInputRef::new("input:echo-request").unwrap();
    io.put_input(input_ref.clone(), json!({"message": "hello tool"}));

    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime.clone(),
        fixture.context.clone(),
        host_runtime_visible_request(&fixture, ["demo"]),
        io.clone(),
        io.clone(),
        fixture.milestone_sink.clone(),
    );
    let host = fixture
        .factory()
        .build_text_only_host_with_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
        )
        .await
        .unwrap();

    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();
    assert!(
        surface
            .descriptors
            .iter()
            .any(|descriptor| descriptor.capability_id == capability_id)
    );

    let outcome = host
        .invoke_capability(CapabilityInvocation {
            surface_version: surface.version.clone(),
            capability_id: capability_id.clone(),
            input_ref,
        })
        .await
        .unwrap();

    let CapabilityOutcome::Completed(message) = outcome else {
        panic!("expected completed capability outcome");
    };
    assert!(message.result_ref.as_str().starts_with("result:"));
    assert_eq!(message.safe_summary, "capability completed");
    let invocations = runtime.invocations();
    assert_eq!(invocations.len(), 1);
    assert_eq!(invocations[0].capability_id, capability_id);
    assert_eq!(invocations[0].input, json!({"message": "hello tool"}));
    assert_eq!(io.results(), vec![(capability_id, json!({"echoed": true}))]);
    assert!(fixture.milestone_names().contains(&"capability_invoked"));
}

#[tokio::test]
async fn text_only_host_profiled_capabilities_filter_surface_and_invocation() {
    let fixture = HostFixture::new("thread-host-runtime-capability-profile", "hello").await;
    let allowed_id = CapabilityId::new("demo.allowed").unwrap();
    let denied_id = CapabilityId::new("demo.denied").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(allowed_id.as_str()),
        capability_descriptor(denied_id.as_str()),
    ])));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime.clone(),
        fixture.context.clone(),
        host_runtime_visible_request(&fixture, ["demo"]),
        io.clone(),
        io,
        fixture.milestone_sink.clone(),
    );
    let resolver = Arc::new(StaticCapabilitySurfaceProfileResolver::new(
        CapabilityAllowSet::allowlist([allowed_id.clone()]),
    ));

    let host = fixture
        .factory()
        .build_text_only_host_with_profiled_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
            resolver,
        )
        .await
        .unwrap();

    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();
    let _descriptor = only_runtime_surface_descriptor(&surface, &allowed_id);

    let outcome = host
        .invoke_capability(CapabilityInvocation {
            surface_version: surface.version,
            capability_id: denied_id,
            input_ref: CapabilityInputRef::new("input:denied-profile").unwrap(),
        })
        .await
        .unwrap();

    assert!(matches!(
        outcome,
        CapabilityOutcome::Denied(denied)
            if denied.reason_kind.as_str() == "surface_profile_denied"
    ));
    assert!(runtime.invocations().is_empty());
}

// Fix 4 (henrypark): composition test — host profile filter wins over strategy `All`.
// This gates the host-wiring/cutover boundary: when the host-level CapabilitySurfaceProfileFilter
// restricts to only `tool_a`, invoking `tool_b` must be denied even though the strategy
// (via `CapabilityAllowSet::All`) would normally permit everything.
#[tokio::test]
async fn default_strategy_filter_all_loses_to_host_profile_filter() {
    let fixture = HostFixture::new("thread-host-profile-filter-wins", "hello").await;
    let tool_a_id = CapabilityId::new("demo.tool_a").unwrap();
    let tool_b_id = CapabilityId::new("demo.tool_b").unwrap();

    // The host runtime exposes both capabilities.
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(tool_a_id.as_str()),
        capability_descriptor(tool_b_id.as_str()),
    ])));
    let io = Arc::new(InMemoryCapabilityIo::default());

    // Build a raw capability port wired to the host runtime (no profile filter yet).
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime.clone(),
        fixture.context.clone(),
        host_runtime_visible_request(&fixture, ["demo"]),
        io.clone(),
        io,
        fixture.milestone_sink.clone(),
    );

    // The profile resolver only allows tool_a — this is the host-level filter.
    // The strategy effectively resolves to `CapabilityAllowSet::All` for any
    // capability not explicitly blocked, but the host filter wraps the port and
    // takes precedence.
    let resolver = Arc::new(StaticCapabilitySurfaceProfileResolver::new(
        CapabilityAllowSet::allowlist([tool_a_id.clone()]),
    ));

    let host = fixture
        .factory()
        .build_text_only_host_with_profiled_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
            resolver,
        )
        .await
        .unwrap();

    // Surface should only expose tool_a (host filter applied).
    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();
    let _descriptor = only_runtime_surface_descriptor(&surface, &tool_a_id);

    // Invoking tool_b must be denied — the host profile filter wins over the
    // strategy's implicit `All` permit.
    let outcome = host
        .invoke_capability(CapabilityInvocation {
            surface_version: surface.version,
            capability_id: tool_b_id,
            input_ref: CapabilityInputRef::new("input:tool-b-denied").unwrap(),
        })
        .await
        .unwrap();

    assert!(
        matches!(
            &outcome,
            CapabilityOutcome::Denied(denied)
                if denied.reason_kind.as_str() == "surface_profile_denied"
        ),
        "expected surface_profile_denied, got {outcome:?}"
    );
    // The host runtime must not have been called for the denied invocation.
    assert!(
        runtime.invocations().is_empty(),
        "host runtime must not be invoked for a profile-denied capability"
    );
}

#[tokio::test]
async fn text_only_host_uses_fresh_execution_context_per_capability_invocation() {
    let fixture = HostFixture::new("thread-host-runtime-capability-context", "hello").await;
    let capability_id = CapabilityId::new("demo.echo").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(capability_id.as_str()),
    ])));
    for output in [json!({"call": 1}), json!({"call": 2})] {
        runtime.push_outcome(RuntimeCapabilityOutcome::Completed(Box::new(
            RuntimeCapabilityCompleted {
                capability_id: capability_id.clone(),
                output,
                display_preview: None,
                usage: ResourceUsage::default(),
            },
        )));
    }
    let io = Arc::new(InMemoryCapabilityIo::default());
    let first_input = CapabilityInputRef::new("input:first-call").unwrap();
    let second_input = CapabilityInputRef::new("input:second-call").unwrap();
    io.put_input(first_input.clone(), json!({"call": 1}));
    io.put_input(second_input.clone(), json!({"call": 2}));
    let visible_request = host_runtime_visible_request(&fixture, ["demo"]);
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime.clone(),
        fixture.context.clone(),
        visible_request.clone(),
        io.clone(),
        io,
        fixture.milestone_sink.clone(),
    );
    let host = fixture
        .factory()
        .build_text_only_host_with_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
        )
        .await
        .unwrap();
    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();

    for input_ref in [first_input, second_input] {
        let outcome = host
            .invoke_capability(CapabilityInvocation {
                surface_version: surface.version.clone(),
                capability_id: capability_id.clone(),
                input_ref,
            })
            .await
            .unwrap();
        assert!(matches!(outcome, CapabilityOutcome::Completed(_)));
    }

    let invocations = runtime.invocations();
    assert_eq!(invocations.len(), 2);
    assert_ne!(
        invocations[0].context.invocation_id,
        invocations[1].context.invocation_id
    );
    assert_eq!(
        invocations[0].context.resource_scope.invocation_id,
        invocations[0].context.invocation_id
    );
    assert_eq!(
        invocations[1].context.resource_scope.invocation_id,
        invocations[1].context.invocation_id
    );
    for invocation in invocations {
        assert_eq!(
            invocation.context.tenant_id,
            visible_request.context.tenant_id
        );
        assert_eq!(invocation.context.user_id, visible_request.context.user_id);
        assert_eq!(
            invocation.context.agent_id,
            visible_request.context.agent_id
        );
        assert_eq!(
            invocation.context.project_id,
            visible_request.context.project_id
        );
        assert_eq!(
            invocation.context.thread_id,
            visible_request.context.thread_id
        );
        assert_eq!(
            invocation.context.extension_id,
            ExtensionId::new(fixture.context.loop_driver_id.as_str()).unwrap()
        );
        assert_eq!(invocation.context.runtime, RuntimeKind::FirstParty);
        assert_eq!(invocation.context.trust, TrustClass::UserTrusted);
        assert_eq!(invocation.context.grants, visible_request.context.grants);
        assert_eq!(invocation.context.mounts, visible_request.context.mounts);
    }
}

#[tokio::test]
async fn text_only_host_rejects_outside_surface_capability_before_host_runtime() {
    let fixture = HostFixture::new("thread-host-runtime-capability-deny", "hello").await;
    let visible_id = CapabilityId::new("demo.echo").unwrap();
    let hidden_id = CapabilityId::new("demo.hidden").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(visible_id.as_str()),
    ])));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime.clone(),
        fixture.context.clone(),
        host_runtime_visible_request(&fixture, ["demo"]),
        io.clone(),
        io,
        fixture.milestone_sink.clone(),
    );
    let host = fixture
        .factory()
        .build_text_only_host_with_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
        )
        .await
        .unwrap();

    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();
    let denied = host
        .invoke_capability(CapabilityInvocation {
            surface_version: surface.version,
            capability_id: hidden_id,
            input_ref: CapabilityInputRef::new("input:hidden-request").unwrap(),
        })
        .await
        .unwrap();

    assert!(matches!(
        denied,
        CapabilityOutcome::Denied(denied) if denied.reason_kind.as_str() == "outside_visible_surface"
    ));
    assert!(runtime.invocations().is_empty());

    let stale = host
        .invoke_capability(CapabilityInvocation {
            surface_version: CapabilitySurfaceVersion::new("sha256:stale").unwrap(),
            capability_id: visible_id,
            input_ref: CapabilityInputRef::new("input:stale-request").unwrap(),
        })
        .await
        .unwrap_err();
    assert_eq!(stale.kind, AgentLoopHostErrorKind::StaleSurface);
    assert!(runtime.invocations().is_empty());
}

#[tokio::test]
async fn text_only_host_sanitizes_runtime_failure_message_before_driver_output() {
    let fixture = HostFixture::new("thread-host-runtime-capability-failure", "hello").await;
    let capability_id = CapabilityId::new("demo.echo").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(capability_id.as_str()),
    ])));
    runtime.push_outcome(RuntimeCapabilityOutcome::Failed(
        RuntimeCapabilityFailure::new(
            capability_id.clone(),
            RuntimeFailureKind::Dispatcher,
            Some("raw provider error sk-secret /host/path tool_input".to_string()),
        ),
    ));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let input_ref = CapabilityInputRef::new("input:failure-request").unwrap();
    io.put_input(input_ref.clone(), json!({"message": "fail"}));
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime,
        fixture.context.clone(),
        host_runtime_visible_request(&fixture, ["demo"]),
        io.clone(),
        io,
        fixture.milestone_sink.clone(),
    );
    let host = fixture
        .factory()
        .build_text_only_host_with_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
        )
        .await
        .unwrap();
    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();

    let outcome = host
        .invoke_capability(CapabilityInvocation {
            surface_version: surface.version,
            capability_id,
            input_ref,
        })
        .await
        .unwrap();

    let CapabilityOutcome::Failed(failure) = outcome else {
        panic!("expected failed capability outcome");
    };
    assert_eq!(failure.safe_summary, "capability invocation failed");
}

#[tokio::test]
async fn text_only_host_maps_runtime_suspension_and_process_outcomes() {
    let fixture = HostFixture::new("thread-host-runtime-capability-suspensions", "hello").await;
    let approval_id = CapabilityId::new("demo.approval").unwrap();
    let auth_id = CapabilityId::new("demo.auth").unwrap();
    let resource_id = CapabilityId::new("demo.resource").unwrap();
    let process_id = CapabilityId::new("demo.process").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(approval_id.as_str()),
        capability_descriptor(auth_id.as_str()),
        capability_descriptor(resource_id.as_str()),
        capability_descriptor(process_id.as_str()),
    ])));
    runtime.push_outcome(RuntimeCapabilityOutcome::ApprovalRequired(
        RuntimeApprovalGate {
            approval_request_id: ApprovalRequestId::new(),
            capability_id: approval_id.clone(),
            reason: RuntimeBlockedReason::ApprovalRequired,
        },
    ));
    runtime.push_outcome(RuntimeCapabilityOutcome::AuthRequired(RuntimeAuthGate {
        boundary: brassclaw_host_api::AuthDispatchBoundary::BeforeDispatch,
        gate_id: RuntimeGateId::new(),
        capability_id: auth_id.clone(),
        reason: RuntimeBlockedReason::AuthRequired,
        required_secrets: vec![SecretHandle::new("api_key").unwrap()],
        credential_requirements: Vec::new(),
    }));
    runtime.push_outcome(RuntimeCapabilityOutcome::ResourceBlocked(
        RuntimeResourceGate {
            gate_id: RuntimeGateId::new(),
            capability_id: resource_id.clone(),
            reason: RuntimeBlockedReason::ResourceLimit,
            estimate: ResourceEstimate::default(),
        },
    ));
    runtime.push_outcome(RuntimeCapabilityOutcome::SpawnedProcess(
        RuntimeProcessHandle {
            process_id: ProcessId::new(),
            capability_id: process_id.clone(),
        },
    ));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let cases = [
        (
            approval_id.clone(),
            CapabilityInputRef::new("input:approval-request").unwrap(),
        ),
        (
            auth_id.clone(),
            CapabilityInputRef::new("input:auth-request").unwrap(),
        ),
        (
            resource_id.clone(),
            CapabilityInputRef::new("input:resource-request").unwrap(),
        ),
        (
            process_id.clone(),
            CapabilityInputRef::new("input:process-request").unwrap(),
        ),
    ];
    for (_, input_ref) in &cases {
        io.put_input(input_ref.clone(), json!({"message": input_ref.as_str()}));
    }
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime.clone(),
        fixture.context.clone(),
        host_runtime_visible_request(&fixture, ["demo"]),
        io.clone(),
        io,
        fixture.milestone_sink.clone(),
    );
    let host = fixture
        .factory()
        .build_text_only_host_with_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
        )
        .await
        .unwrap();
    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();

    let mut outcomes = Vec::new();
    for (capability_id, input_ref) in cases {
        outcomes.push(
            host.invoke_capability(CapabilityInvocation {
                surface_version: surface.version.clone(),
                capability_id,
                input_ref,
            })
            .await
            .unwrap(),
        );
    }

    assert!(matches!(
        &outcomes[0],
        CapabilityOutcome::ApprovalRequired { gate_ref, safe_summary }
            if gate_ref.as_str().starts_with("gate:approval-")
                && safe_summary == "capability requires approval"
    ));
    assert!(matches!(
        &outcomes[1],
        CapabilityOutcome::AuthRequired {
            gate_ref,
            safe_summary,
            ..
        }
            if gate_ref.as_str().starts_with("gate:auth-")
                && safe_summary == "capability requires authentication"
    ));
    assert!(matches!(
        &outcomes[2],
        CapabilityOutcome::ResourceBlocked { gate_ref, safe_summary }
            if gate_ref.as_str().starts_with("gate:resource-")
                && safe_summary == "capability is blocked by resource limits"
    ));
    assert!(matches!(
        &outcomes[3],
        CapabilityOutcome::SpawnedProcess(process)
            if process.process_ref.as_str().starts_with("process:")
                && process.safe_summary == "capability spawned background work"
    ));
    assert!(outcomes.iter().all(CapabilityOutcome::is_suspension));
    assert_eq!(runtime.invocations().len(), 4);
}

#[tokio::test]
async fn text_only_host_maps_explicit_unknown_runtime_outcome_to_failure() {
    let fixture = HostFixture::new("thread-host-runtime-capability-unknown", "hello").await;
    let capability_id = CapabilityId::new("demo.echo").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(capability_id.as_str()),
    ])));
    runtime.push_outcome(RuntimeCapabilityOutcome::Unknown(
        RuntimeCapabilityUnknown {
            capability_id: capability_id.clone(),
            kind: "streaming".to_string(),
            message: Some("streaming outcomes are not supported by this loop port".to_string()),
        },
    ));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let input_ref = CapabilityInputRef::new("input:unknown-outcome").unwrap();
    io.put_input(input_ref.clone(), json!({"message": "unknown"}));
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime,
        fixture.context.clone(),
        host_runtime_visible_request(&fixture, ["demo"]),
        io.clone(),
        io,
        fixture.milestone_sink.clone(),
    );
    let host = fixture
        .factory()
        .build_text_only_host_with_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
        )
        .await
        .unwrap();
    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();

    let outcome = host
        .invoke_capability(CapabilityInvocation {
            surface_version: surface.version,
            capability_id,
            input_ref,
        })
        .await
        .unwrap();

    let CapabilityOutcome::Failed(failure) = outcome else {
        panic!("expected failed capability outcome");
    };
    assert_eq!(
        failure.error_kind,
        CapabilityFailureKind::Unknown(
            brassclaw_turns::run_profile::CapabilityFailureKindValue::new("streaming")
                .expect("valid failure kind")
        )
    );
    assert_eq!(
        failure.safe_summary,
        "streaming outcomes are not supported by this loop port"
    );
}

#[tokio::test]
async fn text_only_host_preserves_host_runtime_error_kind_and_summary() {
    let fixture = HostFixture::new("thread-host-runtime-capability-host-error", "hello").await;
    let capability_id = CapabilityId::new("demo.echo").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(capability_id.as_str()),
    ])));
    runtime.push_error(HostRuntimeError::invalid_request(
        "capability input schema invalid",
    ));
    runtime.push_error(HostRuntimeError::unavailable(
        "resource governor temporarily unavailable",
    ));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let first_input = CapabilityInputRef::new("input:host-error-invalid").unwrap();
    let second_input = CapabilityInputRef::new("input:host-error-unavailable").unwrap();
    io.put_input(first_input.clone(), json!({"message": "invalid"}));
    io.put_input(second_input.clone(), json!({"message": "unavailable"}));
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime,
        fixture.context.clone(),
        host_runtime_visible_request(&fixture, ["demo"]),
        io.clone(),
        io,
        fixture.milestone_sink.clone(),
    );
    let host = fixture
        .factory()
        .build_text_only_host_with_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
        )
        .await
        .unwrap();
    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();

    let invalid = host
        .invoke_capability(CapabilityInvocation {
            surface_version: surface.version.clone(),
            capability_id: capability_id.clone(),
            input_ref: first_input,
        })
        .await
        .unwrap_err();
    let unavailable = host
        .invoke_capability(CapabilityInvocation {
            surface_version: surface.version,
            capability_id,
            input_ref: second_input,
        })
        .await
        .unwrap_err();

    assert_eq!(invalid.kind, AgentLoopHostErrorKind::InvalidInvocation);
    assert_eq!(invalid.safe_summary, "capability input schema invalid");
    assert_eq!(unavailable.kind, AgentLoopHostErrorKind::Unavailable);
    assert_eq!(
        unavailable.safe_summary,
        "resource governor temporarily unavailable"
    );
}

#[tokio::test]
async fn text_only_host_batch_stops_on_first_suspension_before_later_invocations() {
    let fixture = HostFixture::new("thread-host-runtime-capability-batch-stop", "hello").await;
    let approval_id = CapabilityId::new("demo.approval").unwrap();
    let echo_id = CapabilityId::new("demo.echo").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(approval_id.as_str()),
        capability_descriptor(echo_id.as_str()),
    ])));
    runtime.push_outcome(RuntimeCapabilityOutcome::ApprovalRequired(
        RuntimeApprovalGate {
            approval_request_id: ApprovalRequestId::new(),
            capability_id: approval_id.clone(),
            reason: RuntimeBlockedReason::ApprovalRequired,
        },
    ));
    runtime.push_outcome(RuntimeCapabilityOutcome::Completed(Box::new(
        RuntimeCapabilityCompleted {
            capability_id: echo_id.clone(),
            output: json!({"should_not_run": true}),
            display_preview: None,
            usage: ResourceUsage::default(),
        },
    )));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let approval_input = CapabilityInputRef::new("input:batch-approval").unwrap();
    let echo_input = CapabilityInputRef::new("input:batch-echo").unwrap();
    io.put_input(approval_input.clone(), json!({"message": "approval"}));
    io.put_input(echo_input.clone(), json!({"message": "echo"}));
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime.clone(),
        fixture.context.clone(),
        host_runtime_visible_request(&fixture, ["demo"]),
        io.clone(),
        io,
        fixture.milestone_sink.clone(),
    );
    let host = fixture
        .factory()
        .build_text_only_host_with_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
        )
        .await
        .unwrap();
    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();

    let batch = host
        .invoke_capability_batch(brassclaw_turns::run_profile::CapabilityBatchInvocation {
            invocations: vec![
                CapabilityInvocation {
                    surface_version: surface.version.clone(),
                    capability_id: approval_id,
                    input_ref: approval_input,
                },
                CapabilityInvocation {
                    surface_version: surface.version,
                    capability_id: echo_id,
                    input_ref: echo_input,
                },
            ],
            stop_on_first_suspension: true,
        })
        .await
        .unwrap();

    assert!(batch.stopped_on_suspension);
    assert_eq!(batch.outcomes.len(), 1);
    assert!(matches!(
        batch.outcomes.as_slice(),
        [CapabilityOutcome::ApprovalRequired { .. }]
    ));
    assert_eq!(runtime.invocations().len(), 1);
}

#[tokio::test]
async fn text_only_host_does_not_reinvoke_runtime_after_failed_outcome_retry() {
    let fixture =
        HostFixture::new("thread-host-runtime-capability-failed-idempotency", "hello").await;
    let capability_id = CapabilityId::new("demo.echo").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(capability_id.as_str()),
    ])));
    runtime.push_outcome(RuntimeCapabilityOutcome::Failed(
        RuntimeCapabilityFailure::new(capability_id.clone(), RuntimeFailureKind::Dispatcher, None),
    ));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let input_ref = CapabilityInputRef::new("input:failed-idempotent-request").unwrap();
    io.put_input(input_ref.clone(), json!({"message": "fail once"}));
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime.clone(),
        fixture.context.clone(),
        host_runtime_visible_request(&fixture, ["demo"]),
        io.clone(),
        io.clone(),
        fixture.milestone_sink.clone(),
    );
    let host = fixture
        .factory()
        .build_text_only_host_with_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
        )
        .await
        .unwrap();
    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();
    let invocation = CapabilityInvocation {
        surface_version: surface.version,
        capability_id: capability_id.clone(),
        input_ref,
    };

    let first = host.invoke_capability(invocation.clone()).await.unwrap();
    let second = host.invoke_capability(invocation).await.unwrap();

    assert!(matches!(first, CapabilityOutcome::Failed(_)));
    assert_eq!(first, second);
    let invocations = runtime.invocations();
    assert_eq!(invocations.len(), 1);
    assert!(invocations[0].idempotency_key.is_some());
    assert!(io.results().is_empty());
}

#[tokio::test]
async fn text_only_host_prompt_accepts_refetched_surface_version() {
    let fixture = HostFixture::new("thread-host-runtime-capability-prompt-refetch", "hello").await;
    let first_id = CapabilityId::new("demo.echo").unwrap();
    let second_id = CapabilityId::new("demo.other").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(
        host_runtime_surface_with_version(
            "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            [capability_descriptor(first_id.as_str())],
        ),
    ));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime.clone(),
        fixture.context.clone(),
        host_runtime_visible_request(&fixture, ["demo"]),
        io.clone(),
        io,
        fixture.milestone_sink.clone(),
    );
    let host = fixture
        .factory()
        .build_text_only_host_with_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
        )
        .await
        .unwrap();

    runtime.set_surface(host_runtime_surface_with_version(
        "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        [capability_descriptor(second_id.as_str())],
    ));
    let refreshed_surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();

    let prompt = host
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: Some(refreshed_surface.version.clone()),
            checkpoint_state_ref: None,
            max_messages: Some(8),
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();

    assert_eq!(prompt.surface_version, Some(refreshed_surface.version));
}

#[tokio::test]
async fn text_only_host_waits_for_concurrent_duplicate_invocation_result() {
    let fixture = HostFixture::new(
        "thread-host-runtime-capability-concurrent-idempotency",
        "hello",
    )
    .await;
    let capability_id = CapabilityId::new("demo.echo").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(capability_id.as_str()),
    ])));
    for output in [json!({"call": 1}), json!({"call": 2})] {
        runtime.push_outcome(RuntimeCapabilityOutcome::Completed(Box::new(
            RuntimeCapabilityCompleted {
                capability_id: capability_id.clone(),
                output,
                display_preview: None,
                usage: ResourceUsage::default(),
            },
        )));
    }
    let io = Arc::new(InMemoryCapabilityIo::default());
    let input_ref = CapabilityInputRef::new("input:concurrent-idempotent-request").unwrap();
    io.put_input(input_ref.clone(), json!({"message": "once"}));
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime.clone(),
        fixture.context.clone(),
        host_runtime_visible_request(&fixture, ["demo"]),
        io.clone(),
        io,
        fixture.milestone_sink.clone(),
    );
    let host = fixture
        .factory()
        .build_text_only_host_with_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
        )
        .await
        .unwrap();
    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();
    let invocation = CapabilityInvocation {
        surface_version: surface.version,
        capability_id: capability_id.clone(),
        input_ref,
    };

    let (first, second) = tokio::join!(
        host.invoke_capability(invocation.clone()),
        host.invoke_capability(invocation)
    );

    let first = first.unwrap();
    let second = second.unwrap();
    assert!(matches!(first, CapabilityOutcome::Completed(_)));
    assert_eq!(first, second);
    assert_eq!(runtime.invocations().len(), 1);
}

#[tokio::test]
async fn text_only_host_bounds_completed_dispatch_records() {
    let fixture = HostFixture::new(
        "thread-host-runtime-capability-bounded-idempotency",
        "hello",
    )
    .await;
    let capability_id = CapabilityId::new("demo.echo").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(capability_id.as_str()),
    ])));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let invocation_count = BATCH_INVOCATION_COUNT;
    let mut input_refs = Vec::new();
    for index in 0..invocation_count {
        runtime.push_outcome(RuntimeCapabilityOutcome::Completed(Box::new(
            RuntimeCapabilityCompleted {
                capability_id: capability_id.clone(),
                output: json!({"call": index}),
                display_preview: None,
                usage: ResourceUsage::default(),
            },
        )));
        let input_ref = CapabilityInputRef::new(format!("input:bounded-{index}")).unwrap();
        io.put_input(input_ref.clone(), json!({"call": index}));
        input_refs.push(input_ref);
    }
    runtime.push_outcome(RuntimeCapabilityOutcome::Completed(Box::new(
        RuntimeCapabilityCompleted {
            capability_id: capability_id.clone(),
            output: json!({"call": "retried-after-eviction"}),
            display_preview: None,
            usage: ResourceUsage::default(),
        },
    )));
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime.clone(),
        fixture.context.clone(),
        host_runtime_visible_request(&fixture, ["demo"]),
        io.clone(),
        io,
        fixture.milestone_sink.clone(),
    );
    let host = fixture
        .factory()
        .build_text_only_host_with_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
        )
        .await
        .unwrap();
    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();

    for input_ref in input_refs.iter().cloned() {
        let outcome = host
            .invoke_capability(CapabilityInvocation {
                surface_version: surface.version.clone(),
                capability_id: capability_id.clone(),
                input_ref,
            })
            .await
            .unwrap();
        assert!(matches!(outcome, CapabilityOutcome::Completed(_)));
    }
    let retried = host
        .invoke_capability(CapabilityInvocation {
            surface_version: surface.version,
            capability_id,
            input_ref: input_refs[0].clone(),
        })
        .await
        .unwrap();

    assert!(matches!(retried, CapabilityOutcome::Completed(_)));
    assert_eq!(runtime.invocations().len(), invocation_count + 1);
}

#[tokio::test]
async fn text_only_host_rejects_mismatched_capability_authority_context() {
    let fixture = HostFixture::new("thread-host-runtime-capability-scope-mismatch", "hello").await;
    let capability_id = CapabilityId::new("demo.echo").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(capability_id.as_str()),
    ])));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let mut visible_request = host_runtime_visible_request(&fixture, ["demo"]);
    visible_request.context.tenant_id = TenantId::new("tenant-other").unwrap();
    visible_request.context.resource_scope.tenant_id = visible_request.context.tenant_id.clone();
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime.clone(),
        fixture.context.clone(),
        visible_request,
        io.clone(),
        io,
        fixture.milestone_sink.clone(),
    );

    let error = fixture
        .factory()
        .build_text_only_host_with_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
        )
        .await
        .unwrap_err();

    assert!(matches!(
        error,
        brassclaw_reborn::loop_driver_host::RebornLoopDriverHostError::InvalidRequest { .. }
    ));
    assert!(runtime.invocations().is_empty());
}

#[tokio::test]
async fn text_only_host_does_not_reinvoke_runtime_after_result_write_failure_retry() {
    let fixture = HostFixture::new("thread-host-runtime-capability-idempotency", "hello").await;
    let capability_id = CapabilityId::new("demo.echo").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(capability_id.as_str()),
    ])));
    runtime.push_outcome(RuntimeCapabilityOutcome::Completed(Box::new(
        RuntimeCapabilityCompleted {
            capability_id: capability_id.clone(),
            output: json!({"write": "fails"}),
            display_preview: None,
            usage: ResourceUsage::default(),
        },
    )));
    runtime.push_outcome(RuntimeCapabilityOutcome::Completed(Box::new(
        RuntimeCapabilityCompleted {
            capability_id: capability_id.clone(),
            output: json!({"duplicate": true}),
            display_preview: None,
            usage: ResourceUsage::default(),
        },
    )));
    let io = Arc::new(InMemoryCapabilityIo::default());
    io.fail_next_result_write();
    let input_ref = CapabilityInputRef::new("input:idempotent-request").unwrap();
    io.put_input(input_ref.clone(), json!({"message": "once"}));
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime.clone(),
        fixture.context.clone(),
        host_runtime_visible_request(&fixture, ["demo"]),
        io.clone(),
        io.clone(),
        fixture.milestone_sink.clone(),
    );
    let host = fixture
        .factory()
        .build_text_only_host_with_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
        )
        .await
        .unwrap();
    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();
    let invocation = CapabilityInvocation {
        surface_version: surface.version,
        capability_id: capability_id.clone(),
        input_ref,
    };

    let first = host
        .invoke_capability(invocation.clone())
        .await
        .unwrap_err();
    let second = host.invoke_capability(invocation).await.unwrap();

    assert_eq!(first.kind, AgentLoopHostErrorKind::Unavailable);
    assert!(matches!(second, CapabilityOutcome::Completed(_)));
    let invocations = runtime.invocations();
    assert_eq!(invocations.len(), 1);
    assert!(invocations[0].idempotency_key.is_some());
    assert_eq!(
        io.results(),
        vec![(capability_id, json!({"write": "fails"}))]
    );
}

#[tokio::test]
async fn text_only_host_rejects_runtime_outcome_for_different_capability() {
    let fixture = HostFixture::new("thread-host-runtime-capability-mismatch", "hello").await;
    let requested_id = CapabilityId::new("demo.echo").unwrap();
    let returned_id = CapabilityId::new("demo.other").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(requested_id.as_str()),
    ])));
    runtime.push_outcome(RuntimeCapabilityOutcome::Completed(Box::new(
        RuntimeCapabilityCompleted {
            capability_id: returned_id,
            output: json!({"wrong": true}),
            display_preview: None,
            usage: ResourceUsage::default(),
        },
    )));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let input_ref = CapabilityInputRef::new("input:mismatch-request").unwrap();
    io.put_input(input_ref.clone(), json!({"message": "mismatch"}));
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime,
        fixture.context.clone(),
        host_runtime_visible_request(&fixture, ["demo"]),
        io.clone(),
        io.clone(),
        fixture.milestone_sink.clone(),
    );
    let host = fixture
        .factory()
        .build_text_only_host_with_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
        )
        .await
        .unwrap();
    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();

    let error = host
        .invoke_capability(CapabilityInvocation {
            surface_version: surface.version,
            capability_id: requested_id,
            input_ref,
        })
        .await
        .unwrap_err();

    assert_eq!(error.kind, AgentLoopHostErrorKind::Internal);
    assert!(io.results().is_empty());
}

#[tokio::test]
async fn text_only_host_rejects_previous_surface_after_refetch() {
    let fixture = HostFixture::new("thread-host-runtime-capability-refetch", "hello").await;
    let first_id = CapabilityId::new("demo.echo").unwrap();
    let second_id = CapabilityId::new("demo.other").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(
        host_runtime_surface_with_version(
            "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            [capability_descriptor(first_id.as_str())],
        ),
    ));
    runtime.push_outcome(RuntimeCapabilityOutcome::Completed(Box::new(
        RuntimeCapabilityCompleted {
            capability_id: first_id.clone(),
            output: json!({"stale": true}),
            display_preview: None,
            usage: ResourceUsage::default(),
        },
    )));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let input_ref = CapabilityInputRef::new("input:old-surface").unwrap();
    io.put_input(input_ref.clone(), json!({"message": "old"}));
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime.clone(),
        fixture.context.clone(),
        host_runtime_visible_request(&fixture, ["demo"]),
        io.clone(),
        io,
        fixture.milestone_sink.clone(),
    );
    let host = fixture
        .factory()
        .build_text_only_host_with_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
        )
        .await
        .unwrap();

    let first_surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();
    runtime.set_surface(host_runtime_surface_with_version(
        "sha256:bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        [capability_descriptor(second_id.as_str())],
    ));
    let second_surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();
    assert_ne!(first_surface.version, second_surface.version);

    let stale = host
        .invoke_capability(CapabilityInvocation {
            surface_version: first_surface.version,
            capability_id: first_id,
            input_ref,
        })
        .await
        .unwrap_err();

    assert_eq!(stale.kind, AgentLoopHostErrorKind::StaleSurface);
    assert!(runtime.invocations().is_empty());
}

#[tokio::test]
async fn text_only_host_empty_capability_surface_denies_invocation() {
    let fixture = HostFixture::new("thread-host-capability", "hello").await;
    let host = fixture.build_host().await;
    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();

    let outcome = host
        .invoke_capability_batch(brassclaw_turns::run_profile::CapabilityBatchInvocation {
            invocations: vec![CapabilityInvocation {
                surface_version: surface.version.clone(),
                capability_id: CapabilityId::new("demo.echo").unwrap(),
                input_ref: CapabilityInputRef::new("input:opaque-tool-input").unwrap(),
            }],
            stop_on_first_suspension: true,
        })
        .await
        .unwrap();

    assert!(matches!(
        outcome.outcomes.as_slice(),
        [CapabilityOutcome::Denied(denied)] if denied.reason_kind == CapabilityDeniedReasonKind::EmptySurface
    ));

    let stale = host
        .invoke_capability(CapabilityInvocation {
            surface_version: CapabilitySurfaceVersion::new("other:v1").unwrap(),
            capability_id: CapabilityId::new("demo.echo").unwrap(),
            input_ref: CapabilityInputRef::new("input:opaque-tool-input").unwrap(),
        })
        .await
        .unwrap_err();
    assert_eq!(stale.kind, AgentLoopHostErrorKind::StaleSurface);
}

#[tokio::test]
async fn text_only_host_denies_capability_without_provider_trust_before_host_runtime() {
    let fixture = HostFixture::new("thread-host-runtime-capability-missing-trust", "hello").await;
    let capability_id = CapabilityId::new("demo.echo").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(capability_id.as_str()),
    ])));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let input_ref = CapabilityInputRef::new("input:missing-provider-trust").unwrap();
    io.put_input(input_ref.clone(), json!({"message": "must not dispatch"}));
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime.clone(),
        fixture.context.clone(),
        host_runtime_visible_request(&fixture, []),
        io.clone(),
        io,
        fixture.milestone_sink.clone(),
    );
    let host = fixture
        .factory()
        .build_text_only_host_with_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
        )
        .await
        .unwrap();
    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();

    let denied = host
        .invoke_capability(CapabilityInvocation {
            surface_version: surface.version,
            capability_id,
            input_ref,
        })
        .await
        .unwrap();

    assert!(matches!(
        denied,
        CapabilityOutcome::Denied(denied)
            if denied.reason_kind.as_str() == "missing_provider_trust"
                && denied.safe_summary == "capability provider trust is unavailable"
    ));
    assert!(runtime.invocations().is_empty());
}

#[tokio::test]
async fn text_only_host_allows_retry_after_missing_capability_input_is_staged() {
    let fixture = HostFixture::new("thread-host-runtime-capability-input-retry", "hello").await;
    let capability_id = CapabilityId::new("demo.echo").unwrap();
    let runtime = Arc::new(RecordingHostRuntime::with_surface(host_runtime_surface([
        capability_descriptor(capability_id.as_str()),
    ])));
    runtime.push_outcome(RuntimeCapabilityOutcome::Completed(Box::new(
        RuntimeCapabilityCompleted {
            capability_id: capability_id.clone(),
            output: json!({"retried": true}),
            display_preview: None,
            usage: ResourceUsage::default(),
        },
    )));
    let io = Arc::new(InMemoryCapabilityIo::default());
    let input_ref = CapabilityInputRef::new("input:stage-after-miss").unwrap();
    let capability_port = HostRuntimeLoopCapabilityPort::new(
        runtime.clone(),
        fixture.context.clone(),
        host_runtime_visible_request(&fixture, ["demo"]),
        io.clone(),
        io.clone(),
        fixture.milestone_sink.clone(),
    );
    let host = fixture
        .factory()
        .build_text_only_host_with_capabilities(
            RebornLoopDriverHostRequest {
                claimed_run: fixture.claimed.clone(),
                loop_run_context: fixture.context.clone(),
            },
            Arc::new(capability_port),
        )
        .await
        .unwrap();
    let surface = host
        .visible_capabilities(VisibleCapabilityRequest)
        .await
        .unwrap();
    let invocation = CapabilityInvocation {
        surface_version: surface.version,
        capability_id: capability_id.clone(),
        input_ref: input_ref.clone(),
    };

    let missing = host
        .invoke_capability(invocation.clone())
        .await
        .unwrap_err();
    assert_eq!(missing.kind, AgentLoopHostErrorKind::InvalidInvocation);
    assert!(runtime.invocations().is_empty());

    io.put_input(input_ref, json!({"message": "now staged"}));
    let retried = host.invoke_capability(invocation).await.unwrap();

    assert!(matches!(retried, CapabilityOutcome::Completed(_)));
    assert_eq!(runtime.invocations().len(), 1);
    assert_eq!(
        io.results(),
        vec![(capability_id, json!({"retried": true}))]
    );
}

#[derive(Clone)]
struct StaticIdentityContextSource {
    candidates: Vec<HostIdentityContextCandidate>,
    content_by_ref: HashMap<String, HostIdentityMessageContent>,
}

impl StaticIdentityContextSource {
    fn new(candidates: Vec<(HostIdentityContextCandidate, String)>) -> Self {
        let mut context_candidates = Vec::with_capacity(candidates.len());
        let mut content_by_ref = HashMap::new();
        for (candidate, content) in candidates {
            if let Some(message_ref) = candidate.message_ref.as_ref() {
                content_by_ref.insert(
                    message_ref.as_str().to_string(),
                    HostIdentityMessageContent {
                        name: candidate.name.clone(),
                        content,
                    },
                );
            }
            context_candidates.push(candidate);
        }
        Self {
            candidates: context_candidates,
            content_by_ref,
        }
    }
}

#[async_trait]
impl HostIdentityContextSource for StaticIdentityContextSource {
    async fn load_identity_candidates(
        &self,
        _run_context: &LoopRunContext,
        _mode: PromptMode,
    ) -> Result<Vec<HostIdentityContextCandidate>, HostIdentityContextBuildError> {
        Ok(self.candidates.clone())
    }

    async fn resolve_identity_message_content(
        &self,
        _run_context: &LoopRunContext,
        message_ref: &brassclaw_turns::LoopMessageRef,
    ) -> Result<Option<HostIdentityMessageContent>, HostIdentityContextBuildError> {
        Ok(self.content_by_ref.get(message_ref.as_str()).cloned())
    }
}

fn trusted_identity(
    name: &str,
    content: &str,
    applies_when: IdentityApplicability,
) -> (HostIdentityContextCandidate, String) {
    let name = IdentityFileName::new(name).unwrap();
    let message_ref = identity_message_ref(&name, content).unwrap();
    (
        HostIdentityContextCandidate::new_trusted(
            name.clone(),
            message_ref,
            format!("identity file {} available", name.as_str()),
            applies_when,
            content.len(),
        ),
        content.to_string(),
    )
}

struct StaticCapabilitySurfaceProfileResolver {
    allow_set: CapabilityAllowSet,
}

impl StaticCapabilitySurfaceProfileResolver {
    fn new(allow_set: CapabilityAllowSet) -> Self {
        Self { allow_set }
    }
}

#[async_trait]
impl CapabilitySurfaceProfileResolver for StaticCapabilitySurfaceProfileResolver {
    async fn resolve(
        &self,
        _run_context: &LoopRunContext,
    ) -> Result<CapabilityAllowSet, CapabilityResolveError> {
        Ok(self.allow_set.clone())
    }
}

struct FailingCapabilitySurfaceProfileResolver {
    reason: String,
}

impl FailingCapabilitySurfaceProfileResolver {
    fn internal(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}

#[async_trait]
impl CapabilitySurfaceProfileResolver for FailingCapabilitySurfaceProfileResolver {
    async fn resolve(
        &self,
        _run_context: &LoopRunContext,
    ) -> Result<CapabilityAllowSet, CapabilityResolveError> {
        Err(CapabilityResolveError::internal(self.reason.clone()))
    }
}

struct EmptyHostInputQueue;

#[async_trait]
impl HostInputQueue for EmptyHostInputQueue {
    async fn next_after(
        &self,
        _run_id: TurnRunId,
        after: LoopInputCursorToken,
        _limit: usize,
    ) -> Result<HostInputBatch, HostInputQueueError> {
        Ok(HostInputBatch {
            inputs: Vec::<HostInputEnvelope>::new(),
            next_cursor: after,
        })
    }

    async fn ack_consumed(
        &self,
        _run_id: TurnRunId,
        _tokens: Vec<LoopInputAckToken>,
    ) -> Result<(), HostInputQueueError> {
        Ok(())
    }
}

struct EmptyIdentityContextSource;

#[async_trait]
impl HostIdentityContextSource for EmptyIdentityContextSource {
    async fn load_identity_candidates(
        &self,
        _run_context: &LoopRunContext,
        _mode: PromptMode,
    ) -> Result<Vec<HostIdentityContextCandidate>, HostIdentityContextBuildError> {
        Ok(Vec::new())
    }
}

#[derive(Default)]
struct ReadyRunCancellationFactory {
    handles: Arc<Mutex<HashMap<TurnRunId, RunCancellationHandle>>>,
}

#[async_trait]
impl RunCancellationFactory for ReadyRunCancellationFactory {
    async fn handle_for_run(
        &self,
        _scope: &TurnScope,
        run_id: TurnRunId,
    ) -> Result<RunCancellationHandle, AgentLoopHostError> {
        let handle = RunCancellationHandle::default();
        self.handles
            .lock()
            .expect("ready cancellation lock poisoned")
            .insert(run_id, handle.clone());
        Ok(handle)
    }

    fn product_live_cancellation_probe(&self) -> Option<Box<dyn ProductLiveCancellationProbe>> {
        let run_id = TurnRunId::new();
        let handle = RunCancellationHandle::default();
        self.handles
            .lock()
            .expect("ready cancellation lock poisoned")
            .insert(run_id, handle);
        Some(Box::new(ReadyRunCancellationProbe {
            handles: Arc::clone(&self.handles),
            run_id,
        }))
    }

    fn is_product_cancellation_observed(
        &self,
        run_id: TurnRunId,
    ) -> Result<bool, AgentLoopHostError> {
        Ok(self
            .handles
            .lock()
            .expect("ready cancellation lock poisoned")
            .get(&run_id)
            .map(|handle| handle.is_requested())
            .unwrap_or(false))
    }
}

struct ReadyRunCancellationProbe {
    handles: Arc<Mutex<HashMap<TurnRunId, RunCancellationHandle>>>,
    run_id: TurnRunId,
}

impl ReadyRunCancellationProbe {
    fn handle_for(&self) -> Result<RunCancellationHandle, AgentLoopHostError> {
        self.handles
            .lock()
            .expect("ready cancellation lock poisoned")
            .get(&self.run_id)
            .cloned()
            .ok_or_else(|| {
                AgentLoopHostError::new(
                    AgentLoopHostErrorKind::Unavailable,
                    "product cancellation probe handle was not retained",
                )
            })
    }
}

impl ProductLiveCancellationProbe for ReadyRunCancellationProbe {
    fn request_cancellation(
        &self,
        reason_kind: LoopCancelReasonKind,
    ) -> Result<(), AgentLoopHostError> {
        self.handle_for()?.request(reason_kind);
        Ok(())
    }

    fn is_cancellation_observed(&self) -> Result<bool, AgentLoopHostError> {
        Ok(self.handle_for()?.is_requested())
    }
}

struct TestHostRuntimeCapabilityFactory {
    runtime: Arc<RecordingHostRuntime>,
    visible_request: brassclaw_host_runtime::VisibleCapabilityRequest,
    io: Arc<InMemoryCapabilityIo>,
    milestone_sink: Arc<InMemoryLoopHostMilestoneSink>,
}

#[async_trait]
impl LoopCapabilityPortFactory for TestHostRuntimeCapabilityFactory {
    async fn create_capability_port(
        &self,
        run_context: &LoopRunContext,
    ) -> Result<Arc<dyn LoopCapabilityPort>, AgentLoopHostError> {
        let port = HostRuntimeLoopCapabilityPort::new(
            self.runtime.clone(),
            run_context.clone(),
            self.visible_request.clone(),
            self.io.clone(),
            self.io.clone(),
            self.milestone_sink.clone(),
        );
        Ok(Arc::new(port))
    }
}

/// In-memory capability I/O fixture.
///
/// `results` captures the structured capability output, while `result_refs`
/// captures the materialized ref returned to the driver so e2e tests can assert
/// both payload persistence and ref propagation.
#[derive(Default)]
struct InMemoryCapabilityIo {
    inputs: Mutex<BTreeMap<String, Value>>,
    results: Mutex<Vec<(CapabilityId, Value)>>,
    result_refs: Mutex<Vec<String>>,
    fail_result_writes_remaining: Mutex<usize>,
}

impl InMemoryCapabilityIo {
    fn put_input(&self, input_ref: CapabilityInputRef, input: Value) {
        self.inputs
            .lock()
            .unwrap()
            .insert(input_ref.as_str().to_string(), input);
    }

    fn results(&self) -> Vec<(CapabilityId, Value)> {
        self.results.lock().unwrap().clone()
    }

    fn fail_next_result_write(&self) {
        *self.fail_result_writes_remaining.lock().unwrap() += 1;
    }
}

#[async_trait]
impl LoopCapabilityInputResolver for InMemoryCapabilityIo {
    async fn resolve_capability_input(
        &self,
        _run_context: &LoopRunContext,
        input_ref: &CapabilityInputRef,
    ) -> Result<Value, AgentLoopHostError> {
        self.inputs
            .lock()
            .unwrap()
            .get(input_ref.as_str())
            .cloned()
            .ok_or_else(|| {
                AgentLoopHostError::new(
                    AgentLoopHostErrorKind::InvalidInvocation,
                    "capability input ref was not staged for this loop",
                )
            })
    }
}

#[async_trait]
impl LoopCapabilityResultWriter for InMemoryCapabilityIo {
    async fn write_capability_result(
        &self,
        write: CapabilityResultWrite<'_>,
    ) -> Result<LoopResultRef, AgentLoopHostError> {
        let mut remaining_failures = self.fail_result_writes_remaining.lock().unwrap();
        if *remaining_failures > 0 {
            *remaining_failures -= 1;
            return Err(AgentLoopHostError::new(
                AgentLoopHostErrorKind::Unavailable,
                "capability result writer is unavailable",
            ));
        }
        drop(remaining_failures);
        self.results
            .lock()
            .unwrap()
            .push((write.capability_id.clone(), write.output));
        let result_ref = format!(
            "result:{}-{}",
            write.run_context.run_id,
            write.capability_id.as_str()
        );
        self.result_refs.lock().unwrap().push(result_ref.clone());
        LoopResultRef::new(result_ref).map_err(|_| {
            AgentLoopHostError::new(
                AgentLoopHostErrorKind::Internal,
                "capability result ref could not be represented",
            )
        })
    }
}

struct RecordingHostRuntime {
    surface: Mutex<brassclaw_host_runtime::VisibleCapabilitySurface>,
    outcomes: Mutex<Vec<RuntimeCapabilityOutcome>>,
    errors: Mutex<Vec<HostRuntimeError>>,
    invocations: Mutex<Vec<RuntimeCapabilityRequest>>,
}

impl RecordingHostRuntime {
    fn with_surface(surface: brassclaw_host_runtime::VisibleCapabilitySurface) -> Self {
        Self {
            surface: Mutex::new(surface),
            outcomes: Mutex::new(Vec::new()),
            errors: Mutex::new(Vec::new()),
            invocations: Mutex::new(Vec::new()),
        }
    }

    fn push_outcome(&self, outcome: RuntimeCapabilityOutcome) {
        self.outcomes.lock().unwrap().push(outcome);
    }

    fn push_error(&self, error: HostRuntimeError) {
        self.errors.lock().unwrap().push(error);
    }

    fn set_surface(&self, surface: brassclaw_host_runtime::VisibleCapabilitySurface) {
        *self.surface.lock().unwrap() = surface;
    }

    fn invocations(&self) -> Vec<RuntimeCapabilityRequest> {
        self.invocations.lock().unwrap().clone()
    }
}

#[async_trait]
impl HostRuntime for RecordingHostRuntime {
    async fn invoke_capability(
        &self,
        request: RuntimeCapabilityRequest,
    ) -> Result<RuntimeCapabilityOutcome, HostRuntimeError> {
        tokio::task::yield_now().await;
        self.invocations.lock().unwrap().push(request);
        let mut errors = self.errors.lock().unwrap();
        if !errors.is_empty() {
            return Err(errors.remove(0));
        }
        drop(errors);
        Ok(self.outcomes.lock().unwrap().remove(0))
    }

    async fn resume_capability(
        &self,
        _request: RuntimeCapabilityResumeRequest,
    ) -> Result<RuntimeCapabilityOutcome, HostRuntimeError> {
        unreachable!("resume is not used by loop capability tests")
    }

    async fn visible_capabilities(
        &self,
        _request: brassclaw_host_runtime::VisibleCapabilityRequest,
    ) -> Result<brassclaw_host_runtime::VisibleCapabilitySurface, HostRuntimeError> {
        Ok(self.surface.lock().unwrap().clone())
    }

    async fn cancel_work(
        &self,
        _request: CancelRuntimeWorkRequest,
    ) -> Result<CancelRuntimeWorkOutcome, HostRuntimeError> {
        Ok(CancelRuntimeWorkOutcome::default())
    }

    async fn runtime_status(
        &self,
        _request: RuntimeStatusRequest,
    ) -> Result<HostRuntimeStatus, HostRuntimeError> {
        Ok(HostRuntimeStatus::default())
    }

    async fn health(&self) -> Result<HostRuntimeHealth, HostRuntimeError> {
        Ok(HostRuntimeHealth::default())
    }
}

fn host_runtime_surface(
    descriptors: impl IntoIterator<Item = CapabilityDescriptor>,
) -> brassclaw_host_runtime::VisibleCapabilitySurface {
    host_runtime_surface_with_version(
        "sha256:1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef",
        descriptors,
    )
}

fn host_runtime_surface_with_version(
    version: &str,
    descriptors: impl IntoIterator<Item = CapabilityDescriptor>,
) -> brassclaw_host_runtime::VisibleCapabilitySurface {
    brassclaw_host_runtime::VisibleCapabilitySurface {
        version: brassclaw_host_runtime::CapabilitySurfaceVersion::new(version).unwrap(),
        capabilities: descriptors
            .into_iter()
            .map(|descriptor| VisibleCapability {
                descriptor,
                access: VisibleCapabilityAccess::Available,
                estimated_resources: ResourceEstimate::default(),
            })
            .collect(),
    }
}

fn capability_descriptor(id: &str) -> CapabilityDescriptor {
    let provider = id.split('.').next().unwrap_or("demo");
    CapabilityDescriptor {
        id: CapabilityId::new(id).unwrap(),
        provider: ExtensionId::new(provider).unwrap(),
        runtime: RuntimeKind::FirstParty,
        trust_ceiling: TrustClass::Sandbox,
        description: format!("Safe description for {id}"),
        parameters_schema: json!({"type": "object"}),
        effects: vec![EffectKind::DispatchCapability],
        default_permission: PermissionMode::Allow,
        runtime_credentials: Vec::new(),
        resource_profile: None,
    }
}

fn host_runtime_visible_request(
    fixture: &HostFixture,
    trusted_providers: impl IntoIterator<Item = &'static str>,
) -> brassclaw_host_runtime::VisibleCapabilityRequest {
    let user_id = fixture
        .thread_scope
        .owner_user_id
        .clone()
        .unwrap_or_else(|| UserId::new("user-text-host").unwrap());
    let mut context = ExecutionContext::local_default(
        user_id,
        ExtensionId::new(fixture.context.loop_driver_id.as_str()).unwrap(),
        RuntimeKind::FirstParty,
        TrustClass::System,
        CapabilitySet::default(),
        MountView::default(),
    )
    .unwrap();
    context.tenant_id = fixture.context.scope.tenant_id.clone();
    context.agent_id = fixture.context.scope.agent_id.clone();
    context.project_id = fixture.context.scope.project_id.clone();
    context.thread_id = Some(fixture.context.thread_id.clone());
    context.resource_scope.tenant_id = context.tenant_id.clone();
    context.resource_scope.agent_id = context.agent_id.clone();
    context.resource_scope.project_id = context.project_id.clone();
    context.resource_scope.thread_id = context.thread_id.clone();

    let provider_trust = trusted_providers
        .into_iter()
        .map(|provider| (ExtensionId::new(provider).unwrap(), trust_decision()))
        .collect::<BTreeMap<_, _>>();

    brassclaw_host_runtime::VisibleCapabilityRequest::new(
        context,
        SurfaceKind::new("agent_loop").unwrap(),
    )
    .with_policy(CapabilitySurfacePolicy::allow_all())
    .with_provider_trust(provider_trust)
}

fn trust_decision() -> TrustDecision {
    TrustDecision {
        effective_trust: EffectiveTrustClass::user_trusted(),
        authority_ceiling: AuthorityCeiling {
            allowed_effects: vec![EffectKind::DispatchCapability],
            max_resource_ceiling: None,
        },
        provenance: TrustProvenance::AdminConfig,
        evaluated_at: brassclaw_host_api::checked_timestamp_from_system_time(
            std::time::SystemTime::now(),
        )
        .expect("test timestamp"),
    }
}

/// Use only when the test asserts behavior outside evidence verification; use
/// `ThreadCheckpointLoopExitEvidencePort` when the evidence path itself matters.
struct AlwaysVerifiedLoopExitEvidence;

#[async_trait]
impl LoopExitEvidencePort for AlwaysVerifiedLoopExitEvidence {
    async fn verify_completion_refs(
        &self,
        _request: CompletionEvidenceRequest<'_>,
    ) -> Result<bool, TurnError> {
        Ok(true)
    }

    async fn verify_final_checkpoint(
        &self,
        _request: FinalCheckpointEvidenceRequest<'_>,
    ) -> Result<bool, TurnError> {
        Ok(true)
    }

    async fn verify_blocked_evidence(
        &self,
        _request: BlockedEvidenceRequest<'_>,
    ) -> Result<bool, TurnError> {
        Ok(true)
    }

    async fn verify_failure_evidence(
        &self,
        _request: FailureEvidenceRequest<'_>,
    ) -> Result<bool, TurnError> {
        Ok(true)
    }

    async fn is_cancellation_observed(
        &self,
        _scope: &TurnScope,
        _turn_id: TurnId,
        _run_id: TurnRunId,
    ) -> Result<bool, TurnError> {
        Ok(true)
    }

    async fn latest_checkpoint_kind(
        &self,
        _scope: &TurnScope,
        _turn_id: TurnId,
        _run_id: TurnRunId,
    ) -> Result<Option<LoopCheckpointKind>, TurnError> {
        Ok(Some(LoopCheckpointKind::BeforeBlock))
    }
}

async fn wait_for_run_status(
    store: &dyn TurnStateStore,
    scope: &TurnScope,
    run_id: TurnRunId,
    expected: TurnStatus,
    failure_message: &'static str,
) -> brassclaw_turns::TurnRunState {
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let state = store
            .get_run_state(GetRunStateRequest {
                scope: scope.clone(),
                run_id,
            })
            .await
            .unwrap();
        if state.status == expected {
            return state;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "{failure_message}; last status={:?} failure={:?}",
            state.status,
            state.failure
        );
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
}

/// Wraps an `AgentLoopDriver` behind `MontyTurnDriverPort` for integration
/// tests. The first `drive_turn` call delegates to `driver.run`; subsequent
/// calls (resumed runs) delegate to `driver.resume` with a synthetic
/// checkpoint id so approval-block-resume tests work unchanged.
struct WrappingMontyDriver {
    driver: Arc<dyn AgentLoopDriver>,
    call_count: std::sync::atomic::AtomicU32,
}

impl WrappingMontyDriver {
    fn new(driver: Arc<dyn AgentLoopDriver>) -> Arc<Self> {
        Arc::new(Self {
            driver,
            call_count: std::sync::atomic::AtomicU32::new(0),
        })
    }
}

#[async_trait]
impl MontyTurnDriverPort for WrappingMontyDriver {
    async fn reconcile_private_originals(&self) -> Result<(), AgentLoopDriverError> {
        Err(AgentLoopDriverError::Unavailable {
            reason: "this legacy test driver has no private original owner".into(),
        })
    }

    async fn drive_turn(
        &self,
        handoff: brassclaw_turns::run_profile::MontyTaskHandoff,
    ) -> Result<LoopExit, AgentLoopDriverError> {
        let (request, _, host) = handoff.into_parts();
        let call = self
            .call_count
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if call == 0 {
            self.driver.run(request, host.as_ref()).await
        } else {
            self.driver
                .resume(
                    AgentLoopDriverResumeRequest {
                        turn_id: request.turn_id,
                        run_id: request.run_id,
                        checkpoint_id: brassclaw_turns::TurnCheckpointId::new(),
                        resolved_run_profile: request.resolved_run_profile,
                    },
                    host.as_ref(),
                )
                .await
        }
    }
}

struct ApprovalBlockThenFinalReplyDriver {
    descriptor: AgentLoopDriverDescriptor,
}

#[async_trait]
impl AgentLoopDriver for ApprovalBlockThenFinalReplyDriver {
    fn descriptor(&self) -> AgentLoopDriverDescriptor {
        self.descriptor.clone()
    }

    async fn run(
        &self,
        _request: AgentLoopDriverRunRequest,
        _host: &(dyn AgentLoopDriverHost + Send + Sync),
    ) -> Result<LoopExit, AgentLoopDriverError> {
        Ok(LoopExit::Blocked(LoopBlocked {
            kind: LoopBlockedKind::Approval,
            gate_ref: LoopGateRef::new("gate:approval-resume-e2e").unwrap(),
            credential_requirements: Vec::new(),
            checkpoint_id: brassclaw_turns::TurnCheckpointId::new(),
            state_ref: LoopCheckpointStateRef::new("checkpoint:approval-resume-state").unwrap(),
            exit_id: LoopExitId::new("exit:approval-resume-blocked").unwrap(),
        }))
    }

    async fn resume(
        &self,
        request: AgentLoopDriverResumeRequest,
        host: &(dyn AgentLoopDriverHost + Send + Sync),
    ) -> Result<LoopExit, AgentLoopDriverError> {
        TextOnlyFinalReplyDriver {
            descriptor: self.descriptor.clone(),
        }
        .run(
            AgentLoopDriverRunRequest {
                turn_id: request.turn_id,
                run_id: request.run_id,
                resolved_run_profile: request.resolved_run_profile,
            },
            host,
        )
        .await
    }
}

struct TextOnlyFinalReplyDriver {
    descriptor: AgentLoopDriverDescriptor,
}

#[async_trait]
impl AgentLoopDriver for TextOnlyFinalReplyDriver {
    fn descriptor(&self) -> AgentLoopDriverDescriptor {
        self.descriptor.clone()
    }

    async fn run(
        &self,
        _request: AgentLoopDriverRunRequest,
        host: &(dyn AgentLoopDriverHost + Send + Sync),
    ) -> Result<LoopExit, AgentLoopDriverError> {
        let surface = host
            .visible_capabilities(VisibleCapabilityRequest)
            .await
            .map_err(driver_host_error)?;
        let prompt_bundle = host
            .build_prompt_bundle(LoopPromptBundleRequest {
                mode: PromptMode::TextOnly,
                context_cursor: None,
                surface_version: Some(surface.version.clone()),
                checkpoint_state_ref: None,
                max_messages: Some(8),
                inline_messages: Vec::new(),
                capability_view: None,
                recipe_hint: None,
            })
            .await
            .map_err(driver_host_error)?;
        let model_response = host
            .stream_model(LoopModelRequest {
                work_id: Some(brassclaw_turns::run_profile::ModelWorkId::new()),
                dispatch_policy: Default::default(),
                messages: prompt_bundle.messages,
                surface_version: Some(surface.version),
                model_preference: None,
                capability_view: None,
                resolved_messages: None,
            })
            .await
            .map_err(driver_host_error)?;
        let ParentLoopOutput::AssistantReply(reply) = model_response.output else {
            return Err(AgentLoopDriverError::Failed {
                reason_kind: "unexpected_model_output".to_string(),
            });
        };
        let reply_ref = host
            .finalize_assistant_message(FinalizeAssistantMessage { reply })
            .await
            .map_err(driver_host_error)?;

        Ok(LoopExit::Completed(LoopCompleted {
            completion_kind: LoopCompletionKind::FinalReply,
            reply_message_refs: vec![reply_ref],
            result_refs: vec![],
            final_checkpoint_id: None,
            usage_summary_ref: None,
            exit_id: LoopExitId::new("exit:turn-runner-e2e").unwrap(),
        }))
    }

    async fn resume(
        &self,
        request: AgentLoopDriverResumeRequest,
        host: &(dyn AgentLoopDriverHost + Send + Sync),
    ) -> Result<LoopExit, AgentLoopDriverError> {
        self.run(
            AgentLoopDriverRunRequest {
                turn_id: request.turn_id,
                run_id: request.run_id,
                resolved_run_profile: request.resolved_run_profile,
            },
            host,
        )
        .await
    }
}

fn driver_host_error(
    error: brassclaw_turns::run_profile::AgentLoopHostError,
) -> AgentLoopDriverError {
    AgentLoopDriverError::Failed {
        reason_kind: format!("{:?}", error.kind),
    }
}

fn loop_exit_applier_for_fixture(
    fixture: &HostFixture,
    turn_store: Arc<InMemoryTurnStateStore>,
) -> Arc<LoopExitApplier> {
    let loop_checkpoint_store: Arc<dyn LoopCheckpointStore> = turn_store.clone();
    let evidence = Arc::new(ThreadCheckpointLoopExitEvidencePort::new(
        Arc::clone(&fixture.thread_service),
        turn_store.clone(),
        loop_checkpoint_store,
    ));
    Arc::new(LoopExitApplier::new(turn_store, evidence))
}

struct StaticTurnStateStore {
    state: Mutex<TurnRunState>,
}

impl StaticTurnStateStore {
    fn new(state: TurnRunState) -> Self {
        Self {
            state: Mutex::new(state),
        }
    }
}

#[async_trait]
impl TurnStateStore for StaticTurnStateStore {
    async fn submit_turn(
        &self,
        _request: SubmitTurnRequest,
        _admission_policy: &dyn TurnAdmissionPolicy,
        _run_profile_resolver: &dyn RunProfileResolver,
    ) -> Result<SubmitTurnResponse, TurnError> {
        panic!("submit_turn should not be called by static test turn state store")
    }

    async fn resume_turn(
        &self,
        _request: ResumeTurnRequest,
    ) -> Result<brassclaw_turns::ResumeTurnResponse, TurnError> {
        panic!("resume_turn should not be called by static test turn state store")
    }

    async fn request_cancel(
        &self,
        _request: CancelRunRequest,
    ) -> Result<CancelRunResponse, TurnError> {
        panic!("request_cancel should not be called by static test turn state store")
    }

    async fn get_run_state(&self, _request: GetRunStateRequest) -> Result<TurnRunState, TurnError> {
        Ok(self.state.lock().unwrap().clone())
    }
}

async fn queue_fixture_turn(
    fixture: &HostFixture,
    turn_store: &InMemoryTurnStateStore,
    resolver: &dyn RunProfileResolver,
    idempotency_key: &str,
) -> TurnRunId {
    let submit = turn_store
        .submit_turn(
            SubmitTurnRequest {
                scope: fixture.context.scope.clone(),
                actor: TurnActor::new(UserId::new("user-text-host").unwrap()),
                accepted_message_ref: AcceptedMessageRef::new(format!(
                    "msg:{}",
                    fixture.accepted_message_id
                ))
                .unwrap(),
                source_binding_ref: SourceBindingRef::new("source-web").unwrap(),
                reply_target_binding_ref: ReplyTargetBindingRef::new("reply-web").unwrap(),
                requested_run_profile: None,
                idempotency_key: IdempotencyKey::new(idempotency_key).unwrap(),
                received_at: brassclaw_host_api::checked_timestamp_from_system_time(
                    std::time::SystemTime::now(),
                )
                .expect("test timestamp"),
                requested_run_id: None,
                parent_run_id: None,
                subagent_depth: 0,
                spawn_tree_root_run_id: None,
            },
            &brassclaw_turns::AllowAllTurnAdmissionPolicy,
            resolver,
        )
        .await
        .unwrap();
    let SubmitTurnResponse::Accepted {
        turn_id,
        run_id,
        status,
        ..
    } = submit;
    assert_eq!(status, TurnStatus::Queued);

    fixture
        .thread_service
        .mark_message_submitted(
            &fixture.thread_scope,
            &fixture.thread_id,
            fixture.accepted_message_id,
            turn_id.to_string(),
            run_id.to_string(),
        )
        .await
        .unwrap();
    run_id
}

struct HostFixture {
    thread_service: Arc<InMemorySessionThreadService>,
    checkpoint_state_store: Arc<InMemoryCheckpointStateStore>,
    turn_state_store: Arc<StaticTurnStateStore>,
    loop_checkpoint_store: Arc<InMemoryLoopCheckpointStore>,
    gateway: Arc<RecordingGateway>,
    milestone_sink: Arc<InMemoryLoopHostMilestoneSink>,
    thread_scope: ThreadScope,
    thread_id: ThreadId,
    accepted_message_id: ThreadMessageId,
    claimed: ClaimedTurnRun,
    context: LoopRunContext,
}

impl HostFixture {
    async fn new(thread_name: &str, user_content: &str) -> Self {
        Self::new_with_submission_state(thread_name, user_content, true).await
    }

    async fn new_unsubmitted(thread_name: &str, user_content: &str) -> Self {
        Self::new_with_submission_state(thread_name, user_content, false).await
    }

    async fn new_with_submission_state(
        thread_name: &str,
        user_content: &str,
        mark_submitted: bool,
    ) -> Self {
        brassclaw_reborn::loop_driver_host::init_compaction_summarizer(
            include_str!("../../brassclaw_loop_support/prompts/compaction_summarizer_fresh.md")
                .to_owned(),
        );
        let thread_service = Arc::new(InMemorySessionThreadService::default());
        let checkpoint_state_store = Arc::new(InMemoryCheckpointStateStore::default());
        let loop_checkpoint_store = Arc::new(InMemoryLoopCheckpointStore::default());
        let gateway = Arc::new(RecordingGateway::reply("model says hi"));
        let milestone_sink = Arc::new(InMemoryLoopHostMilestoneSink::default());
        let tenant_id = TenantId::new("tenant-text-host").unwrap();
        let agent_id = AgentId::new("agent-text-host").unwrap();
        let project_id = ProjectId::new("project-text-host").unwrap();
        let user_id = UserId::new("user-text-host").unwrap();
        let thread_id = ThreadId::new(thread_name).unwrap();
        let thread_scope = ThreadScope {
            tenant_id: tenant_id.clone(),
            agent_id: agent_id.clone(),
            project_id: Some(project_id.clone()),
            owner_user_id: None,
        };
        thread_service
            .ensure_thread(EnsureThreadRequest {
                scope: thread_scope.clone(),
                thread_id: Some(thread_id.clone()),
                created_by_actor_id: user_id.to_string(),
                title: None,
                metadata_json: None,
            })
            .await
            .unwrap();
        let accepted = thread_service
            .accept_inbound_message(AcceptInboundMessageRequest {
                scope: thread_scope.clone(),
                thread_id: thread_id.clone(),
                actor_id: user_id.to_string(),
                source_binding_id: Some("source-web".to_string()),
                reply_target_binding_id: Some("reply-web".to_string()),
                external_event_id: Some(format!("event-{thread_name}")),
                content: MessageContent::text(user_content),
            })
            .await
            .unwrap();

        let turn_scope = TurnScope::new(
            tenant_id,
            Some(agent_id),
            Some(project_id),
            thread_id.clone(),
        );
        let resolved = InMemoryRunProfileResolver::default()
            .resolve_run_profile(RunProfileResolutionRequest::interactive_default())
            .await
            .unwrap();
        let turn_id = brassclaw_turns::TurnId::new();
        let run_id = TurnRunId::new();
        let state = brassclaw_turns::TurnRunState {
            scope: turn_scope.clone(),
            actor: Some(TurnActor::new(user_id.clone())),
            turn_id,
            run_id,
            status: TurnStatus::Running,
            accepted_message_ref: AcceptedMessageRef::new(format!("msg:{}", accepted.message_id))
                .unwrap(),
            source_binding_ref: SourceBindingRef::new("source-web").unwrap(),
            reply_target_binding_ref: ReplyTargetBindingRef::new("reply-web").unwrap(),
            resolved_run_profile_id: RunProfileId::default_profile(),
            resolved_run_profile_version: RunProfileVersion::new(1),
            resolved_model_route: None,
            received_at: brassclaw_host_api::checked_timestamp_from_system_time(
                std::time::SystemTime::now(),
            )
            .expect("test timestamp"),
            checkpoint_id: None,
            gate_ref: None,
            credential_requirements: Vec::new(),
            failure: None,
            event_cursor: EventCursor(1),
        };
        let claimed = ClaimedTurnRun {
            state,
            resolved_run_profile: resolved.clone(),
            runner_id: TurnRunnerId::new(),
            lease_token: TurnLeaseToken::new(),
        };
        let turn_state_store = Arc::new(StaticTurnStateStore::new(claimed.state.clone()));
        let context = LoopRunContext::new(turn_scope, turn_id, run_id, resolved);
        if mark_submitted {
            thread_service
                .mark_message_submitted(
                    &thread_scope_from_turn(&context.scope),
                    &thread_id,
                    accepted.message_id,
                    turn_id.to_string(),
                    run_id.to_string(),
                )
                .await
                .unwrap();
        }

        Self {
            thread_service,
            checkpoint_state_store,
            turn_state_store,
            loop_checkpoint_store,
            gateway,
            milestone_sink,
            thread_scope,
            thread_id,
            accepted_message_id: accepted.message_id,
            claimed,
            context,
        }
    }

    fn factory(
        &self,
    ) -> RebornLoopDriverHostFactory<InMemorySessionThreadService, RecordingGateway> {
        self.factory_with_loop_checkpoint_store(self.loop_checkpoint_store.clone())
    }

    fn factory_with_loop_checkpoint_store(
        &self,
        loop_checkpoint_store: Arc<dyn LoopCheckpointStore>,
    ) -> RebornLoopDriverHostFactory<InMemorySessionThreadService, RecordingGateway> {
        self.factory_with_config_and_loop_checkpoint_store(
            TextOnlyLoopHostConfig {
                max_messages: 8,
                require_model_route_snapshot: false,
            },
            loop_checkpoint_store,
        )
    }

    fn factory_with_config(
        &self,
        config: TextOnlyLoopHostConfig,
    ) -> RebornLoopDriverHostFactory<InMemorySessionThreadService, RecordingGateway> {
        self.factory_with_config_and_loop_checkpoint_store(
            config,
            self.loop_checkpoint_store.clone(),
        )
    }

    fn factory_with_config_and_loop_checkpoint_store(
        &self,
        config: TextOnlyLoopHostConfig,
        loop_checkpoint_store: Arc<dyn LoopCheckpointStore>,
    ) -> RebornLoopDriverHostFactory<InMemorySessionThreadService, RecordingGateway> {
        RebornLoopDriverHostFactory::new(
            Arc::clone(&self.thread_service),
            self.thread_scope.clone(),
            Arc::clone(&self.gateway),
            self.checkpoint_state_store.clone(),
            self.turn_state_store.clone(),
            loop_checkpoint_store,
            self.milestone_sink.clone(),
            config,
            InstructionSafetyContext::local_development_noop(),
        )
    }

    async fn build_host(&self) -> RebornLoopDriverHost {
        self.factory()
            .build_text_only_host(RebornLoopDriverHostRequest {
                claimed_run: self.claimed.clone(),
                loop_run_context: self.context.clone(),
            })
            .await
            .unwrap()
    }

    async fn stage_checkpoint_state(
        &self,
        kind: LoopCheckpointKind,
        payload: &[u8],
    ) -> brassclaw_turns::CheckpointStateRecord {
        self.checkpoint_state_store
            .put_checkpoint_state(PutCheckpointStateRequest::new(
                self.context.scope.clone(),
                self.context.turn_id,
                self.context.run_id,
                self.context.checkpoint_schema_id.clone(),
                self.context.checkpoint_schema_version,
                kind,
                payload.to_vec(),
            ))
            .await
            .unwrap()
    }

    fn milestones(&self) -> Vec<LoopHostMilestone> {
        self.milestone_sink.milestones()
    }

    fn milestone_names(&self) -> Vec<&'static str> {
        self.milestones()
            .iter()
            .map(|milestone| milestone.kind.kind_name())
            .collect()
    }
}

fn thread_scope_from_turn(scope: &TurnScope) -> ThreadScope {
    ThreadScope {
        tenant_id: scope.tenant_id.clone(),
        agent_id: scope.agent_id.clone().unwrap(),
        project_id: scope.project_id.clone(),
        owner_user_id: None,
    }
}

fn assign_driver_to_fixture(fixture: &mut HostFixture, descriptor: AgentLoopDriverDescriptor) {
    fixture.context.resolved_run_profile.loop_driver = descriptor.clone();
    fixture.context.loop_driver_id = descriptor.id.clone();
    fixture.context.loop_driver_version = descriptor.version;
    fixture.claimed.resolved_run_profile = fixture.context.resolved_run_profile.clone();
}

fn driver_request(context: &LoopRunContext) -> AgentLoopDriverRunRequest {
    AgentLoopDriverRunRequest {
        turn_id: context.turn_id,
        run_id: context.run_id,
        resolved_run_profile: context.resolved_run_profile.clone(),
    }
}

async fn assert_no_assistant_message(fixture: &HostFixture) {
    let history = fixture
        .thread_service
        .list_thread_history(ThreadHistoryRequest {
            scope: fixture.thread_scope.clone(),
            thread_id: fixture.thread_id.clone(),
        })
        .await
        .unwrap();
    assert!(
        !history
            .messages
            .iter()
            .any(|message| message.kind == MessageKind::Assistant)
    );
}

fn assert_driver_error_hides_raw_payloads(error: &AgentLoopDriverError) {
    assert_serialized_or_debug_hides_raw_payloads(&format!("{error:?}"));
}

fn assert_driver_public_outputs_hide_raw_payloads<T: serde::Serialize>(value: &T) {
    let wire = serde_json::to_string(value).unwrap();
    assert_serialized_or_debug_hides_raw_payloads(&wire);
}

fn assert_serialized_or_debug_hides_raw_payloads(wire: &str) {
    for forbidden in [
        "RAW_CHECKPOINT_PAYLOAD",
        "RAW_PROMPT_TEXT_SENTINEL",
        "RAW_PROVIDER_ERROR",
        "invalid api key",
        "sk-secret",
        "sk-prompt-secret",
        "sk-provider-secret",
        "/host/path",
        "tool_input",
        "model says hi",
    ] {
        assert!(
            !wire.contains(forbidden),
            "public output leaked {forbidden}"
        );
    }
}

fn assert_public_milestones_hide_raw_payloads(milestones: &[LoopHostMilestone]) {
    // Milestones are public progress metadata: they may carry durable refs and
    // safe summaries, never raw model text, checkpoint bytes, tool input,
    // secrets, or host paths. Drivers must rehydrate content through scoped
    // stores instead of learning it from milestone JSON.
    let wire = serde_json::to_string(milestones).unwrap();
    assert_serialized_or_debug_hides_raw_payloads(&wire);
}

struct FailingLoopCheckpointStore;

#[async_trait]
impl LoopCheckpointStore for FailingLoopCheckpointStore {
    async fn put_loop_checkpoint(
        &self,
        _request: PutLoopCheckpointRequest,
    ) -> Result<LoopCheckpointRecord, TurnError> {
        Err(TurnError::Unavailable {
            reason: "loop checkpoint store offline".to_string(),
        })
    }

    async fn get_loop_checkpoint(
        &self,
        _request: GetLoopCheckpointRequest,
    ) -> Result<Option<LoopCheckpointRecord>, TurnError> {
        Err(TurnError::Unavailable {
            reason: "loop checkpoint store offline".to_string(),
        })
    }
}

struct RecordingGateway {
    requests: Mutex<Vec<HostManagedModelRequest>>,
    response: Mutex<Result<HostManagedModelResponse, HostManagedModelError>>,
    barrier: Mutex<Option<Arc<GatewayResponseBarrier>>>,
}

struct GatewayResponseBarrier {
    entered: tokio::sync::Semaphore,
    release: tokio::sync::Semaphore,
}

impl RecordingGateway {
    fn reply(content: impl Into<String>) -> Self {
        Self {
            requests: Mutex::new(Vec::new()),
            response: Mutex::new(Ok(HostManagedModelResponse::assistant_reply(content))),
            barrier: Mutex::new(None),
        }
    }

    fn set_response(&self, response: Result<HostManagedModelResponse, HostManagedModelError>) {
        *self.response.lock().unwrap() = response;
    }

    fn fail_with_model_error(
        &self,
        kind: HostManagedModelErrorKind,
        raw_detail: impl Into<String>,
    ) {
        *self.response.lock().unwrap() = Err(HostManagedModelError::new(kind, raw_detail));
    }

    fn respond_with_capability_calls(&self) {
        *self.response.lock().unwrap() = Ok(HostManagedModelResponse {
            safe_text_deltas: Vec::new(),
            safe_reasoning_deltas: Vec::new(),
            usage: None,
            output: ParentLoopOutput::CapabilityCalls(vec![
                brassclaw_turns::run_profile::CapabilityCallCandidate {
                    surface_version: CapabilitySurfaceVersion::new("empty:v1").unwrap(),
                    capability_id: CapabilityId::new("demo.echo").unwrap(),
                    input_ref: CapabilityInputRef::new("input:opaque-tool-call").unwrap(),
                    effective_capability_ids: vec![CapabilityId::new("demo.echo").unwrap()],
                    provider_replay: None,
                },
            ]),
        });
    }

    fn requests(&self) -> Vec<HostManagedModelRequest> {
        self.requests.lock().unwrap().clone()
    }
}

#[async_trait]
impl HostManagedModelGateway for RecordingGateway {
    async fn stream_model(
        &self,
        request: HostManagedModelRequest,
    ) -> Result<HostManagedModelResponse, HostManagedModelError> {
        self.requests.lock().unwrap().push(request);
        let barrier = self.barrier.lock().unwrap().clone();
        if let Some(barrier) = barrier {
            barrier.entered.add_permits(1);
            barrier.release.acquire().await.unwrap().forget();
        }
        self.response.lock().unwrap().clone()
    }
}

#[derive(Default)]
struct RecordingBudgetAccountant {
    pre_calls: Mutex<usize>,
    post_calls: Mutex<Vec<bool>>,
}

impl RecordingBudgetAccountant {
    fn was_pre_called(&self) -> bool {
        *self.pre_calls.lock().unwrap() > 0
    }

    fn was_post_called(&self) -> bool {
        !self.post_calls.lock().unwrap().is_empty()
    }

    fn post_saw_failure(&self) -> bool {
        self.post_calls.lock().unwrap().iter().any(|failed| *failed)
    }
}

#[async_trait]
impl LoopModelBudgetAccountant for RecordingBudgetAccountant {
    async fn pre_model_work(
        &self,
        _context: &LoopRunContext,
        _request: &ModelWorkRequest,
    ) -> Result<(), LoopModelGatewayError> {
        *self.pre_calls.lock().unwrap() += 1;
        Ok(())
    }

    async fn post_model_work(
        &self,
        _context: &LoopRunContext,
        _request: &ModelWorkRequest,
        outcome: ModelWorkOutcome,
    ) -> Result<(), LoopModelGatewayError> {
        self.post_calls
            .lock()
            .unwrap()
            .push(matches!(outcome, ModelWorkOutcome::Failure(_)));
        Ok(())
    }
}

#[derive(Default)]
struct RejectingSystemInferenceBudgetAccountant {
    pre_calls: Mutex<usize>,
}

impl RejectingSystemInferenceBudgetAccountant {
    fn was_pre_called(&self) -> bool {
        *self.pre_calls.lock().unwrap() > 0
    }
}

#[async_trait]
impl LoopModelBudgetAccountant for RejectingSystemInferenceBudgetAccountant {
    async fn pre_model_work(
        &self,
        _context: &LoopRunContext,
        request: &ModelWorkRequest,
    ) -> Result<(), LoopModelGatewayError> {
        assert!(matches!(
            request.kind,
            ModelWorkKind::SystemInference { .. }
        ));
        *self.pre_calls.lock().unwrap() += 1;
        Err(LoopModelGatewayError::new(
            AgentLoopHostErrorKind::BudgetExceeded,
            "system inference budget exceeded",
        )
        .expect("safe summary is valid"))
    }

    async fn post_model_work(
        &self,
        _context: &LoopRunContext,
        _request: &ModelWorkRequest,
        _outcome: ModelWorkOutcome,
    ) -> Result<(), LoopModelGatewayError> {
        panic!("post_model_work must not run when pre_model_work rejects")
    }
}

#[tokio::test]
async fn monty_model_capture_persists_resolved_prompt_and_structured_response() {
    use brassclaw_interceptor::{InterceptorStore, PacketStatus, PgInterceptorStore};
    use brassclaw_reborn::monty_task_host::MontyTaskHost;
    use brassclaw_turns::run_profile::{MontyTaskAttempt, MontyTaskHandoff};

    let database = native_pg::NativePostgres::start().await;
    let fixture = HostFixture::new(
        "opaque-capture-conversation",
        "question with {{vars.literal}} and quotes '",
    )
    .await;
    let store = Arc::new(PgInterceptorStore::new(
        database.pool.clone(),
        fixture.thread_scope.tenant_id.to_string(),
    ));
    let host = fixture
        .factory()
        .with_interceptor_store(store.clone())
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap();
    let task = MontyTaskHost::new(
        MontyTaskHandoff::new(
            AgentLoopDriverRunRequest {
                turn_id: fixture.context.turn_id,
                run_id: fixture.context.run_id,
                resolved_run_profile: fixture.context.resolved_run_profile.clone(),
            },
            MontyTaskAttempt {
                run_id: fixture.context.run_id,
                runner_id: fixture.claimed.runner_id,
                lease_token: fixture.claimed.lease_token,
            },
            Arc::new(host),
        )
        .unwrap(),
    );
    let mut expected_outputs = Vec::new();
    for iteration in 0..2 {
        if iteration == 1 {
            fixture.gateway.respond_with_capability_calls();
        }
        let bundle = task
            .build_prompt_bundle(LoopPromptBundleRequest {
                mode: PromptMode::TextOnly,
                context_cursor: None,
                surface_version: None,
                checkpoint_state_ref: None,
                max_messages: None,
                inline_messages: Vec::new(),
                capability_view: None,
                recipe_hint: None,
            })
            .await
            .unwrap();
        let response = task
            .stream_model(LoopModelRequest {
                dispatch_policy: Default::default(),
                messages: bundle.messages,
                surface_version: bundle.surface_version,
                ..LoopModelRequest::default()
            })
            .await
            .unwrap();
        expected_outputs.push(response.output);
    }
    let requests = fixture.gateway.requests();
    let mut packets = store.list_recent(10).await.unwrap();
    packets.sort_by_key(|packet| packet.iteration);
    assert_eq!(packets.len(), 2);
    for (index, packet) in packets.iter().enumerate() {
        assert_eq!(packet.run_id, fixture.context.run_id.to_string());
        assert_eq!(packet.iteration, index as u32);
        assert_eq!(packet.status, PacketStatus::Complete);
        assert!(packet.completed_at.is_some());
        let sent: Vec<_> = requests[index]
            .messages
            .iter()
            .map(|message| {
                (
                    match message.role {
                        HostManagedModelMessageRole::System => "system",
                        HostManagedModelMessageRole::User => "user",
                        HostManagedModelMessageRole::Assistant => "assistant",
                        HostManagedModelMessageRole::ToolResult => "tool_result_reference",
                    }
                    .to_owned(),
                    message.content.clone(),
                )
            })
            .collect();
        assert_eq!(packet.prompt.messages, sent);
        assert!(
            packet
                .prompt
                .messages
                .iter()
                .any(|(role, content)| role == "user"
                    && content == "question with {{vars.literal}} and quotes '")
        );
        assert_eq!(packet.prompt.segments.len(), sent.len());
        let exchange = packet.model_exchange.as_ref().unwrap();
        assert_eq!(exchange.format, "host-model-exchange/1");
        assert_eq!(
            exchange.original_request_bytes,
            exchange.effective_request_bytes.as_deref().unwrap()
        );
        let request: HostManagedModelRequest =
            serde_json::from_str(&exchange.original_request_bytes).unwrap();
        assert_eq!(request, requests[index]);
        let response: HostManagedModelResponse =
            serde_json::from_str(exchange.response_bytes.as_deref().unwrap()).unwrap();
        assert_eq!(response.output, expected_outputs[index]);
        assert!(exchange.failure.is_none());
    }
    assert_eq!(packets[0].kohai_response.as_deref(), Some("model says hi"));
    assert_eq!(
        serde_json::from_str::<ParentLoopOutput>(packets[1].kohai_response.as_deref().unwrap())
            .unwrap(),
        expected_outputs[1]
    );
    assert!(matches!(
        expected_outputs[1],
        ParentLoopOutput::CapabilityCalls(_)
    ));
    // No tool or reply is dispatched merely because telemetry observes it.
    assert!(task.finalized_reply_ref().is_none());
    // A returned error is retained without claiming the provider did no work.
    fixture.gateway.set_response(Err(HostManagedModelError::new(
        HostManagedModelErrorKind::Unavailable,
        "private provider detail",
    )));
    let bundle = task
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: None,
            max_messages: None,
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();
    assert!(
        task.stream_model(LoopModelRequest {
            dispatch_policy: Default::default(),
            messages: bundle.messages,
            surface_version: bundle.surface_version,
            ..LoopModelRequest::default()
        })
        .await
        .is_err()
    );
    let failed = store
        .list_recent(10)
        .await
        .unwrap()
        .into_iter()
        .find(|packet| packet.iteration == 2)
        .unwrap();
    assert!(failed.completed_at.is_none());
    assert!(failed.kohai_response.is_none());
    let exchange = failed.model_exchange.unwrap();
    assert!(exchange.response_bytes.is_none());
    assert!(exchange.effective_request_bytes.is_some());
    assert_eq!(exchange.failure.as_ref().unwrap()["stage"], "kohai_gateway");
    assert_eq!(
        exchange.failure.as_ref().unwrap()["provider_outcome"],
        "unresolved"
    );
    assert_eq!(
        exchange.failure.as_ref().unwrap()["kohai_gateway_entered"],
        true
    );
    assert!(
        !serde_json::to_string(&exchange)
            .unwrap()
            .contains("private provider detail")
    );
}

#[cfg(feature = "root-llm-provider")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[tracing_test::traced_test]
async fn monty_model_capture_rerouting_keeps_selected_system_prefix_and_records_review() {
    use brassclaw_interceptor::{
        InterceptorStore, PacketStatus, PgInterceptorStore, SempaiReviewOutcome,
        SharedInterceptorMode,
    };
    use brassclaw_loop_support::{GovernorBackedAccountant, ModelCost, StaticModelCostTable};
    use brassclaw_resources::{
        BudgetPeriod, PersistentResourceGovernor, PgResourceGovernorStore, ResourceAccount,
        ResourceGovernor, ResourceLimits,
    };
    use brassclaw_turns::run_profile::{LoopInterceptorPort, LoopModelUsage, ModelProfileId};
    use rust_decimal::Decimal;
    brassclaw_reborn::loop_driver_host::init_sempai_persona("review the resolved prompt".into());
    let database = native_pg::NativePostgres::start().await;
    let mut fixture = HostFixture::new(
        "opaque-rerouting-conversation",
        "original volatile question",
    )
    .await;
    fixture.context = fixture
        .context
        .with_actor(fixture.claimed.state.actor.clone().unwrap());
    let store = Arc::new(PgInterceptorStore::new(
        database.pool.clone(),
        fixture.thread_scope.tenant_id.to_string(),
    ));
    let governor = Arc::new(PersistentResourceGovernor::new(
        PgResourceGovernorStore::new(
            database.pool.clone(),
            fixture.thread_scope.tenant_id.to_string(),
        ),
    ));
    let account = ResourceAccount::user(
        fixture.thread_scope.tenant_id.clone(),
        fixture.context.actor.as_ref().unwrap().user_id.clone(),
    );
    governor
        .set_limit(
            account.clone(),
            ResourceLimits {
                max_usd: Some(Decimal::new(1000, 0)),
                period: BudgetPeriod::Rolling24h,
                ..ResourceLimits::default()
            },
        )
        .unwrap();
    let cost = ModelCost {
        input_per_token: Decimal::new(1, 2),
        output_per_token: Decimal::new(1, 1),
        max_output_tokens: 32,
        cache_write_multiplier_milli: 0,
        cache_read_multiplier_milli: 0,
    };
    let costs = Arc::new(
        StaticModelCostTable::new()
            .with_entry(
                fixture
                    .context
                    .resolved_run_profile
                    .model_profile_id
                    .clone(),
                cost,
            )
            .with_entry(ModelProfileId::new("sempai_model").unwrap(), cost),
    );
    let accountant = Arc::new(GovernorBackedAccountant::new(governor.clone(), costs));
    fixture
        .gateway
        .set_response(Ok(HostManagedModelResponse::assistant_reply(
            "model says hi",
        )
        .with_usage(LoopModelUsage {
            input_tokens: 3,
            output_tokens: 2,
            cache_read_input_tokens: 0,
            cache_creation_input_tokens: 0,
        })));
    let mut review = SempaiReviewOutcome {
        adjusted_volatile_messages: Vec::new(),
        bridge_messages: vec![("system".into(), "reviewed bridge".into())],
        composition_summary: "retain the selected prefix".into(),
        proposed_recipe_updates: Vec::new(),
        proposed_intent_examples: Vec::new(),
        settings_adjustments: Vec::new(),
        proposed_components: Vec::new(),
    };
    let sempai = Arc::new(RecordingGateway::reply(
        serde_json::to_string(&review).unwrap(),
    ));
    let mode = SharedInterceptorMode::new();
    let host = fixture
        .factory()
        .with_identity_context_source(Arc::new(StaticIdentityContextSource::new(vec![
            trusted_identity(
                "AGENTS.md",
                "selected identity prefix",
                IdentityApplicability::Always,
            ),
        ])))
        .with_model_budget_accountant(accountant)
        .with_interceptor_store(store.clone())
        .with_sempai_gateway(sempai.clone())
        .with_interceptor_mode(mode.clone())
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap();
    let bundle = host
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: None,
            max_messages: None,
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();
    host.stream_model(LoopModelRequest {
        dispatch_policy: Default::default(),
        messages: bundle.messages,
        surface_version: bundle.surface_version,
        ..LoopModelRequest::default()
    })
    .await
    .unwrap();
    assert!(sempai.requests().is_empty());
    let baseline = fixture.gateway.requests().remove(0);
    let prefix_length = baseline
        .messages
        .iter()
        .take_while(|message| message.role == HostManagedModelMessageRole::System)
        .count();
    review.adjusted_volatile_messages = baseline.messages[prefix_length..]
        .iter()
        .map(|message| {
            let role = match message.role {
                HostManagedModelMessageRole::System => "system",
                HostManagedModelMessageRole::User => "user",
                HostManagedModelMessageRole::Assistant => "assistant",
                HostManagedModelMessageRole::ToolResult => "tool_result_reference",
            };
            let content = if message.role == HostManagedModelMessageRole::User {
                "reviewed volatile question".to_owned()
            } else {
                message.content.clone()
            };
            (role.to_owned(), content)
        })
        .collect();
    sempai.set_response(Ok(HostManagedModelResponse::assistant_reply(
        serde_json::to_string(&review).unwrap(),
    )
    .with_usage(LoopModelUsage {
        input_tokens: 7,
        output_tokens: 3,
        cache_read_input_tokens: 0,
        cache_creation_input_tokens: 0,
    })));
    mode.set_rerouting();
    let bundle = host
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: None,
            max_messages: None,
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();
    // The reference-only executor hook no longer creates a competing packet.
    assert!(
        host.on_prompt_assembled(
            &fixture.context.run_id.to_string(),
            0,
            json!({"messages": &bundle.messages})
        )
        .await
        .is_none()
    );
    host.stream_model(LoopModelRequest {
        dispatch_policy: Default::default(),
        messages: bundle.messages,
        surface_version: bundle.surface_version,
        ..LoopModelRequest::default()
    })
    .await
    .unwrap();
    let mut packets = store.list_recent(10).await.unwrap();
    packets.sort_by_key(|packet| packet.iteration);
    assert_eq!(packets.len(), 2);
    assert_eq!(packets[0].status, PacketStatus::Complete);
    let packet = &packets[1];
    assert_eq!(
        sempai.requests().len(),
        1,
        "rerouting reaches the actual review gateway"
    );
    let expected_response = sempai.response.lock().unwrap().clone().unwrap();
    let ParentLoopOutput::AssistantReply(expected_review) = expected_response.output else {
        panic!("review fixture must be textual");
    };
    let _: SempaiReviewOutcome = serde_json::from_str(&expected_review.content)
        .expect("review fixture JSON survives model sanitization");
    assert_eq!(
        packet.status,
        PacketStatus::SempaiReviewed,
        "resolved roles: {:?}; reviewed roles: {:?}",
        packet
            .prompt
            .messages
            .iter()
            .map(|(role, _)| role)
            .collect::<Vec<_>>(),
        review
            .adjusted_volatile_messages
            .iter()
            .map(|(role, _)| role)
            .collect::<Vec<_>>()
    );
    assert!(packet.completed_at.is_some());
    assert_eq!(packet.kohai_response.as_deref(), Some("model says hi"));
    assert_eq!(
        packet.sempai_review.as_ref().unwrap().composition_summary,
        review.composition_summary
    );
    let sent = fixture.gateway.requests();
    let checked = sempai.requests();
    assert_eq!(sent.len(), 2);
    assert_eq!(checked.len(), 1);
    let exchange = packet.model_exchange.as_ref().unwrap();
    let original: serde_json::Value =
        serde_json::from_str(&exchange.original_request_bytes).unwrap();
    let effective: serde_json::Value =
        serde_json::from_str(exchange.effective_request_bytes.as_deref().unwrap()).unwrap();
    assert_ne!(original, effective);
    assert_eq!(
        original["messages"][0]["content"],
        baseline.messages[0].content
    );
    for (retained, (role, content)) in original["messages"]
        .as_array()
        .unwrap()
        .iter()
        .zip(&packet.prompt.messages)
    {
        assert_eq!(retained["content"], *content);
        assert!(matches!(role.as_str(), "system" | "user" | "assistant"));
    }
    assert_eq!(
        effective["messages"].as_array().unwrap().len(),
        sent[1].messages.len()
    );
    for (actual, retained) in sent[1]
        .messages
        .iter()
        .zip(effective["messages"].as_array().unwrap())
    {
        assert_eq!(retained["content"], actual.content);
        assert_eq!(retained["content_ref"], actual.content_ref.as_str());
    }
    let prefix_length = packet
        .prompt
        .messages
        .iter()
        .take_while(|(role, _)| role == "system")
        .count();
    assert!(prefix_length > 0);
    for index in 0..prefix_length {
        assert_eq!(sent[1].messages[index], checked[0].messages[index]);
        assert_eq!(
            sent[1].messages[index].content,
            packet.prompt.messages[index].1
        );
    }
    assert_eq!(sent[1].messages[prefix_length].content, "reviewed bridge");
    assert!(
        sent[1]
            .messages
            .iter()
            .any(|message| message.role == HostManagedModelMessageRole::User
                && message.content == "reviewed volatile question")
    );
    for (index, original) in baseline.messages[prefix_length..].iter().enumerate() {
        if original.role == HostManagedModelMessageRole::System {
            assert_eq!(&sent[1].messages[prefix_length + 1 + index], original);
        }
    }
    assert!(
        checked[0]
            .messages
            .last()
            .unwrap()
            .content
            .contains("original volatile question")
    );
    assert!(
        packet
            .prompt
            .messages
            .iter()
            .any(|(_, content)| content == "original volatile question")
    );
    let ledger = governor.account_snapshot(&account).unwrap().unwrap().ledger;
    assert_eq!(ledger.spent.usd, Decimal::new(83, 2));
    assert_eq!(ledger.spent.input_tokens, 13);
    assert_eq!(ledger.spent.output_tokens, 7);
    assert_eq!(ledger.reserved.usd, Decimal::ZERO);
}

#[cfg(feature = "root-llm-provider")]
struct DenySempaiPolicy;
#[cfg(feature = "root-llm-provider")]
#[async_trait]
impl brassclaw_turns::run_profile::LoopModelPolicyGuard for DenySempaiPolicy {
    async fn check_model_work_policy(
        &self,
        _context: &LoopRunContext,
        work: &ModelWorkRequest,
    ) -> Result<(), LoopModelGatewayError> {
        if work.kind == ModelWorkKind::SempaiReview {
            Err(LoopModelGatewayError::new(
                AgentLoopHostErrorKind::PolicyDenied,
                "Sempai model policy denied",
            )
            .unwrap())
        } else {
            Ok(())
        }
    }
}

#[cfg(feature = "root-llm-provider")]
#[tokio::test]
async fn monty_model_capture_policy_denial_prevents_both_provider_calls() {
    use brassclaw_interceptor::{
        InterceptorStore, PacketStatus, PgInterceptorStore, SharedInterceptorMode,
    };
    brassclaw_reborn::loop_driver_host::init_sempai_persona("review the resolved prompt".into());
    let database = native_pg::NativePostgres::start().await;
    let fixture = HostFixture::new("opaque-denied-review", "policy check").await;
    let store = Arc::new(PgInterceptorStore::new(
        database.pool.clone(),
        fixture.thread_scope.tenant_id.to_string(),
    ));
    let sempai = Arc::new(RecordingGateway::reply("must not reach provider"));
    let mode = SharedInterceptorMode::new();
    mode.set_rerouting();
    let host = fixture
        .factory()
        .with_interceptor_store(store.clone())
        .with_sempai_gateway(sempai.clone())
        .with_interceptor_mode(mode)
        .with_model_policy_guard(Arc::new(DenySempaiPolicy))
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap();
    let bundle = host
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: None,
            max_messages: None,
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();
    let error = host
        .stream_model(LoopModelRequest {
            dispatch_policy: Default::default(),
            messages: bundle.messages,
            surface_version: bundle.surface_version,
            ..LoopModelRequest::default()
        })
        .await
        .unwrap_err();
    assert_eq!(error.kind, AgentLoopHostErrorKind::PolicyDenied);
    assert!(sempai.requests().is_empty());
    assert!(fixture.gateway.requests().is_empty());
    let packets = store.list_recent(10).await.unwrap();
    assert_eq!(packets.len(), 1);
    assert_eq!(packets[0].status, PacketStatus::AwaitingKohai);
    assert!(packets[0].completed_at.is_none());
    assert!(packets[0].kohai_response.is_none());
    let exchange = packets[0].model_exchange.as_ref().unwrap();
    assert!(exchange.effective_request_bytes.is_none());
    assert!(exchange.response_bytes.is_none());
    assert_eq!(
        exchange.failure.as_ref().unwrap()["stage"],
        "sempai_preparation"
    );
    assert_eq!(
        exchange.failure.as_ref().unwrap()["kohai_gateway_entered"],
        false
    );
}

#[cfg(feature = "root-llm-provider")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn monty_model_capture_review_budget_denial_releases_primary_hold() {
    use brassclaw_interceptor::{
        InterceptorStore, PacketStatus, PgInterceptorStore, SharedInterceptorMode,
    };
    use brassclaw_loop_support::{GovernorBackedAccountant, ModelCost, StaticModelCostTable};
    use brassclaw_resources::{
        BudgetPeriod, PersistentResourceGovernor, PgResourceGovernorStore, ResourceAccount,
        ResourceGovernor, ResourceLimits,
    };
    use brassclaw_turns::run_profile::ModelProfileId;
    use rust_decimal::Decimal;
    brassclaw_reborn::loop_driver_host::init_sempai_persona("review the resolved prompt".into());
    let database = native_pg::NativePostgres::start().await;
    let mut fixture = HostFixture::new("opaque-budget-review", "check review budget").await;
    fixture.context = fixture
        .context
        .with_actor(fixture.claimed.state.actor.clone().unwrap());
    let store = Arc::new(PgInterceptorStore::new(
        database.pool.clone(),
        fixture.thread_scope.tenant_id.to_string(),
    ));
    let governor = Arc::new(PersistentResourceGovernor::new(
        PgResourceGovernorStore::new(
            database.pool.clone(),
            fixture.thread_scope.tenant_id.to_string(),
        ),
    ));
    let account = ResourceAccount::user(
        fixture.thread_scope.tenant_id.clone(),
        fixture.context.actor.as_ref().unwrap().user_id.clone(),
    );
    governor
        .set_limit(
            account.clone(),
            ResourceLimits {
                max_usd: Some(Decimal::new(1, 2)),
                period: BudgetPeriod::Rolling24h,
                ..ResourceLimits::default()
            },
        )
        .unwrap();
    let costs = Arc::new(
        StaticModelCostTable::new()
            .with_entry(
                fixture
                    .context
                    .resolved_run_profile
                    .model_profile_id
                    .clone(),
                ModelCost::with_cache_pricing(Decimal::ZERO, Decimal::ZERO, 32),
            )
            .with_entry(
                ModelProfileId::new("sempai_model").unwrap(),
                ModelCost {
                    input_per_token: Decimal::new(1, 2),
                    output_per_token: Decimal::new(1, 1),
                    max_output_tokens: 32,
                    cache_write_multiplier_milli: 0,
                    cache_read_multiplier_milli: 0,
                },
            ),
    );
    let sempai = Arc::new(RecordingGateway::reply("must not reach provider"));
    let mode = SharedInterceptorMode::new();
    mode.set_rerouting();
    let host = fixture
        .factory()
        .with_model_budget_accountant(Arc::new(GovernorBackedAccountant::new(
            governor.clone(),
            costs,
        )))
        .with_interceptor_store(store.clone())
        .with_sempai_gateway(sempai.clone())
        .with_interceptor_mode(mode)
        .build_text_only_host(RebornLoopDriverHostRequest {
            claimed_run: fixture.claimed.clone(),
            loop_run_context: fixture.context.clone(),
        })
        .await
        .unwrap();
    let bundle = host
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: None,
            max_messages: None,
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();
    let error = host
        .stream_model(LoopModelRequest {
            dispatch_policy: Default::default(),
            messages: bundle.messages,
            surface_version: bundle.surface_version,
            ..LoopModelRequest::default()
        })
        .await
        .unwrap_err();
    assert_eq!(error.kind, AgentLoopHostErrorKind::BudgetExceeded);
    assert!(sempai.requests().is_empty());
    assert!(fixture.gateway.requests().is_empty());
    let ledger = governor.account_snapshot(&account).unwrap().unwrap().ledger;
    assert_eq!(ledger.spent.usd, Decimal::ZERO);
    assert_eq!(ledger.reserved.usd, Decimal::ZERO);
    assert_eq!(ledger.reserved.input_tokens, 0);
    assert_eq!(ledger.reserved.output_tokens, 0);
    let packets = store.list_recent(10).await.unwrap();
    assert_eq!(packets.len(), 1);
    assert_eq!(packets[0].status, PacketStatus::AwaitingKohai);
    assert!(packets[0].completed_at.is_none());
    let exchange = packets[0].model_exchange.as_ref().unwrap();
    assert!(exchange.effective_request_bytes.is_none());
    assert_eq!(
        exchange.failure.as_ref().unwrap()["kind"],
        "budget_exceeded"
    );

    // A native store rejection must preserve the primary hold even though the
    // trusted adapter proved non-submission. No error category may turn an
    // unacknowledged release into zero spend or permit another provider call.
    let client = database.pool.get().await.unwrap();
    client.batch_execute(r#"
        CREATE FUNCTION reject_primary_release() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            IF EXISTS (
                SELECT 1 FROM jsonb_array_elements(NEW.payload #> '{state,reservations}') AS current_record
                WHERE current_record->1->>'status' = 'Released'
                AND NOT EXISTS (
                    SELECT 1 FROM jsonb_array_elements(OLD.payload #> '{state,reservations}') AS prior_record
                    WHERE prior_record->0 = current_record->0
                    AND prior_record->1->>'status' = 'Released'
                )
            ) THEN
                RAISE EXCEPTION 'deliberate primary release rejection';
            END IF;
            RETURN NEW;
        END $$;
        CREATE TRIGGER reject_primary_release BEFORE UPDATE ON brassclaw_resource_accounts
        FOR EACH ROW EXECUTE FUNCTION reject_primary_release();
    "#).await.unwrap();
    let bundle = host
        .build_prompt_bundle(LoopPromptBundleRequest {
            mode: PromptMode::TextOnly,
            context_cursor: None,
            surface_version: None,
            checkpoint_state_ref: None,
            max_messages: None,
            inline_messages: Vec::new(),
            capability_view: None,
            recipe_hint: None,
        })
        .await
        .unwrap();
    let error = host
        .stream_model(LoopModelRequest {
            messages: bundle.messages,
            surface_version: bundle.surface_version,
            ..LoopModelRequest::default()
        })
        .await
        .unwrap_err();
    assert_eq!(error.kind, AgentLoopHostErrorKind::BudgetAccountingFailed);
    let ledger = governor.account_snapshot(&account).unwrap().unwrap().ledger;
    assert_eq!(ledger.spent.usd, Decimal::ZERO);
    assert!(ledger.reserved.input_tokens > 0);
    assert_eq!(ledger.reserved.output_tokens, 32);
    assert!(sempai.requests().is_empty());
    assert!(fixture.gateway.requests().is_empty());
    assert_eq!(store.list_recent(10).await.unwrap().len(), 2);
}
