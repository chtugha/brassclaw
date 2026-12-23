use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use brassclaw_host_api::{CapabilityId, RuntimeKind, TenantId, ThreadId};
use brassclaw_turns::{
    AgentLoopDriverDescriptor, LoopFailureKind, LoopMessageRef, RunProfileId, RunProfileVersion,
    TurnCheckpointId, TurnId, TurnRunId, TurnScope,
    run_profile::{
        AgentLoopHostError, AgentLoopHostErrorKind, AppendCapabilityResultRef, AssistantReply,
        CancellationPolicy, CapabilityBatchInvocation, CapabilityCallCandidate,
        CapabilityDescriptorView, CapabilityInputRef, CapabilityInvocation, CapabilityOutcome,
        CapabilitySurfaceProfileId, CapabilitySurfaceVersion, CheckpointPolicy, CheckpointSchemaId,
        ConcurrencyClass, ContextProfileId, FinalizeAssistantMessage, LoopCancelReasonKind,
        LoopCancellationPort, LoopCancellationSignal, LoopCheckpointKind, LoopCheckpointRequest,
        LoopCheckpointStateRef, LoopCompactionError, LoopCompactionOutcome, LoopCompactionRequest,
        LoopContextBundle, LoopContextRequest, LoopDriverId, LoopInputAck, LoopInputAckToken,
        LoopInputBatch, LoopInputCursor, LoopInputCursorToken, LoopModelMessage, LoopModelRequest,
        LoopModelResponse, LoopPromptBundle, LoopPromptBundleRef, LoopPromptBundleRequest,
        LoopRunContext, ModelProfileId, ModelStreamChunk, OrchestratorLookup, ParentLoopOutput,
        PromptMode, ProviderToolCallReplay, RedactedRunProfileProvenance, ResolvedRunProfile,
        ResourceBudgetPolicy, ResourceBudgetTier, RetrievalLookup, RetrievalLookupError,
        RetrievalTurnResult, RunClassId, RunProfileFingerprint, RuntimeProfileConstraints,
        SchedulingClass, StageCheckpointPayloadRequest, SteeringPolicy, VisibleCapabilityRequest,
        VisibleCapabilitySurface,
    },
};

use crate::{
    default_planner::DefaultPlanner,
    family::{ComponentDigest, ComponentIdentity, LoopFamily, LoopFamilyId},
    state::{CheckpointKind, GateStrategyState, LoopExecutionState, StopStrategyState},
    strategies::{
        CapabilityErrorClass, CapabilityErrorSummary, CapabilityFilter, CapabilityStrategy,
        ContextStrategy, DefaultCompactionStrategy, GateHandlingStrategy, GateOutcome, GateSummary,
        InputDrainStrategy, ModelErrorSummary, RecoveryOutcome, RecoveryStrategy,
        ReplyAdmissionOutcome, ReplyAdmissionStrategy, RetryAlteration, RetryScope,
        StopConditionStrategy, StopKind, StopOutcome, TurnSummary,
    },
};

mod compaction;

use compaction::MockCompactionSupport;

#[derive(Clone)]
pub(super) struct MockHost {
    context: LoopRunContext,
    model_responses: Arc<Mutex<VecDeque<LoopModelResponse>>>,
    model_errors: Arc<Mutex<VecDeque<AgentLoopHostError>>>,
    model_requests: Arc<Mutex<Vec<LoopModelRequest>>>,
    prompt_requests: Arc<Mutex<Vec<LoopPromptBundleRequest>>>,
    compaction: MockCompactionSupport,
    input_batches: Arc<Mutex<VecDeque<LoopInputBatch>>>,
    acked_input_tokens: Arc<Mutex<Vec<LoopInputAckToken>>>,
    batch_outcomes: Arc<Mutex<VecDeque<brassclaw_turns::run_profile::CapabilityBatchOutcome>>>,
    single_outcomes: Arc<Mutex<VecDeque<CapabilityOutcome>>>,
    checkpoints: Arc<Mutex<Vec<LoopCheckpointKind>>>,
    batch_invocations: Arc<Mutex<Vec<CapabilityBatchInvocation>>>,
    single_invocations: Arc<Mutex<Vec<CapabilityInvocation>>>,
    staged_payloads: Arc<Mutex<Vec<StageCheckpointPayloadRequest>>>,
    appended_result_refs: Arc<Mutex<Vec<AppendCapabilityResultRef>>>,
    events: Arc<Mutex<Vec<String>>>,
    prompt_surface_version: Option<CapabilitySurfaceVersion>,
    visible_surface_version: CapabilitySurfaceVersion,
    progress_events: Arc<Mutex<Vec<brassclaw_turns::run_profile::LoopProgressEvent>>>,
    fail_progress_port: bool,
    fail_append_result_ref: bool,
    cancellation: Arc<Mutex<Option<LoopCancellationSignal>>>,
    cancellation_notify: Arc<tokio::sync::Notify>,
    cancel_after_poll_inputs: Arc<Mutex<bool>>,
    cancel_after_prompt_bundle_count: Arc<Mutex<Option<usize>>>,
    cancel_after_checkpoint: Arc<Mutex<Option<LoopCheckpointKind>>>,
    cancel_after_model_response: Arc<Mutex<bool>>,
    cancel_after_batch_invocation: Arc<Mutex<bool>>,
    fail_checkpoint: Arc<Mutex<Option<LoopCheckpointKind>>>,
    fail_visible_capabilities: bool,
    fail_prompt_bundle: bool,
    /// Scripted raw message text returned by `resolve_message_text` (v3 plan §H3).
    /// `None` → `Err(Unimplemented)` (Tier-2 fall-through, matching the default).
    scripted_message_text: Arc<Mutex<Option<String>>>,
    /// Captured `message_ref` arg from every `resolve_message_text` call.
    recorded_message_refs: Arc<Mutex<Vec<LoopMessageRef>>>,
    /// Captured `context` arg from every `resolve_message_text` call.
    recorded_resolve_contexts: Arc<Mutex<Vec<LoopRunContext>>>,
    /// Optional wired `RetrievalLookup` exposed via `LoopRetrievalPort` (v3 plan
    /// §H4). `None` (default) → `retrieval_lookup()` returns `None` (Tier-2
    /// fall-through). Tests install a `StubRetrievalLookup` to exercise
    /// `RecipeStage::process`'s `fetch_for_turn` call.
    retrieval_lookup: Option<Arc<dyn RetrievalLookup>>,
    /// Optional wired `OrchestratorLookup` exposed via `LoopOrchestratorPort`
    /// (v3 plan §H7). `None` (default) → `orchestrator_lookup()` returns `None`
    /// (Tier-2 fall-through). Tests install a stub to exercise Tier-0/Tier-1
    /// dispatch.
    orchestrator_lookup: Option<Arc<dyn OrchestratorLookup>>,
}

impl MockHost {
    pub(super) fn new(model_responses: Vec<LoopModelResponse>) -> Self {
        Self {
            context: test_run_context(),
            model_responses: Arc::new(Mutex::new(model_responses.into())),
            model_errors: Arc::new(Mutex::new(VecDeque::new())),
            model_requests: Arc::new(Mutex::new(Vec::new())),
            prompt_requests: Arc::new(Mutex::new(Vec::new())),
            compaction: MockCompactionSupport::new(),
            input_batches: Arc::new(Mutex::new(VecDeque::new())),
            acked_input_tokens: Arc::new(Mutex::new(Vec::new())),
            batch_outcomes: Arc::new(Mutex::new(VecDeque::new())),
            single_outcomes: Arc::new(Mutex::new(VecDeque::new())),
            checkpoints: Arc::new(Mutex::new(Vec::new())),
            batch_invocations: Arc::new(Mutex::new(Vec::new())),
            single_invocations: Arc::new(Mutex::new(Vec::new())),
            staged_payloads: Arc::new(Mutex::new(Vec::new())),
            appended_result_refs: Arc::new(Mutex::new(Vec::new())),
            events: Arc::new(Mutex::new(Vec::new())),
            prompt_surface_version: Some(surface_version()),
            visible_surface_version: surface_version(),
            progress_events: Arc::new(Mutex::new(Vec::new())),
            fail_progress_port: false,
            fail_append_result_ref: false,
            cancellation: Arc::new(Mutex::new(None)),
            cancellation_notify: Arc::new(tokio::sync::Notify::new()),
            cancel_after_poll_inputs: Arc::new(Mutex::new(false)),
            cancel_after_prompt_bundle_count: Arc::new(Mutex::new(None)),
            cancel_after_checkpoint: Arc::new(Mutex::new(None)),
            cancel_after_model_response: Arc::new(Mutex::new(false)),
            cancel_after_batch_invocation: Arc::new(Mutex::new(false)),
            fail_checkpoint: Arc::new(Mutex::new(None)),
            fail_visible_capabilities: false,
            fail_prompt_bundle: false,
            scripted_message_text: Arc::new(Mutex::new(None)),
            recorded_message_refs: Arc::new(Mutex::new(Vec::new())),
            recorded_resolve_contexts: Arc::new(Mutex::new(Vec::new())),
            retrieval_lookup: None,
            orchestrator_lookup: None,
        }
    }

    pub(super) fn with_prompt_surface_version(
        mut self,
        version: Option<CapabilitySurfaceVersion>,
    ) -> Self {
        self.prompt_surface_version = version;
        self
    }

    pub(super) fn with_batch_outcomes(
        self,
        outcomes: Vec<brassclaw_turns::run_profile::CapabilityBatchOutcome>,
    ) -> Self {
        *self.batch_outcomes.lock().expect("lock") = outcomes.into();
        self
    }

    pub(super) fn with_single_outcomes(self, outcomes: Vec<CapabilityOutcome>) -> Self {
        *self.single_outcomes.lock().expect("lock") = outcomes.into();
        self
    }

    pub(super) fn with_model_errors(self, errors: Vec<AgentLoopHostError>) -> Self {
        *self.model_errors.lock().expect("lock") = errors.into();
        self
    }

    pub(super) fn with_failing_progress_port(mut self) -> Self {
        self.fail_progress_port = true;
        self
    }

    pub(super) fn with_failing_result_append(mut self) -> Self {
        self.fail_append_result_ref = true;
        self
    }

    pub(super) fn with_failing_visible_capabilities(mut self) -> Self {
        self.fail_visible_capabilities = true;
        self
    }

    pub(super) fn with_failing_prompt_bundle(mut self) -> Self {
        self.fail_prompt_bundle = true;
        self
    }

    /// Script the raw text returned by `resolve_message_text` (v3 plan §H3).
    /// When set, `InputStage::drain` populates `state.last_user_text` with this
    /// text; when unset, `resolve_message_text` returns `Err(Unimplemented)`
    /// and `last_user_text` stays `None` (Tier-2 fall-through).
    pub(super) fn with_scripted_message_text(self, text: impl Into<String>) -> Self {
        *self.scripted_message_text.lock().expect("lock") = Some(text.into());
        self
    }

    /// Captured `message_ref` args from every `resolve_message_text` call.
    pub(super) fn recorded_message_refs(&self) -> Vec<LoopMessageRef> {
        self.recorded_message_refs.lock().expect("lock").clone()
    }

    /// Captured `context` args from every `resolve_message_text` call.
    pub(super) fn recorded_resolve_contexts(&self) -> Vec<LoopRunContext> {
        self.recorded_resolve_contexts.lock().expect("lock").clone()
    }

    /// Install a `RetrievalLookup` exposed via `LoopRetrievalPort::retrieval_lookup`
    /// (v3 plan §H4) so `RecipeStage::process` fires `fetch_for_turn` in tests.
    /// When unset, `retrieval_lookup()` returns `None` (Tier-2 fall-through).
    pub(super) fn with_retrieval_lookup(mut self, lookup: Arc<dyn RetrievalLookup>) -> Self {
        self.retrieval_lookup = Some(lookup);
        self
    }

    /// Install an `OrchestratorLookup` exposed via `LoopOrchestratorPort`
    /// (v3 plan §H7/H.13) so `TierZeroExecutionStage::process` calls
    /// `run_tier_zero` in tests. When unset, `orchestrator_lookup()` returns
    /// `None` (Tier-2 fall-through / degrade).
    pub(super) fn with_orchestrator_lookup(mut self, lookup: Arc<dyn OrchestratorLookup>) -> Self {
        self.orchestrator_lookup = Some(lookup);
        self
    }

    pub(super) fn with_input_batches(self, batches: Vec<LoopInputBatch>) -> Self {
        *self.input_batches.lock().expect("lock") = batches.into();
        self
    }

    pub(super) fn checkpoint_kinds(&self) -> Vec<LoopCheckpointKind> {
        self.checkpoints.lock().expect("lock").clone()
    }

    pub(super) fn batch_invocations(&self) -> Vec<CapabilityBatchInvocation> {
        self.batch_invocations.lock().expect("lock").clone()
    }

    pub(super) fn single_invocations(&self) -> Vec<CapabilityInvocation> {
        self.single_invocations.lock().expect("lock").clone()
    }

    pub(super) fn model_requests(&self) -> Vec<LoopModelRequest> {
        self.model_requests.lock().expect("lock").clone()
    }

    pub(super) fn prompt_requests(&self) -> Vec<LoopPromptBundleRequest> {
        self.prompt_requests.lock().expect("lock").clone()
    }

    pub(super) fn acked_input_tokens(&self) -> Vec<LoopInputAckToken> {
        self.acked_input_tokens.lock().expect("lock").clone()
    }

    pub(super) fn staged_payloads(&self) -> Vec<StageCheckpointPayloadRequest> {
        self.staged_payloads.lock().expect("lock").clone()
    }

    pub(super) fn appended_result_refs(&self) -> Vec<AppendCapabilityResultRef> {
        self.appended_result_refs.lock().expect("lock").clone()
    }

    pub(super) fn events(&self) -> Vec<String> {
        self.events.lock().expect("lock").clone()
    }

    pub(super) fn progress_events(&self) -> Vec<brassclaw_turns::run_profile::LoopProgressEvent> {
        self.progress_events.lock().expect("lock").clone()
    }

    pub(super) fn progress_event_names(&self) -> Vec<&'static str> {
        self.progress_events()
            .iter()
            .map(|event| event.kind_name())
            .collect()
    }

    pub(super) fn request_cancellation(&self, reason_kind: LoopCancelReasonKind) {
        *self.cancellation.lock().expect("lock") = Some(LoopCancellationSignal {
            reason_kind,
            requested_at: std::time::SystemTime::now(),
        });
        self.cancellation_notify.notify_waiters();
    }

    pub(super) fn cancel_after_checkpoint(self, kind: LoopCheckpointKind) -> Self {
        *self.cancel_after_checkpoint.lock().expect("lock") = Some(kind);
        self
    }

    pub(super) fn cancel_after_poll_inputs(self) -> Self {
        *self.cancel_after_poll_inputs.lock().expect("lock") = true;
        self
    }

    pub(super) fn cancel_after_prompt_bundle(self, count: usize) -> Self {
        *self.cancel_after_prompt_bundle_count.lock().expect("lock") = Some(count);
        self
    }

    pub(super) fn cancel_after_model_response(self) -> Self {
        *self.cancel_after_model_response.lock().expect("lock") = true;
        self
    }

    pub(super) fn cancel_after_batch_invocation(self) -> Self {
        *self.cancel_after_batch_invocation.lock().expect("lock") = true;
        self
    }

    pub(super) fn fail_checkpoint(self, kind: LoopCheckpointKind) -> Self {
        *self.fail_checkpoint.lock().expect("lock") = Some(kind);
        self
    }

    pub(super) fn with_require_final_checkpoint(mut self, require_final_checkpoint: bool) -> Self {
        self.context
            .resolved_run_profile
            .checkpoint_policy
            .require_final_checkpoint = require_final_checkpoint;
        self
    }
}

pub(super) struct FixedCapabilityStrategy {
    filter: CapabilityFilter,
}

#[async_trait]
impl CapabilityStrategy for FixedCapabilityStrategy {
    async fn filter(&self, _state: &LoopExecutionState) -> CapabilityFilter {
        self.filter.clone()
    }
}

pub(super) struct FixedDrainStrategy {
    drain_steering: bool,
    drain_followup: bool,
}

#[async_trait]
impl InputDrainStrategy for FixedDrainStrategy {
    async fn drain_steering(&self, _state: &LoopExecutionState) -> bool {
        self.drain_steering
    }

    async fn drain_followup(&self, _state: &LoopExecutionState) -> bool {
        self.drain_followup
    }
}

pub(super) struct FixedGateStrategy {
    outcome: GateOutcome,
}

#[async_trait]
impl GateHandlingStrategy for FixedGateStrategy {
    async fn handle(&self, _state: &LoopExecutionState, _gate: &GateSummary) -> GateOutcome {
        self.outcome.clone()
    }
}

pub(super) enum FixedReplyAdmissionPolicy {
    RejectFirst,
    RejectAlways,
}

pub(super) struct FixedReplyAdmissionStrategy {
    policy: FixedReplyAdmissionPolicy,
}

#[async_trait]
impl ReplyAdmissionStrategy for FixedReplyAdmissionStrategy {
    async fn admit_reply(
        &self,
        state: &LoopExecutionState,
        _reply: &AssistantReply,
    ) -> ReplyAdmissionOutcome {
        let should_reject = match self.policy {
            FixedReplyAdmissionPolicy::RejectFirst => {
                state.reply_admission_state.rejected_reply_candidates == 0
            }
            FixedReplyAdmissionPolicy::RejectAlways => true,
        };
        if should_reject {
            return ReplyAdmissionOutcome::RejectFinal {
                rejection: crate::state::ReplyAdmissionRejection::stop_condition_not_met(),
            };
        }
        ReplyAdmissionOutcome::AcceptFinal
    }
}

pub(super) struct NoInlineContextStrategy;

#[async_trait]
impl ContextStrategy for NoInlineContextStrategy {
    async fn plan_context_request(
        &self,
        _state: &LoopExecutionState,
    ) -> crate::strategies::ContextPlan {
        crate::strategies::ContextPlan {
            request: LoopPromptBundleRequest {
                mode: PromptMode::TextOnly,
                context_cursor: None,
                surface_version: None,
                checkpoint_state_ref: None,
                max_messages: Some(16),
                inline_messages: Vec::new(),
                capability_view: None,
                recipe_hint: None,
            },
            emitted_admission_control: false,
            emitted_repeated_call_warning: false,
        }
    }
}

pub(super) struct StopAfterObservedTurns {
    turns_completed: u32,
}

#[async_trait]
impl StopConditionStrategy for StopAfterObservedTurns {
    async fn observe_completed_turn(
        &self,
        state: &LoopExecutionState,
        _just_completed: &TurnSummary,
    ) -> StopStrategyState {
        StopStrategyState {
            turns_completed: state.stop_state.turns_completed.saturating_add(1),
            ..state.stop_state.clone()
        }
    }

    async fn should_stop_after_observed_turn(
        &self,
        state: &LoopExecutionState,
        _just_completed: &TurnSummary,
    ) -> StopOutcome {
        if state.stop_state.turns_completed >= self.turns_completed {
            StopOutcome::Stop {
                kind: StopKind::GracefulStop,
            }
        } else {
            StopOutcome::Continue {}
        }
    }
}

pub(super) struct AlwaysRetryCapabilityRecoveryStrategy;

#[async_trait]
impl RecoveryStrategy for AlwaysRetryCapabilityRecoveryStrategy {
    async fn on_capability_error(
        &self,
        state: &LoopExecutionState,
        _err: &CapabilityErrorSummary,
    ) -> RecoveryOutcome {
        RecoveryOutcome::Retry {
            recovery: state.recovery_state.clone(),
            scope: RetryScope::Call,
            alter: None,
        }
    }
    async fn on_model_error(
        &self,
        state: &LoopExecutionState,
        _err: &ModelErrorSummary,
    ) -> RecoveryOutcome {
        RecoveryOutcome::Abort {
            recovery: state.recovery_state.clone(),
            failure_kind: LoopFailureKind::DriverBug,
        }
    }
}

pub(super) struct RetryPolicyDeniedRecoveryStrategy;

#[async_trait]
impl RecoveryStrategy for RetryPolicyDeniedRecoveryStrategy {
    async fn on_capability_error(
        &self,
        state: &LoopExecutionState,
        err: &CapabilityErrorSummary,
    ) -> RecoveryOutcome {
        if err.class == CapabilityErrorClass::PolicyDenied {
            return RecoveryOutcome::Retry {
                recovery: state.recovery_state.clone(),
                scope: RetryScope::Call,
                alter: None,
            };
        }
        RecoveryOutcome::Abort {
            recovery: state.recovery_state.clone(),
            failure_kind: LoopFailureKind::CapabilityProtocolError,
        }
    }

    async fn on_model_error(
        &self,
        state: &LoopExecutionState,
        _err: &ModelErrorSummary,
    ) -> RecoveryOutcome {
        RecoveryOutcome::Abort {
            recovery: state.recovery_state.clone(),
            failure_kind: LoopFailureKind::DriverBug,
        }
    }
}

pub(super) struct ShrinkContextCallScopeRecoveryStrategy;

#[async_trait]
impl RecoveryStrategy for ShrinkContextCallScopeRecoveryStrategy {
    async fn on_capability_error(
        &self,
        state: &LoopExecutionState,
        _err: &CapabilityErrorSummary,
    ) -> RecoveryOutcome {
        RecoveryOutcome::Abort {
            recovery: state.recovery_state.clone(),
            failure_kind: LoopFailureKind::CapabilityProtocolError,
        }
    }

    async fn on_model_error(
        &self,
        state: &LoopExecutionState,
        _err: &ModelErrorSummary,
    ) -> RecoveryOutcome {
        RecoveryOutcome::Retry {
            recovery: state.recovery_state.clone(),
            scope: RetryScope::Call,
            alter: Some(RetryAlteration::ShrinkContext),
        }
    }
}

impl brassclaw_turns::run_profile::LoopRunInfoPort for MockHost {
    fn run_context(&self) -> &LoopRunContext {
        &self.context
    }
}

#[async_trait]
impl brassclaw_turns::run_profile::LoopContextPort for MockHost {
    async fn load_loop_context(
        &self,
        _request: LoopContextRequest,
    ) -> Result<LoopContextBundle, AgentLoopHostError> {
        Ok(LoopContextBundle {
            identity_messages: Vec::new(),
            messages: Vec::new(),
            instruction_snippets: Vec::new(),
            memory_snippets: Vec::new(),
        })
    }

    // v3 plan §H3: override the default (Err(Unimplemented)) with a scripted
    // raw text so `InputStage::drain` can populate `state.last_user_text`.
    // Captures both args (AGENTS.md): the `context` and `message_ref` the
    // production caller passes. When no text is scripted, returns
    // `Err(Unimplemented)` — matching the default Tier-2 fall-through.
    async fn resolve_message_text(
        &self,
        context: &LoopRunContext,
        message_ref: &LoopMessageRef,
    ) -> Result<String, AgentLoopHostError> {
        self.recorded_message_refs
            .lock()
            .expect("lock")
            .push(message_ref.clone());
        self.recorded_resolve_contexts
            .lock()
            .expect("lock")
            .push(context.clone());
        match self.scripted_message_text.lock().expect("lock").clone() {
            Some(text) => Ok(text),
            None => Err(AgentLoopHostError::new(
                AgentLoopHostErrorKind::Unimplemented,
                "no scripted message text on MockHost",
            )),
        }
    }
}

#[async_trait]
impl brassclaw_turns::run_profile::LoopPromptPort for MockHost {
    async fn build_prompt_bundle(
        &self,
        request: LoopPromptBundleRequest,
    ) -> Result<LoopPromptBundle, AgentLoopHostError> {
        self.prompt_requests.lock().expect("lock").push(request);
        if self.fail_prompt_bundle {
            return Err(AgentLoopHostError::new(
                AgentLoopHostErrorKind::Unavailable,
                "prompt bundle unavailable",
            ));
        }
        let bundle = LoopPromptBundle {
            bundle_ref: LoopPromptBundleRef::for_run(&self.context, "bundle").expect("valid"),
            messages: vec![LoopModelMessage {
                role: "user".to_string(),
                content_ref: LoopMessageRef::new("msg:user").expect("valid"),
            }],
            surface_version: self.prompt_surface_version.clone(),
            compaction_message_index: self.compaction.next_prompt_index(),
            instruction_fingerprint: None,
            identity_message_count: 0,
            instruction_snippet_count: 0,
        };
        let should_cancel = {
            let mut remaining = self.cancel_after_prompt_bundle_count.lock().expect("lock");
            match remaining.as_mut() {
                Some(count) => {
                    *count = count.saturating_sub(1);
                    if *count == 0 {
                        *remaining = None;
                        true
                    } else {
                        false
                    }
                }
                None => false,
            }
        };
        if should_cancel {
            self.request_cancellation(LoopCancelReasonKind::UserRequested);
        }
        Ok(bundle)
    }
}

#[async_trait]
impl brassclaw_turns::run_profile::LoopInputPort for MockHost {
    async fn poll_inputs(
        &self,
        after: LoopInputCursor,
        _limit: usize,
    ) -> Result<LoopInputBatch, AgentLoopHostError> {
        if let Some(batch) = self.input_batches.lock().expect("lock").pop_front() {
            if *self.cancel_after_poll_inputs.lock().expect("lock") {
                self.request_cancellation(LoopCancelReasonKind::UserRequested);
            }
            return Ok(batch);
        }
        Ok(LoopInputBatch {
            inputs: Vec::new(),
            input_acks: Vec::new(),
            next_cursor: after,
        })
    }

    async fn ack_inputs(&self, tokens: Vec<LoopInputAckToken>) -> Result<(), AgentLoopHostError> {
        self.events
            .lock()
            .expect("lock")
            .push("ack_inputs".to_string());
        self.acked_input_tokens.lock().expect("lock").extend(tokens);
        Ok(())
    }
}

#[async_trait]
impl brassclaw_turns::run_profile::LoopModelPort for MockHost {
    async fn stream_model(
        &self,
        request: LoopModelRequest,
    ) -> Result<LoopModelResponse, AgentLoopHostError> {
        self.model_requests.lock().expect("lock").push(request);
        if let Some(error) = self.model_errors.lock().expect("lock").pop_front() {
            return Err(error);
        }
        let response = self
            .model_responses
            .lock()
            .expect("lock")
            .pop_front()
            .ok_or_else(|| {
                AgentLoopHostError::new(AgentLoopHostErrorKind::Internal, "model script exhausted")
            })?;
        if *self.cancel_after_model_response.lock().expect("lock") {
            self.request_cancellation(LoopCancelReasonKind::UserRequested);
        }
        Ok(response)
    }
}

#[async_trait]
impl brassclaw_turns::run_profile::LoopCapabilityPort for MockHost {
    async fn visible_capabilities(
        &self,
        _request: VisibleCapabilityRequest,
    ) -> Result<VisibleCapabilitySurface, AgentLoopHostError> {
        if self.fail_visible_capabilities {
            return Err(AgentLoopHostError::new(
                AgentLoopHostErrorKind::Unavailable,
                "visible capabilities unavailable",
            ));
        }
        Ok(VisibleCapabilitySurface {
            version: self.visible_surface_version.clone(),
            descriptors: vec![CapabilityDescriptorView {
                capability_id: capability_id(),
                provider: None,
                runtime: RuntimeKind::FirstParty,
                safe_name: "demo".to_string(),
                safe_description: "demo capability".to_string(),
                concurrency_hint: brassclaw_turns::run_profile::ConcurrencyHint::SafeForParallel,
                parameters_schema: serde_json::json!({"type":"object","properties":{"input":{"type":"string"}}}),
            }],
        })
    }

    async fn invoke_capability(
        &self,
        request: CapabilityInvocation,
    ) -> Result<CapabilityOutcome, AgentLoopHostError> {
        self.single_invocations.lock().expect("lock").push(request);
        self.single_outcomes
            .lock()
            .expect("lock")
            .pop_front()
            .ok_or_else(|| {
                AgentLoopHostError::new(AgentLoopHostErrorKind::Internal, "single script exhausted")
            })
    }

    async fn invoke_capability_batch(
        &self,
        request: CapabilityBatchInvocation,
    ) -> Result<brassclaw_turns::run_profile::CapabilityBatchOutcome, AgentLoopHostError> {
        self.batch_invocations.lock().expect("lock").push(request);
        let outcome = self
            .batch_outcomes
            .lock()
            .expect("lock")
            .pop_front()
            .ok_or_else(|| {
                AgentLoopHostError::new(AgentLoopHostErrorKind::Internal, "batch script exhausted")
            })?;
        if *self.cancel_after_batch_invocation.lock().expect("lock") {
            self.request_cancellation(LoopCancelReasonKind::UserRequested);
        }
        Ok(outcome)
    }
}

#[async_trait]
impl brassclaw_turns::run_profile::LoopTranscriptPort for MockHost {
    async fn finalize_assistant_message(
        &self,
        _request: FinalizeAssistantMessage,
    ) -> Result<LoopMessageRef, AgentLoopHostError> {
        Ok(LoopMessageRef::new("msg:assistant").expect("valid"))
    }

    async fn append_capability_result_ref(
        &self,
        request: AppendCapabilityResultRef,
    ) -> Result<LoopMessageRef, AgentLoopHostError> {
        if self.fail_append_result_ref {
            return Err(AgentLoopHostError::new(
                AgentLoopHostErrorKind::TranscriptWriteFailed,
                "append failed",
            ));
        }
        self.appended_result_refs
            .lock()
            .expect("lock")
            .push(request.clone());
        Ok(LoopMessageRef::new(format!(
            "msg:tool-result-{}",
            request.result_ref.as_str().trim_start_matches("result:")
        ))
        .expect("valid"))
    }
}

#[async_trait]
impl brassclaw_turns::run_profile::LoopCheckpointPort for MockHost {
    async fn checkpoint(
        &self,
        request: LoopCheckpointRequest,
    ) -> Result<TurnCheckpointId, AgentLoopHostError> {
        self.events
            .lock()
            .expect("lock")
            .push(format!("checkpoint:{}", request.kind.as_str()));
        self.checkpoints.lock().expect("lock").push(request.kind);
        if self
            .fail_checkpoint
            .lock()
            .expect("lock")
            .is_some_and(|kind| kind == request.kind)
        {
            return Err(AgentLoopHostError::new(
                AgentLoopHostErrorKind::CheckpointRejected,
                "scripted checkpoint failure",
            ));
        }
        if self
            .cancel_after_checkpoint
            .lock()
            .expect("lock")
            .is_some_and(|kind| kind == request.kind)
        {
            self.request_cancellation(LoopCancelReasonKind::UserRequested);
        }
        Ok(TurnCheckpointId::new())
    }

    async fn stage_checkpoint_payload(
        &self,
        request: StageCheckpointPayloadRequest,
    ) -> Result<LoopCheckpointStateRef, AgentLoopHostError> {
        self.staged_payloads.lock().expect("lock").push(request);
        LoopCheckpointStateRef::for_run(&self.context, "state")
            .map_err(|error| AgentLoopHostError::new(AgentLoopHostErrorKind::Internal, error))
    }
}

#[async_trait]
impl brassclaw_turns::run_profile::LoopProgressPort for MockHost {
    async fn emit_loop_progress(
        &self,
        event: brassclaw_turns::run_profile::LoopProgressEvent,
    ) -> Result<(), AgentLoopHostError> {
        if self.fail_progress_port {
            return Err(AgentLoopHostError::new(
                AgentLoopHostErrorKind::Unavailable,
                "progress sink unavailable",
            ));
        }
        self.progress_events.lock().expect("lock").push(event);
        Ok(())
    }
}

#[async_trait]
impl brassclaw_turns::run_profile::LoopCompactionPort for MockHost {
    async fn compact_loop_context(
        &self,
        request: LoopCompactionRequest,
    ) -> Result<LoopCompactionOutcome, LoopCompactionError> {
        self.compact_loop_context_for_tests(request).await
    }
}

#[async_trait]
impl LoopCancellationPort for MockHost {
    fn observe_cancellation(&self) -> Option<LoopCancellationSignal> {
        self.cancellation.lock().expect("lock").clone()
    }

    async fn cancellation_requested(&self) -> LoopCancellationSignal {
        crate::test_support::wait_for_cancellation_signal(
            &self.cancellation,
            &self.cancellation_notify,
        )
        .await
    }
}

impl brassclaw_turns::run_profile::LoopRecipePort for MockHost {
    fn recipe_lookup(&self) -> Option<&dyn brassclaw_turns::run_profile::RecipeLookup> {
        None
    }
}

impl brassclaw_turns::run_profile::LoopRetrievalPort for MockHost {
    fn retrieval_lookup(&self) -> Option<&dyn brassclaw_turns::run_profile::RetrievalLookup> {
        // `Arc<dyn RetrievalLookup>: Deref<Target = dyn RetrievalLookup>`, so
        // `Option::as_deref` yields `Option<&dyn RetrievalLookup>` directly.
        self.retrieval_lookup.as_deref()
    }
}

impl brassclaw_turns::run_profile::LoopOrchestratorPort for MockHost {
    fn orchestrator_lookup(&self) -> Option<&dyn brassclaw_turns::run_profile::OrchestratorLookup> {
        self.orchestrator_lookup.as_deref()
    }
}

#[async_trait::async_trait]
impl brassclaw_turns::run_profile::LoopInterceptorPort for MockHost {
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

pub(super) fn reply_response() -> LoopModelResponse {
    reply_response_with_text("hello")
}

pub(super) fn reply_response_with_text(text: &str) -> LoopModelResponse {
    LoopModelResponse {
        chunks: vec![ModelStreamChunk {
            safe_text_delta: text.to_string(),
        }],
        safe_reasoning_deltas: Vec::new(),
        output: ParentLoopOutput::AssistantReply(brassclaw_turns::run_profile::AssistantReply {
            content: text.to_string(),
        }),
        effective_model_profile_id: ModelProfileId::new("model").expect("valid"),
        usage: None,
    }
}

pub(super) fn calls_response() -> LoopModelResponse {
    LoopModelResponse {
        chunks: Vec::new(),
        safe_reasoning_deltas: Vec::new(),
        output: ParentLoopOutput::CapabilityCalls(vec![CapabilityCallCandidate {
            surface_version: surface_version(),
            capability_id: capability_id(),
            input_ref: CapabilityInputRef::new("input:demo").expect("valid"),
            effective_capability_ids: vec![capability_id()],
            provider_replay: None,
        }]),
        effective_model_profile_id: ModelProfileId::new("model").expect("valid"),
        usage: None,
    }
}

pub(super) fn two_calls_response() -> LoopModelResponse {
    LoopModelResponse {
        chunks: Vec::new(),
        safe_reasoning_deltas: Vec::new(),
        output: ParentLoopOutput::CapabilityCalls(vec![
            CapabilityCallCandidate {
                surface_version: surface_version(),
                capability_id: capability_id(),
                input_ref: CapabilityInputRef::new("input:first").expect("valid"), // safety: test-only fixture
                effective_capability_ids: vec![capability_id()],
                provider_replay: None,
            },
            CapabilityCallCandidate {
                surface_version: surface_version(),
                capability_id: capability_id(),
                input_ref: CapabilityInputRef::new("input:second").expect("valid"), // safety: test-only fixture
                effective_capability_ids: vec![capability_id()],
                provider_replay: None,
            },
        ]),
        effective_model_profile_id: ModelProfileId::new("model").expect("valid"), // safety: test-only fixture
        usage: None,
    }
}

pub(super) fn provider_calls_response() -> LoopModelResponse {
    LoopModelResponse {
        chunks: Vec::new(),
        safe_reasoning_deltas: Vec::new(),
        output: ParentLoopOutput::CapabilityCalls(vec![CapabilityCallCandidate {
            surface_version: surface_version(),
            capability_id: capability_id(),
            input_ref: CapabilityInputRef::new("input:demo").expect("valid"),
            effective_capability_ids: vec![capability_id()],
            provider_replay: Some(ProviderToolCallReplay {
                provider_id: "test-provider".to_string(),
                provider_model_id: "test-model".to_string(),
                provider_turn_id: "turn_1".to_string(),
                provider_call_id: "call_1".to_string(),
                provider_tool_name: "demo__echo".to_string(),
                arguments: serde_json::json!({"message":"hello"}),
                response_reasoning: Some("response reasoning".to_string()),
                reasoning: Some("call reasoning".to_string()),
                signature: Some("sig-1".to_string()),
            }),
        }]),
        effective_model_profile_id: ModelProfileId::new("model").expect("valid"),
        usage: None,
    }
}

pub(super) fn provider_two_calls_response() -> LoopModelResponse {
    LoopModelResponse {
        chunks: Vec::new(),
        safe_reasoning_deltas: Vec::new(),
        output: ParentLoopOutput::CapabilityCalls(vec![
            CapabilityCallCandidate {
                surface_version: surface_version(),
                capability_id: capability_id(),
                input_ref: CapabilityInputRef::new("input:first").expect("valid"),
                effective_capability_ids: vec![capability_id()],
                provider_replay: Some(ProviderToolCallReplay {
                    provider_id: "test-provider".to_string(),
                    provider_model_id: "test-model".to_string(),
                    provider_turn_id: "turn_1".to_string(),
                    provider_call_id: "call_1".to_string(),
                    provider_tool_name: "demo__echo".to_string(),
                    arguments: serde_json::json!({"message":"first"}),
                    response_reasoning: Some("response reasoning".to_string()),
                    reasoning: Some("first call reasoning".to_string()),
                    signature: Some("sig-1".to_string()),
                }),
            },
            CapabilityCallCandidate {
                surface_version: surface_version(),
                capability_id: capability_id(),
                input_ref: CapabilityInputRef::new("input:second").expect("valid"),
                effective_capability_ids: vec![capability_id()],
                provider_replay: Some(ProviderToolCallReplay {
                    provider_id: "test-provider".to_string(),
                    provider_model_id: "test-model".to_string(),
                    provider_turn_id: "turn_1".to_string(),
                    provider_call_id: "call_2".to_string(),
                    provider_tool_name: "demo__echo".to_string(),
                    arguments: serde_json::json!({"message":"second"}),
                    response_reasoning: Some("response reasoning".to_string()),
                    reasoning: Some("second call reasoning".to_string()),
                    signature: Some("sig-2".to_string()),
                }),
            },
        ]),
        effective_model_profile_id: ModelProfileId::new("model").expect("valid"),
        usage: None,
    }
}

pub(super) fn stale_surface_calls_response() -> LoopModelResponse {
    LoopModelResponse {
        chunks: Vec::new(),
        safe_reasoning_deltas: Vec::new(),
        output: ParentLoopOutput::CapabilityCalls(vec![CapabilityCallCandidate {
            surface_version: stale_surface_version(),
            capability_id: capability_id(),
            input_ref: CapabilityInputRef::new("input:demo").expect("valid"),
            effective_capability_ids: vec![capability_id()],
            provider_replay: None,
        }]),
        effective_model_profile_id: ModelProfileId::new("model").expect("valid"),
        usage: None,
    }
}

pub(super) fn mixed_surface_calls_response() -> LoopModelResponse {
    LoopModelResponse {
        chunks: Vec::new(),
        safe_reasoning_deltas: Vec::new(),
        output: ParentLoopOutput::CapabilityCalls(vec![
            CapabilityCallCandidate {
                surface_version: stale_surface_version(),
                capability_id: capability_id(),
                input_ref: CapabilityInputRef::new("input:stale").expect("valid"),
                effective_capability_ids: vec![capability_id()],
                provider_replay: None,
            },
            CapabilityCallCandidate {
                surface_version: surface_version(),
                capability_id: capability_id(),
                input_ref: CapabilityInputRef::new("input:visible").expect("valid"),
                effective_capability_ids: vec![capability_id()],
                provider_replay: None,
            },
        ]),
        effective_model_profile_id: ModelProfileId::new("model").expect("valid"),
        usage: None,
    }
}

pub(super) fn capability_id() -> CapabilityId {
    CapabilityId::new("demo.echo").expect("valid")
}

pub(super) fn surface_version() -> CapabilitySurfaceVersion {
    CapabilitySurfaceVersion::new("surface:v1").expect("valid")
}

pub(super) fn stale_surface_version() -> CapabilitySurfaceVersion {
    CapabilitySurfaceVersion::new("surface:stale").expect("valid")
}

pub(super) fn input_cursor(context: &LoopRunContext, token: &str) -> LoopInputCursor {
    LoopInputCursor::from_host_token(
        context,
        LoopInputCursorToken::new(token).expect("valid input cursor token"),
    )
}

pub(super) fn input_ack(
    context: &LoopRunContext,
    cursor_token: &str,
    ack_token: &str,
) -> LoopInputAck {
    LoopInputAck {
        cursor: input_cursor(context, cursor_token),
        token: LoopInputAckToken::new(ack_token).expect("valid input ack token"),
    }
}

pub(super) fn message_ref(value: &str) -> LoopMessageRef {
    LoopMessageRef::new(value).expect("valid message ref")
}

pub(super) fn family_with_capability_filter(filter: CapabilityFilter) -> LoopFamily {
    let planner = DefaultPlanner::compose_default()
        .with_capability(Arc::new(FixedCapabilityStrategy { filter }));
    let id = LoopFamilyId::new("executor-filter-test").expect("valid test family id");
    let version = ComponentIdentity::from_static("executor-filter-test", ComponentDigest([1; 32]));
    LoopFamily::new(id, version, Arc::new(planner))
}

pub(super) fn family_with_drain(drain_steering: bool, drain_followup: bool) -> LoopFamily {
    let planner = DefaultPlanner::compose_default().with_drain(Arc::new(FixedDrainStrategy {
        drain_steering,
        drain_followup,
    }));
    let id = LoopFamilyId::new("executor-drain-test").expect("valid test family id");
    let version = ComponentIdentity::from_static("executor-drain-test", ComponentDigest([2; 32]));
    LoopFamily::new(id, version, Arc::new(planner))
}

pub(super) fn family_with_gate_outcome(outcome: GateOutcome) -> LoopFamily {
    let planner =
        DefaultPlanner::compose_default().with_gate(Arc::new(FixedGateStrategy { outcome }));
    let id = LoopFamilyId::new("executor-gate-test").expect("valid test family id");
    let version = ComponentIdentity::from_static("executor-gate-test", ComponentDigest([4; 32]));
    LoopFamily::new(id, version, Arc::new(planner))
}

pub(super) fn family_with_compaction_strategy(strategy: DefaultCompactionStrategy) -> LoopFamily {
    let planner = DefaultPlanner::compose_default().with_compaction(Arc::new(strategy));
    let id = LoopFamilyId::new("executor-compaction-test").expect("valid test family id");
    let version =
        ComponentIdentity::from_static("executor-compaction-test", ComponentDigest([5; 32]));
    LoopFamily::new(id, version, Arc::new(planner))
}

pub(super) fn family_with_stop_after_observed_turns(turns_completed: u32) -> LoopFamily {
    let planner = DefaultPlanner::compose_default()
        .with_stop(Arc::new(StopAfterObservedTurns { turns_completed }));
    let id = LoopFamilyId::new("executor-stop-test").expect("valid test family id");
    let version = ComponentIdentity::from_static("executor-stop-test", ComponentDigest([6; 32]));
    LoopFamily::new(id, version, Arc::new(planner))
}

pub(super) fn family_with_reply_admission(policy: FixedReplyAdmissionPolicy) -> LoopFamily {
    let planner = DefaultPlanner::compose_default()
        .with_reply_admission(Arc::new(FixedReplyAdmissionStrategy { policy }));
    let id = LoopFamilyId::new("executor-reply-admission-test").expect("valid test family id");
    let version =
        ComponentIdentity::from_static("executor-reply-admission-test", ComponentDigest([7; 32]));
    LoopFamily::new(id, version, Arc::new(planner))
}

pub(super) fn family_with_reply_admission_without_inline_context(
    policy: FixedReplyAdmissionPolicy,
) -> LoopFamily {
    let planner = DefaultPlanner::compose_default()
        .with_reply_admission(Arc::new(FixedReplyAdmissionStrategy { policy }))
        .with_context(Arc::new(NoInlineContextStrategy));
    let id =
        LoopFamilyId::new("executor-reply-admission-no-inline-test").expect("valid test family id");
    let version = ComponentIdentity::from_static(
        "executor-reply-admission-no-inline-test",
        ComponentDigest([8; 32]),
    );
    LoopFamily::new(id, version, Arc::new(planner))
}

pub(super) fn empty_gate_state() -> GateStrategyState {
    GateStrategyState::default()
}

pub(super) fn family_with_always_retry_capability_recovery() -> LoopFamily {
    let planner = DefaultPlanner::compose_default()
        .with_recovery(Arc::new(AlwaysRetryCapabilityRecoveryStrategy));
    let id = LoopFamilyId::new("executor-unresolved-effect-test").expect("valid test family id");
    let version = ComponentIdentity::from_static(
        "executor-unresolved-effect-test",
        ComponentDigest([10; 32]),
    );
    LoopFamily::new(id, version, Arc::new(planner))
}

pub(super) fn family_with_retry_policy_denied_recovery() -> LoopFamily {
    let planner = DefaultPlanner::compose_default()
        .with_recovery(Arc::new(RetryPolicyDeniedRecoveryStrategy));
    let id = LoopFamilyId::new("executor-retry-policy-denied-test").expect("valid test family id"); // safety: test-only fixture
    let version = ComponentIdentity::from_static(
        "executor-retry-policy-denied-test",
        ComponentDigest([3; 32]),
    );
    LoopFamily::new(id, version, Arc::new(planner))
}

pub(super) fn family_with_shrink_context_call_scope_recovery() -> LoopFamily {
    let planner = DefaultPlanner::compose_default()
        .with_recovery(Arc::new(ShrinkContextCallScopeRecoveryStrategy));
    let id =
        LoopFamilyId::new("executor-shrink-context-call-scope-test").expect("valid test family id");
    let version = ComponentIdentity::from_static(
        "executor-shrink-context-call-scope-test",
        ComponentDigest([9; 32]),
    );
    LoopFamily::new(id, version, Arc::new(planner))
}

pub(super) fn checkpoint_kind_from_host(kind: LoopCheckpointKind) -> CheckpointKind {
    match kind {
        LoopCheckpointKind::BeforeModel => CheckpointKind::BeforeModel,
        LoopCheckpointKind::BeforeSideEffect => CheckpointKind::BeforeSideEffect,
        LoopCheckpointKind::BeforeBlock => CheckpointKind::BeforeBlock,
        LoopCheckpointKind::Final => CheckpointKind::Final,
    }
}

pub(super) fn final_staged_state(host: &MockHost) -> LoopExecutionState {
    final_staged_state_for_kind(host, LoopCheckpointKind::Final)
}

pub(super) fn final_staged_state_for_kind(
    host: &MockHost,
    kind: LoopCheckpointKind,
) -> LoopExecutionState {
    let staged_payloads = host.staged_payloads();
    let final_payload = staged_payloads
        .iter()
        .rev()
        .find(|request| request.kind == kind)
        .expect("checkpoint payload"); // safety: test-only assertion
    LoopExecutionState::from_checkpoint_payload(
        &final_payload.payload,
        checkpoint_kind_from_host(kind),
    )
    .expect("checkpoint payload") // safety: test-only assertion
}

pub(super) fn test_run_context() -> LoopRunContext {
    let scope = TurnScope::new(
        TenantId::new("tenant-executor").expect("valid"),
        None,
        None,
        ThreadId::new("thread-executor").expect("valid"),
    );
    let descriptor = AgentLoopDriverDescriptor {
        id: LoopDriverId::new("executor_test_driver").expect("valid"),
        version: RunProfileVersion::new(1),
        checkpoint_schema_id: Some(
            CheckpointSchemaId::new("executor_test_checkpoint").expect("valid"),
        ),
        checkpoint_schema_version: Some(RunProfileVersion::new(1)),
    };
    let resolved_run_profile = ResolvedRunProfile {
        run_class_id: RunClassId::new("executor_test_class").expect("valid"),
        profile_id: RunProfileId::default_profile(),
        profile_version: RunProfileVersion::new(1),
        loop_driver: descriptor.clone(),
        checkpoint_schema_id: descriptor
            .checkpoint_schema_id
            .clone()
            .expect("descriptor checkpoint id"),
        checkpoint_schema_version: descriptor
            .checkpoint_schema_version
            .expect("descriptor checkpoint version"),
        model_profile_id: ModelProfileId::new("executor_test_model").expect("valid"),
        capability_surface_profile_id: CapabilitySurfaceProfileId::new(
            "executor_test_capabilities",
        )
        .expect("valid"),
        context_profile_id: ContextProfileId::new("executor_test_context").expect("valid"),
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
            tier: ResourceBudgetTier::new("executor_test_tier").expect("valid"),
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
        resolution_fingerprint: RunProfileFingerprint::new("executor-test-fingerprint")
            .expect("valid"),
        provenance: RedactedRunProfileProvenance {
            sources: vec![],
            effective_privileges: vec![],
        },
    };
    LoopRunContext::new(scope, TurnId::new(), TurnRunId::new(), resolved_run_profile)
}

// =========================================================================
// StubRetrievalLookup — test double for `RetrievalLookup` (v3 plan §H4).
// Captures every argument `RecipeStage::process` passes to `fetch_for_turn`
// (AGENTS.md: mocks of multi-arg runtime APIs must capture every arg) and
// returns a scripted `Ok(Some)`, `Ok(None)`, or `Err` so the recipe stage's
// producer-only retrieval path can be exercised without Postgres.
// =========================================================================

#[derive(Clone)]
pub(super) struct RetrievedCall {
    pub(super) context: LoopRunContext,
    pub(super) query: String,
    pub(super) token_budget: Option<usize>,
    pub(super) sender_class_code: String,
}

pub(super) struct StubRetrievalLookup {
    calls: Arc<Mutex<Vec<RetrievedCall>>>,
    result: Option<RetrievalTurnResult>,
    error: Mutex<Option<RetrievalLookupError>>,
}

impl StubRetrievalLookup {
    /// Return `Ok(Some(result))` from `fetch_for_turn`.
    pub(super) fn returning(result: RetrievalTurnResult) -> Self {
        Self {
            calls: Arc::new(Mutex::new(Vec::new())),
            result: Some(result),
            error: Mutex::new(None),
        }
    }

    /// Return `Ok(None)` (soft miss) from `fetch_for_turn`.
    pub(super) fn soft_miss() -> Self {
        Self {
            calls: Arc::new(Mutex::new(Vec::new())),
            result: None,
            error: Mutex::new(None),
        }
    }

    /// Return `Err(error)` from `fetch_for_turn` (one-shot; the error is
    /// consumed on the first call).
    pub(super) fn failing(error: RetrievalLookupError) -> Self {
        Self {
            calls: Arc::new(Mutex::new(Vec::new())),
            result: None,
            error: Mutex::new(Some(error)),
        }
    }

    /// Shared handle to the captured calls — clone this BEFORE wiring the
    /// stub behind `Arc<dyn RetrievalLookup>` so the test can read the
    /// recorded args after the stage runs.
    pub(super) fn calls(&self) -> Arc<Mutex<Vec<RetrievedCall>>> {
        Arc::clone(&self.calls)
    }
}

#[async_trait]
impl RetrievalLookup for StubRetrievalLookup {
    async fn fetch_for_turn(
        &self,
        context: &LoopRunContext,
        query: &str,
        token_budget: Option<usize>,
        sender_class_code: &str,
    ) -> Result<Option<RetrievalTurnResult>, RetrievalLookupError> {
        self.calls.lock().expect("lock").push(RetrievedCall {
            context: context.clone(),
            query: query.to_string(),
            token_budget,
            sender_class_code: sender_class_code.to_string(),
        });
        if let Some(error) = self.error.lock().expect("lock").take() {
            return Err(error);
        }
        Ok(self.result.clone())
    }
}

// =========================================================================
// StubOrchestratorLookup — test double for `OrchestratorLookup` (v3 H.13).
// Captures every argument `TierZeroExecutionStage::process` passes to
// `run_tier_zero` (AGENTS.md: mocks must capture every arg) and returns a
// scripted `Some(TierZeroReply)` or `None` so Tier-0 / degrade paths can be
// exercised without the full composition + engine stack.
// =========================================================================

#[derive(Clone)]
pub(super) struct TierZeroCall {
    pub(super) context: LoopRunContext,
    pub(super) recipe_hint: serde_json::Value,
    pub(super) recipe_rust_context: serde_json::Value,
}

pub(super) struct StubOrchestratorLookup {
    calls: Arc<Mutex<Vec<TierZeroCall>>>,
    reply: Option<brassclaw_turns::run_profile::TierZeroReply>,
}

impl StubOrchestratorLookup {
    /// Return `Some(TierZeroReply { text, matched_component_ids })` from
    /// `run_tier_zero`.
    pub(super) fn returning(text: impl Into<String>, matched: Vec<String>) -> Self {
        Self {
            calls: Arc::new(Mutex::new(Vec::new())),
            reply: Some(brassclaw_turns::run_profile::TierZeroReply {
                text: text.into(),
                matched_component_ids: matched,
            }),
        }
    }

    /// Return `None` from `run_tier_zero` (bridge degrade path).
    pub(super) fn returning_none() -> Self {
        Self {
            calls: Arc::new(Mutex::new(Vec::new())),
            reply: None,
        }
    }

    /// Shared handle to the captured calls — clone BEFORE wiring behind `Arc`.
    pub(super) fn calls(&self) -> Arc<Mutex<Vec<TierZeroCall>>> {
        Arc::clone(&self.calls)
    }
}

#[async_trait]
impl OrchestratorLookup for StubOrchestratorLookup {
    async fn run_step_zero(
        &self,
        _context: &LoopRunContext,
        _recipe_hint: Option<&serde_json::Value>,
    ) -> Option<brassclaw_turns::run_profile::PriorKnowledgeBundle> {
        None
    }

    async fn run_tier_zero(
        &self,
        context: &LoopRunContext,
        recipe_hint: &serde_json::Value,
        recipe_rust_context: &serde_json::Value,
    ) -> Option<brassclaw_turns::run_profile::TierZeroReply> {
        self.calls.lock().expect("lock").push(TierZeroCall {
            context: context.clone(),
            recipe_hint: recipe_hint.clone(),
            recipe_rust_context: recipe_rust_context.clone(),
        });
        self.reply.clone()
    }
}
