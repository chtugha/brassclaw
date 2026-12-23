//! Caller-level contract tests for the WebChat v2 axum handlers.
//!
//! Per `.claude/rules/testing.md` "Test Through the Caller", these tests
//! drive a real axum [`Router`] (built from [`webui_v2_router`]) against a
//! stub [`RebornServicesApi`] so the regression target is the wire
//! contract — body shape, path/query plumbing, error mapping — not just
//! the facade method bodies that are already covered in
//! `brassclaw_product_workflow`.

// HTTP 101 Switching Protocols — the expected status for a successful
// WebSocket upgrade handshake.
const HTTP_SWITCHING_PROTOCOLS: u16 = 101;

// Reduction-rule max_chars values used in truncation rule test fixtures.
const REDUCTION_RULE_NOISE_MAX_CHARS: u32 = 80;
const REDUCTION_RULE_CONTENT_MAX_CHARS: u32 = 150;

// Token budget fixture values for the provider token settings round-trip test.
const TOKEN_SETTINGS_CONVERSATION_HISTORY: u64 = 6000;
const TOKEN_SETTINGS_MAX_OUTPUT: u64 = 2048;

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::header;
use axum::http::{Method, Request, StatusCode};
use brassclaw_host_api::{
    AgentId, CapabilityId, ExtensionId, InvocationId, ProjectId, RuntimeKind, TenantId, ThreadId,
    UserId,
};
use brassclaw_product_adapters::{
    AdapterInstallationId, CapabilityActivityStatusView, CapabilityActivityView,
    ExternalConversationRef, FinalReplyView, ProductAdapterId, ProductOutboundEnvelope,
    ProductOutboundPayload, ProductOutboundTarget, ProductProjectionItem, ProductProjectionState,
    ProgressKind, ProgressUpdateView, ProjectionCursor,
};
use brassclaw_product_workflow::{
    AuthorReductionRuleRequest, AuthorReductionRuleResponse, InterceptorConfigSnapshot,
    LifecyclePackageRef, LifecyclePhase, LlmActiveSelection, LlmConfigSnapshot, LlmModelsResult,
    LlmProbeRequest, LlmProbeResult, LlmProviderView, MontyVmRestartRequest,
    MontyVmRestartResponse, MontyVmSettings, MontyVmSettingsResponse, MontyVmState,
    MontyVmStatusResponse, RebornAutomationInfo, RebornAutomationRunHistoryResponse,
    RebornAutomationSource, RebornAutomationState, RebornCancelRunResponse,
    RebornChannelConnectAction, RebornChannelConnectStrategy, RebornConnectableChannelInfo,
    RebornConnectableChannelListResponse, RebornCreateAutomationResponse,
    RebornCreateThreadResponse, RebornDeleteAutomationResponse, RebornDeleteThreadRequest,
    RebornDeleteThreadResponse, RebornExtensionActionResponse, RebornExtensionListResponse,
    RebornExtensionRegistryResponse, RebornFireAutomationNowResponse, RebornGetAutomationResponse,
    RebornGetRunStateRequest, RebornGetRunStateResponse, RebornListAutomationsResponse,
    RebornListThreadsResponse, RebornOutboundDeliveryTargetListResponse,
    RebornOutboundPreferencesResponse, RebornResolveGateResponse, RebornResumeGateResponse,
    RebornServicesApi, RebornServicesError, RebornServicesErrorCode, RebornServicesErrorKind,
    RebornSetOutboundPreferencesRequest, RebornSetupExtensionResponse, RebornStreamEventsRequest,
    RebornStreamEventsResponse, RebornSubmitTurnResponse, RebornTimelineRequest,
    RebornTimelineResponse, RebornUpdateAutomationResponse, RecordOutcomeRequest,
    RecordOutcomeResponse, ReductionRuleConfigView, ReductionRulesRequest, ReductionRulesResponse,
    RuleType, SetActiveLlmRequest, SettingsComponentDetail, SettingsListResponse,
    TokenSettingsResponse, ToolSkillDetail, UpdateChatPreferenceRequest,
    UpdateChatPreferenceResponse, UpdateInterceptorConfigRequest, UpdateMontyVmSettingsRequest,
    UpdateTokenSettingsRequest, UpdateValidationStatusRequest, UpdateValidationStatusResponse,
    UpsertLlmProviderRequest, ValidationQueueCountResponse, ValidationQueueFilter,
    ValidationQueueItem, ValidationQueueListResponse, WebUiAuthenticatedCaller,
    WebUiCancelRunRequest, WebUiCreateAutomationRequest, WebUiCreateThreadRequest,
    WebUiListAutomationsRequest, WebUiListThreadsRequest, WebUiResolveGateRequest,
    WebUiSendMessageRequest, WebUiSetAutomationStateRequest, WebUiSetupExtensionRequest,
    WebUiUpdateAutomationRequest,
};
use brassclaw_product_workflow::{
    NearAiWalletLoginRequest, NearAiWalletLoginResult, NearAiWalletLoginStart,
    NearAiWalletLoginStartRequest, ProviderMutationReceipt,
};
use brassclaw_threads::SessionThreadRecord;
use brassclaw_turns::{
    EventCursor, ReplyTargetBindingRef, RunProfileId, RunProfileVersion, TurnRunId, TurnStatus,
};
use brassclaw_webui_v2::{WebUiV2State, webui_v2_router};
use http_body_util::BodyExt;
use serde_json::Value;
use tokio::sync::Notify;
use tower::ServiceExt;

fn caller() -> WebUiAuthenticatedCaller {
    WebUiAuthenticatedCaller::new(
        TenantId::new("tenant-alpha").expect("tenant"),
        UserId::new("user-alpha").expect("user"),
        Some(AgentId::new("agent-alpha").expect("agent")),
        Some(ProjectId::new("project-alpha").expect("project")),
    )
}

fn router_with(services: Arc<dyn RebornServicesApi>) -> Router {
    webui_v2_router(WebUiV2State::new(services))
        // Production composition runs the bearer-token middleware that
        // constructs this `Extension`; tests bypass auth and inject the
        // caller directly so the regression target is the handler itself.
        .layer(axum::Extension(caller()))
}

fn service_unavailable_error(retryable: bool) -> RebornServicesError {
    RebornServicesError {
        code: RebornServicesErrorCode::Unavailable,
        kind: RebornServicesErrorKind::ServiceUnavailable,
        status_code: 503,
        retryable,
        field: None,
        validation_code: None,
    }
}

#[derive(Default)]
struct StubServices {
    component_human_decisions: Mutex<Vec<(WebUiAuthenticatedCaller, String, Value)>>,
    pair_acceptance_calls: Mutex<Vec<(WebUiAuthenticatedCaller, String, serde_json::Value)>>,

    setup_job_calls: Mutex<Vec<(WebUiAuthenticatedCaller, String, u64, String)>>,
    create_thread_calls: Mutex<Vec<WebUiCreateThreadRequest>>,
    delete_thread_calls: Mutex<Vec<RebornDeleteThreadRequest>>,
    submit_turn_calls: Mutex<Vec<WebUiSendMessageRequest>>,
    get_timeline_calls: Mutex<Vec<RebornTimelineRequest>>,
    stream_events_calls: Mutex<Vec<RebornStreamEventsRequest>>,
    cancel_run_calls: Mutex<Vec<WebUiCancelRunRequest>>,
    resolve_gate_calls: Mutex<Vec<WebUiResolveGateRequest>>,
    list_automations_calls: Mutex<Vec<WebUiListAutomationsRequest>>,
    next_list_automations_error: Mutex<Option<RebornServicesError>>,
    list_connectable_channels_calls: Mutex<usize>,
    next_list_connectable_channels_error: Mutex<Option<RebornServicesError>>,
    list_extensions_calls: Mutex<usize>,
    list_extension_registry_calls: Mutex<usize>,
    install_extension_calls: Mutex<Vec<String>>,
    activate_extension_calls: Mutex<Vec<String>>,
    remove_extension_calls: Mutex<Vec<String>>,
    get_llm_config_calls: Mutex<usize>,
    start_codex_calls: Mutex<Vec<SetActiveLlmRequest>>,
    codex_status_calls: Mutex<Vec<uuid::Uuid>>,
    upsert_llm_provider_calls: Mutex<Vec<String>>,
    delete_llm_provider_calls: Mutex<Vec<String>>,
    set_active_llm_calls: Mutex<Vec<ActiveLlmSelectionCall>>,
    start_wallet_calls: Mutex<Vec<WalletStartCall>>,
    complete_wallet_calls: Mutex<Vec<WalletCompleteCall>>,
    test_llm_connection_calls: Mutex<Vec<String>>,
    list_llm_models_calls: Mutex<Vec<String>>,
    next_create_thread_error: Mutex<Option<RebornServicesError>>,
    /// Per-call queued responses for `stream_events`. When non-empty, the
    /// front entry is popped and returned on each call so SSE tests can
    /// drive the handler through specific projection envelopes, error
    /// branches, or empty drains in a deterministic order.
    next_stream_events: Mutex<VecDeque<Result<RebornStreamEventsResponse, RebornServicesError>>>,
    stream_events_notify: Arc<Notify>,
    list_reduction_rules_calls: Mutex<Vec<(WebUiAuthenticatedCaller, String)>>,
    replace_reduction_rules_calls: Mutex<Vec<ReductionRulesRequest>>,
    author_reduction_rule_calls: Mutex<Vec<AuthorReductionRuleRequest>>,
    next_reduction_rules_response:
        Mutex<Option<Result<ReductionRulesResponse, RebornServicesError>>>,
    next_author_reduction_rule_response:
        Mutex<Option<Result<AuthorReductionRuleResponse, RebornServicesError>>>,
    get_token_settings_calls: Mutex<Vec<(WebUiAuthenticatedCaller, String)>>,
    update_token_settings_calls: Mutex<Vec<(String, UpdateTokenSettingsRequest)>>,
    next_token_settings_response: Mutex<Option<Result<TokenSettingsResponse, RebornServicesError>>>,
    get_settings_component_calls: Mutex<Vec<(String, String)>>,
    /// `(class_code, component_id, new_status, feedback)` for every
    /// generalized validation-status transition (Q2 validate / reject).
    update_component_validation_calls: Mutex<Vec<ComponentValidationCall>>,
}

type ActiveLlmSelectionCall = (
    String,
    Option<String>,
    Option<brassclaw_product_workflow::ProviderRole>,
);
type WalletStartCall = (WebUiAuthenticatedCaller, Option<String>);
type WalletCompleteCall = (WebUiAuthenticatedCaller, NearAiWalletLoginRequest);
type ComponentValidationCall = (u16, String, String, Option<String>);

impl StubServices {
    fn fail_create_thread(&self, error: RebornServicesError) {
        *self.next_create_thread_error.lock().expect("lock") = Some(error);
    }

    fn fail_list_automations(&self, error: RebornServicesError) {
        *self.next_list_automations_error.lock().expect("lock") = Some(error);
    }

    fn fail_list_connectable_channels(&self, error: RebornServicesError) {
        *self
            .next_list_connectable_channels_error
            .lock()
            .expect("lock") = Some(error);
    }

    /// Queue one response for the next `stream_events` call. Tests use this
    /// to drive the SSE handler through programmable projection envelopes
    /// or error branches. Falls back to an empty `Ok` drain when the queue
    /// is empty.
    fn enqueue_stream_events(
        &self,
        response: Result<RebornStreamEventsResponse, RebornServicesError>,
    ) {
        self.next_stream_events
            .lock()
            .expect("lock")
            .push_back(response);
    }

    /// Triggered the first time `stream_events` is invoked. Lets the SSE
    /// test wait on the actual facade call rather than guessing at a
    /// timeout — axum's SSE body is lazy, so the handler does not run
    /// until the client polls the body.
    fn stream_events_signal(&self) -> Arc<Notify> {
        self.stream_events_notify.clone()
    }
}

#[async_trait]
impl RebornServicesApi for StubServices {
    async fn decide_component_review(
        &self,
        caller: WebUiAuthenticatedCaller,
        submission_id: &str,
        request: brassclaw_product_workflow::ComponentReviewDecisionRequest,
        _preparation: Option<brassclaw_host_api::task_preparation::RetainedPreparation>,
    ) -> Result<brassclaw_product_workflow::ComponentReviewDecisionReceipt, RebornServicesError>
    {
        self.component_human_decisions.lock().unwrap().push((
            caller,
            submission_id.into(),
            serde_json::to_value(&request).unwrap(),
        ));
        // Wire forwarding only. Actual Q1/human/approval is the Composition
        // native acceptance; this stub deliberately issues no approval ID.
        Ok(brassclaw_product_workflow::ComponentReviewDecisionReceipt {
            decision_id: request.decision_id,
            submission_id: submission_id.into(),
            decision: request.decision,
            review_checksum: request.review_checksum,
            approval_id: None,
            catalogue_activated: false,
        })
    }
    async fn get_prefix_pair_acceptance(
        &self,
        caller: WebUiAuthenticatedCaller,
        pair: brassclaw_product_workflow::PrefixPairAcceptanceReference,
    ) -> Result<Option<brassclaw_product_workflow::PrefixPairAcceptanceReceipt>, RebornServicesError>
    {
        self.pair_acceptance_calls.lock().unwrap().push((
            caller,
            "get".into(),
            serde_json::to_value(&pair).unwrap(),
        ));
        if pair.specification == "0".repeat(64) {
            return Err(service_unavailable_error(false));
        }
        Ok(None)
    }
    async fn reconcile_prefix_pair_acceptance(
        &self,
        caller: WebUiAuthenticatedCaller,
        decision: brassclaw_product_workflow::PrefixPairAcceptanceDecision,
    ) -> Result<Option<brassclaw_product_workflow::PrefixPairAcceptanceReceipt>, RebornServicesError>
    {
        self.pair_acceptance_calls.lock().unwrap().push((
            caller.clone(),
            "reconcile".into(),
            serde_json::to_value(&decision).unwrap(),
        ));
        Ok(Some(
            brassclaw_product_workflow::PrefixPairAcceptanceReceipt {
                pair_acceptance: uuid::Uuid::from_u128(1),
                evidence_checksum: "e".repeat(64),
                selection: decision.selection,
                review: brassclaw_product_workflow::PrefixAcceptanceView {
                    review_checksum: decision.review_checksum,
                    review: serde_json::json!({"fixture":"original native review, no independent design seal"}),
                },
                actor: caller.user_id.to_string(),
                semantic_review: decision.semantic_review,
                evidence:
                    brassclaw_product_workflow::PrefixPairAcceptanceEvidence::LegacyNativeReview,
            },
        ))
    }
    async fn prepare_prefix_pair_acceptance(
        &self,
        caller: WebUiAuthenticatedCaller,
        selection: brassclaw_product_workflow::PrefixPairAcceptanceSelection,
    ) -> Result<brassclaw_product_workflow::PrefixPairAcceptanceView, RebornServicesError> {
        self.pair_acceptance_calls.lock().unwrap().push((
            caller,
            "review".into(),
            serde_json::to_value(&selection).unwrap(),
        ));
        Ok(brassclaw_product_workflow::PrefixPairAcceptanceView {
            selection,
            review: brassclaw_product_workflow::PrefixAcceptanceView {
                review_checksum: "c".repeat(64),
                review: serde_json::json!({"fixture":"native review"}),
            },
            release_blocked_reason: "prefix.qualifiedDesignWorkflowRequired".into(),
        })
    }
    async fn approve_prefix_pair_acceptance(
        &self,
        caller: WebUiAuthenticatedCaller,
        decision: brassclaw_product_workflow::PrefixPairAcceptanceDecision,
    ) -> Result<brassclaw_product_workflow::PrefixPairAcceptanceReceipt, RebornServicesError> {
        self.pair_acceptance_calls.lock().unwrap().push((
            caller.clone(),
            "approve_pair".into(),
            serde_json::to_value(&decision).unwrap(),
        ));
        Ok(brassclaw_product_workflow::PrefixPairAcceptanceReceipt {
            pair_acceptance: uuid::Uuid::from_u128(2),
            evidence_checksum: "f".repeat(64),
            selection: decision.selection,
            review: brassclaw_product_workflow::PrefixAcceptanceView {
                review_checksum: decision.review_checksum,
                review: serde_json::json!({"fixture":"pair-only native review, no generation qualification"}),
            },
            actor: caller.user_id.to_string(),
            semantic_review: decision.semantic_review,
            evidence: brassclaw_product_workflow::PrefixPairAcceptanceEvidence::LegacyNativeReview,
        })
    }

    async fn create_thread(
        &self,
        _caller: WebUiAuthenticatedCaller,
        request: WebUiCreateThreadRequest,
    ) -> Result<RebornCreateThreadResponse, RebornServicesError> {
        self.create_thread_calls
            .lock()
            .expect("lock")
            .push(request.clone());
        if let Some(error) = self.next_create_thread_error.lock().expect("lock").take() {
            return Err(error);
        }
        Ok(RebornCreateThreadResponse {
            thread: SessionThreadRecord {
                thread_id: brassclaw_host_api::ThreadId::new("thread:fake").expect("thread id"),
                scope: brassclaw_threads::ThreadScope {
                    tenant_id: TenantId::new("tenant-alpha").expect("tenant"),
                    agent_id: AgentId::new("agent-alpha").expect("agent"),
                    project_id: Some(ProjectId::new("project-alpha").expect("project")),
                    owner_user_id: Some(UserId::new("user-alpha").expect("user")),
                },
                created_by_actor_id: "user-alpha".to_string(),
                title: None,
                metadata_json: request
                    .client_action_id
                    .as_ref()
                    .map(|id| format!("{{\"client_action_id\":\"{id}\"}}")),
                goal: None,
            },
        })
    }

    async fn submit_turn(
        &self,
        _caller: WebUiAuthenticatedCaller,
        request: WebUiSendMessageRequest,
    ) -> Result<RebornSubmitTurnResponse, RebornServicesError> {
        self.submit_turn_calls
            .lock()
            .expect("lock")
            .push(request.clone());
        Ok(RebornSubmitTurnResponse::Submitted {
            thread_id: brassclaw_host_api::ThreadId::new(
                request.thread_id.clone().unwrap_or_default(),
            )
            .expect("thread id"),
            accepted_message_ref: brassclaw_turns::AcceptedMessageRef::new("msg:fake")
                .expect("ref"),
            turn_id: "turn:fake".to_string(),
            run_id: TurnRunId::new(),
            status: TurnStatus::Queued,
            resolved_run_profile_id: RunProfileId::default_profile().as_str().to_string(),
            resolved_run_profile_version: RunProfileVersion::new(1).as_u64(),
            event_cursor: EventCursor(1),
        })
    }

    async fn delete_thread(
        &self,
        _caller: WebUiAuthenticatedCaller,
        request: RebornDeleteThreadRequest,
    ) -> Result<RebornDeleteThreadResponse, RebornServicesError> {
        self.delete_thread_calls
            .lock()
            .expect("lock")
            .push(request.clone());
        Ok(RebornDeleteThreadResponse {
            thread_id: ThreadId::new(request.thread_id).expect("thread id"),
            deleted: true,
        })
    }

    async fn get_timeline(
        &self,
        _caller: WebUiAuthenticatedCaller,
        request: RebornTimelineRequest,
    ) -> Result<RebornTimelineResponse, RebornServicesError> {
        self.get_timeline_calls
            .lock()
            .expect("lock")
            .push(request.clone());
        Ok(RebornTimelineResponse {
            thread: SessionThreadRecord {
                thread_id: brassclaw_host_api::ThreadId::new(request.thread_id.clone())
                    .expect("thread id"),
                scope: brassclaw_threads::ThreadScope {
                    tenant_id: TenantId::new("tenant-alpha").expect("tenant"),
                    agent_id: AgentId::new("agent-alpha").expect("agent"),
                    project_id: Some(ProjectId::new("project-alpha").expect("project")),
                    owner_user_id: Some(UserId::new("user-alpha").expect("user")),
                },
                created_by_actor_id: "user-alpha".to_string(),
                title: None,
                metadata_json: None,
                goal: None,
            },
            messages: Vec::new(),
            summary_artifacts: Vec::new(),
            next_cursor: None,
        })
    }

    async fn stream_events(
        &self,
        _caller: WebUiAuthenticatedCaller,
        request: RebornStreamEventsRequest,
    ) -> Result<RebornStreamEventsResponse, RebornServicesError> {
        self.stream_events_calls
            .lock()
            .expect("lock")
            .push(request.clone());
        self.stream_events_notify.notify_waiters();
        if let Some(response) = self.next_stream_events.lock().expect("lock").pop_front() {
            return response;
        }
        // Empty drain; SSE handler will keep-alive until the test drops it.
        Ok(RebornStreamEventsResponse { events: Vec::new() })
    }

    async fn get_run_state(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _request: RebornGetRunStateRequest,
    ) -> Result<RebornGetRunStateResponse, RebornServicesError> {
        // Not exercised by any current handler test — `get_run_state` is on
        // the facade trait but not wired to a WebChat v2 HTTP route. Fail
        // loud rather than fabricate a response so a future caller-level
        // test that forgets to program this path can't quietly pass.
        Err(RebornServicesError {
            code: RebornServicesErrorCode::Internal,
            kind: RebornServicesErrorKind::Internal,
            status_code: 500,
            retryable: false,
            field: None,
            validation_code: None,
        })
    }

    async fn cancel_run(
        &self,
        _caller: WebUiAuthenticatedCaller,
        request: WebUiCancelRunRequest,
    ) -> Result<RebornCancelRunResponse, RebornServicesError> {
        self.cancel_run_calls
            .lock()
            .expect("lock")
            .push(request.clone());
        Ok(RebornCancelRunResponse {
            run_id: TurnRunId::new(),
            status: TurnStatus::Cancelled,
            event_cursor: EventCursor(2),
            already_terminal: false,
        })
    }

    async fn resolve_gate(
        &self,
        _caller: WebUiAuthenticatedCaller,
        request: WebUiResolveGateRequest,
    ) -> Result<RebornResolveGateResponse, RebornServicesError> {
        self.resolve_gate_calls
            .lock()
            .expect("lock")
            .push(request.clone());
        Ok(RebornResolveGateResponse::Resumed(
            RebornResumeGateResponse {
                run_id: TurnRunId::new(),
                status: TurnStatus::Queued,
                event_cursor: EventCursor(3),
            },
        ))
    }

    async fn list_threads(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _request: WebUiListThreadsRequest,
    ) -> Result<RebornListThreadsResponse, RebornServicesError> {
        Ok(RebornListThreadsResponse {
            threads: Vec::new(),
            next_cursor: None,
        })
    }

    async fn list_automations(
        &self,
        _caller: WebUiAuthenticatedCaller,
        request: WebUiListAutomationsRequest,
    ) -> Result<RebornListAutomationsResponse, RebornServicesError> {
        self.list_automations_calls
            .lock()
            .expect("lock")
            .push(request);
        if let Some(error) = self
            .next_list_automations_error
            .lock()
            .expect("lock")
            .take()
        {
            return Err(error);
        }
        Ok(RebornListAutomationsResponse {
            automations: vec![automation_info(
                "automation-listed",
                "Daily status",
                "0 9 * * *",
            )],
        })
    }

    async fn list_extensions(
        &self,
        _caller: WebUiAuthenticatedCaller,
    ) -> Result<RebornExtensionListResponse, RebornServicesError> {
        *self.list_extensions_calls.lock().expect("lock") += 1;
        Ok(RebornExtensionListResponse {
            extensions: Vec::new(),
        })
    }

    async fn list_connectable_channels(
        &self,
        _caller: WebUiAuthenticatedCaller,
    ) -> Result<RebornConnectableChannelListResponse, RebornServicesError> {
        *self.list_connectable_channels_calls.lock().expect("lock") += 1;
        if let Some(error) = self
            .next_list_connectable_channels_error
            .lock()
            .expect("lock")
            .take()
        {
            return Err(error);
        }
        Ok(RebornConnectableChannelListResponse {
            channels: vec![RebornConnectableChannelInfo {
                channel: "slack".to_string(),
                display_name: "Slack".to_string(),
                strategy: RebornChannelConnectStrategy::InboundProofCode,
                action: RebornChannelConnectAction {
                    title: "Slack account connection".to_string(),
                    instructions: "Message the Slack app, then enter the code here.".to_string(),
                    input_placeholder: "Enter Slack pairing code...".to_string(),
                    submit_label: "Connect".to_string(),
                    success_message: "Slack account connected.".to_string(),
                    error_message: "Invalid or expired Slack pairing code.".to_string(),
                },
                command_aliases: vec!["slack".to_string()],
            }],
        })
    }

    async fn get_outbound_preferences(
        &self,
        _caller: WebUiAuthenticatedCaller,
    ) -> Result<RebornOutboundPreferencesResponse, RebornServicesError> {
        Ok(RebornOutboundPreferencesResponse::default())
    }

    async fn set_outbound_preferences(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _request: RebornSetOutboundPreferencesRequest,
    ) -> Result<RebornOutboundPreferencesResponse, RebornServicesError> {
        Err(service_unavailable_error(false))
    }

    async fn list_outbound_delivery_targets(
        &self,
        _caller: WebUiAuthenticatedCaller,
    ) -> Result<RebornOutboundDeliveryTargetListResponse, RebornServicesError> {
        Err(service_unavailable_error(false))
    }

    async fn list_extension_registry(
        &self,
        _caller: WebUiAuthenticatedCaller,
    ) -> Result<RebornExtensionRegistryResponse, RebornServicesError> {
        *self.list_extension_registry_calls.lock().expect("lock") += 1;
        Ok(RebornExtensionRegistryResponse {
            entries: Vec::new(),
        })
    }

    async fn install_extension(
        &self,
        _caller: WebUiAuthenticatedCaller,
        package_ref: LifecyclePackageRef,
    ) -> Result<RebornExtensionActionResponse, RebornServicesError> {
        self.install_extension_calls
            .lock()
            .expect("lock")
            .push(package_ref.id.as_str().to_string());
        Ok(extension_action_response("installed"))
    }

    async fn activate_extension(
        &self,
        _caller: WebUiAuthenticatedCaller,
        package_ref: LifecyclePackageRef,
    ) -> Result<RebornExtensionActionResponse, RebornServicesError> {
        self.activate_extension_calls
            .lock()
            .expect("lock")
            .push(package_ref.id.as_str().to_string());
        Ok(extension_action_response("activated"))
    }

    async fn remove_extension(
        &self,
        _caller: WebUiAuthenticatedCaller,
        package_ref: LifecyclePackageRef,
    ) -> Result<RebornExtensionActionResponse, RebornServicesError> {
        self.remove_extension_calls
            .lock()
            .expect("lock")
            .push(package_ref.id.as_str().to_string());
        Ok(extension_action_response("removed"))
    }

    async fn setup_extension(
        &self,
        _caller: WebUiAuthenticatedCaller,
        package_ref: LifecyclePackageRef,
        _request: WebUiSetupExtensionRequest,
    ) -> Result<RebornSetupExtensionResponse, RebornServicesError> {
        Ok(RebornSetupExtensionResponse {
            package_ref,
            phase: LifecyclePhase::UnsupportedOrLegacy,
            blockers: Vec::new(),
            payload: None,
            secrets: Vec::new(),
            fields: Vec::new(),
            onboarding: None,
        })
    }

    async fn start_nearai_wallet_login(
        &self,
        caller: WebUiAuthenticatedCaller,
        request: NearAiWalletLoginStartRequest,
    ) -> Result<NearAiWalletLoginStart, RebornServicesError> {
        self.start_wallet_calls
            .lock()
            .unwrap()
            .push((caller, request.callback_url.clone()));
        Ok(NearAiWalletLoginStart {
            mutation_id: uuid::Uuid::from_u128(1),
            message: "Sign in to NEAR AI Cloud".into(),
            recipient: "cloud.near.ai".into(),
            nonce: vec![7; 32],
            callback_url: request.callback_url,
        })
    }
    async fn complete_nearai_wallet_login(
        &self,
        caller: WebUiAuthenticatedCaller,
        request: NearAiWalletLoginRequest,
    ) -> Result<NearAiWalletLoginResult, RebornServicesError> {
        let id = request.mutation_id;
        self.complete_wallet_calls
            .lock()
            .unwrap()
            .push((caller, request));
        Ok(NearAiWalletLoginResult {
            active: true,
            mutation_receipt: ProviderMutationReceipt {
                bootstrap_job_id: None,
                bootstrap_target: None,
                mutation_id: id,
                operation: "upsert".into(),
                selected_role: None,
                provider_id: Some("nearai".into()),
                provider_revision: Some(7),
                role_selections: Default::default(),
            },
        })
    }

    async fn start_codex_login(
        &self,
        _caller: WebUiAuthenticatedCaller,
        request: SetActiveLlmRequest,
    ) -> Result<brassclaw_product_workflow::CodexLoginStart, RebornServicesError> {
        let mutation_id = request.mutation_id;
        self.start_codex_calls.lock().unwrap().push(request);
        Ok(brassclaw_product_workflow::CodexLoginStart {
            mutation_id,
            expires_at: "2026-10-31T12:00:00Z".parse().unwrap(),
            poll_interval_millis: 713,
            user_code: Some("CONTROLLED_CODE".into()),
            verification_uri: Some("https://issuer.example/device".into()),
        })
    }
    async fn codex_login_status(
        &self,
        _caller: WebUiAuthenticatedCaller,
        id: uuid::Uuid,
    ) -> Result<brassclaw_product_workflow::CodexLoginStatus, RebornServicesError> {
        self.codex_status_calls.lock().unwrap().push(id);
        Ok(serde_json::from_value(serde_json::json!({
            "mutation_id":id,
            "status":"completed",
            "disposition":"published",
            "expires_at":"2026-10-31T12:00:00Z",
            "error":null,
            "poll_interval_millis":713,
            "mutation_receipt":{
                "mutation_id":id,"operation":"upsert","provider_id":"clicked-codex",
                "provider_revision":7,
                "role_selections":{"llm.sempai.provider_id":"clicked-codex","llm.sempai.model":"clicked-model"},
                "bootstrap_job_id":"00000000-0000-4000-8000-000000000009",
                "bootstrap_target":{"target_kind":"model_setup","specification":"a".repeat(64),"setup_revision":0}
            }
        })).unwrap())
    }

    async fn get_llm_config(
        &self,
        _caller: WebUiAuthenticatedCaller,
    ) -> Result<LlmConfigSnapshot, RebornServicesError> {
        *self.get_llm_config_calls.lock().expect("lock") += 1;
        Ok(llm_snapshot("openai"))
    }

    async fn upsert_llm_provider(
        &self,
        _caller: WebUiAuthenticatedCaller,
        request: UpsertLlmProviderRequest,
    ) -> Result<LlmConfigSnapshot, RebornServicesError> {
        self.upsert_llm_provider_calls
            .lock()
            .expect("lock")
            .push(request.id.clone());
        Ok(llm_snapshot(&request.id))
    }

    async fn delete_llm_provider(
        &self,
        _caller: WebUiAuthenticatedCaller,
        provider_id: String,
        expected_revision: u64,
        _mutation_id: uuid::Uuid,
    ) -> Result<LlmConfigSnapshot, RebornServicesError> {
        assert_eq!(expected_revision, 1);
        self.delete_llm_provider_calls
            .lock()
            .expect("lock")
            .push(provider_id);
        Ok(llm_snapshot("openai"))
    }

    async fn set_active_llm(
        &self,
        _caller: WebUiAuthenticatedCaller,
        request: SetActiveLlmRequest,
    ) -> Result<LlmConfigSnapshot, RebornServicesError> {
        self.set_active_llm_calls.lock().expect("lock").push((
            request.provider_id.clone(),
            request.model.clone(),
            request.role,
        ));
        Ok(llm_snapshot(&request.provider_id))
    }

    async fn test_llm_connection(
        &self,
        _caller: WebUiAuthenticatedCaller,
        request: LlmProbeRequest,
    ) -> Result<LlmProbeResult, RebornServicesError> {
        self.test_llm_connection_calls
            .lock()
            .expect("lock")
            .push(request.provider_id);
        Ok(LlmProbeResult {
            ok: true,
            message: "ok".to_string(),
        })
    }

    async fn list_llm_models(
        &self,
        _caller: WebUiAuthenticatedCaller,
        request: LlmProbeRequest,
    ) -> Result<LlmModelsResult, RebornServicesError> {
        self.list_llm_models_calls
            .lock()
            .expect("lock")
            .push(request.provider_id);
        Ok(LlmModelsResult {
            ok: true,
            models: vec!["model-a".to_string()],
            message: String::new(),
        })
    }

    async fn list_capabilities(
        &self,
        _caller: WebUiAuthenticatedCaller,
    ) -> Result<brassclaw_product_workflow::RebornListCapabilitiesResponse, RebornServicesError>
    {
        use brassclaw_product_workflow::{RebornCapabilityInfo, RebornListCapabilitiesResponse};
        Ok(RebornListCapabilitiesResponse {
            capabilities: vec![
                RebornCapabilityInfo {
                    id: "web_search".to_string(),
                    description: "Search the web".to_string(),
                    provider: "builtin".to_string(),
                    effects: vec!["network".to_string()],
                    permission_mode: "allowed".to_string(),
                    default_permission: "allowed".to_string(),
                },
                RebornCapabilityInfo {
                    id: "file_read".to_string(),
                    description: "Read files".to_string(),
                    provider: "builtin".to_string(),
                    effects: vec!["filesystem".to_string()],
                    permission_mode: "prompt".to_string(),
                    default_permission: "prompt".to_string(),
                },
            ],
        })
    }

    async fn update_capability_permission(
        &self,
        _caller: WebUiAuthenticatedCaller,
        request: brassclaw_product_workflow::RebornUpdateCapabilityPermissionRequest,
    ) -> Result<
        brassclaw_product_workflow::RebornUpdateCapabilityPermissionResponse,
        RebornServicesError,
    > {
        use brassclaw_product_workflow::RebornUpdateCapabilityPermissionResponse;
        Ok(RebornUpdateCapabilityPermissionResponse {
            capability_id: request.capability_id,
            permission_mode: request.permission_mode,
            updated: true,
        })
    }

    async fn list_reduction_rules(
        &self,
        caller: WebUiAuthenticatedCaller,
        project_id: &str,
    ) -> Result<ReductionRulesResponse, RebornServicesError> {
        self.list_reduction_rules_calls
            .lock()
            .expect("lock")
            .push((caller, project_id.to_string()));
        if let Some(queued) = self
            .next_reduction_rules_response
            .lock()
            .expect("lock")
            .take()
        {
            return queued;
        }
        Ok(ReductionRulesResponse {
            project_id: project_id.to_string(),
            rules: Vec::new(),
        })
    }

    async fn replace_reduction_rules(
        &self,
        _caller: WebUiAuthenticatedCaller,
        project_id: &str,
        request: ReductionRulesRequest,
    ) -> Result<ReductionRulesResponse, RebornServicesError> {
        self.replace_reduction_rules_calls
            .lock()
            .expect("lock")
            .push(request);
        if let Some(queued) = self
            .next_reduction_rules_response
            .lock()
            .expect("lock")
            .take()
        {
            return queued;
        }
        Ok(ReductionRulesResponse {
            project_id: project_id.to_string(),
            rules: Vec::new(),
        })
    }

    async fn author_reduction_rule(
        &self,
        _caller: WebUiAuthenticatedCaller,
        request: AuthorReductionRuleRequest,
    ) -> Result<AuthorReductionRuleResponse, RebornServicesError> {
        self.author_reduction_rule_calls
            .lock()
            .expect("lock")
            .push(request);
        if let Some(queued) = self
            .next_author_reduction_rule_response
            .lock()
            .expect("lock")
            .take()
        {
            return queued;
        }
        Ok(AuthorReductionRuleResponse {
            rule: brassclaw_product_workflow::ReductionRuleConfigView {
                id: "auto-truncate-0".to_string(),
                rule_type: brassclaw_product_workflow::RuleType::Truncate,
                params: serde_json::json!({"field": "content", "max_chars": 200}),
                priority: 100,
            },
            description: None,
        })
    }

    async fn get_provider_token_settings(
        &self,
        caller: WebUiAuthenticatedCaller,
        provider_id: &str,
    ) -> Result<TokenSettingsResponse, RebornServicesError> {
        self.get_token_settings_calls
            .lock()
            .expect("lock")
            .push((caller, provider_id.to_string()));
        if let Some(queued) = self
            .next_token_settings_response
            .lock()
            .expect("lock")
            .take()
        {
            return queued;
        }
        Ok(TokenSettingsResponse {
            profile: None,
            conversation_history: Some(8000),
            skills: None,
            identity: None,
            inline_control: None,
            memory: None,
            safety: None,
            capability_surface: None,
            total_input: None,
            max_output: Some(4096),
            cache_retention: None,
        })
    }

    async fn update_provider_token_settings(
        &self,
        _caller: WebUiAuthenticatedCaller,
        provider_id: &str,
        request: UpdateTokenSettingsRequest,
    ) -> Result<TokenSettingsResponse, RebornServicesError> {
        self.update_token_settings_calls
            .lock()
            .expect("lock")
            .push((provider_id.to_string(), request.clone()));
        if let Some(queued) = self
            .next_token_settings_response
            .lock()
            .expect("lock")
            .take()
        {
            return queued;
        }
        Ok(TokenSettingsResponse {
            profile: request.profile,
            conversation_history: request.conversation_history,
            skills: request.skills,
            identity: request.identity,
            inline_control: request.inline_control,
            memory: request.memory,
            safety: request.safety,
            capability_surface: request.capability_surface,
            total_input: request.total_input,
            max_output: request.max_output,
            cache_retention: request.cache_retention,
        })
    }

    // ── Phase 6: Settings UI stubs ────────────────────────────────────────

    async fn list_settings_skills(
        &self,
        _caller: WebUiAuthenticatedCaller,
    ) -> Result<SettingsListResponse, RebornServicesError> {
        Ok(SettingsListResponse { items: Vec::new() })
    }

    async fn list_settings_tools(
        &self,
        _caller: WebUiAuthenticatedCaller,
    ) -> Result<SettingsListResponse, RebornServicesError> {
        Ok(SettingsListResponse { items: Vec::new() })
    }

    async fn list_settings_extensions(
        &self,
        _caller: WebUiAuthenticatedCaller,
    ) -> Result<SettingsListResponse, RebornServicesError> {
        Ok(SettingsListResponse { items: Vec::new() })
    }

    async fn list_settings_actions(
        &self,
        _caller: WebUiAuthenticatedCaller,
    ) -> Result<SettingsListResponse, RebornServicesError> {
        Ok(SettingsListResponse { items: Vec::new() })
    }

    async fn list_settings_orchestrators(
        &self,
        _caller: WebUiAuthenticatedCaller,
    ) -> Result<SettingsListResponse, RebornServicesError> {
        Ok(SettingsListResponse { items: Vec::new() })
    }

    async fn list_settings_scaffolds(
        &self,
        _caller: WebUiAuthenticatedCaller,
    ) -> Result<SettingsListResponse, RebornServicesError> {
        Ok(SettingsListResponse { items: Vec::new() })
    }

    async fn get_monty_vm_settings(
        &self,
        _caller: WebUiAuthenticatedCaller,
    ) -> Result<MontyVmSettingsResponse, RebornServicesError> {
        Ok(MontyVmSettingsResponse {
            runtime: None,
            settings: MontyVmSettings {
                max_recipes_per_task: 8,
                memory_policy: Default::default(),
                execution_limits: Default::default(),
                revision: 0,
                max_duration_secs: 300,
                max_allocations: None,
                allocation_count_limit_supported: false,
                retired_max_allocations: None,
                max_memory_bytes: None,
                failure_rollback_threshold: 3,
                prior_knowledge_token_budget: 2000,
                q4_retention_days: 30,
                forensic_packet_retention_days: 90,
                active_orchestrator_id: None,
                token_budgets_enabled: false,
            },
        })
    }

    async fn update_monty_vm_settings(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _request: UpdateMontyVmSettingsRequest,
    ) -> Result<MontyVmSettingsResponse, RebornServicesError> {
        Ok(MontyVmSettingsResponse {
            runtime: None,
            settings: MontyVmSettings {
                max_recipes_per_task: 8,
                memory_policy: Default::default(),
                execution_limits: Default::default(),
                revision: 0,
                max_duration_secs: 300,
                max_allocations: None,
                allocation_count_limit_supported: false,
                retired_max_allocations: None,
                max_memory_bytes: None,
                failure_rollback_threshold: 3,
                prior_knowledge_token_budget: 2000,
                q4_retention_days: 30,
                forensic_packet_retention_days: 90,
                active_orchestrator_id: None,
                token_budgets_enabled: false,
            },
        })
    }

    async fn restart_monty_vm(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _request: MontyVmRestartRequest,
    ) -> Result<MontyVmRestartResponse, RebornServicesError> {
        Ok(MontyVmRestartResponse {
            state: MontyVmState::Restarting,
        })
    }

    async fn get_monty_vm_status(
        &self,
        _caller: WebUiAuthenticatedCaller,
    ) -> Result<MontyVmStatusResponse, RebornServicesError> {
        Ok(MontyVmStatusResponse {
            recipe_budget: None,
            memory_budget: None,
            state: MontyVmState::Running,
            orchestrator_version: None,
            settings_hash: None,
            restart_supported: true,
            task_budget: None,
            execution_limits: None,
        })
    }

    async fn update_chat_preference(
        &self,
        _caller: WebUiAuthenticatedCaller,
        key: String,
        request: UpdateChatPreferenceRequest,
    ) -> Result<UpdateChatPreferenceResponse, RebornServicesError> {
        Ok(UpdateChatPreferenceResponse {
            key,
            value: request.value,
        })
    }

    // ── Phase 5 / 5.5: validation queue + interceptor config stubs ────────────

    async fn get_tool_skill(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _project_id: &str,
        _skill_id: &str,
    ) -> Result<ToolSkillDetail, RebornServicesError> {
        Err(service_unavailable_error(false))
    }

    async fn list_validation_queue(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _project_id: &str,
        _filter: ValidationQueueFilter,
        _after: Option<&str>,
    ) -> Result<ValidationQueueListResponse, RebornServicesError> {
        Ok(ValidationQueueListResponse {
            page_size: 0,
            next_cursor: None,
            items: Vec::<ValidationQueueItem>::new(),
        })
    }

    async fn count_validation_queue(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _project_id: &str,
        _status: &str,
    ) -> Result<ValidationQueueCountResponse, RebornServicesError> {
        Ok(ValidationQueueCountResponse {
            count: 0,
            status: "pending".to_string(),
        })
    }

    async fn validate_recipe(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _project_id: &str,
        _recipe_id: &str,
        _request: UpdateValidationStatusRequest,
    ) -> Result<UpdateValidationStatusResponse, RebornServicesError> {
        Ok(UpdateValidationStatusResponse {
            id: "stub-id".to_string(),
            item_type: brassclaw_product_workflow::RecipeKind::Recipe,
            previous_status: "pending".to_string(),
            new_status: "validated".to_string(),
            review_attempts: 0,
        })
    }

    async fn reject_recipe(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _project_id: &str,
        _recipe_id: &str,
        _request: UpdateValidationStatusRequest,
    ) -> Result<UpdateValidationStatusResponse, RebornServicesError> {
        Ok(UpdateValidationStatusResponse {
            id: "stub-id".to_string(),
            item_type: brassclaw_product_workflow::RecipeKind::Recipe,
            previous_status: "pending".to_string(),
            new_status: "rejected".to_string(),
            review_attempts: 1,
        })
    }

    async fn record_recipe_outcome(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _project_id: &str,
        _request: RecordOutcomeRequest,
    ) -> Result<RecordOutcomeResponse, RebornServicesError> {
        Ok(RecordOutcomeResponse {
            id: "stub-id".to_string(),
            kind: brassclaw_product_workflow::OutcomeKind::Recipe,
            recorded: true,
        })
    }

    async fn get_interceptor_config(
        &self,
        _caller: WebUiAuthenticatedCaller,
    ) -> Result<InterceptorConfigSnapshot, RebornServicesError> {
        Ok(InterceptorConfigSnapshot {
            sempai_connected: false,
            mode: "routing".to_string(),
            persona: String::new(),
        })
    }

    async fn update_interceptor_config(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _request: UpdateInterceptorConfigRequest,
    ) -> Result<InterceptorConfigSnapshot, RebornServicesError> {
        Ok(InterceptorConfigSnapshot {
            sempai_connected: false,
            mode: "routing".to_string(),
            persona: String::new(),
        })
    }

    async fn get_prefix_model_setup_job(
        &self,
        caller: WebUiAuthenticatedCaller,
        specification: &str,
        revision: u64,
        job: &str,
    ) -> Result<brassclaw_product_workflow::PrefixJobDetail, RebornServicesError> {
        self.setup_job_calls.lock().unwrap().push((
            caller,
            specification.into(),
            revision,
            job.into(),
        ));
        Ok(brassclaw_product_workflow::PrefixJobDetail::Chat {
            thread_id: "original-conversation".into(),
            run_status: None,
            metadata: brassclaw_product_workflow::PrefixJobMetadata {
                job_id: job.into(),
                target: brassclaw_product_workflow::PrefixJobTarget::ModelSetup {
                    specification: specification.into(),
                    setup_revision: revision,
                },
                operation: "bootstrap_setup".into(),
                mode: "target".into(),
                created_at: "date".into(),
                request_sha256: "r".into(),
                program_sha256: "p".into(),
                input_sha256: "i".into(),
                admission_phase: None,
                answered_tool_calls: 0,
                pending_tool_calls: 0,
                failure_kind: None,
                internal_receipt: Some("original literal result".into()),
                result_ref: None,
            },
        })
    }
    async fn list_interceptor_prefixes(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _user_id: &str,
        _project_id: &str,
    ) -> Result<brassclaw_product_workflow::PrefixListResponse, RebornServicesError> {
        Ok(brassclaw_product_workflow::PrefixListResponse { prefixes: vec![] })
    }

    async fn regenerate_interceptor_prefix(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _name: &str,
        _user_id: &str,
        _project_id: &str,
    ) -> Result<brassclaw_product_workflow::PrefixRegenerateResponse, RebornServicesError> {
        Ok(brassclaw_product_workflow::PrefixRegenerateResponse {
            name: "base-prompt".to_string(),
            fingerprint: String::new(),
            assembled_at: "2024-01-01T00:00:00Z".to_string(),
            prewarm_last_at: None,
            generation_ms: None,
        })
    }

    async fn create_automation(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _request: WebUiCreateAutomationRequest,
    ) -> Result<RebornCreateAutomationResponse, RebornServicesError> {
        Ok(RebornCreateAutomationResponse {
            automation: automation_info("stub-automation", "Stub", "0 9 * * *"),
        })
    }

    async fn get_automation(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _automation_id: String,
    ) -> Result<RebornGetAutomationResponse, RebornServicesError> {
        Ok(RebornGetAutomationResponse {
            automation: Some(automation_info("stub-automation", "Stub", "0 9 * * *")),
        })
    }

    async fn update_automation(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _automation_id: String,
        _request: WebUiUpdateAutomationRequest,
    ) -> Result<RebornUpdateAutomationResponse, RebornServicesError> {
        Ok(RebornUpdateAutomationResponse {
            automation: Some(automation_info("stub-automation", "Stub", "0 9 * * *")),
        })
    }

    async fn set_automation_state(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _automation_id: String,
        _request: WebUiSetAutomationStateRequest,
    ) -> Result<RebornUpdateAutomationResponse, RebornServicesError> {
        Ok(RebornUpdateAutomationResponse { automation: None })
    }

    async fn delete_automation(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _automation_id: String,
    ) -> Result<RebornDeleteAutomationResponse, RebornServicesError> {
        Ok(RebornDeleteAutomationResponse { deleted: true })
    }

    async fn fire_automation_now(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _automation_id: String,
    ) -> Result<RebornFireAutomationNowResponse, RebornServicesError> {
        Ok(RebornFireAutomationNowResponse {
            run_ref: "stub-run-ref".to_string(),
        })
    }

    async fn get_automation_run_history(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _automation_id: String,
        _limit: Option<u32>,
    ) -> Result<RebornAutomationRunHistoryResponse, RebornServicesError> {
        Ok(RebornAutomationRunHistoryResponse { runs: vec![] })
    }

    async fn list_settings_recipes(
        &self,
        _caller: WebUiAuthenticatedCaller,
    ) -> Result<SettingsListResponse, RebornServicesError> {
        Ok(SettingsListResponse { items: Vec::new() })
    }

    async fn get_settings_component(
        &self,
        _caller: WebUiAuthenticatedCaller,
        component_type: String,
        id: String,
    ) -> Result<SettingsComponentDetail, RebornServicesError> {
        self.get_settings_component_calls
            .lock()
            .expect("lock")
            .push((component_type.clone(), id.clone()));
        Ok(SettingsComponentDetail {
            id,
            class_code: 21,
            component: serde_json::json!({ "component_type": component_type }),
        })
    }

    async fn update_component_validation_status(
        &self,
        _caller: WebUiAuthenticatedCaller,
        _project_id: &str,
        class_code: u16,
        component_id: &str,
        new_status: &str,
        feedback: Option<String>,
    ) -> Result<UpdateValidationStatusResponse, RebornServicesError> {
        self.update_component_validation_calls
            .lock()
            .expect("lock")
            .push((
                class_code,
                component_id.to_string(),
                new_status.to_string(),
                feedback,
            ));
        Ok(UpdateValidationStatusResponse {
            id: component_id.to_string(),
            item_type: brassclaw_product_workflow::RecipeKind::Recipe,
            previous_status: "auto_passed".to_string(),
            new_status: new_status.to_string(),
            review_attempts: 1,
        })
    }
}

fn extension_action_response(message: &str) -> RebornExtensionActionResponse {
    RebornExtensionActionResponse {
        success: true,
        message: message.to_string(),
        activated: None,
        auth_url: None,
        awaiting_token: None,
        instructions: None,
        onboarding_state: None,
        onboarding: None,
    }
}

fn automation_info(automation_id: &str, name: &str, cron: &str) -> RebornAutomationInfo {
    RebornAutomationInfo {
        automation_id: automation_id.to_string(),
        name: name.to_string(),
        source: RebornAutomationSource::Schedule {
            cron: cron.to_string(),
        },
        state: RebornAutomationState::Active,
        next_run_at: None,
        last_run_at: None,
        last_status: None,
        is_active: true,
        created_at: None,
        prompt: None,
        completion_policy: None,
    }
}

fn llm_snapshot(provider_id: &str) -> LlmConfigSnapshot {
    let selection = LlmActiveSelection {
        provider_id: provider_id.to_string(),
        model: Some("model-a".to_string()),
    };
    LlmConfigSnapshot {
        desired_publications: Default::default(),
        role_selection_refs: Default::default(),
        runtime_publications: Default::default(),
        runtime_publication_failures: Default::default(),
        mutation_receipt: None,
        model_discovery_defaults: Default::default(),
        request_policy_defaults: Default::default(),
        inactive_providers: Vec::new(),
        response_cache_defaults: Default::default(),
        providers: vec![LlmProviderView {
            native_auth: None,
            embedding_models: Default::default(),
            model_token_limits: Default::default(),
            model_context_windows: Default::default(),
            model_discovery: Default::default(),
            request_policy: Default::default(),
            revision: 1,
            response_cache: Default::default(),
            id: provider_id.to_string(),
            description: "provider".to_string(),
            adapter: "open_ai_completions".to_string(),
            default_model: "model-a".to_string(),
            base_url: Some("https://api.example.test/v1".to_string()),
            builtin: true,
            active: true,
            active_model: Some("model-a".to_string()),
            api_key_required: true,
            accepts_api_key: true,
            api_key_set: true,
            can_list_models: true,
            token_budget: None,
            context_window_tokens: None,
            is_kohai: true,
            is_sempai: false,
            is_embedding: false,
        }],
        active: Some(selection.clone()),
        kohai_active: Some(selection),
        sempai_active: None,
        embedding_active: None,
    }
}

async fn read_json(response: axum::response::Response) -> Value {
    let bytes = to_bytes(response.into_body(), 64 * 1024)
        .await
        .expect("body bytes");
    serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(bytes.as_ref()).into_owned()))
}

#[tokio::test]
async fn create_thread_dispatches_through_facade() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/threads")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"client_action_id":"act-1"}"#))
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert!(body["thread"]["thread_id"].is_string(), "thread_id present");
    assert_eq!(
        services.create_thread_calls.lock().expect("lock").len(),
        1,
        "facade called exactly once"
    );
}

#[tokio::test]
async fn delete_thread_path_dispatches_through_facade() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri("/api/webchat/v2/threads/thread-delete")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["thread_id"], "thread-delete");
    assert_eq!(body["deleted"], true);
    let calls = services.delete_thread_calls.lock().expect("lock").clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].thread_id, "thread-delete");
}

#[tokio::test]
async fn send_message_path_overrides_body_thread_id() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/threads/thread-from-path/messages")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"client_action_id":"act-1","thread_id":"thread-from-body","content":"hi"}"#,
                ))
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let calls = services.submit_turn_calls.lock().expect("lock").clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0].thread_id.as_deref(),
        Some("thread-from-path"),
        "path segment must win over body field"
    );
}

#[tokio::test]
async fn get_timeline_threads_path_into_request() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/webchat/v2/threads/thread-x/timeline")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let calls = services.get_timeline_calls.lock().expect("lock").clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].thread_id, "thread-x");
}

// Regression for the timeline pagination wire plumbing. Per
// `.claude/rules/testing.md` "Test Through the Caller", a facade-only
// test on `get_timeline` is not enough — the Query<TimelineQuery>
// extractor sits between the URL and the facade, and a future refactor
// that drops or renames a query field would only fail here.
#[tokio::test]
async fn get_timeline_forwards_query_params_to_facade() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(
                    "/api/webchat/v2/threads/thread-x/timeline?limit=42&cursor=opaque-from-browser",
                )
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let calls = services.get_timeline_calls.lock().expect("lock").clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].thread_id, "thread-x");
    assert_eq!(calls[0].limit, Some(42), "?limit= must reach the facade");
    assert_eq!(
        calls[0].cursor.as_deref(),
        Some("opaque-from-browser"),
        "?cursor= must reach the facade"
    );
}

#[tokio::test]
async fn cancel_run_path_overrides_body_run_id() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/threads/thread-x/runs/run-from-path/cancel")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"client_action_id":"cancel-1","thread_id":"other","run_id":"run-from-body","reason":"user_requested"}"#,
                ))
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let calls = services.cancel_run_calls.lock().expect("lock").clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].thread_id.as_deref(), Some("thread-x"));
    assert_eq!(calls[0].run_id.as_deref(), Some("run-from-path"));
}

#[tokio::test]
async fn resolve_gate_path_overrides_body_gate_ref() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(
                    "/api/webchat/v2/threads/thread-x/runs/run-y/gates/gate-from-path/resolve",
                )
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"client_action_id":"gate-1","thread_id":"other","run_id":"other","gate_ref":"gate-from-body","resolution":"approved"}"#,
                ))
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let calls = services.resolve_gate_calls.lock().expect("lock").clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].thread_id.as_deref(), Some("thread-x"));
    assert_eq!(calls[0].run_id.as_deref(), Some("run-y"));
    assert_eq!(calls[0].gate_ref.as_deref(), Some("gate-from-path"));
}

#[tokio::test]
async fn create_thread_error_maps_to_http_status() {
    let services = Arc::new(StubServices::default());
    services.fail_create_thread(RebornServicesError {
        code: RebornServicesErrorCode::Forbidden,
        kind: RebornServicesErrorKind::ParticipantDenied,
        status_code: 403,
        retryable: false,
        field: None,
        validation_code: None,
    });
    let router = router_with(services);

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/threads")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"client_action_id":"act-1"}"#))
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let body = read_json(response).await;
    assert_eq!(body["error"], "forbidden");
    assert_eq!(body["kind"], "participant_denied");
    assert_eq!(body["retryable"], false);
}

#[tokio::test]
async fn stream_events_emits_sse_content_type_and_drains_facade() {
    let services = Arc::new(StubServices::default());
    let signal = services.stream_events_signal();
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/webchat/v2/threads/thread-x/events")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let content_type = response
        .headers()
        .get(http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    assert!(
        content_type.starts_with("text/event-stream"),
        "SSE content type expected, got: {content_type}"
    );

    // The SSE body is lazy — drive it by polling the first frame, which
    // forces the handler's stream future to run. Notify resolves the
    // moment the stub's stream_events is hit, decoupling the assertion
    // from the SSE polling cadence.
    let mut body = response.into_body();
    let _poll = tokio::spawn(async move {
        let _ = body.frame().await;
    });
    tokio::time::timeout(std::time::Duration::from_secs(2), signal.notified())
        .await
        .expect("stream_events must be called within 2s after the body is polled");

    let calls = services.stream_events_calls.lock().expect("lock").len();
    assert!(
        calls >= 1,
        "facade.stream_events must be called at least once after the first SSE frame is read"
    );
}

#[tokio::test]
async fn stream_events_last_event_id_header_takes_precedence_over_query() {
    // Two distinct, parseable cursors so the precedence is observable in
    // the captured RebornStreamEventsRequest — if a future refactor flips
    // the `.or()` order, the facade will see cursor-B and this test fails.
    let header_cursor =
        brassclaw_product_workflow::ProjectionCursor::new("cursor-from-header").expect("cursor");
    let query_cursor =
        brassclaw_product_workflow::ProjectionCursor::new("cursor-from-query").expect("cursor");
    let header_json = serde_json::to_string(&header_cursor).expect("serialize header cursor");
    let query_json = serde_json::to_string(&query_cursor).expect("serialize query cursor");
    let query_encoded = url_encode(&query_json);

    let services = Arc::new(StubServices::default());
    let signal = services.stream_events_signal();
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!(
                    "/api/webchat/v2/threads/thread-x/events?after_cursor={query_encoded}"
                ))
                .header("Last-Event-ID", header_json)
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let mut body = response.into_body();
    let _poll = tokio::spawn(async move {
        let _ = body.frame().await;
    });
    tokio::time::timeout(std::time::Duration::from_secs(2), signal.notified())
        .await
        .expect("stream_events must be called within 2s after the body is polled");

    let calls = services.stream_events_calls.lock().expect("lock").clone();
    assert_eq!(calls.len(), 1, "facade.stream_events called exactly once");
    assert_eq!(
        calls[0].after_cursor.as_ref(),
        Some(&header_cursor),
        "Last-Event-ID header must win over ?after_cursor= query param"
    );
}

#[tokio::test]
async fn list_automations_forwards_query_limit_to_facade() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/webchat/v2/automations?limit=5")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["automations"][0]["automation_id"], "automation-listed");

    let calls = services
        .list_automations_calls
        .lock()
        .expect("lock")
        .clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].limit, Some(5));
}

#[tokio::test]
async fn list_automations_omits_limit_and_forwards_none() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/webchat/v2/automations")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["automations"][0]["automation_id"], "automation-listed");

    let calls = services
        .list_automations_calls
        .lock()
        .expect("lock")
        .clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].limit, None);
}

#[tokio::test]
async fn list_automations_rejects_invalid_limit_query_with_400() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/webchat/v2/automations?limit=not-a-number")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert!(
        services
            .list_automations_calls
            .lock()
            .expect("lock")
            .is_empty(),
        "invalid query input must be rejected before reaching the facade"
    );
}

#[tokio::test]
async fn list_automations_error_maps_to_http_status() {
    let services = Arc::new(StubServices::default());
    services.fail_list_automations(RebornServicesError {
        code: RebornServicesErrorCode::Forbidden,
        kind: RebornServicesErrorKind::ParticipantDenied,
        status_code: 403,
        retryable: false,
        field: None,
        validation_code: None,
    });
    let router = router_with(services);

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/webchat/v2/automations")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let body = read_json(response).await;
    assert_eq!(body["error"], "forbidden");
    assert_eq!(body["kind"], "participant_denied");
    assert_eq!(body["retryable"], false);
}

#[tokio::test]
async fn list_connectable_channels_dispatches_through_facade() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/webchat/v2/channels/connectable")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["channels"][0]["channel"], "slack");
    assert_eq!(body["channels"][0]["strategy"], "inbound_proof_code");
    assert_eq!(
        body["channels"][0]["action"]["instructions"],
        "Message the Slack app, then enter the code here."
    );
    assert_eq!(
        *services
            .list_connectable_channels_calls
            .lock()
            .expect("lock"),
        1
    );
}

#[tokio::test]
async fn list_connectable_channels_error_maps_to_http_status() {
    let services = Arc::new(StubServices::default());
    services.fail_list_connectable_channels(RebornServicesError {
        code: RebornServicesErrorCode::Unavailable,
        kind: RebornServicesErrorKind::ServiceUnavailable,
        status_code: 503,
        retryable: true,
        field: None,
        validation_code: None,
    });
    let router = router_with(services);

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/webchat/v2/channels/connectable")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    let body = read_json(response).await;
    assert_eq!(body["error"], "unavailable");
    assert_eq!(body["kind"], "service_unavailable");
    assert_eq!(body["retryable"], true);
}

#[tokio::test]
async fn extension_list_and_registry_dispatch_through_facade() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    for uri in [
        "/api/webchat/v2/extensions",
        "/api/webchat/v2/extensions/registry",
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(uri)
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("oneshot");

        assert_eq!(response.status(), StatusCode::OK);
    }

    assert_eq!(*services.list_extensions_calls.lock().expect("lock"), 1);
    assert_eq!(
        *services.list_extension_registry_calls.lock().expect("lock"),
        1
    );
}

#[tokio::test]
async fn install_extension_decodes_body_package_ref_to_facade_call() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/extensions/install")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"package_ref":{"kind":"extension","id":"nearai-mcp"}}"#,
                ))
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        services
            .install_extension_calls
            .lock()
            .expect("lock")
            .as_slice(),
        ["nearai-mcp"]
    );
}

#[tokio::test]
async fn install_extension_rejects_non_extension_package_kind_with_400() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/extensions/install")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"package_ref":{"kind":"mcp","id":"nearai-mcp"}}"#,
                ))
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body = read_json(response).await;
    assert_eq!(body["error"], "invalid_request");
    assert_eq!(body["field"], "package_ref");
    assert_eq!(body["validation_code"], "invalid_id");
    assert!(
        services
            .install_extension_calls
            .lock()
            .expect("lock")
            .is_empty(),
        "invalid package kind must not reach the facade"
    );
}

#[tokio::test]
async fn activate_and_remove_extension_decode_path_package_id_to_facade_call() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    for uri in [
        "/api/webchat/v2/extensions/google-calendar/activate",
        "/api/webchat/v2/extensions/google-calendar/remove",
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(uri)
                    .body(Body::empty())
                    .expect("request"),
            )
            .await
            .expect("oneshot");

        assert_eq!(response.status(), StatusCode::OK);
    }

    assert_eq!(
        services
            .activate_extension_calls
            .lock()
            .expect("lock")
            .as_slice(),
        ["google-calendar"]
    );
    assert_eq!(
        services
            .remove_extension_calls
            .lock()
            .expect("lock")
            .as_slice(),
        ["google-calendar"]
    );
}

#[tokio::test]
async fn get_extension_setup_dispatches_package_ref_to_facade() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/webchat/v2/extensions/telegram/setup")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["package_ref"]["id"], "telegram");
    assert_eq!(body["package_ref"]["kind"], "extension");
    assert_eq!(body["phase"], "unsupported_or_legacy");
}

// The path segment must become a lifecycle package ref at the
// handler/facade boundary. A well-formed package id reaches the facade
// and round-trips into the response.
#[tokio::test]
async fn setup_extension_dispatches_package_ref_to_facade() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/extensions/telegram/setup")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"action":"begin"}"#))
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(
        body["package_ref"]["id"], "telegram",
        "facade must echo the package id from the path",
    );
    assert_eq!(body["package_ref"]["kind"], "extension");
    assert_eq!(body["phase"], "unsupported_or_legacy");
    assert!(
        body.get("status").is_none(),
        "setup_extension must not expose legacy status aliases: {body}"
    );
}

// Companion to the typed-internals fix: a malformed identifier in
// the route path must be rejected at the handler/facade boundary
// before the facade is called, with the same `invalid_request` wire
// shape any other inbound validation failure produces. Without
// boundary validation, a path like `../etc` would silently flow
// into the facade as a raw `String` and the typed-internals rule in
// `.claude/rules/types.md` would be broken in practice.
#[tokio::test]
async fn setup_extension_rejects_malformed_package_id_with_400() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    // `%0A` decodes to a newline and triggers control-character validation in
    // LifecyclePackageRef::new.
    let response = router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/extensions/bad%0Aid/setup")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body = read_json(response).await;
    assert_eq!(body["error"], "invalid_request");
    assert_eq!(body["field"], "package_id");
    assert_eq!(body["validation_code"], "invalid_id");
    assert_eq!(body["retryable"], false);
}

#[tokio::test]
async fn get_extension_setup_rejects_malformed_package_id_with_400() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/webchat/v2/extensions/bad%0Aid/setup")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body = read_json(response).await;
    assert_eq!(body["error"], "invalid_request");
    assert_eq!(body["field"], "package_id");
    assert_eq!(body["validation_code"], "invalid_id");
}

#[tokio::test]
async fn llm_provider_routes_dispatch_to_facade_methods() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let get_response = router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/webchat/v2/llm/providers")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");
    assert_eq!(get_response.status(), StatusCode::OK);
    let get_body = read_json(get_response).await;
    assert_eq!(get_body["providers"][0]["accepts_api_key"], true);

    let null_policy = router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/llm/providers")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"mutation_id":"579bf426-a7dc-44ca-9ae9-cdc51f381a4c","id":"acme","adapter":"open_ai_completions","response_cache":null}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(null_policy.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        services
            .upsert_llm_provider_calls
            .lock()
            .unwrap()
            .is_empty()
    );
    let upsert_response = router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/llm/providers")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"mutation_id":"579bf426-a7dc-44ca-9ae9-cdc51f381a4c","id":"acme","name":"Acme","adapter":"open_ai_completions","base_url":"https://api.acme.test/v1","default_model":"acme-1","api_key":"sk-test","set_active":true,"model":"acme-1","expected_selection_ref":"ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"}"#,
                ))
                .expect("request"),
        )
        .await
        .expect("oneshot");
    assert_eq!(upsert_response.status(), StatusCode::OK);

    let missing_revision = router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/llm/providers/acme/delete")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(missing_revision.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        services
            .delete_llm_provider_calls
            .lock()
            .unwrap()
            .is_empty()
    );
    let delete_response = router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/llm/providers/acme/delete")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"mutation_id":"579bf426-a7dc-44ca-9ae9-cdc51f381a4c","expected_revision":1}"#))
                .expect("request"),
        )
        .await
        .expect("oneshot");
    assert_eq!(delete_response.status(), StatusCode::OK);

    let active_response = router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/llm/active")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"mutation_id":"579bf426-a7dc-44ca-9ae9-cdc51f381a4c","provider_id":"openai","model":"gpt-5","expected_revision":1,"expected_selection_ref":"ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff"}"#))
                .expect("request"),
        )
        .await
        .expect("oneshot");
    assert_eq!(active_response.status(), StatusCode::OK);

    let probe_body = r#"{"provider_id":"openai","adapter":"open_ai_completions","base_url":"https://api.openai.com/v1","model":"gpt-5","api_key":"sk-test"}"#;
    let test_response = router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/llm/test-connection")
                .header("content-type", "application/json")
                .body(Body::from(probe_body))
                .expect("request"),
        )
        .await
        .expect("oneshot");
    assert_eq!(test_response.status(), StatusCode::OK);

    let models_response = router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/llm/list-models")
                .header("content-type", "application/json")
                .body(Body::from(probe_body))
                .expect("request"),
        )
        .await
        .expect("oneshot");
    assert_eq!(models_response.status(), StatusCode::OK);

    assert_eq!(*services.get_llm_config_calls.lock().expect("lock"), 1);
    assert_eq!(
        services
            .upsert_llm_provider_calls
            .lock()
            .expect("lock")
            .as_slice(),
        ["acme"]
    );
    assert_eq!(
        services
            .delete_llm_provider_calls
            .lock()
            .expect("lock")
            .as_slice(),
        ["acme"]
    );
    assert_eq!(
        services
            .set_active_llm_calls
            .lock()
            .expect("lock")
            .as_slice(),
        [("openai".to_string(), Some("gpt-5".to_string()), None)]
    );
    assert_eq!(
        services
            .test_llm_connection_calls
            .lock()
            .expect("lock")
            .as_slice(),
        ["openai"]
    );
    assert_eq!(
        services
            .list_llm_models_calls
            .lock()
            .expect("lock")
            .as_slice(),
        ["openai"]
    );
}

fn url_encode(value: &str) -> String {
    // Minimal application/x-www-form-urlencoded helper: percent-encode every
    // byte that is not an unreserved character per RFC 3986. Avoids pulling
    // in a urlencoding dep just for one test value.
    let mut out = String::with_capacity(value.len() * 3);
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

// Regression for the WS-shares-SSE-pool review (Medium): the WS
// transport must draw from the same `SseCapacity` pool as the SSE
// transport for the same `(tenant, user)`. If they kept independent
// counters, a caller could open `cap` SSE streams *and* `cap` WS
// streams concurrently — doubling the backend `stream_events` drain
// the cap is supposed to bound.
//
// The PR description claims this shared-pool semantic; this test
// locks it in by making the pool size 1, consuming the only slot
// with an held-open SSE response, then asserting a same-caller WS
// upgrade attempt returns 429 until the SSE body is dropped.
#[tokio::test]
async fn stream_events_ws_shares_capacity_with_sse_streams() {
    let services: Arc<dyn RebornServicesApi> = Arc::new(StubServices::default());
    // Pool size 1: any one open stream (SSE or WS) must exhaust the
    // budget for the caller.
    let router = webui_v2_router(WebUiV2State::with_sse_concurrency_limit(services, 1))
        .layer(axum::Extension(caller()));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("local_addr");
    let serve_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });

    // Step 1: consume the only slot with a held-open SSE connection
    // via a low-level reqwest-style raw HTTP GET. We use plain TCP
    // so we can hold the response open without consuming the body
    // — the `SseSlot` guard lives inside the response body and is
    // released only when the stream drops.
    let mut sse_stream = tokio::net::TcpStream::connect(addr).await.expect("tcp");
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    sse_stream
        .write_all(
            b"GET /api/webchat/v2/threads/thread-x/events HTTP/1.1\r\n\
              Host: localhost\r\n\
              Accept: text/event-stream\r\n\
              Connection: keep-alive\r\n\
              \r\n",
        )
        .await
        .expect("write sse request");
    // Read just enough to confirm we got a 200 OK + the start of
    // headers; this guarantees the handler ran `try_acquire`.
    let mut header_buf = [0u8; 512];
    let n = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        sse_stream.read(&mut header_buf),
    )
    .await
    .expect("sse header read within 5s")
    .expect("sse header read");
    let header_prefix = std::str::from_utf8(&header_buf[..n]).expect("utf8 headers");
    assert!(
        header_prefix.starts_with("HTTP/1.1 200"),
        "SSE handshake must return 200; got: {header_prefix:?}",
    );

    // Step 2: same-caller WS upgrade must hit the shared cap. Use a
    // real WS handshake against the same listener; the upgrade
    // response carries the 429 from `try_acquire` before any frames
    // flow.
    let ws_url = format!("ws://{addr}/api/webchat/v2/threads/thread-x/ws");
    let ws_attempt = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        tokio_tungstenite::connect_async(ws_url.clone()),
    )
    .await
    .expect("ws connect attempt within 5s");
    match ws_attempt {
        Ok((_ws, response)) => panic!(
            "WS upgrade must be rejected while SSE holds the only slot; \
             instead the server returned status {} and completed the upgrade",
            response.status().as_u16(),
        ),
        Err(tokio_tungstenite::tungstenite::Error::Http(response)) => {
            assert_eq!(
                response.status().as_u16(),
                429,
                "WS upgrade must hit the same per-caller cap as SSE",
            );
        }
        Err(other) => panic!("WS upgrade failed with unexpected error: {other:?}"),
    }

    // Step 3: drop the SSE stream → kernel closes the connection
    // → axum drops the response body → `SseSlot` decrements. After
    // a yield the slot is reusable and the WS upgrade succeeds.
    drop(sse_stream);
    tokio::task::yield_now().await;
    // Give the server task a moment to observe the EOF and drop
    // the body; we cannot await a specific signal, but a short
    // polling loop converges quickly without timing flakiness.
    let recovered = tokio::time::timeout(std::time::Duration::from_secs(5), async {
        loop {
            match tokio_tungstenite::connect_async(ws_url.clone()).await {
                Ok((ws, response)) => return Ok::<_, ()>((ws, response)),
                Err(_) => tokio::time::sleep(std::time::Duration::from_millis(25)).await,
            }
        }
    })
    .await
    .expect("WS must complete upgrade within 5s after the SSE slot is released");
    let (mut ws, response) = recovered.expect("recovered ws");
    assert_eq!(
        response.status().as_u16(),
        HTTP_SWITCHING_PROTOCOLS,
        "WS must complete the upgrade once the SSE slot has been released",
    );
    let _ = ws.close(None).await;
    serve_handle.abort();
}

// Regression for the per-caller SSE concurrency review (Medium): once the
// router is mounted, an authenticated caller must not be able to keep
// opening long-lived `EventSource` connections beyond the configured cap
// — even though each new request stays under the descriptor's per-caller
// rate limit. Without the cap, sustained reconnects would multiply
// backend `stream_events` drains at `connections × poll-interval`.
#[tokio::test]
async fn stream_events_caps_concurrent_streams_per_caller() {
    let services: Arc<dyn RebornServicesApi> = Arc::new(StubServices::default());
    // Use a low custom cap so the test runs without burning resources.
    let router = webui_v2_router(WebUiV2State::with_sse_concurrency_limit(services, 2))
        .layer(axum::Extension(caller()));

    let open_stream = || {
        router.clone().oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/webchat/v2/threads/thread-x/events")
                .body(Body::empty())
                .expect("request"),
        )
    };

    let first = open_stream().await.expect("first oneshot");
    assert_eq!(first.status(), StatusCode::OK);
    let second = open_stream().await.expect("second oneshot");
    assert_eq!(second.status(), StatusCode::OK);

    // Third open must hit the cap. Keep the first two responses alive so
    // their slots stay reserved — the SSE generator (and the slot it
    // owns) lives inside the response body.
    let third = open_stream().await.expect("third oneshot");
    assert_eq!(
        third.status(),
        StatusCode::TOO_MANY_REQUESTS,
        "third concurrent open from same caller must be rejected"
    );
    let body = read_json(third).await;
    assert_eq!(body["error"], "rate_limited");
    assert_eq!(body["kind"], "busy");
    assert_eq!(body["retryable"], true);

    // Release the first stream — slot returns to the pool.
    drop(first);
    // The SSE body's drop chain runs synchronously, but yield once so any
    // pending wakers settle before we measure recovery.
    tokio::task::yield_now().await;

    let recovered = open_stream().await.expect("oneshot after release");
    assert_eq!(
        recovered.status(),
        StatusCode::OK,
        "slot must be reusable after the earlier stream is dropped"
    );

    drop(second);
    drop(recovered);
}

// Regression for the "stalled facade drain" review point: SSE_MAX_LIFETIME
// must bound the await on `services.stream_events`, not just the top-of-loop
// check. If a projection drain stalls (e.g. an upstream wedge), an unbounded
// `.await` would keep the `SseSlot` held even after the configured lifetime
// elapses — defeating the per-caller concurrency recovery the cap promises.
//
// Drives a stub whose `stream_events` returns a future that never resolves,
// advances Tokio's virtual time past `SSE_MAX_LIFETIME`, and asserts the
// stream actually terminates and the slot is reusable for a new connection.
#[tokio::test(start_paused = true)]
async fn stream_events_releases_slot_when_facade_drain_stalls_past_max_lifetime() {
    /// Facade whose `stream_events` never returns; all other methods are
    /// unreachable for this regression.
    #[derive(Default)]
    struct StallingServices;

    #[async_trait]
    impl RebornServicesApi for StallingServices {
        async fn create_thread(
            &self,
            _caller: WebUiAuthenticatedCaller,
            _request: WebUiCreateThreadRequest,
        ) -> Result<RebornCreateThreadResponse, RebornServicesError> {
            unreachable!("not exercised by this test")
        }
        async fn submit_turn(
            &self,
            _caller: WebUiAuthenticatedCaller,
            _request: WebUiSendMessageRequest,
        ) -> Result<RebornSubmitTurnResponse, RebornServicesError> {
            unreachable!("not exercised by this test")
        }
        async fn delete_thread(
            &self,
            _caller: WebUiAuthenticatedCaller,
            _request: RebornDeleteThreadRequest,
        ) -> Result<RebornDeleteThreadResponse, RebornServicesError> {
            unreachable!("not exercised by this test")
        }
        async fn get_timeline(
            &self,
            _caller: WebUiAuthenticatedCaller,
            _request: RebornTimelineRequest,
        ) -> Result<RebornTimelineResponse, RebornServicesError> {
            unreachable!("not exercised by this test")
        }
        async fn stream_events(
            &self,
            _caller: WebUiAuthenticatedCaller,
            _request: RebornStreamEventsRequest,
        ) -> Result<RebornStreamEventsResponse, RebornServicesError> {
            // Never resolves — simulates a wedged projection stream.
            std::future::pending().await
        }
        async fn cancel_run(
            &self,
            _caller: WebUiAuthenticatedCaller,
            _request: WebUiCancelRunRequest,
        ) -> Result<RebornCancelRunResponse, RebornServicesError> {
            unreachable!("not exercised by this test")
        }
        async fn resolve_gate(
            &self,
            _caller: WebUiAuthenticatedCaller,
            _request: WebUiResolveGateRequest,
        ) -> Result<RebornResolveGateResponse, RebornServicesError> {
            unreachable!("not exercised by this test")
        }
        async fn get_run_state(
            &self,
            _caller: WebUiAuthenticatedCaller,
            _request: RebornGetRunStateRequest,
        ) -> Result<RebornGetRunStateResponse, RebornServicesError> {
            unreachable!("not exercised by this test")
        }
        async fn list_threads(
            &self,
            _caller: WebUiAuthenticatedCaller,
            _request: WebUiListThreadsRequest,
        ) -> Result<RebornListThreadsResponse, RebornServicesError> {
            unreachable!("not exercised by this test")
        }
        async fn list_automations(
            &self,
            _caller: WebUiAuthenticatedCaller,
            _request: WebUiListAutomationsRequest,
        ) -> Result<RebornListAutomationsResponse, RebornServicesError> {
            unreachable!("not exercised by this test")
        }
        async fn get_outbound_preferences(
            &self,
            _caller: WebUiAuthenticatedCaller,
        ) -> Result<RebornOutboundPreferencesResponse, RebornServicesError> {
            unreachable!("not exercised by this test")
        }
        async fn set_outbound_preferences(
            &self,
            _caller: WebUiAuthenticatedCaller,
            _request: RebornSetOutboundPreferencesRequest,
        ) -> Result<RebornOutboundPreferencesResponse, RebornServicesError> {
            unreachable!("not exercised by this test")
        }
        async fn list_outbound_delivery_targets(
            &self,
            _caller: WebUiAuthenticatedCaller,
        ) -> Result<RebornOutboundDeliveryTargetListResponse, RebornServicesError> {
            unreachable!("not exercised by this test")
        }
        async fn list_extensions(
            &self,
            _caller: WebUiAuthenticatedCaller,
        ) -> Result<RebornExtensionListResponse, RebornServicesError> {
            unreachable!("not exercised by this test")
        }
        async fn list_extension_registry(
            &self,
            _caller: WebUiAuthenticatedCaller,
        ) -> Result<RebornExtensionRegistryResponse, RebornServicesError> {
            unreachable!("not exercised by this test")
        }
        async fn install_extension(
            &self,
            _caller: WebUiAuthenticatedCaller,
            _package_ref: LifecyclePackageRef,
        ) -> Result<RebornExtensionActionResponse, RebornServicesError> {
            unreachable!("not exercised by this test")
        }
        async fn activate_extension(
            &self,
            _caller: WebUiAuthenticatedCaller,
            _package_ref: LifecyclePackageRef,
        ) -> Result<RebornExtensionActionResponse, RebornServicesError> {
            unreachable!("not exercised by this test")
        }
        async fn remove_extension(
            &self,
            _caller: WebUiAuthenticatedCaller,
            _package_ref: LifecyclePackageRef,
        ) -> Result<RebornExtensionActionResponse, RebornServicesError> {
            unreachable!("not exercised by this test")
        }
        async fn setup_extension(
            &self,
            _caller: WebUiAuthenticatedCaller,
            _package_ref: LifecyclePackageRef,
            _request: WebUiSetupExtensionRequest,
        ) -> Result<RebornSetupExtensionResponse, RebornServicesError> {
            unreachable!("not exercised by this test")
        }
        async fn list_capabilities(
            &self,
            _caller: WebUiAuthenticatedCaller,
        ) -> Result<brassclaw_product_workflow::RebornListCapabilitiesResponse, RebornServicesError>
        {
            unreachable!("not exercised by this test")
        }
        async fn update_capability_permission(
            &self,
            _caller: WebUiAuthenticatedCaller,
            _request: brassclaw_product_workflow::RebornUpdateCapabilityPermissionRequest,
        ) -> Result<
            brassclaw_product_workflow::RebornUpdateCapabilityPermissionResponse,
            RebornServicesError,
        > {
            unreachable!("not exercised by this test")
        }
    }

    // Cap of 1 so we can observe slot release directly: a second open
    // returns 429 while the first is held, and 200 once it's released.
    let services: Arc<dyn RebornServicesApi> = Arc::new(StallingServices);
    let router = webui_v2_router(WebUiV2State::with_sse_concurrency_limit(services, 1))
        .layer(axum::Extension(caller()));

    let open_stream = || {
        router.clone().oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/webchat/v2/threads/thread-x/events")
                .body(Body::empty())
                .expect("request"),
        )
    };

    // First open: handler acquires the slot and constructs the SSE body.
    let first = open_stream().await.expect("first oneshot");
    assert_eq!(first.status(), StatusCode::OK);

    // Spawn a task that drains the body so the SSE generator actually runs
    // and reaches the `tokio::time::timeout(...)` against the stalled drain.
    let mut first_body = first.into_body();
    let body_task = tokio::spawn(async move { while (first_body.frame().await).is_some() {} });

    // Yield so the spawned body poll runs at least once and parks inside
    // the drain timeout future.
    tokio::task::yield_now().await;
    tokio::task::yield_now().await;

    // While the only stream is stalled, opening another must hit the cap.
    let blocked = open_stream().await.expect("blocked oneshot");
    assert_eq!(
        blocked.status(),
        StatusCode::TOO_MANY_REQUESTS,
        "with the only stream stalled inside the drain, the slot must be held"
    );
    drop(blocked);

    // Advance virtual time past SSE_MAX_LIFETIME. The drain timeout fires,
    // the generator returns, the `SseSlot` Drop releases the slot.
    tokio::time::advance(Duration::from_secs(6 * 60)).await;

    // Body task completes when the generator returns. Cap with a real
    // timeout in case the body hangs (would surface a regression cleanly).
    tokio::time::timeout(Duration::from_secs(2), body_task)
        .await
        .expect("body task must complete after SSE_MAX_LIFETIME elapses")
        .expect("body task joined cleanly");

    // Slot must now be free; a fresh open succeeds.
    let recovered = open_stream().await.expect("oneshot after slot release");
    assert_eq!(
        recovered.status(),
        StatusCode::OK,
        "slot must be released after the lifetime budget bounds the stalled drain"
    );
    drop(recovered);
}

/// Build a minimal `ProductOutboundEnvelope` with a caller-supplied
/// projection cursor and reply text. The exact payload shape is not the
/// contract under test (it lives in `brassclaw_product_adapters`); these
/// tests only care that whatever the facade hands back becomes a
/// well-formed SSE event.
fn make_projection_envelope(cursor: &str, text: &str) -> ProductOutboundEnvelope {
    make_outbound_envelope(
        cursor,
        ProductOutboundPayload::FinalReply(FinalReplyView {
            turn_run_id: TurnRunId::new(),
            text: text.into(),
            generated_at: "2026-12-22T12:34:56.123456+00:00".parse().unwrap(),
        }),
    )
}

fn make_tool_progress_envelope(cursor: &str) -> ProductOutboundEnvelope {
    make_outbound_envelope(
        cursor,
        ProductOutboundPayload::Progress(ProgressUpdateView {
            turn_run_id: TurnRunId::new(),
            kind: ProgressKind::ToolRunning,
            generated_at: "2026-12-22T12:34:56.123456+00:00".parse().unwrap(),
        }),
    )
}

fn make_projection_update_envelope(cursor: &str) -> ProductOutboundEnvelope {
    make_outbound_envelope(
        cursor,
        ProductOutboundPayload::ProjectionUpdate {
            state: ProductProjectionState::new(
                "thread-x",
                vec![ProductProjectionItem::Text {
                    id: "message-1".to_string(),
                    body: "projection body".to_string(),
                }],
            )
            .expect("projection state"),
        },
    )
}

fn make_capability_activity_envelope(cursor: &str) -> ProductOutboundEnvelope {
    make_outbound_envelope(
        cursor,
        ProductOutboundPayload::CapabilityActivity(CapabilityActivityView {
            invocation_id: InvocationId::new(),
            turn_run_id: Some(TurnRunId::new()),
            thread_id: Some(ThreadId::new("thread-x").expect("thread id")),
            capability_id: CapabilityId::new("script.echo").expect("capability id"),
            status: CapabilityActivityStatusView::Running,
            provider: Some(ExtensionId::new("script").expect("provider id")),
            runtime: Some(RuntimeKind::Mcp),
            process_id: None,
            output_bytes: None,
            error_kind: None,
            updated_at: "2026-12-22T12:34:56.123456+00:00".parse().unwrap(),
        }),
    )
}

fn make_outbound_envelope(
    cursor: &str,
    payload: ProductOutboundPayload,
) -> ProductOutboundEnvelope {
    ProductOutboundEnvelope::new(
        ProductAdapterId::new("webui_v2").expect("adapter id"), // safety: literal valid id
        AdapterInstallationId::new("install:alpha").expect("install id"), // safety: literal valid id
        ProductOutboundTarget::new(
            ReplyTargetBindingRef::new("reply:fake").expect("reply ref"), // safety: literal valid ref
            ExternalConversationRef::new(None, "conv-1", None, None).expect("conv ref"), // safety: literal valid ref
            None,
        ),
        ProjectionCursor::new(cursor).expect("cursor"), // safety: test-supplied
        payload,
    )
}

/// One parsed SSE event from the wire bytes. `event:`, `id:`, and `data:`
/// fields are extracted; everything else (comments, keep-alives) is
/// ignored.
#[derive(Default, Debug)]
struct ParsedSseEvent {
    event: Option<String>,
    id: Option<String>,
    data: Option<String>,
}

/// Minimal SSE chunk parser tailored to the handler's emit shape. The
/// handler writes each event as `event: <name>\n[id: <cursor>\n]data:
/// <json>\n\n`; this helper splits the buffer on the blank-line
/// separator and pulls out the three fields. It is deliberately not a
/// general SSE parser — the handler's emit shape is fixed and any drift
/// would be the regression the surrounding tests are pinning.
fn parse_sse_events(bytes: &[u8]) -> Vec<ParsedSseEvent> {
    let text = String::from_utf8_lossy(bytes);
    let mut events = Vec::new();
    for block in text.split("\n\n") {
        let block = block.trim_matches(|c| c == '\n' || c == '\r');
        if block.is_empty() {
            continue;
        }
        let mut parsed = ParsedSseEvent::default();
        for line in block.split('\n') {
            let line = line.trim_end_matches('\r');
            if let Some(rest) = line.strip_prefix("event:") {
                parsed.event = Some(rest.trim_start().to_string());
            } else if let Some(rest) = line.strip_prefix("id:") {
                parsed.id = Some(rest.trim_start().to_string());
            } else if let Some(rest) = line.strip_prefix("data:") {
                parsed.data = Some(rest.trim_start().to_string());
            }
        }
        if parsed.event.is_some() || parsed.data.is_some() {
            events.push(parsed);
        }
    }
    events
}

/// Pull body frames until the predicate fires or the timeout elapses,
/// returning whatever bytes were collected. SSE bodies in axum surface as
/// a stream of frames where each frame is a single `\n\n`-terminated
/// event; tests want to inspect the wire shape after N events arrive.
async fn collect_sse_until<F>(body: &mut Body, timeout: Duration, mut done: F) -> Vec<u8>
where
    F: FnMut(&[u8]) -> bool,
{
    let deadline = std::time::Instant::now() + timeout;
    let mut buf = Vec::<u8>::new();
    while std::time::Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        match tokio::time::timeout(remaining, body.frame()).await {
            Ok(Some(Ok(frame))) => {
                if let Some(data) = frame.data_ref() {
                    buf.extend_from_slice(data.as_ref());
                    if done(&buf) {
                        return buf;
                    }
                }
            }
            // Stream closed or errored: return what we have so the caller
            // can still assert on the bytes we collected before close.
            Ok(_) => return buf,
            Err(_) => return buf,
        }
    }
    buf
}

// Pins the *wire* contract the browser sees, not just the handler being
// called: each envelope must emit a typed WebChat v2 event with the
// JSON-serialized projection cursor as the SSE `id` and the redacted
// browser frame as `data`. Also asserts that the next poll carries the
// *latest* cursor in `after_cursor`, so a future refactor that loses
// cursor advancement breaks loudly.
#[tokio::test]
async fn stream_events_emits_typed_browser_events_with_cursor_ids() {
    let services = Arc::new(StubServices::default());

    let envelope_a = make_projection_envelope("cursor:a", "hello");
    let envelope_b = make_tool_progress_envelope("cursor:b");
    let envelope_c = make_projection_update_envelope("cursor:c");
    let envelope_d = make_capability_activity_envelope("cursor:d");

    services.enqueue_stream_events(Ok(RebornStreamEventsResponse {
        events: vec![
            envelope_a.clone(),
            envelope_b.clone(),
            envelope_c.clone(),
            envelope_d.clone(),
        ],
    }));
    // Second drain is empty: lets the test observe `after_cursor`
    // advancement on the follow-up call without producing more events.
    services.enqueue_stream_events(Ok(RebornStreamEventsResponse { events: Vec::new() }));

    let router = router_with(services.clone());
    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/webchat/v2/threads/thread-x/events")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");
    assert_eq!(response.status(), StatusCode::OK);

    // Pump frames directly in this task — the body cannot be moved to a
    // background task and then dropped, since dropping kills the SSE
    // generator before the second `stream_events` call can run. Instead,
    // keep awaiting frames in-place, accumulating bytes, until we have
    // both (a) the two emitted SSE events and (b) the second drain call
    // observed via `services.stream_events_calls`.
    let mut body = response.into_body();
    let mut bytes = Vec::<u8>::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        let have_events = bytes.windows(2).filter(|w| *w == b"\n\n").count() >= 4;
        let saw_second_call = services.stream_events_calls.lock().expect("lock").len() >= 2;
        if have_events && saw_second_call {
            break;
        }
        if std::time::Instant::now() >= deadline {
            break;
        }
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        match tokio::time::timeout(remaining, body.frame()).await {
            Ok(Some(Ok(frame))) => {
                if let Some(data) = frame.data_ref() {
                    bytes.extend_from_slice(data.as_ref());
                }
            }
            _ => break,
        }
    }
    drop(body);

    let events = parse_sse_events(&bytes);
    assert!(
        events.len() >= 4,
        "expected at least four SSE events, got: {events:?}; raw: {}",
        String::from_utf8_lossy(&bytes)
    );

    let cursor_a_json =
        serde_json::to_string(envelope_a.projection_cursor()).expect("cursor-a json");
    let cursor_b_json =
        serde_json::to_string(envelope_b.projection_cursor()).expect("cursor-b json");
    let cursor_c_json =
        serde_json::to_string(envelope_c.projection_cursor()).expect("cursor-c json");
    let cursor_d_json =
        serde_json::to_string(envelope_d.projection_cursor()).expect("cursor-d json");

    assert_eq!(events[0].event.as_deref(), Some("final_reply"));
    assert_eq!(events[0].id.as_deref(), Some(cursor_a_json.as_str()));
    let event_a_json: Value =
        serde_json::from_str(events[0].data.as_deref().expect("data")).expect("event a json");
    assert_eq!(event_a_json["cursor"], "cursor:a");
    assert_eq!(event_a_json["type"], "final_reply");
    assert_eq!(event_a_json["reply"]["text"], "hello");
    assert!(event_a_json["reply"]["turn_run_id"].is_string());
    assert!(event_a_json["reply"]["generated_at"].is_string());
    assert!(
        event_a_json.get("target").is_none(),
        "browser event frame must not expose adapter target metadata"
    );
    assert!(
        event_a_json.get("delivery_attempt_id").is_none(),
        "browser event frame must not expose delivery metadata"
    );

    assert_eq!(events[1].event.as_deref(), Some("capability_progress"));
    assert_eq!(events[1].id.as_deref(), Some(cursor_b_json.as_str()));
    let event_b_json: Value =
        serde_json::from_str(events[1].data.as_deref().expect("data")).expect("event b json");
    assert_eq!(event_b_json["cursor"], "cursor:b");
    assert_eq!(event_b_json["type"], "capability_progress");
    assert_eq!(event_b_json["progress"]["kind"], "tool_running");

    assert_eq!(events[2].event.as_deref(), Some("projection_update"));
    assert_eq!(events[2].id.as_deref(), Some(cursor_c_json.as_str()));
    let event_c_json: Value =
        serde_json::from_str(events[2].data.as_deref().expect("data")).expect("event c json");
    assert_eq!(event_c_json["cursor"], "cursor:c");
    assert_eq!(event_c_json["type"], "projection_update");
    assert_eq!(event_c_json["state"]["thread_id"], "thread-x");
    assert_eq!(
        event_c_json["state"]["items"][0]["text"]["body"],
        "projection body"
    );

    assert_eq!(events[3].event.as_deref(), Some("capability_activity"));
    assert_eq!(events[3].id.as_deref(), Some(cursor_d_json.as_str()));
    let event_d_json: Value =
        serde_json::from_str(events[3].data.as_deref().expect("data")).expect("event d json");
    assert_eq!(event_d_json["cursor"], "cursor:d");
    assert_eq!(event_d_json["type"], "capability_activity");
    assert_eq!(event_d_json["activity"]["status"], "running");
    assert_eq!(event_d_json["activity"]["capability_id"], "script.echo");
    assert!(event_d_json["activity"].get("arguments").is_none());
    assert!(event_d_json["activity"].get("result").is_none());
    assert_no_adapter_metadata(&event_b_json);
    assert_no_adapter_metadata(&event_c_json);
    assert_no_adapter_metadata(&event_d_json);

    let calls = services.stream_events_calls.lock().expect("lock").clone();
    assert!(
        calls.len() >= 2,
        "second poll must occur so cursor advancement is observable; saw {} call(s)",
        calls.len()
    );
    assert_eq!(
        calls[1].after_cursor.as_ref(),
        Some(envelope_d.projection_cursor()),
        "second poll must advance after_cursor to the last emitted cursor"
    );
}

fn assert_no_adapter_metadata(json: &Value) {
    assert!(
        json.get("target").is_none(),
        "browser event frame must not expose adapter target metadata"
    );
    assert!(
        json.get("delivery_attempt_id").is_none(),
        "browser event frame must not expose delivery metadata"
    );
}

// Regression for the "SSE facade error event path is untested" review
// (Medium). When `RebornServicesApi::stream_events` returns Err, the
// handler must emit one SSE `error` frame carrying only the redacted
// `error` code + `retryable` flag (no `field`, no internal `detail`),
// then close the stream — never propagate an HTTP error on a long-lived
// SSE connection because the browser would replay it as a hard
// reconnect failure.
#[tokio::test]
async fn stream_events_facade_error_emits_redacted_error_event_and_closes() {
    let services = Arc::new(StubServices::default());
    services.enqueue_stream_events(Err(RebornServicesError {
        code: RebornServicesErrorCode::Forbidden,
        kind: RebornServicesErrorKind::ParticipantDenied,
        status_code: 403,
        retryable: false,
        // The handler must NOT echo these into the SSE payload — the
        // redacted shape carries only `error`, `kind`, and `retryable`.
        field: Some("thread_id".into()),
        validation_code: None,
    }));

    let router = router_with(services.clone());
    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/webchat/v2/threads/thread-x/events")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    // The handler must surface the facade error as an SSE event, not as a
    // failed HTTP open. EventSource cannot recover from a non-OK status.
    assert_eq!(
        response.status(),
        StatusCode::OK,
        "SSE open must succeed even when the facade drain errors; the error path is an in-stream event"
    );

    let mut body = response.into_body();
    // Read until we see an `error` event chunk, or the stream closes.
    let bytes = collect_sse_until(&mut body, Duration::from_secs(2), |buf| {
        buf.windows(b"event: error".len())
            .any(|w| w == b"event: error")
            && buf.windows(2).any(|w| w == b"\n\n")
    })
    .await;

    let events = parse_sse_events(&bytes);
    let error_event = events
        .iter()
        .find(|event| event.event.as_deref() == Some("error"))
        .unwrap_or_else(|| {
            panic!(
                "expected an SSE `error` event, got: {events:?}; raw: {}",
                String::from_utf8_lossy(&bytes)
            )
        });
    let payload: Value = serde_json::from_str(error_event.data.as_deref().expect("error data"))
        .expect("error data is JSON");
    assert_eq!(
        payload["error"], "forbidden",
        "error event must carry the redacted error code"
    );
    assert_eq!(
        payload["kind"], "participant_denied",
        "error event must carry the redacted error kind"
    );
    assert_eq!(
        payload["retryable"], false,
        "error event must carry the retryable flag verbatim"
    );
    assert!(
        payload.get("field").is_none(),
        "redacted SSE error payload must not leak the failing field name"
    );
    assert!(
        payload.get("validation_code").is_none(),
        "redacted SSE error payload must not leak validation metadata"
    );

    // The stream closes after the error event. Polling once more must
    // return `None` (end-of-stream) within a small budget.
    let final_frame = tokio::time::timeout(Duration::from_millis(500), body.frame()).await;
    let closed = matches!(final_frame, Ok(None) | Err(_));
    assert!(
        closed,
        "facade error must close the SSE stream, but body.frame() yielded another chunk"
    );
}

#[tokio::test]
async fn missing_caller_extension_returns_500() {
    // No `Extension(caller)` layer — exercises the failure mode if host
    // composition forgets to run the bearer middleware.
    let services: Arc<dyn RebornServicesApi> = Arc::new(StubServices::default());
    let router = webui_v2_router(WebUiV2State::new(services));

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/threads")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"client_action_id":"act-1"}"#))
                .expect("request"),
        )
        .await
        .expect("oneshot");

    // axum's `Extension` extractor maps a missing extension to 500.
    assert_eq!(
        response.status(),
        StatusCode::INTERNAL_SERVER_ERROR,
        "missing caller extension must fail closed, not bypass auth"
    );

    // Drain the body to make sure no facade method was hit before the
    // extractor failed.
    let _ = response.into_body().collect().await.expect("drain body");
}

// Regression for the "WS transport's projection payload + redacted
// error frame untested" review (Medium). The composition crate's WS
// caller-level test verifies the upgrade returns 101, but only a real
// WS connection that pumps frames can catch breakage in the
// per-envelope JSON serialization, cursor advancement on the
// `after_cursor` field, or the redacted error frame the handler emits
// on facade failure.
#[tokio::test]
async fn stream_events_ws_emits_projection_frames_and_redacted_error() {
    use futures::StreamExt;
    use tokio_tungstenite::tungstenite::Message as WsMessage;

    let services = Arc::new(StubServices::default());

    let envelope_a = make_projection_envelope("cursor:a", "hello");
    let envelope_b = make_projection_envelope("cursor:b", "world");
    services.enqueue_stream_events(Ok(RebornStreamEventsResponse {
        events: vec![envelope_a.clone(), envelope_b.clone()],
    }));
    // After draining the two real events, the next drain produces a
    // facade error so the handler exercises the redacted-error-frame +
    // close path before lifetime expiry.
    services.enqueue_stream_events(Err(RebornServicesError {
        code: RebornServicesErrorCode::Unavailable,
        kind: RebornServicesErrorKind::ServiceUnavailable,
        status_code: 503,
        retryable: true,
        field: None,
        validation_code: None,
    }));

    let router = router_with(services.clone());

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("local_addr");
    let serve_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });

    let url = format!("ws://{addr}/api/webchat/v2/threads/thread-x/ws");
    let (mut ws, response) = tokio::time::timeout(
        Duration::from_secs(5),
        tokio_tungstenite::connect_async(url),
    )
    .await
    .expect("ws connect within 5s")
    .expect("ws upgrade");
    assert_eq!(response.status().as_u16(), 101);

    // Read frames until we see both projection envelopes and the
    // redacted error frame, or the stream closes.
    let mut text_frames: Vec<String> = Vec::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    while std::time::Instant::now() < deadline && text_frames.len() < 3 {
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        match tokio::time::timeout(remaining, ws.next()).await {
            Ok(Some(Ok(WsMessage::Text(text)))) => text_frames.push(text.to_string()),
            Ok(Some(Ok(WsMessage::Close(_)))) | Ok(None) => break,
            Ok(Some(Ok(_))) => continue, // ignore ping/pong/binary
            Ok(Some(Err(_))) => break,
            Err(_) => break,
        }
    }
    let _ = ws.close(None).await;
    serve_handle.abort();

    assert!(
        text_frames.len() >= 3,
        "expected projection envelopes + error frame; got {} text frame(s): {:?}",
        text_frames.len(),
        text_frames,
    );

    // First two frames carry the projection envelopes, in order.
    let envelope_a_json: Value = serde_json::from_str(&text_frames[0]).expect("envelope a parses");
    let expected_a: Value = serde_json::to_value(&envelope_a).expect("envelope a value");
    assert_eq!(
        envelope_a_json, expected_a,
        "first WS frame must carry the first ProductOutboundEnvelope verbatim",
    );
    let envelope_b_json: Value = serde_json::from_str(&text_frames[1]).expect("envelope b parses");
    let expected_b: Value = serde_json::to_value(&envelope_b).expect("envelope b value");
    assert_eq!(envelope_b_json, expected_b);

    // Third frame is the redacted error payload — `error` code +
    // `retryable` flag only. No `detail`, `field`, `validation_code`,
    // or any internal diagnostic must leak through.
    let error_json: Value =
        serde_json::from_str(&text_frames[2]).expect("error frame parses as json");
    assert_eq!(error_json["error"], serde_json::json!("unavailable"));
    assert_eq!(error_json["retryable"], serde_json::json!(true));
    assert!(
        error_json.get("detail").is_none(),
        "redacted error frame must not carry server diagnostics",
    );
    assert!(error_json.get("field").is_none());
    assert!(error_json.get("validation_code").is_none());

    // The handler must have advanced `after_cursor` between the two
    // drains so the browser would resume from cursor:b on reconnect.
    let calls = services.stream_events_calls.lock().expect("lock").clone();
    assert!(
        calls.len() >= 2,
        "second poll must occur for the redacted-error path to fire",
    );
    assert_eq!(
        calls[1].after_cursor.as_ref(),
        Some(envelope_b.projection_cursor()),
        "second WS poll must advance after_cursor to the last emitted projection cursor",
    );
}

#[tokio::test]
async fn stream_events_ws_resumes_from_last_event_id_before_query_cursor() {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;

    let services = Arc::new(StubServices::default());
    services.enqueue_stream_events(Err(RebornServicesError {
        code: RebornServicesErrorCode::Unavailable,
        kind: RebornServicesErrorKind::ServiceUnavailable,
        status_code: 503,
        retryable: true,
        field: None,
        validation_code: None,
    }));

    let query_cursor = make_projection_envelope("cursor:query", "query");
    let header_cursor = make_projection_envelope("cursor:header", "header");
    let query_cursor_json =
        serde_json::to_string(query_cursor.projection_cursor()).expect("query cursor");
    let header_cursor_json =
        serde_json::to_string(header_cursor.projection_cursor()).expect("header cursor");

    let router = router_with(services.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("local_addr");
    let serve_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });

    let url = format!(
        "ws://{addr}/api/webchat/v2/threads/thread-x/ws?after_cursor={}",
        url_encode(&query_cursor_json)
    );
    let mut request = url.into_client_request().expect("ws request");
    request.headers_mut().insert(
        "Last-Event-ID",
        header_cursor_json.parse().expect("header cursor value"),
    );

    let (mut ws, response) = tokio::time::timeout(
        Duration::from_secs(5),
        tokio_tungstenite::connect_async(request),
    )
    .await
    .expect("ws connect within 5s")
    .expect("ws upgrade");
    assert_eq!(response.status().as_u16(), 101);

    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    loop {
        if !services
            .stream_events_calls
            .lock()
            .expect("lock")
            .is_empty()
        {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "WS handler did not call stream_events"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let _ = ws.close(None).await;
    serve_handle.abort();

    let calls = services.stream_events_calls.lock().expect("lock").clone();
    assert_eq!(
        calls[0].after_cursor.as_ref(),
        Some(header_cursor.projection_cursor()),
        "Last-Event-ID must win over ?after_cursor= for WS reconnects, matching SSE"
    );
}

// Regression for the WS-idle-close review (Medium): the WS drain
// loop must observe socket close immediately. Without this, an
// idle peer (closed tab, dropped network) leaves the loop polling
// the facade at the 1Hz cadence — its per-caller `SseSlot` stays
// reserved until `SSE_MAX_LIFETIME` (5 min). With the recv-aware
// select, a peer close releases the slot within one poll cycle.
//
// The test pins the budget at 1 stream per caller, opens a WS,
// closes the browser side, and asserts a subsequent WS upgrade from
// the same caller succeeds within ~2s (well under the 5-minute
// lifetime). If the loop didn't observe the close, the second
// upgrade would 429 for minutes.
#[tokio::test]
async fn stream_events_ws_releases_slot_on_peer_close() {
    use futures::SinkExt;

    let services: Arc<dyn RebornServicesApi> = Arc::new(StubServices::default());
    let router = webui_v2_router(WebUiV2State::with_sse_concurrency_limit(services, 1))
        .layer(axum::Extension(caller()));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("local_addr");
    let serve_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });

    let url = format!("ws://{addr}/api/webchat/v2/threads/thread-x/ws");

    // Open WS #1, send a Close frame, drop the client.
    let (mut ws_one, response) = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        tokio_tungstenite::connect_async(url.clone()),
    )
    .await
    .expect("ws connect within 5s")
    .expect("ws upgrade");
    assert_eq!(response.status().as_u16(), 101);
    let _ = ws_one
        .send(tokio_tungstenite::tungstenite::Message::Close(None))
        .await;
    drop(ws_one);

    // Wait briefly for the server-side WS task to observe the close
    // and release the slot. With the recv-aware select the slot
    // returns within one poll cycle; without it, it would be pinned
    // for SSE_MAX_LIFETIME.
    let recovered = tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            match tokio_tungstenite::connect_async(url.clone()).await {
                Ok(pair) => return pair,
                Err(_) => tokio::time::sleep(std::time::Duration::from_millis(50)).await,
            }
        }
    })
    .await
    .expect(
        "second WS upgrade must succeed within 3s after peer close \
         — the slot should have been released by the recv-aware select",
    );
    assert_eq!(
        recovered.1.status().as_u16(),
        HTTP_SWITCHING_PROTOCOLS,
        "second WS upgrade must complete once the slot has been released",
    );
    let mut ws_two = recovered.0;
    let _ = ws_two.close(None).await;
    serve_handle.abort();
}

#[tokio::test]
async fn list_tools_returns_capabilities() {
    let services: Arc<dyn RebornServicesApi> = Arc::new(StubServices::default());
    let router = router_with(services);

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/webchat/v2/tools")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");

    assert_eq!(response.status(), StatusCode::OK);

    let body_bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body bytes");
    let body: Value = serde_json::from_slice(&body_bytes).expect("json");

    assert!(body.get("capabilities").is_some());
    let capabilities = body["capabilities"].as_array().expect("capabilities array");
    assert_eq!(capabilities.len(), 2);

    // Verify first capability
    assert_eq!(capabilities[0]["id"], "web_search");
    assert_eq!(capabilities[0]["provider"], "builtin");
    assert_eq!(capabilities[0]["permission_mode"], "allowed");

    // Verify second capability
    assert_eq!(capabilities[1]["id"], "file_read");
    assert_eq!(capabilities[1]["permission_mode"], "prompt");
}

#[tokio::test]
async fn update_tool_permission_updates_capability() {
    let services: Arc<dyn RebornServicesApi> = Arc::new(StubServices::default());
    let router = router_with(services);

    let request_body = serde_json::json!({
        "capability_id": "web_search",
        "permission_mode": "denied"
    });

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/webchat/v2/tools/web_search/permission")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_vec(&request_body).expect("json")))
                .expect("request"),
        )
        .await
        .expect("response");

    assert_eq!(response.status(), StatusCode::OK);

    let body_bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body bytes");
    let body: Value = serde_json::from_slice(&body_bytes).expect("json");

    assert_eq!(body["capability_id"], "web_search");
    assert_eq!(body["permission_mode"], "denied");
    assert_eq!(body["updated"], true);
}

// ── Reduction-rule route contract ──────────────────────────────
//
// `.claude/rules/testing.md`: webchat-v2 routes gate a side effect (writes
// to the libSQL reduction-rule store), so a unit test on the stub method
// alone is not sufficient regression coverage. The tests below drive the
// actual `Router` against a `StubServices` facade so the dispatch table,
// path/body parsing, project_id extraction, and error mapping all get
// exercised — exactly what a real WebUI operator triggers.

/// Build the same router as `router_with`, but inject a caller that has
/// no `project_id`. Used to assert that the handler boundary rejects
/// per-project endpoints with `400 InvalidRequest` before delegating to
/// the facade (see `require_project_id`).
fn router_with_no_project(services: Arc<dyn RebornServicesApi>) -> Router {
    let caller_no_project = WebUiAuthenticatedCaller::new(
        TenantId::new("tenant-alpha").expect("tenant"),
        UserId::new("user-alpha").expect("user"),
        None,
        None,
    );
    webui_v2_router(WebUiV2State::new(services)).layer(axum::Extension(caller_no_project))
}

#[tokio::test]
async fn list_reduction_rules_dispatches_through_facade() {
    let services = Arc::new(StubServices::default());
    let canned = ReductionRulesResponse {
        project_id: "project-alpha".to_string(),
        rules: vec![ReductionRuleConfigView {
            id: "rt-noise".to_string(),
            rule_type: RuleType::Drop,
            params: serde_json::json!({"field": "noise"}),
            priority: 50,
        }],
    };
    *services.next_reduction_rules_response.lock().expect("lock") = Some(Ok(canned));

    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/webchat/v2/tokens/reduction-rules")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["project_id"], "project-alpha");
    assert_eq!(body["rules"].as_array().map(|a| a.len()), Some(1));
    assert_eq!(body["rules"][0]["id"], "rt-noise");

    let calls = services
        .list_reduction_rules_calls
        .lock()
        .expect("lock")
        .clone();
    assert_eq!(calls.len(), 1, "facade called exactly once");
    assert_eq!(
        calls[0].0.project_id.as_ref().map(|p| p.as_str()),
        Some("project-alpha")
    );
    // The handler must thread the operator's project_id to the trait, not
    // the caller's user_id. This guards against future regressions where
    // someone copies the tokens handler shape and crosses the wires.
    assert_eq!(calls[0].1, "project-alpha");
    assert_ne!(calls[0].1, "user-alpha");
}

#[tokio::test]
async fn replace_reduction_rules_dispatches_through_facade() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let request_body = serde_json::json!({
        "rules": [
            {
                "id": "rt-truncate-content",
                "rule_type": "truncate",
                "params": {"field": "content", "max_chars": 200},
                "priority": 100,
            },
            {
                "id": "rt-truncate-noise",
                "rule_type": "truncate",
                "params": {"field": "noise", "max_chars": REDUCTION_RULE_NOISE_MAX_CHARS},
                "priority": 200,
            },
        ],
    });

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/webchat/v2/tokens/reduction-rules")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_vec(&request_body).expect("json")))
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);

    let calls = services
        .replace_reduction_rules_calls
        .lock()
        .expect("lock")
        .clone();
    assert_eq!(calls.len(), 1, "facade called exactly once");
    assert_eq!(calls[0].rules.len(), 2);
    assert_eq!(calls[0].rules[0].id, "rt-truncate-content");
    assert_eq!(calls[0].rules[1].priority, 200);
}

#[tokio::test]
async fn author_reduction_rule_dispatches_through_facade() {
    let services = Arc::new(StubServices::default());
    let canned = AuthorReductionRuleResponse {
        rule: ReductionRuleConfigView {
            id: "rt-truncate-content-150".to_string(),
            rule_type: RuleType::Truncate,
            params: serde_json::json!({"field": "content", "max_chars": REDUCTION_RULE_CONTENT_MAX_CHARS}),
            priority: 100,
        },
        description: Some("shrink long content blocks".to_string()),
    };
    *services
        .next_author_reduction_rule_response
        .lock()
        .expect("lock") = Some(Ok(canned));
    let router = router_with(services.clone());

    let request_body = serde_json::json!({
        "rule_type": "truncate",
        "params": {"field": "content", "max_chars": REDUCTION_RULE_CONTENT_MAX_CHARS},
        "description": "shrink long content blocks",
    });

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/tokens/reduction-rules/author")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_vec(&request_body).expect("json")))
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["rule"]["id"], "rt-truncate-content-150");
    assert_eq!(body["rule"]["rule_type"], "truncate");
    assert_eq!(body["rule"]["params"]["field"], "content");
    assert_eq!(body["rule"]["params"]["max_chars"], 150);
    assert_eq!(body["rule"]["priority"], 100);
    assert_eq!(body["description"], "shrink long content blocks");

    let calls = services
        .author_reduction_rule_calls
        .lock()
        .expect("lock")
        .clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].rule_type, RuleType::Truncate);
    assert_eq!(
        calls[0].description.as_deref(),
        Some("shrink long content blocks"),
    );
}

#[tokio::test]
async fn reduction_rule_endpoints_reject_missing_project_id() {
    let services = Arc::new(StubServices::default());
    let router = router_with_no_project(services.clone());

    // GET, PUT, POST must all short-circuit with 400 at the handler
    // boundary; the facade must NOT see any of these calls because a
    // wildcard-bucket write would land rules in the wrong scope and the
    // orchestrator's `(project_id, user_id)` cache would never observe
    // them on subsequent turns. The handler guards project_id with
    // `require_project_id`; this test pins that guard.
    for (method, path, body) in [
        (Method::GET, "/api/webchat/v2/tokens/reduction-rules", None),
        (
            Method::PUT,
            "/api/webchat/v2/tokens/reduction-rules",
            Some(serde_json::json!({"rules": []})),
        ),
        (
            Method::POST,
            "/api/webchat/v2/tokens/reduction-rules/author",
            Some(serde_json::json!({
                "rule_type": "truncate",
                "params": {"field": "content", "max_chars": 100},
            })),
        ),
    ] {
        let method_str = method.as_str().to_string();
        let mut builder = Request::builder().method(method).uri(path);
        if body.is_some() {
            builder = builder.header("content-type", "application/json");
        }
        let body_bytes = body
            .map(|v| serde_json::to_vec(&v).expect("json"))
            .unwrap_or_default();
        let request = builder.body(Body::from(body_bytes)).expect("request");

        let response = router.clone().oneshot(request).await.expect("oneshot");
        assert_eq!(
            response.status(),
            StatusCode::BAD_REQUEST,
            "{method_str} {path} must reject no-project callers"
        );
        let body = read_json(response).await;
        assert_eq!(
            body["error"],
            serde_json::to_value(RebornServicesErrorCode::InvalidRequest)
                .expect("error code value"),
        );
    }

    assert_eq!(
        services
            .list_reduction_rules_calls
            .lock()
            .expect("lock")
            .len(),
        0,
        "facade must not be reached when caller has no project_id"
    );
    assert_eq!(
        services
            .replace_reduction_rules_calls
            .lock()
            .expect("lock")
            .len(),
        0,
    );
    assert_eq!(
        services
            .author_reduction_rule_calls
            .lock()
            .expect("lock")
            .len(),
        0,
    );
}

// ── Provider token-settings route contract ──────────────────────────────
//
// The HTTP handler in `handlers/tokens.rs` wires path extraction, body
// deserialization, caller injection, and service delegation. These tests
// drive the real `Router` against `StubServices` so the dispatch table and
// wire contract — not just the facade method — are covered.

#[tokio::test]
async fn get_provider_token_settings_dispatches_through_facade() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/webchat/v2/providers/anthropic/tokens")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["conversation_history"], 8000);
    assert_eq!(body["max_output"], 4096);

    let calls = services
        .get_token_settings_calls
        .lock()
        .expect("lock")
        .clone();
    assert_eq!(calls.len(), 1, "facade called exactly once");
    assert_eq!(
        calls[0].1, "anthropic",
        "provider_id must be threaded from path to facade"
    );
}

#[tokio::test]
async fn update_provider_token_settings_round_trips_body_and_provider_id() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let request_body = serde_json::json!({
        "conversation_history": TOKEN_SETTINGS_CONVERSATION_HISTORY,
        "max_output": TOKEN_SETTINGS_MAX_OUTPUT,
        "cache_retention": "short",
    });

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/webchat/v2/providers/ollama/tokens")
                .header("content-type", "application/json")
                .body(Body::from(serde_json::to_vec(&request_body).expect("json")))
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["conversation_history"], 6000);
    assert_eq!(body["max_output"], 2048);
    assert_eq!(body["cache_retention"], "short");

    let calls = services
        .update_token_settings_calls
        .lock()
        .expect("lock")
        .clone();
    assert_eq!(calls.len(), 1, "facade called exactly once");
    assert_eq!(
        calls[0].0, "ollama",
        "provider_id must be threaded from path to facade"
    );
    assert_eq!(calls[0].1.conversation_history, Some(6000));
    assert_eq!(calls[0].1.max_output, Some(2048));
    assert_eq!(calls[0].1.cache_retention.as_deref(), Some("short"));
}

#[tokio::test]
async fn update_provider_token_settings_propagates_facade_error() {
    let services = Arc::new(StubServices::default());
    *services.next_token_settings_response.lock().expect("lock") =
        Some(Err(service_unavailable_error(true)));
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/webchat/v2/providers/openai/tokens")
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    let body = read_json(response).await;
    assert_eq!(body["retryable"], true);
}

// ── Phase 6: Settings UI handler tests ────────────────────────────────────────

#[tokio::test]
async fn get_settings_skills_returns_ok() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/settings/skills")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert!(body["items"].is_array(), "items array present");
}

#[tokio::test]
async fn get_settings_tools_returns_ok() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/settings/tools")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert!(body["items"].is_array(), "items array present");
}

#[tokio::test]
async fn get_settings_extensions_returns_ok() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/settings/extensions")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn get_settings_actions_returns_ok() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/settings/actions")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn get_settings_orchestrators_returns_ok() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/settings/orchestrators")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn get_settings_scaffolds_returns_ok() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/settings/scaffolds")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn get_settings_component_dispatches_recipe_path_segments() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/settings/recipes/3f0f1a6c-1c3f-4a1b-9c6d-0b4a1f2e3d44")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["id"], "3f0f1a6c-1c3f-4a1b-9c6d-0b4a1f2e3d44");
    assert_eq!(body["class_code"], 21);
    assert_eq!(body["component"]["component_type"], "recipes");

    let calls = services
        .get_settings_component_calls
        .lock()
        .expect("lock")
        .clone();
    assert_eq!(
        calls,
        vec![(
            "recipes".to_string(),
            "3f0f1a6c-1c3f-4a1b-9c6d-0b4a1f2e3d44".to_string()
        )]
    );
}

/// The Q2 reject action must carry the operator's reason through to the
/// service layer — a rejection with no feedback tells the author nothing.
#[tokio::test]
async fn reject_component_forwards_operator_feedback() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/webchat/v2/components/22/pc-exec-demo/reject?project_id=default")
                .header("content-type", "application/json")
                .body(Body::from(
                    serde_json::json!({ "feedback": "body calls open() — forbidden at Q1" })
                        .to_string(),
                ))
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["new_status"], "rejected");

    let calls = services
        .update_component_validation_calls
        .lock()
        .expect("lock")
        .clone();
    assert_eq!(
        calls,
        vec![(
            22,
            "pc-exec-demo".to_string(),
            "rejected".to_string(),
            Some("body calls open() — forbidden at Q1".to_string()),
        )]
    );
}

#[tokio::test]
async fn get_settings_component_dispatches_python_code_path_segments() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/settings/python-code/8a5cd8e2-6f5a-4a0e-9a3d-7c1f5b2e9a10")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["component"]["component_type"], "python-code");

    let calls = services
        .get_settings_component_calls
        .lock()
        .expect("lock")
        .clone();
    assert_eq!(
        calls,
        vec![(
            "python-code".to_string(),
            "8a5cd8e2-6f5a-4a0e-9a3d-7c1f5b2e9a10".to_string()
        )]
    );
}

/// The detail route is a two-segment wildcard under `/api/settings`; the
/// static sibling paths must keep winning the match.
#[tokio::test]
async fn get_settings_component_does_not_shadow_static_settings_paths() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/settings/monty-vm/status")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    assert!(
        services
            .get_settings_component_calls
            .lock()
            .expect("lock")
            .is_empty(),
        "static path must not reach the component detail handler"
    );
}

#[tokio::test]
async fn get_settings_monty_vm_returns_ok() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/settings/monty-vm")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert!(body["settings"].is_object(), "settings object present");
    assert_eq!(body["settings"]["max_duration_secs"], 300);
}

#[tokio::test]
async fn put_settings_monty_vm_updates_settings() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/settings/monty-vm")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"max_duration_secs":600}"#))
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn post_settings_monty_vm_restart_returns_restarting() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/settings/monty-vm/restart")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"force":false}"#))
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["state"], "restarting");
}

#[tokio::test]
async fn get_settings_monty_vm_status_returns_running() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/settings/monty-vm/status")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["state"], "running");
}

#[tokio::test]
async fn put_chat_preference_persists_and_echoes_key_value() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());

    let response = router
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/api/chat/preferences/ai_before_user")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"value":true}"#))
                .expect("request"),
        )
        .await
        .expect("oneshot");

    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["key"], "ai_before_user");
    assert_eq!(body["value"], true);
}

#[tokio::test]
async fn wallet_challenge_and_completion_preserve_server_identity_and_signed_payload() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/llm/nearai/wallet/start")
                .header("content-type", "application/json")
                .body(Body::from(
                    r#"{"callback_url":"http://localhost/wallet-callback"}"#,
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let challenge = read_json(response).await;
    assert_eq!(challenge["nonce"].as_array().unwrap().len(), 32);
    let original = challenge["mutation_id"].as_str().unwrap();
    let mut body = serde_json::json!({"mutation_id":original,"account_id":"alice.near","public_key":"ed25519:fixture","signature":"private-signed-payload",
        "message":challenge["message"],"recipient":challenge["recipient"],"nonce":challenge["nonce"],"callback_url":challenge["callback_url"],"user_id":"foreign-user"});
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/llm/nearai/wallet")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let completed = read_json(response).await;
    assert_eq!(completed["mutation_receipt"]["mutation_id"], original);
    assert!(!completed.to_string().contains("private-signed-payload"));
    {
        let started = services.start_wallet_calls.lock().unwrap();
        assert_eq!(started[0].0, caller());
        assert_eq!(
            started[0].1.as_deref(),
            Some("http://localhost/wallet-callback")
        );
    }
    {
        let calls = services.complete_wallet_calls.lock().unwrap();
        assert_eq!(calls[0].0, caller());
        assert_eq!(calls[0].1.mutation_id.to_string(), original);
        assert_eq!(calls[0].1.signature, "private-signed-payload");
        assert!(!format!("{:?}", calls[0].1).contains("private-signed-payload"));
    }
    body.as_object_mut().unwrap().remove("mutation_id");
    let rejected = router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/llm/nearai/wallet")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(rejected.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(services.complete_wallet_calls.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn original_model_setup_job_route_passes_zero_and_exact_revision_to_existing_facade() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());
    for revision in [
        0,
        brassclaw_product_workflow::PREFIX_SETUP_MAX_EXACT_INTEGER,
    ] {
        let response=router.clone().oneshot(Request::builder().method(Method::GET).uri(format!("/api/webchat/v2/prefix-model-designs/{}/setups/{revision}/jobs/original-job","a".repeat(64))).body(Body::empty()).unwrap()).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let value = read_json(response).await;
        assert_eq!(value["target_kind"], "model_setup");
        assert_eq!(value["setup_revision"], revision.to_string());
        assert_eq!(value["internal_receipt"], "original literal result");
    }
    let calls = services.setup_job_calls.lock().unwrap();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].0, caller());
    assert_eq!(calls[0].1, "a".repeat(64));
    assert_eq!(calls[0].2, 0);
    assert_eq!(
        calls[1].2,
        brassclaw_product_workflow::PREFIX_SETUP_MAX_EXACT_INTEGER
    );
    assert_eq!(calls[0].3, "original-job");
}

#[tokio::test]
async fn codex_login_http_retains_original_set_active_payload_and_reads_only_requested_status() {
    let services = Arc::new(StubServices::default());
    let app = router_with(services.clone());
    let id = uuid::Uuid::new_v4();
    let payload = serde_json::json!({"mutation_id":id,"provider_id":"clicked-codex","expected_revision":7,
        "expected_selection_ref":"b".repeat(64),"model":"clicked-model","role":"sempai"});
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/llm/codex/login")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(payload.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["mutation_id"], id.to_string());
    assert_eq!(body["poll_interval_millis"], 713);
    {
        let calls = services.start_codex_calls.lock().unwrap();
        assert_eq!(calls.len(), 1);
        let call = &calls[0];
        assert_eq!(call.mutation_id, id);
        assert_eq!(call.provider_id, "clicked-codex");
        assert_eq!(call.expected_revision, Some(7));
        assert_eq!(call.expected_selection_ref, Some("b".repeat(64)));
        assert_eq!(call.model.as_deref(), Some("clicked-model"));
        assert_eq!(
            call.role,
            Some(brassclaw_product_workflow::ProviderRole::Sempai)
        );
    }
    let response = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/webchat/v2/llm/codex/login/{id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["mutation_id"], id.to_string());
    assert_eq!(body["disposition"], "published");
    assert_eq!(body["mutation_receipt"]["mutation_id"], id.to_string());
    assert_eq!(
        body["mutation_receipt"]["bootstrap_target"]["setup_revision"],
        "0"
    );
    assert_eq!(
        services.codex_status_calls.lock().unwrap().as_slice(),
        &[id]
    );
    assert_eq!(
        services.start_codex_calls.lock().unwrap().len(),
        1,
        "GET must not start/resume a flow"
    );
}

#[tokio::test]
async fn codex_login_http_rejects_missing_or_extra_request_fields_without_facade_call() {
    let services = Arc::new(StubServices::default());
    let app = router_with(services.clone());
    for payload in [
        serde_json::json!({}),
        serde_json::json!({"mutation_id":uuid::Uuid::new_v4(),"provider_id":"p","token":"not-a-request-field"}),
    ] {
        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/webchat/v2/llm/codex/login")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(payload.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
    assert!(services.start_codex_calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn pair_acceptance_http_retains_exact_original_identity_and_blocked_summary() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());
    let pair = serde_json::json!({"specification":"a".repeat(64),"pair_proposal":"b".repeat(64)});
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/api/webchat/v2/prefix-model-designs/proposals/{}/{}/acceptance",
                    "a".repeat(64),
                    "b".repeat(64)
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert!(read_json(response).await.is_null());
    let selection = serde_json::json!({"pair":pair,"evaluation":{"profile":"base-prompt","generation":"d".repeat(64)}});
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/prefix-model-designs/pair-acceptance/review")
                .header("content-type", "application/json")
                .body(Body::from(selection.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let summary = read_json(response).await;
    assert_eq!(summary["selection"], selection);
    assert_eq!(
        summary["release_blocked_reason"],
        "prefix.qualifiedDesignWorkflowRequired"
    );
    let decision = serde_json::json!({"selection":selection,"review_checksum":"c".repeat(64),"semantic_review":"original explicit operator statement"});
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/prefix-model-designs/pair-acceptance/reconcile")
                .header("content-type", "application/json")
                .body(Body::from(decision.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let original = read_json(response).await;
    assert_eq!(original["selection"], selection);
    assert_eq!(original["actor"], caller().user_id.to_string());
    assert_eq!(original["evidence"], "legacy_native_review");
    assert!(original.get("generation_qualification").is_none());
    assert!(original.get("serving_activated").is_none());
    let mut forged = decision.clone();
    forged["approved"] = serde_json::json!(true);
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/prefix-model-designs/pair-acceptance/reconcile")
                .header("content-type", "application/json")
                .body(Body::from(forged.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!(
                    "/api/webchat/v2/prefix-model-designs/proposals/{}/{}/acceptance",
                    "0".repeat(64),
                    "b".repeat(64)
                ))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        response.status(),
        StatusCode::SERVICE_UNAVAILABLE,
        "reader errors cannot become no design"
    );
    let response = router
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/webchat/v2/prefix-model-designs/pair-acceptance/approve")
                .header("content-type", "application/json")
                .body(Body::from(decision.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let approve_receipt = read_json(response).await;
    // Pair-only receipt must not carry generation_qualification or serving_activated.
    assert!(approve_receipt.get("generation_qualification").is_none());
    assert!(approve_receipt.get("serving_activated").is_none());
    assert!(approve_receipt.get("pair_acceptance").is_some());
    let calls = services.pair_acceptance_calls.lock().unwrap();
    assert_eq!(calls.len(), 5);
    assert!(calls.iter().all(|(who, _, _)| who == &caller()));
    assert_eq!(calls[0].2, pair);
    assert_eq!(calls[1].2, selection);
    assert_eq!(calls[2].2, decision);
    // calls[3] is the erroring get with spec=0s; calls[4] is the approve_pair decision.
    assert_eq!(calls[4].2, decision);
}

#[tokio::test]
async fn original_component_decision_http_uses_host_caller_and_refuses_posted_authority() {
    let services = Arc::new(StubServices::default());
    let router = router_with(services.clone());
    let id = uuid::Uuid::new_v4();
    let path = format!("/api/webchat/v2/component-review-submissions/{id}/decision");
    let decision = serde_json::json!({"decision_id":uuid::Uuid::new_v4(),"review_checksum":"c".repeat(64),
        "decision":"reject","semantic_review":"Reviewed the exact original interface, body and behavior expectations; revise the boundary contract."});
    for (field, value) in [
        ("human", serde_json::json!(true)),
        ("class_code", serde_json::json!(22)),
        ("reviewer", serde_json::to_value(caller()).unwrap()),
        ("mode", serde_json::json!("system_seed")),
    ] {
        let mut forged = decision.clone();
        forged[field] = value;
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(&path)
                    .header("content-type", "application/json")
                    .body(Body::from(forged.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
    assert!(
        services
            .component_human_decisions
            .lock()
            .unwrap()
            .is_empty()
    );
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(&path)
                .header("content-type", "application/json")
                .body(Body::from(decision.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = read_json(response).await;
    assert_eq!(body["submission_id"], id.to_string());
    assert_eq!(body["approval_id"], Value::Null);
    assert_eq!(body["catalogue_activated"], false);
    {
        let calls = services.component_human_decisions.lock().unwrap();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0], (caller(), id.to_string(), decision.clone()));
    }
    let missing = webui_v2_router(WebUiV2State::new(services.clone()))
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(&path)
                .header("content-type", "application/json")
                .body(Body::from(decision.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let unmounted = brassclaw_webui_v2::webui_v2_router_with_options(
        WebUiV2State::new(services.clone()),
        brassclaw_webui_v2::WebUiV2RouteOptions::without_llm_config_routes(),
    )
    .layer(axum::Extension(caller()))
    .oneshot(
        Request::builder()
            .method(Method::POST)
            .uri(&path)
            .header("content-type", "application/json")
            .body(Body::from(decision.to_string()))
            .unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(unmounted.status(), StatusCode::NOT_FOUND);
    assert_eq!(services.component_human_decisions.lock().unwrap().len(), 1);
    assert!(brassclaw_webui_v2::is_webui_v2_operator_route_id(
        brassclaw_webui_v2::WEBUI_V2_ROUTE_DECIDE_COMPONENT_REVIEW
    ));
}
