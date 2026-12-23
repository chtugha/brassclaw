use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use tokio_util::sync::CancellationToken;

use brassclaw_host_api::{TenantId, ThreadId};
use brassclaw_turns::{
    AcceptedMessageRef, AgentLoopDriverError, AgentLoopDriverRunRequest, EventCursor,
    LoopCheckpointKind, LoopCompleted, LoopCompletionKind, LoopExit, LoopExitId, LoopExitMapping,
    LoopMessageRef, ReplyTargetBindingRef, RunProfileVersion, SourceBindingRef, TurnError, TurnId,
    TurnLeaseToken, TurnRunId, TurnRunState, TurnRunnerId, TurnScope, TurnStatus,
    run_profile::{
        AgentLoopDriverHost, AgentLoopHostError, CheckpointSchemaId, LoopDriverId,
        MontyTurnDriverPort,
    },
    runner::{
        ApplyValidatedLoopExitRequest, BlockRunRequest, CancelRunCompletionRequest,
        ClaimRunRequest, ClaimedTurnRun, CompleteRunRequest, FailRunRequest, HeartbeatRequest,
        RecordModelRouteSnapshotRequest, RecordRunnerFailureRequest, RecoverExpiredLeasesRequest,
        RecoverExpiredLeasesResponse, RelinquishRunRequest, TurnRunTransitionPort,
        TurnRunnerOutcome,
    },
};

use crate::loop_exit_applier::{InMemoryLoopExitEvidencePort, LoopExitApplier};

use super::*;

// ─── Test helpers ───────────────────────────────────────────────────────────

fn test_scope() -> TurnScope {
    TurnScope::new(
        TenantId::new("test-tenant").expect("valid"),
        None,
        None,
        ThreadId::new("test-thread").expect("valid"),
    )
}

fn test_descriptor() -> brassclaw_turns::run_profile::AgentLoopDriverDescriptor {
    brassclaw_turns::run_profile::AgentLoopDriverDescriptor {
        id: LoopDriverId::new("test_loop").expect("valid"),
        version: RunProfileVersion::new(1),
        checkpoint_schema_id: Some(CheckpointSchemaId::new("test_checkpoint").expect("valid")),
        checkpoint_schema_version: Some(RunProfileVersion::new(1)),
    }
}

fn test_resolved_profile_with_driver(
    desc: &brassclaw_turns::run_profile::AgentLoopDriverDescriptor,
) -> brassclaw_turns::ResolvedRunProfile {
    use brassclaw_turns::run_profile::*;
    use brassclaw_turns::*;

    ResolvedRunProfile {
        run_class_id: RunClassId::new("test_class").expect("valid"),
        profile_id: RunProfileId::default_profile(),
        profile_version: RunProfileVersion::new(1),
        loop_driver: desc.clone(),
        checkpoint_schema_id: desc
            .checkpoint_schema_id
            .clone()
            .unwrap_or_else(|| CheckpointSchemaId::new("fallback_checkpoint").expect("valid")),
        checkpoint_schema_version: desc
            .checkpoint_schema_version
            .unwrap_or_else(|| RunProfileVersion::new(1)),
        model_profile_id: ModelProfileId::new("test_model").expect("valid"),
        capability_surface_profile_id: CapabilitySurfaceProfileId::new("test_capabilities")
            .expect("valid"),
        context_profile_id: ContextProfileId::new("test_context").expect("valid"),
        steering_policy: SteeringPolicy {
            allow_steering: false,
            allow_interrupt: true,
            allow_driver_specific_nudges: false,
        },
        cancellation_policy: CancellationPolicy {
            allow_cancel: true,
            require_checkpoint_before_cancel: false,
        },
        checkpoint_policy: CheckpointPolicy {
            require_before_model: false,
            require_before_side_effect: false,
            require_before_block: true,
            max_checkpoint_bytes: 64 * 1024,
            require_final_checkpoint: false,
            allow_no_reply_completion: false,
        },
        resource_budget_policy: ResourceBudgetPolicy {
            tier: ResourceBudgetTier::new("test_tier").expect("valid"),
            max_model_calls: 32,
            max_capability_invocations: 64,
        },
        personal_context_policy: brassclaw_turns::run_profile::PersonalContextPolicy::Excluded,
        runtime_constraints: RuntimeProfileConstraints {
            allow_raw_runtime_backend_selection: false,
            allow_broad_capability_surface: false,
        },
        runner_pool_id: None,
        scheduling_class: SchedulingClass::new("interactive").expect("valid"),
        concurrency_class: ConcurrencyClass::new("thread_serial").expect("valid"),
        resolution_fingerprint: RunProfileFingerprint::new("test-fingerprint-v1").expect("valid"),
        provenance: RedactedRunProfileProvenance {
            sources: vec![],
            effective_privileges: vec![],
        },
    }
}

fn test_run_state(scope: TurnScope, status: TurnStatus) -> TurnRunState {
    TurnRunState {
        scope,
        actor: None,
        turn_id: TurnId::new(),
        run_id: TurnRunId::new(),
        status,
        accepted_message_ref: AcceptedMessageRef::new("test-msg").expect("valid"),
        source_binding_ref: SourceBindingRef::new("test-source").expect("valid"),
        reply_target_binding_ref: ReplyTargetBindingRef::new("test-reply").expect("valid"),
        resolved_run_profile_id: brassclaw_turns::RunProfileId::default_profile(),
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
        event_cursor: EventCursor(0),
    }
}

fn test_completed_exit() -> LoopExit {
    LoopExit::Completed(LoopCompleted {
        completion_kind: LoopCompletionKind::FinalReply,
        reply_message_refs: vec![LoopMessageRef::new("msg:test-1").expect("valid")],
        result_refs: vec![],
        final_checkpoint_id: None,
        usage_summary_ref: None,
        exit_id: LoopExitId::new("exit:test-1").expect("valid"),
    })
}

// ─── Mock transition port ───────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
enum TransitionCall {
    Claim,
    Heartbeat,
    RecoverExpiredLeases,
    ApplyValidatedLoopExit,
    RecordModelRouteSnapshot,
    RecordRunnerFailure,
    Relinquish,
}

struct MockTransitionPort {
    claim_results: Mutex<Vec<Result<Option<ClaimedTurnRun>, TurnError>>>,
    heartbeat_result: Mutex<Result<EventCursor, TurnError>>,
    recover_result: Mutex<Result<RecoverExpiredLeasesResponse, TurnError>>,
    apply_exit_result: Mutex<Result<TurnRunState, TurnError>>,
    runner_failure_result: Mutex<Result<TurnRunState, TurnError>>,
    applied_mappings: Mutex<Vec<LoopExitMapping>>,
    calls: Mutex<Vec<TransitionCall>>,
    claim_requests: Mutex<Vec<ClaimRunRequest>>,
    heartbeat_requests: Mutex<Vec<HeartbeatRequest>>,
    recover_requests: Mutex<Vec<RecoverExpiredLeasesRequest>>,
    apply_exit_requests: Mutex<Vec<ApplyValidatedLoopExitRequest>>,
    route_snapshot_requests: Mutex<Vec<RecordModelRouteSnapshotRequest>>,
    runner_failure_requests: Mutex<Vec<RecordRunnerFailureRequest>>,
    relinquish_result: Mutex<Result<TurnRunState, TurnError>>,
    relinquish_requests: Mutex<Vec<RelinquishRunRequest>>,
}

impl MockTransitionPort {
    fn new() -> Self {
        Self {
            claim_results: Mutex::new(Vec::new()),
            heartbeat_result: Mutex::new(Ok(EventCursor(1))),
            recover_result: Mutex::new(Ok(RecoverExpiredLeasesResponse {
                recovered: Vec::new(),
            })),
            apply_exit_result: Mutex::new(Ok(test_run_state(test_scope(), TurnStatus::Completed))),
            runner_failure_result: Mutex::new(Ok(test_run_state(test_scope(), TurnStatus::Failed))),
            applied_mappings: Mutex::new(Vec::new()),
            calls: Mutex::new(Vec::new()),
            claim_requests: Mutex::new(Vec::new()),
            heartbeat_requests: Mutex::new(Vec::new()),
            recover_requests: Mutex::new(Vec::new()),
            apply_exit_requests: Mutex::new(Vec::new()),
            route_snapshot_requests: Mutex::new(Vec::new()),
            runner_failure_requests: Mutex::new(Vec::new()),
            relinquish_result: Mutex::new(Ok(test_run_state(test_scope(), TurnStatus::Queued))),
            relinquish_requests: Mutex::new(Vec::new()),
        }
    }

    fn with_claim_result(self, result: Result<Option<ClaimedTurnRun>, TurnError>) -> Self {
        self.claim_results.lock().expect("lock").push(result);
        self
    }

    fn with_heartbeat_result(self, result: Result<EventCursor, TurnError>) -> Self {
        *self.heartbeat_result.lock().expect("lock") = result;
        self
    }

    fn calls(&self) -> Vec<TransitionCall> {
        self.calls.lock().expect("lock").clone()
    }

    fn applied_mappings(&self) -> Vec<LoopExitMapping> {
        self.applied_mappings.lock().expect("lock").clone()
    }
}

#[async_trait]
impl TurnRunTransitionPort for MockTransitionPort {
    async fn claim_next_run(
        &self,
        request: ClaimRunRequest,
    ) -> Result<Option<ClaimedTurnRun>, TurnError> {
        self.calls.lock().expect("lock").push(TransitionCall::Claim);
        self.claim_requests
            .lock()
            .expect("lock")
            .push(request.clone());
        let mut results = self.claim_results.lock().expect("lock");
        if results.is_empty() {
            Ok(None)
        } else {
            results.remove(0).map(|maybe_claimed| {
                maybe_claimed.map(|mut claimed| {
                    claimed.runner_id = request.runner_id;
                    claimed.lease_token = request.lease_token;
                    claimed.state.status = TurnStatus::Running;
                    claimed
                })
            })
        }
    }

    async fn heartbeat(&self, request: HeartbeatRequest) -> Result<EventCursor, TurnError> {
        self.calls
            .lock()
            .expect("lock")
            .push(TransitionCall::Heartbeat);
        self.heartbeat_requests.lock().expect("lock").push(request);
        self.heartbeat_result.lock().expect("lock").clone()
    }

    async fn recover_expired_leases(
        &self,
        request: RecoverExpiredLeasesRequest,
    ) -> Result<RecoverExpiredLeasesResponse, TurnError> {
        self.calls
            .lock()
            .expect("lock")
            .push(TransitionCall::RecoverExpiredLeases);
        self.recover_requests.lock().expect("lock").push(request);
        self.recover_result.lock().expect("lock").clone()
    }

    async fn record_model_route_snapshot(
        &self,
        request: RecordModelRouteSnapshotRequest,
    ) -> Result<TurnRunState, TurnError> {
        self.calls
            .lock()
            .expect("lock")
            .push(TransitionCall::RecordModelRouteSnapshot);
        request
            .snapshot
            .validate()
            .map_err(|reason| TurnError::InvalidRequest { reason })?;
        self.route_snapshot_requests
            .lock()
            .expect("lock")
            .push(request.clone());
        let mut state = test_run_state(test_scope(), TurnStatus::Running);
        state.resolved_model_route = Some(request.snapshot);
        Ok(state)
    }

    async fn block_run(&self, _request: BlockRunRequest) -> Result<TurnRunState, TurnError> {
        Ok(test_run_state(test_scope(), TurnStatus::BlockedApproval))
    }

    async fn complete_run(&self, _request: CompleteRunRequest) -> Result<TurnRunState, TurnError> {
        Ok(test_run_state(test_scope(), TurnStatus::Completed))
    }

    async fn cancel_run(
        &self,
        _request: CancelRunCompletionRequest,
    ) -> Result<TurnRunState, TurnError> {
        Ok(test_run_state(test_scope(), TurnStatus::Cancelled))
    }

    async fn fail_run(&self, _request: FailRunRequest) -> Result<TurnRunState, TurnError> {
        Ok(test_run_state(test_scope(), TurnStatus::Failed))
    }

    async fn record_runner_failure(
        &self,
        request: RecordRunnerFailureRequest,
    ) -> Result<TurnRunState, TurnError> {
        self.calls
            .lock()
            .expect("lock")
            .push(TransitionCall::RecordRunnerFailure);
        self.runner_failure_requests
            .lock()
            .expect("lock")
            .push(request);
        self.runner_failure_result.lock().expect("lock").clone()
    }

    async fn relinquish_run(
        &self,
        request: RelinquishRunRequest,
    ) -> Result<TurnRunState, TurnError> {
        self.calls
            .lock()
            .expect("lock")
            .push(TransitionCall::Relinquish);
        self.relinquish_requests.lock().expect("lock").push(request);
        self.relinquish_result.lock().expect("lock").clone()
    }

    async fn apply_validated_loop_exit(
        &self,
        request: ApplyValidatedLoopExitRequest,
    ) -> Result<TurnRunState, TurnError> {
        self.calls
            .lock()
            .expect("lock")
            .push(TransitionCall::ApplyValidatedLoopExit);
        self.applied_mappings
            .lock()
            .expect("lock")
            .push(request.mapping.clone());
        self.apply_exit_requests.lock().expect("lock").push(request);
        self.apply_exit_result.lock().expect("lock").clone()
    }
}

// ─── Mock Monty driver ──────────────────────────────────────────────────────

struct MockMontyDriver {
    drive_result: Mutex<Result<LoopExit, AgentLoopDriverError>>,
    drive_delay: Duration,
    stop_error: Option<AgentLoopDriverError>,
    drive_requests: Mutex<Vec<AgentLoopDriverRunRequest>>,
    drive_attempts: Mutex<Vec<brassclaw_turns::run_profile::MontyTaskAttempt>>,
    stop_attempts: Mutex<Vec<brassclaw_turns::run_profile::MontyTaskAttempt>>,
}

impl MockMontyDriver {
    fn completing() -> Self {
        Self {
            drive_result: Mutex::new(Ok(test_completed_exit())),
            drive_delay: Duration::ZERO,
            stop_error: None,
            drive_requests: Mutex::new(Vec::new()),
            drive_attempts: Mutex::new(Vec::new()),
            stop_attempts: Mutex::new(Vec::new()),
        }
    }

    fn failing(error: AgentLoopDriverError) -> Self {
        Self {
            drive_result: Mutex::new(Err(error)),
            drive_delay: Duration::ZERO,
            stop_error: None,
            drive_requests: Mutex::new(Vec::new()),
            drive_attempts: Mutex::new(Vec::new()),
            stop_attempts: Mutex::new(Vec::new()),
        }
    }

    fn with_delay(mut self, delay: Duration) -> Self {
        self.drive_delay = delay;
        self
    }
}

#[async_trait]
impl MontyTurnDriverPort for MockMontyDriver {
    async fn reconcile_private_originals(&self) -> Result<(), AgentLoopDriverError> {
        Err(AgentLoopDriverError::Unavailable {
            reason: "this legacy test driver has no private original owner".into(),
        })
    }

    async fn drive_turn(
        &self,
        handoff: brassclaw_turns::run_profile::MontyTaskHandoff,
    ) -> Result<LoopExit, AgentLoopDriverError> {
        let claimed = handoff
            .claimed_run()
            .expect("ordinary worker retains its real claim")
            .clone();
        let (request, attempt, _) = handoff.into_parts();
        assert_eq!(claimed.state.run_id, request.run_id);
        assert_eq!(claimed.runner_id, attempt.runner_id);
        assert_eq!(claimed.lease_token, attempt.lease_token);
        self.drive_requests.lock().expect("lock").push(request);
        self.drive_attempts.lock().expect("lock").push(attempt);
        if !self.drive_delay.is_zero() {
            tokio::time::sleep(self.drive_delay).await;
        }
        self.drive_result.lock().expect("lock").clone()
    }
    async fn stop_attempt(
        &self,
        attempt: brassclaw_turns::run_profile::MontyTaskAttempt,
    ) -> Result<(), AgentLoopDriverError> {
        // This test adapter owns no independent service task: its drive future
        // is already dropped by the worker before this notification.
        self.stop_attempts.lock().expect("lock").push(attempt);
        match &self.stop_error {
            Some(error) => Err(error.clone()),
            None => Ok(()),
        }
    }
}

struct PanickingMontyDriver;

#[async_trait]
impl MontyTurnDriverPort for PanickingMontyDriver {
    async fn reconcile_private_originals(&self) -> Result<(), AgentLoopDriverError> {
        Err(AgentLoopDriverError::Unavailable {
            reason: "this legacy test driver has no private original owner".into(),
        })
    }

    async fn drive_turn(
        &self,
        handoff: brassclaw_turns::run_profile::MontyTaskHandoff,
    ) -> Result<LoopExit, AgentLoopDriverError> {
        let _ = handoff;
        panic!("simulated Monty driver panic")
    }
    async fn stop_attempt(
        &self,
        _attempt: brassclaw_turns::run_profile::MontyTaskAttempt,
    ) -> Result<(), AgentLoopDriverError> {
        // The panicked drive future owns all execution in this test adapter.
        // It has already unwound; there is no independent task to reconcile.
        Ok(())
    }
}

// ─── Test-double host (mock driver never calls host methods) ─────────────────

struct StubHost {
    context: brassclaw_turns::run_profile::LoopRunContext,
}

impl brassclaw_turns::run_profile::LoopRunInfoPort for StubHost {
    fn run_context(&self) -> &brassclaw_turns::run_profile::LoopRunContext {
        &self.context
    }
}

#[async_trait]
impl brassclaw_turns::run_profile::LoopContextPort for StubHost {
    async fn load_loop_context(
        &self,
        _request: brassclaw_turns::run_profile::LoopContextRequest,
    ) -> Result<brassclaw_turns::run_profile::LoopContextBundle, AgentLoopHostError> {
        panic!("test double: load_loop_context is never called by the mock driver")
    }
}

#[async_trait]
impl brassclaw_turns::run_profile::LoopPromptPort for StubHost {
    async fn build_prompt_bundle(
        &self,
        _request: brassclaw_turns::run_profile::LoopPromptBundleRequest,
    ) -> Result<brassclaw_turns::run_profile::LoopPromptBundle, AgentLoopHostError> {
        panic!("test double: build_prompt_bundle is never called by the mock driver")
    }
}

#[async_trait]
impl brassclaw_turns::run_profile::LoopInputPort for StubHost {
    async fn poll_inputs(
        &self,
        _after: brassclaw_turns::run_profile::LoopInputCursor,
        _limit: usize,
    ) -> Result<brassclaw_turns::run_profile::LoopInputBatch, AgentLoopHostError> {
        panic!("test double: poll_inputs is never called by the mock driver")
    }

    async fn ack_inputs(
        &self,
        _tokens: Vec<brassclaw_turns::run_profile::LoopInputAckToken>,
    ) -> Result<(), AgentLoopHostError> {
        panic!("test double: ack_inputs is never called by the mock driver")
    }
}

#[async_trait]
impl brassclaw_turns::run_profile::LoopModelPort for StubHost {
    async fn stream_model(
        &self,
        _request: brassclaw_turns::run_profile::LoopModelRequest,
    ) -> Result<brassclaw_turns::run_profile::LoopModelResponse, AgentLoopHostError> {
        panic!("test double: stream_model is never called by the mock driver")
    }
}

#[async_trait]
impl brassclaw_turns::run_profile::LoopCompactionPort for StubHost {
    async fn compact_loop_context(
        &self,
        _request: brassclaw_turns::run_profile::LoopCompactionRequest,
    ) -> Result<
        brassclaw_turns::run_profile::LoopCompactionOutcome,
        brassclaw_turns::run_profile::LoopCompactionError,
    > {
        unimplemented!("test-double host: never called by mock driver")
    }
}

#[async_trait]
impl brassclaw_turns::run_profile::LoopCapabilityPort for StubHost {
    async fn visible_capabilities(
        &self,
        _request: brassclaw_turns::run_profile::VisibleCapabilityRequest,
    ) -> Result<brassclaw_turns::run_profile::VisibleCapabilitySurface, AgentLoopHostError> {
        unimplemented!("test-double host: never called by mock driver")
    }

    async fn invoke_capability(
        &self,
        _request: brassclaw_turns::run_profile::CapabilityInvocation,
    ) -> Result<brassclaw_turns::run_profile::CapabilityOutcome, AgentLoopHostError> {
        unimplemented!("test-double host: never called by mock driver")
    }

    async fn invoke_capability_batch(
        &self,
        _request: brassclaw_turns::run_profile::CapabilityBatchInvocation,
    ) -> Result<brassclaw_turns::run_profile::CapabilityBatchOutcome, AgentLoopHostError> {
        unimplemented!("test-double host: never called by mock driver")
    }
}

#[async_trait]
impl brassclaw_turns::run_profile::LoopTranscriptPort for StubHost {
    async fn finalize_assistant_message(
        &self,
        _request: brassclaw_turns::run_profile::FinalizeAssistantMessage,
    ) -> Result<LoopMessageRef, AgentLoopHostError> {
        unimplemented!("test-double host: never called by mock driver")
    }
}

#[async_trait]
impl brassclaw_turns::run_profile::LoopCheckpointPort for StubHost {
    async fn checkpoint(
        &self,
        _request: brassclaw_turns::run_profile::LoopCheckpointRequest,
    ) -> Result<brassclaw_turns::TurnCheckpointId, AgentLoopHostError> {
        unimplemented!("test-double host: never called by mock driver")
    }
}

#[async_trait]
impl brassclaw_turns::run_profile::LoopProgressPort for StubHost {
    async fn emit_loop_progress(
        &self,
        _event: brassclaw_turns::run_profile::LoopProgressEvent,
    ) -> Result<(), AgentLoopHostError> {
        unimplemented!("test-double host: never called by mock driver")
    }
}

#[async_trait]
impl brassclaw_turns::run_profile::LoopCancellationPort for StubHost {
    fn observe_cancellation(&self) -> Option<brassclaw_turns::run_profile::LoopCancellationSignal> {
        None
    }

    async fn cancellation_requested(&self) -> brassclaw_turns::run_profile::LoopCancellationSignal {
        std::future::pending().await
    }
}

impl brassclaw_turns::run_profile::LoopRecipePort for StubHost {
    fn recipe_lookup(&self) -> Option<&dyn brassclaw_turns::run_profile::RecipeLookup> {
        None
    }
}

impl brassclaw_turns::run_profile::LoopRetrievalPort for StubHost {
    fn retrieval_lookup(&self) -> Option<&dyn brassclaw_turns::run_profile::RetrievalLookup> {
        None
    }
}

impl brassclaw_turns::run_profile::LoopOrchestratorPort for StubHost {
    fn orchestrator_lookup(&self) -> Option<&dyn brassclaw_turns::run_profile::OrchestratorLookup> {
        None
    }
}

#[async_trait::async_trait]
impl brassclaw_turns::run_profile::LoopInterceptorPort for StubHost {
    async fn on_prompt_assembled(
        &self,
        _run_id: &str,
        _iteration: u32,
        _prompt_snapshot: serde_json::Value,
    ) -> Option<brassclaw_turns::run_profile::InterceptorResult> {
        None
    }

    async fn on_kohai_response(
        &self,
        _packet_id: &str,
        _response_text: &str,
        _usage_json: Option<serde_json::Value>,
    ) {
    }
}

// ─── Mock host factory ──────────────────────────────────────────────────────

struct MockHostFactory;

impl MockHostFactory {
    fn host_for_claim(claimed: &ClaimedTurnRun) -> StubHost {
        let mut context = brassclaw_turns::run_profile::LoopRunContext::new(
            claimed.state.scope.clone(),
            claimed.state.turn_id,
            claimed.state.run_id,
            claimed.resolved_run_profile.clone(),
        );
        context = context.with_accepted_message_ref(claimed.state.accepted_message_ref.clone());
        if let Some(actor) = claimed.state.actor.clone() {
            context = context.with_actor(actor);
        }
        if claimed.state.source_binding_ref.as_str()
            == brassclaw_turns::run_profile::TRUSTED_INTERNAL_SOURCE_BINDING
        {
            context = context.with_trusted_internal_turn();
        }
        if let Some(snapshot) = claimed.state.resolved_model_route.clone() {
            context = context.with_resolved_model_route(snapshot);
        }
        StubHost { context }
    }
}

#[async_trait]
impl HostFactory for MockHostFactory {
    async fn create_host(
        &self,
        claimed: &ClaimedTurnRun,
    ) -> Result<Box<dyn AgentLoopDriverHost + Send + Sync>, HostFactoryError> {
        Ok(Box::new(Self::host_for_claim(claimed)))
    }
}

struct FailingHostFactory {
    reason: String,
}

#[async_trait]
impl HostFactory for FailingHostFactory {
    async fn create_host(
        &self,
        _claimed: &ClaimedTurnRun,
    ) -> Result<Box<dyn AgentLoopDriverHost + Send + Sync>, HostFactoryError> {
        Err(HostFactoryError::new(self.reason.clone()))
    }
}

// ─── Test setup ─────────────────────────────────────────────────────────────

fn make_claimed_run(
    descriptor: &brassclaw_turns::run_profile::AgentLoopDriverDescriptor,
    scope: TurnScope,
    status: TurnStatus,
) -> ClaimedTurnRun {
    let runner_id = TurnRunnerId::new();
    let lease_token = TurnLeaseToken::new();
    let profile = test_resolved_profile_with_driver(descriptor);
    let mut state = test_run_state(scope, status);
    state.resolved_run_profile_id = profile.persisted_profile_id();
    state.resolved_run_profile_version = profile.profile_version;
    ClaimedTurnRun {
        state,
        resolved_run_profile: profile,
        runner_id,
        lease_token,
    }
}

fn assert_first_terminal_failure_matches_first_claim(port: &MockTransitionPort, run_id: TurnRunId) {
    let claim_requests = port.claim_requests.lock().expect("lock");
    let runner_failure_requests = port.runner_failure_requests.lock().expect("lock");
    let claim = claim_requests
        .first()
        .expect("worker should issue a claim request before recovery");
    let runner_failure = runner_failure_requests
        .first()
        .expect("worker should record terminal failure");
    assert_eq!(runner_failure.run_id, run_id);
    assert_eq!(runner_failure.runner_id, claim.runner_id);
    assert_eq!(runner_failure.lease_token, claim.lease_token);
}

fn first_terminal_failure_category(port: &MockTransitionPort) -> String {
    port.runner_failure_requests
        .lock()
        .expect("lock")
        .first()
        .expect("worker should record terminal failure")
        .failure
        .category()
        .to_string()
}

fn make_applier(port: Arc<MockTransitionPort>) -> Arc<LoopExitApplier> {
    Arc::new(LoopExitApplier::new(
        port,
        Arc::new(InMemoryLoopExitEvidencePort::all_verified()),
    ))
}

fn make_fail_closed_recovery_applier(port: Arc<MockTransitionPort>) -> Arc<LoopExitApplier> {
    Arc::new(LoopExitApplier::new(
        port,
        Arc::new(
            InMemoryLoopExitEvidencePort::new()
                .with_latest_checkpoint_kind(Some(LoopCheckpointKind::BeforeSideEffect)),
        ),
    ))
}

// ─── Tests ──────────────────────────────────────────────────────────────────

#[tokio::test]
async fn claimed_monty_handoff_keeps_exact_host_owned_identity_without_inventing_claims() {
    use brassclaw_turns::run_profile::{MontyTaskAttempt, MontyTaskHandoff};
    let claim = Arc::new(make_claimed_run(
        &test_descriptor(),
        test_scope(),
        TurnStatus::Running,
    ));
    let host: Arc<dyn AgentLoopDriverHost + Send + Sync> =
        Arc::new(MockHostFactory::host_for_claim(&claim));
    let request = AgentLoopDriverRunRequest {
        turn_id: claim.state.turn_id,
        run_id: claim.state.run_id,
        resolved_run_profile: claim.resolved_run_profile.clone(),
    };
    let task = crate::monty_task_host::MontyTaskHost::new(
        MontyTaskHandoff::new_claimed(request.clone(), claim.clone(), host.clone()).unwrap(),
    );
    assert!(Arc::ptr_eq(task.claimed_run().unwrap(), &claim));
    assert_eq!(task.attempt().runner_id, claim.runner_id);
    assert_eq!(task.attempt().lease_token, claim.lease_token);
    // Metadata consistency is not durable freshness or authorization evidence.
    for case in 0..9 {
        let mut different = claim.as_ref().clone();
        match case {
            0 => different.state.run_id = TurnRunId::new(),
            1 => different.state.turn_id = TurnId::new(),
            2 => different.state.scope.thread_id = ThreadId::new("foreign-thread").unwrap(),
            3 => {
                different.state.actor = Some(brassclaw_turns::TurnActor::new(
                    brassclaw_host_api::UserId::new("foreign-actor").unwrap(),
                ))
            }
            4 => {
                different.state.accepted_message_ref =
                    AcceptedMessageRef::new("msg:foreign").unwrap()
            }
            5 => different.state.status = TurnStatus::Completed,
            6 => different.resolved_run_profile.profile_version = RunProfileVersion::new(2),
            7 => different.state.resolved_run_profile_version = RunProfileVersion::new(2),
            8 => {
                different.state.source_binding_ref = SourceBindingRef::new(
                    brassclaw_turns::run_profile::TRUSTED_INTERNAL_SOURCE_BINDING,
                )
                .unwrap()
            }
            _ => unreachable!(),
        }
        assert!(
            matches!(
                MontyTaskHandoff::new_claimed(request.clone(), Arc::new(different), host.clone()),
                Err(AgentLoopDriverError::InvalidRequest { .. })
            ),
            "case {case}"
        );
    }
    // Legacy/internal callers lacking an owned claim must not reconstruct one
    // from their public IDs; a future child adapter must reject this absence.
    let handoff = MontyTaskHandoff::new(
        request,
        MontyTaskAttempt {
            run_id: claim.state.run_id,
            runner_id: claim.runner_id,
            lease_token: claim.lease_token,
        },
        host,
    )
    .unwrap();
    assert!(handoff.claimed_run().is_none());
    assert!(
        crate::monty_task_host::MontyTaskHost::new(handoff)
            .claimed_run()
            .is_none()
    );
}

#[tokio::test]
async fn pending_input_relinquishes_only_before_execution_and_expires() {
    for expired in [false, true] {
        let monty = Arc::new(MockMontyDriver::failing(
            AgentLoopDriverError::InputAdmissionPending,
        ));
        let mut claimed = make_claimed_run(&test_descriptor(), test_scope(), TurnStatus::Queued);
        if expired {
            claimed.state.received_at = claimed
                .state
                .received_at
                .checked_sub(time::SignedDuration::seconds(31))
                .unwrap();
        }
        let port = Arc::new(MockTransitionPort::new().with_claim_result(Ok(Some(claimed))));
        let (_, receiver) = TurnRunnerWakeReceiver::new();
        let worker = TurnRunnerWorker::new(
            TurnRunnerWorkerConfig::default(),
            port.clone(),
            make_applier(port.clone()),
            Arc::new(MockHostFactory),
            receiver,
        )
        .with_monty_driver(monty.clone());
        assert!(
            worker
                .try_claim_and_run(&CancellationToken::new())
                .await
                .unwrap()
        );
        assert_eq!(port.calls().contains(&TransitionCall::Relinquish), !expired);
        assert_eq!(
            port.calls().contains(&TransitionCall::RecordRunnerFailure),
            expired
        );
        assert!(
            !port
                .calls()
                .contains(&TransitionCall::ApplyValidatedLoopExit)
        );
        assert_eq!(
            *monty.stop_attempts.lock().expect("lock"),
            *monty.drive_attempts.lock().expect("lock"),
        );
    }
}

#[tokio::test]
async fn worker_recovers_expired_leases_before_claiming() {
    let desc = test_descriptor();
    let monty = Arc::new(MockMontyDriver::completing());
    let claimed = make_claimed_run(&desc, test_scope(), TurnStatus::Queued);
    let port = Arc::new(MockTransitionPort::new().with_claim_result(Ok(Some(claimed))));

    let (wake_sender, wake_receiver) = TurnRunnerWakeReceiver::new();
    let config = TurnRunnerWorkerConfig {
        heartbeat_interval: Duration::from_secs(60),
        poll_interval: Duration::from_secs(60),
        scope_filter: None,
        max_driver_wall_time: None,
    };

    let worker = TurnRunnerWorker::new(
        config,
        port.clone(),
        make_applier(port.clone()),
        Arc::new(MockHostFactory),
        wake_receiver,
    )
    .with_monty_driver(monty);

    let cancel = CancellationToken::new();
    let cancel_clone = cancel.clone();
    let handle = tokio::spawn(async move { worker.run(cancel_clone).await });

    wake_sender.wake();
    tokio::time::sleep(Duration::from_millis(150)).await;
    cancel.cancel();
    handle.await.expect("worker task should complete");

    let calls = port.calls();
    let recover_pos = calls
        .iter()
        .position(|call| *call == TransitionCall::RecoverExpiredLeases)
        .expect("worker should recover expired leases before claiming");
    let claim_pos = calls
        .iter()
        .position(|call| *call == TransitionCall::Claim)
        .expect("worker should claim after recovery sweep");
    assert!(recover_pos < claim_pos);
    assert!(!port.recover_requests.lock().expect("lock").is_empty());
}

#[tokio::test]
async fn worker_reuses_claim_runner_and_lease_for_heartbeat_and_exit() {
    let desc = test_descriptor();
    let monty = Arc::new(MockMontyDriver::completing().with_delay(Duration::from_millis(150)));
    let claimed = make_claimed_run(&desc, test_scope(), TurnStatus::Queued);
    let run_id = claimed.state.run_id;
    let port = Arc::new(MockTransitionPort::new().with_claim_result(Ok(Some(claimed))));

    let (wake_sender, wake_receiver) = TurnRunnerWakeReceiver::new();
    let config = TurnRunnerWorkerConfig {
        heartbeat_interval: Duration::from_millis(25),
        poll_interval: Duration::from_secs(60),
        scope_filter: None,
        max_driver_wall_time: None,
    };

    let worker = TurnRunnerWorker::new(
        config,
        port.clone(),
        make_applier(port.clone()),
        Arc::new(MockHostFactory),
        wake_receiver,
    )
    .with_monty_driver(monty.clone());
    let worker_runner_id = worker.runner_id();

    let cancel = CancellationToken::new();
    let cancel_clone = cancel.clone();
    let handle = tokio::spawn(async move { worker.run(cancel_clone).await });

    wake_sender.wake();
    tokio::time::sleep(Duration::from_millis(250)).await;
    cancel.cancel();
    handle.await.expect("worker task should complete");

    let claim_requests = port.claim_requests.lock().expect("lock").clone();
    let first_claim = claim_requests
        .first()
        .expect("worker should issue a claim request");
    assert_eq!(first_claim.runner_id, worker_runner_id);

    let attempts = monty.drive_attempts.lock().expect("lock").clone();
    assert_eq!(
        attempts,
        vec![brassclaw_turns::run_profile::MontyTaskAttempt {
            run_id,
            runner_id: first_claim.runner_id,
            lease_token: first_claim.lease_token,
        }]
    );

    let heartbeat_requests = port.heartbeat_requests.lock().expect("lock").clone();
    assert!(
        heartbeat_requests
            .iter()
            .any(|request| request.run_id == run_id
                && request.runner_id == first_claim.runner_id
                && request.lease_token == first_claim.lease_token),
        "heartbeat must use the same runner and lease token as the claim"
    );

    let apply_requests = port.apply_exit_requests.lock().expect("lock").clone();
    assert!(
        apply_requests.iter().any(|request| request.run_id == run_id
            && request.runner_id == first_claim.runner_id
            && request.lease_token == first_claim.lease_token),
        "exit application must use the same runner and lease token as the claim"
    );
}

#[tokio::test]
async fn default_worker_policy_rejects_fabricated_completion_refs() {
    let desc = test_descriptor();
    let monty = Arc::new(MockMontyDriver::completing());
    let claimed = make_claimed_run(&desc, test_scope(), TurnStatus::Queued);
    let port = Arc::new(MockTransitionPort::new().with_claim_result(Ok(Some(claimed))));

    let (_wake_sender, wake_receiver) = TurnRunnerWakeReceiver::new();
    let worker = TurnRunnerWorker::new(
        TurnRunnerWorkerConfig::default(),
        port.clone(),
        make_fail_closed_recovery_applier(port.clone()),
        Arc::new(MockHostFactory),
        wake_receiver,
    )
    .with_monty_driver(monty);

    let cancel = CancellationToken::new();
    worker.try_claim_and_run(&cancel).await.unwrap();

    assert!(
        port.calls()
            .contains(&TransitionCall::ApplyValidatedLoopExit)
    );
    assert!(matches!(
        port.applied_mappings().as_slice(),
        [LoopExitMapping::RunnerOutcome(
            TurnRunnerOutcome::Failed { .. }
        )]
    ));
}

#[tokio::test]
async fn worker_claims_and_completes_run() {
    let desc = test_descriptor();
    let monty = Arc::new(MockMontyDriver::completing());
    let claimed = make_claimed_run(&desc, test_scope(), TurnStatus::Queued);
    let port = Arc::new(MockTransitionPort::new().with_claim_result(Ok(Some(claimed))));

    let (_wake_sender, wake_receiver) = TurnRunnerWakeReceiver::new();
    let config = TurnRunnerWorkerConfig {
        heartbeat_interval: Duration::from_secs(60),
        poll_interval: Duration::from_millis(50),
        scope_filter: None,
        max_driver_wall_time: None,
    };

    let worker = TurnRunnerWorker::new(
        config,
        port.clone(),
        make_applier(port.clone()),
        Arc::new(MockHostFactory),
        wake_receiver,
    )
    .with_monty_driver(monty);

    let cancel = CancellationToken::new();
    let cancel_clone = cancel.clone();
    let handle = tokio::spawn(async move { worker.run(cancel_clone).await });

    tokio::time::sleep(Duration::from_millis(200)).await;
    cancel.cancel();
    handle.await.expect("worker task should complete");

    let calls = port.calls();
    assert!(calls.contains(&TransitionCall::Claim));
    assert!(calls.contains(&TransitionCall::ApplyValidatedLoopExit));
    assert!(matches!(
        port.applied_mappings().as_slice(),
        [LoopExitMapping::RunnerOutcome(TurnRunnerOutcome::Completed)]
    ));
}

#[tokio::test]
async fn worker_records_terminal_failure_when_heartbeat_fails() {
    let desc = test_descriptor();
    let monty = Arc::new(MockMontyDriver::completing().with_delay(Duration::from_secs(60)));
    let claimed = make_claimed_run(&desc, test_scope(), TurnStatus::Queued);
    let run_id = claimed.state.run_id;
    let port = Arc::new(
        MockTransitionPort::new()
            .with_claim_result(Ok(Some(claimed)))
            .with_heartbeat_result(Err(TurnError::LeaseMismatch)),
    );

    let (_ws, wake_receiver) = TurnRunnerWakeReceiver::new();
    let config = TurnRunnerWorkerConfig {
        heartbeat_interval: Duration::from_millis(10),
        poll_interval: Duration::from_millis(50),
        scope_filter: None,
        max_driver_wall_time: None,
    };

    let worker = TurnRunnerWorker::new(
        config,
        port.clone(),
        make_applier(port.clone()),
        Arc::new(MockHostFactory),
        wake_receiver,
    )
    .with_monty_driver(monty.clone());

    let cancel = CancellationToken::new();
    let result = tokio::time::timeout(
        Duration::from_millis(300),
        worker.try_claim_and_run(&cancel),
    )
    .await;
    assert!(
        result.is_ok(),
        "heartbeat failure should stop active driver promptly"
    );
    result.unwrap().unwrap();
    assert!(port.calls().contains(&TransitionCall::Heartbeat));
    assert!(port.calls().contains(&TransitionCall::RecordRunnerFailure));
    assert_first_terminal_failure_matches_first_claim(&port, run_id);
    assert_eq!(
        *monty.stop_attempts.lock().expect("lock"),
        *monty.drive_attempts.lock().expect("lock"),
        "worker must stop exactly the attempt whose heartbeat failed"
    );
}

#[tokio::test]
async fn worker_cancellation_does_not_requeue_interrupted_run() {
    let desc = test_descriptor();
    let monty = Arc::new(MockMontyDriver::completing().with_delay(Duration::from_secs(60)));
    let claimed = make_claimed_run(&desc, test_scope(), TurnStatus::Queued);
    let run_id = claimed.state.run_id;
    let port = Arc::new(MockTransitionPort::new().with_claim_result(Ok(Some(claimed))));

    let (_wake_sender, wake_receiver) = TurnRunnerWakeReceiver::new();
    let config = TurnRunnerWorkerConfig {
        heartbeat_interval: Duration::from_secs(60),
        poll_interval: Duration::from_millis(50),
        scope_filter: None,
        max_driver_wall_time: None,
    };

    let worker = TurnRunnerWorker::new(
        config,
        port.clone(),
        make_applier(port.clone()),
        Arc::new(MockHostFactory),
        wake_receiver,
    )
    .with_monty_driver(monty);

    let cancel = CancellationToken::new();
    let cancel_clone = cancel.clone();
    let mut handle = tokio::spawn(async move { worker.run(cancel_clone).await });

    tokio::time::sleep(Duration::from_millis(100)).await;
    cancel.cancel();
    let result = tokio::time::timeout(Duration::from_millis(300), &mut handle).await;
    if result.is_err() {
        handle.abort();
        panic!("worker cancellation should stop active driver promptly");
    }
    result.unwrap().expect("worker task should complete");
    assert!(!port.calls().contains(&TransitionCall::Relinquish));
    assert!(port.calls().contains(&TransitionCall::RecordRunnerFailure));
    assert_first_terminal_failure_matches_first_claim(&port, run_id);
    assert_eq!(first_terminal_failure_category(&port), "worker_cancelled");
}

#[tokio::test]
async fn worker_records_terminal_failure_on_driver_error() {
    let desc = test_descriptor();
    let monty = Arc::new(MockMontyDriver::failing(AgentLoopDriverError::Failed {
        reason_kind: "test_failure".to_string(),
    }));
    let claimed = make_claimed_run(&desc, test_scope(), TurnStatus::Queued);
    let run_id = claimed.state.run_id;
    let port = Arc::new(MockTransitionPort::new().with_claim_result(Ok(Some(claimed))));

    let (_ws, wake_receiver) = TurnRunnerWakeReceiver::new();
    let config = TurnRunnerWorkerConfig {
        heartbeat_interval: Duration::from_secs(60),
        poll_interval: Duration::from_millis(50),
        scope_filter: None,
        max_driver_wall_time: None,
    };

    let worker = TurnRunnerWorker::new(
        config,
        port.clone(),
        make_applier(port.clone()),
        Arc::new(MockHostFactory),
        wake_receiver,
    )
    .with_monty_driver(monty);

    let cancel = CancellationToken::new();
    let cancel_clone = cancel.clone();
    let handle = tokio::spawn(async move { worker.run(cancel_clone).await });

    tokio::time::sleep(Duration::from_millis(200)).await;
    cancel.cancel();
    handle.await.expect("worker task should complete");

    assert!(port.calls().contains(&TransitionCall::RecordRunnerFailure));
    assert_first_terminal_failure_matches_first_claim(&port, run_id);
    assert_eq!(first_terminal_failure_category(&port), "driver_failed");
}

#[tokio::test]
async fn worker_preserves_model_credit_exhaustion_failure_category() {
    let desc = test_descriptor();
    let monty = Arc::new(MockMontyDriver::failing(AgentLoopDriverError::Failed {
        reason_kind: MODEL_CREDITS_EXHAUSTED_CATEGORY.to_string(),
    }));
    let claimed = make_claimed_run(&desc, test_scope(), TurnStatus::Queued);
    let port = Arc::new(MockTransitionPort::new().with_claim_result(Ok(Some(claimed))));

    let (_ws, wake_receiver) = TurnRunnerWakeReceiver::new();
    let worker = TurnRunnerWorker::new(
        TurnRunnerWorkerConfig {
            heartbeat_interval: Duration::from_secs(60),
            poll_interval: Duration::from_millis(50),
            scope_filter: None,
            max_driver_wall_time: None,
        },
        port.clone(),
        make_applier(port.clone()),
        Arc::new(MockHostFactory),
        wake_receiver,
    )
    .with_monty_driver(monty);

    let cancel = CancellationToken::new();
    let cancel_clone = cancel.clone();
    let handle = tokio::spawn(async move { worker.run(cancel_clone).await });

    tokio::time::sleep(Duration::from_millis(200)).await;
    cancel.cancel();
    handle.await.expect("worker task should complete");

    assert_eq!(
        first_terminal_failure_category(&port),
        MODEL_CREDITS_EXHAUSTED_CATEGORY
    );
}

#[tokio::test]
async fn worker_records_terminal_failure_on_driver_panic() {
    let desc = test_descriptor();
    let claimed = make_claimed_run(&desc, test_scope(), TurnStatus::Queued);
    let port = Arc::new(MockTransitionPort::new().with_claim_result(Ok(Some(claimed))));

    let (_ws, wake_receiver) = TurnRunnerWakeReceiver::new();
    let config = TurnRunnerWorkerConfig {
        heartbeat_interval: Duration::from_secs(60),
        poll_interval: Duration::from_millis(50),
        scope_filter: None,
        max_driver_wall_time: None,
    };

    let worker = TurnRunnerWorker::new(
        config,
        port.clone(),
        make_applier(port.clone()),
        Arc::new(MockHostFactory),
        wake_receiver,
    )
    .with_monty_driver(Arc::new(PanickingMontyDriver));

    let cancel = CancellationToken::new();
    let cancel_clone = cancel.clone();
    let handle = tokio::spawn(async move { worker.run(cancel_clone).await });

    tokio::time::sleep(Duration::from_millis(200)).await;
    cancel.cancel();
    handle.await.expect("worker task should complete");

    assert!(port.calls().contains(&TransitionCall::RecordRunnerFailure));
}

#[tokio::test]
async fn worker_records_terminal_failure_on_host_factory_error() {
    let desc = test_descriptor();
    let monty = Arc::new(MockMontyDriver::completing());
    let claimed = make_claimed_run(&desc, test_scope(), TurnStatus::Queued);
    let run_id = claimed.state.run_id;
    let port = Arc::new(MockTransitionPort::new().with_claim_result(Ok(Some(claimed))));

    let (_ws, wake_receiver) = TurnRunnerWakeReceiver::new();
    let config = TurnRunnerWorkerConfig {
        heartbeat_interval: Duration::from_secs(60),
        poll_interval: Duration::from_millis(50),
        scope_filter: None,
        max_driver_wall_time: None,
    };

    let host_factory = Arc::new(FailingHostFactory {
        reason: "test host creation failure".to_string(),
    });

    let worker = TurnRunnerWorker::new(
        config,
        port.clone(),
        make_applier(port.clone()),
        host_factory,
        wake_receiver,
    )
    .with_monty_driver(monty);

    let cancel = CancellationToken::new();
    let cancel_clone = cancel.clone();
    let handle = tokio::spawn(async move { worker.run(cancel_clone).await });

    tokio::time::sleep(Duration::from_millis(200)).await;
    cancel.cancel();
    handle.await.expect("worker task should complete");

    assert!(port.calls().contains(&TransitionCall::RecordRunnerFailure));
    assert_first_terminal_failure_matches_first_claim(&port, run_id);
}

#[tokio::test]
async fn worker_continues_when_no_runs_available() {
    let monty = Arc::new(MockMontyDriver::completing());
    let port = Arc::new(MockTransitionPort::new());

    let (_ws, wake_receiver) = TurnRunnerWakeReceiver::new();
    let config = TurnRunnerWorkerConfig {
        heartbeat_interval: Duration::from_secs(60),
        poll_interval: Duration::from_millis(50),
        scope_filter: None,
        max_driver_wall_time: None,
    };

    let worker = TurnRunnerWorker::new(
        config,
        port.clone(),
        make_applier(port.clone()),
        Arc::new(MockHostFactory),
        wake_receiver,
    )
    .with_monty_driver(monty);

    let cancel = CancellationToken::new();
    let cancel_clone = cancel.clone();
    let handle = tokio::spawn(async move { worker.run(cancel_clone).await });

    tokio::time::sleep(Duration::from_millis(200)).await;
    cancel.cancel();
    handle.await.expect("worker task should complete");

    let claim_count = port
        .calls()
        .iter()
        .filter(|c| **c == TransitionCall::Claim)
        .count();
    assert!(
        claim_count >= 1,
        "should have attempted claims, got {claim_count}"
    );
}

#[tokio::test]
async fn wake_signal_drains_available_runs_until_queue_empty() {
    let desc = test_descriptor();
    let monty = Arc::new(MockMontyDriver::completing());
    let first = make_claimed_run(&desc, test_scope(), TurnStatus::Queued);
    let second = make_claimed_run(&desc, test_scope(), TurnStatus::Queued);
    let port = Arc::new(
        MockTransitionPort::new()
            .with_claim_result(Ok(Some(first)))
            .with_claim_result(Ok(Some(second))),
    );

    let (wake_sender, wake_receiver) = TurnRunnerWakeReceiver::new();
    let config = TurnRunnerWorkerConfig {
        heartbeat_interval: Duration::from_secs(60),
        poll_interval: Duration::from_secs(60),
        scope_filter: None,
        max_driver_wall_time: None,
    };

    let worker = TurnRunnerWorker::new(
        config,
        port.clone(),
        make_applier(port.clone()),
        Arc::new(MockHostFactory),
        wake_receiver,
    )
    .with_monty_driver(monty);

    let cancel = CancellationToken::new();
    let cancel_clone = cancel.clone();
    let handle = tokio::spawn(async move { worker.run(cancel_clone).await });

    wake_sender.wake();
    tokio::time::sleep(Duration::from_millis(150)).await;
    cancel.cancel();
    handle.await.expect("worker task should complete");

    let calls = port.calls();
    let claim_count = calls
        .iter()
        .filter(|call| **call == TransitionCall::Claim)
        .count();
    let apply_count = calls
        .iter()
        .filter(|call| **call == TransitionCall::ApplyValidatedLoopExit)
        .count();
    assert!(
        claim_count >= 3,
        "drain should process queued runs and observe an empty claim"
    );
    assert_eq!(
        apply_count, 2,
        "single wake should process both queued runs"
    );
}

#[tokio::test]
async fn wake_signal_triggers_claim_attempt() {
    let monty = Arc::new(MockMontyDriver::completing());
    let port = Arc::new(MockTransitionPort::new());

    let (wake_sender, wake_receiver) = TurnRunnerWakeReceiver::new();
    let config = TurnRunnerWorkerConfig {
        heartbeat_interval: Duration::from_secs(60),
        poll_interval: Duration::from_secs(60), // very long so wake is the trigger
        scope_filter: None,
        max_driver_wall_time: None,
    };

    let worker = TurnRunnerWorker::new(
        config,
        port.clone(),
        make_applier(port.clone()),
        Arc::new(MockHostFactory),
        wake_receiver,
    )
    .with_monty_driver(monty);

    let cancel = CancellationToken::new();
    let cancel_clone = cancel.clone();
    let handle = tokio::spawn(async move { worker.run(cancel_clone).await });

    tokio::time::sleep(Duration::from_millis(50)).await;
    wake_sender.wake();
    tokio::time::sleep(Duration::from_millis(100)).await;
    cancel.cancel();
    handle.await.expect("worker task should complete");

    assert!(port.calls().contains(&TransitionCall::Claim));
}

#[tokio::test]
async fn heartbeat_runs_during_driver_execution() {
    let desc = test_descriptor();
    let monty = Arc::new(MockMontyDriver::completing().with_delay(Duration::from_millis(300)));
    let claimed = make_claimed_run(&desc, test_scope(), TurnStatus::Queued);
    let port = Arc::new(MockTransitionPort::new().with_claim_result(Ok(Some(claimed))));

    let (_ws, wake_receiver) = TurnRunnerWakeReceiver::new();
    let config = TurnRunnerWorkerConfig {
        heartbeat_interval: Duration::from_millis(50), // fast heartbeats
        poll_interval: Duration::from_millis(50),
        scope_filter: None,
        max_driver_wall_time: None,
    };

    let worker = TurnRunnerWorker::new(
        config,
        port.clone(),
        make_applier(port.clone()),
        Arc::new(MockHostFactory),
        wake_receiver,
    )
    .with_monty_driver(monty);

    let cancel = CancellationToken::new();
    let cancel_clone = cancel.clone();
    let handle = tokio::spawn(async move { worker.run(cancel_clone).await });

    tokio::time::sleep(Duration::from_millis(600)).await;
    cancel.cancel();
    handle.await.expect("worker task should complete");

    let heartbeat_count = port
        .calls()
        .iter()
        .filter(|c| **c == TransitionCall::Heartbeat)
        .count();
    assert!(
        heartbeat_count >= 2,
        "should have sent multiple heartbeats, got {heartbeat_count}"
    );
}

#[tokio::test]
async fn explicit_driver_wall_deadline_stops_the_exact_attempt_before_failure() {
    // This contract fixture owns no independent service or external effect.
    // It supplies no completed reply and acknowledges only its dropped future.
    let monty = Arc::new(
        MockMontyDriver::failing(AgentLoopDriverError::Unavailable {
            reason: "delayed driver should not finish".into(),
        })
        .with_delay(Duration::from_secs(10)),
    );
    let claimed = make_claimed_run(&test_descriptor(), test_scope(), TurnStatus::Queued);
    let port = Arc::new(MockTransitionPort::new().with_claim_result(Ok(Some(claimed))));
    let (_, receiver) = TurnRunnerWakeReceiver::new();
    let worker = TurnRunnerWorker::new(
        TurnRunnerWorkerConfig {
            max_driver_wall_time: Some(Duration::from_millis(5)),
            ..TurnRunnerWorkerConfig::default()
        },
        port.clone(),
        make_applier(port.clone()),
        Arc::new(MockHostFactory),
        receiver,
    )
    .with_monty_driver(monty.clone());
    assert!(
        worker
            .try_claim_and_run(&CancellationToken::new())
            .await
            .unwrap()
    );
    assert_eq!(first_terminal_failure_category(&port), "turn_timeout");
    assert_eq!(
        *monty.stop_attempts.lock().unwrap(),
        *monty.drive_attempts.lock().unwrap(),
    );
    assert_eq!(monty.stop_attempts.lock().unwrap().len(), 1);
    assert!(
        !port
            .calls()
            .contains(&TransitionCall::ApplyValidatedLoopExit)
    );
}

#[tokio::test]
async fn worker_generates_stable_runner_id() {
    let port = Arc::new(MockTransitionPort::new());
    let (_ws, wake_receiver) = TurnRunnerWakeReceiver::new();

    let worker = TurnRunnerWorker::new(
        TurnRunnerWorkerConfig::default(),
        port.clone(),
        make_applier(port.clone()),
        Arc::new(MockHostFactory),
        wake_receiver,
    );

    let id1 = worker.runner_id();
    let id2 = worker.runner_id();
    assert_eq!(id1, id2, "runner_id should be stable across calls");
}

#[test]
fn sanitized_driver_failure_returns_credits_exhausted_for_known_category() {
    let result = sanitized_driver_failure(MODEL_CREDITS_EXHAUSTED_CATEGORY);
    let failure = result.expect("should return Some for credits exhausted category");
    assert_eq!(failure.category(), MODEL_CREDITS_EXHAUSTED_CATEGORY);
}

#[test]
fn sanitized_driver_failure_returns_driver_failed_for_unknown_category() {
    let result = sanitized_driver_failure("some_unknown_driver_category");
    let failure = result.expect("should return Some fallback for unknown category");
    assert_eq!(failure.category(), "driver_failed");
}

#[tokio::test]
async fn cancellation_ack_failure_stops_new_worker_claims() {
    let desc = test_descriptor();
    let mut driver = MockMontyDriver::failing(AgentLoopDriverError::Failed {
        reason_kind: "test_failure".into(),
    });
    driver.stop_error = Some(AgentLoopDriverError::Unavailable {
        reason: "Monty attempt did not acknowledge settlement before deadline".into(),
    });
    let driver = Arc::new(driver);
    let claimed = make_claimed_run(&desc, test_scope(), TurnStatus::Queued);
    let run_id = claimed.state.run_id;
    let port = Arc::new(MockTransitionPort::new().with_claim_result(Ok(Some(claimed))));
    let (_, wake_receiver) = TurnRunnerWakeReceiver::new();
    let worker = TurnRunnerWorker::new(
        TurnRunnerWorkerConfig::default(),
        port.clone(),
        make_applier(port.clone()),
        Arc::new(MockHostFactory),
        wake_receiver,
    )
    .with_monty_driver(driver.clone());
    let cancel = CancellationToken::new();
    tokio::time::timeout(Duration::from_secs(2), worker.run(cancel.clone()))
        .await
        .expect("worker must stop after failed cancellation");
    assert!(cancel.is_cancelled());
    assert_eq!(driver.drive_requests.lock().expect("lock").len(), 1);
    assert_eq!(driver.stop_attempts.lock().expect("lock").len(), 1);
    assert_first_terminal_failure_matches_first_claim(&port, run_id);
    assert_eq!(
        first_terminal_failure_category(&port),
        "monty_stop_unacknowledged"
    );
}

#[tokio::test]
async fn claimed_handoff_preserves_persisted_profile_identity_and_rejects_changed_custody() {
    use brassclaw_turns::run_profile::{MontyTaskHandoff, RunProfileResolutionRequest};
    use brassclaw_turns::{RunProfileId, RunProfileResolver, TurnRunProfile};

    let mut claimed = make_claimed_run(&test_descriptor(), test_scope(), TurnStatus::Running);
    claimed.resolved_run_profile =
        brassclaw_turns::run_profile::InMemoryRunProfileResolver::default()
            .resolve_run_profile(RunProfileResolutionRequest::interactive_default())
            .await
            .unwrap();
    for profile_id in [
        RunProfileId::interactive_default(),
        RunProfileId::new("custom_identity").unwrap(),
    ] {
        claimed.resolved_run_profile.profile_id = profile_id.clone();
        let persisted = TurnRunProfile::from_resolved(claimed.resolved_run_profile.clone());
        claimed.state.resolved_run_profile_id = persisted.id.clone();
        claimed.state.resolved_run_profile_version = persisted.version;
        assert_eq!(
            persisted.id,
            if profile_id.is_interactive_default() {
                RunProfileId::default_profile()
            } else {
                profile_id
            }
        );
        let request = AgentLoopDriverRunRequest {
            turn_id: claimed.state.turn_id,
            run_id: claimed.state.run_id,
            resolved_run_profile: claimed.resolved_run_profile.clone(),
        };
        let host: Arc<dyn AgentLoopDriverHost + Send + Sync> =
            Arc::new(MockHostFactory::host_for_claim(&claimed));
        assert!(
            MontyTaskHandoff::new_claimed(request.clone(), Arc::new(claimed.clone()), host.clone())
                .is_ok()
        );
        for changed in 0..4 {
            let mut invalid = claimed.clone();
            match changed {
                0 => {
                    invalid.state.resolved_run_profile_id =
                        RunProfileId::new("different_identity").unwrap()
                }
                1 => invalid.state.resolved_run_profile_version = RunProfileVersion::new(2),
                2 => {
                    invalid.state.actor = Some(brassclaw_turns::TurnActor::new(
                        brassclaw_host_api::UserId::new("different_actor").unwrap(),
                    ))
                }
                3 => {
                    invalid.state.accepted_message_ref =
                        AcceptedMessageRef::new("different_input").unwrap()
                }
                _ => unreachable!(),
            }
            assert!(
                MontyTaskHandoff::new_claimed(request.clone(), Arc::new(invalid), host.clone())
                    .is_err(),
                "a canonical profile must not hide changed custody field {changed}"
            );
        }
    }
}
