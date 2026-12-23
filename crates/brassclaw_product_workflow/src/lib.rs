//! Product-facing workflow facade for BrassClaw Reborn.
//!
//! `brassclaw_product_workflow` sits between product adapters and host-layer
//! Reborn services. It owns the product action orchestration so that adapters
//! (Web, API, CLI, Telegram, etc.) do not each reimplement binding resolution,
//! message staging, idempotency, busy/deferred handling, gate routing, mission
//! routing, and redacted acknowledgements.
//!
//! ## Key types
//!
//! - [`DefaultProductWorkflow`] — top-level orchestrator that implements
//!   [`brassclaw_product_adapters::ProductWorkflow`].
//! - [`InboundTurnService`] / [`DefaultInboundTurnService`] — the narrower
//!   user-message path that coordinates binding + turn submission.
//! - [`ConversationBindingService`] — resolves external adapter refs to
//!   canonical Reborn identifiers.
//! - [`ProductConversationBindingService`] — bridges product adapter bindings to
//!   `brassclaw_conversations` using trusted installation configuration for
//!   tenant/default scope selection.
//! - [`IdempotencyLedger`] — durable action deduplication port.
//! - [`InMemoryIdempotencyLedger`] — local-dev/test ledger with in-flight lease
//!   recovery semantics.
//! - [`ProductInboundAction`] — durable ledger record for inbound actions.

#![forbid(unsafe_code)]

mod action;
mod approval_interaction;
mod auth_continuation;
mod auth_interaction;
mod binding;
mod binding_ref;
mod clock;
mod command_dispatch;
mod commands;
mod conversation_binding;
mod error;
#[cfg(any(test, feature = "test-support"))]
mod fakes;
mod gate_state;
mod in_memory_ledger;
mod inbound_turn;
pub mod instance_tools;
mod ledger;
mod lifecycle;
mod outbound_delivery;
mod pg_safety_config_store;
mod policy;
mod pure_behavior_review;
mod reborn_services;
mod recipes;
pub use pure_behavior_review::{
    PureBehaviorCase, PureBehaviorPlanView, PureBehaviorPlannedCaseView, PureBehaviorSourceView,
    SubmitPureBehaviorPlanRequest,
};
mod reduction_rules;
mod safety_config;
mod safety_config_store;
mod settings;
mod token_settings;
mod token_settings_store;
mod webui_inbound;
mod workflow;

pub use action::{
    ActionDispatchKind, ActionFingerprintKey, ActionPhase, AuthRequestRef, LinkedThreadActionId,
    ProductActionId, ProductCommandName, ProductInboundAction, SourceBindingKey,
};
pub use approval_interaction::{
    ApprovalBlockedTurnRun, ApprovalGateRecord, ApprovalInteractionActionView,
    ApprovalInteractionDecision, ApprovalInteractionReadModel, ApprovalInteractionRejectionKind,
    ApprovalInteractionScope, ApprovalInteractionService, ApprovalLeaseTermsProvider,
    ApprovalResolutionPort, ApprovalResolverPort, ApprovalTurnRunLocator,
    DefaultApprovalInteractionService, ListPendingApprovalsRequest, ListPendingApprovalsResponse,
    PendingApprovalInteractionView, ResolveApprovalInteractionRequest,
    ResolveApprovalInteractionResponse, RunStateApprovalInteractionReadModel, approval_gate_ref,
    is_approval_gate_ref,
};
/// Concrete turn-gate resume dispatcher used by the Reborn composition crate to
/// bridge product-auth continuations into the workflow-owned turn boundary.
pub use auth_continuation::ProductAuthTurnGateResumeDispatcher;
pub use auth_interaction::{
    AuthCredentialAccountChoiceView, AuthGateRecord, AuthInteractionChallengeView,
    AuthInteractionDecision, AuthInteractionReadModel, AuthInteractionRejectionKind,
    AuthInteractionScope, AuthInteractionService, AuthInteractionStatus,
    DefaultAuthInteractionService, ListPendingAuthInteractionsRequest,
    ListPendingAuthInteractionsResponse, PendingAuthInteractionView, ResolveAuthInteractionRequest,
    ResolveAuthInteractionResponse, is_auth_gate_ref,
};
pub use binding::{
    ConversationBindingService, ProductConversationRouteKind, ResolveBindingRequest,
    ResolvedBinding, route_kind_for_inbound_payload,
};
pub use command_dispatch::{
    ProductCommandAdmission, ProductCommandAdmissionService, ProductCommandContext,
    ProductCommandService, RejectingProductCommandAdmissionService, RejectingProductCommandService,
};
pub use commands::{
    LifecycleProductCommandService, ProductCommand, ProductCommandDescriptor, ProductModelCommand,
    product_command_descriptors,
};
pub use conversation_binding::{
    ProductActorBindingPolicy, ProductActorUserResolutionRequest, ProductActorUserResolver,
    ProductConversationBindingService, ProductConversationRouteKey,
    ProductConversationSubjectRouteResolutionRequest, ProductConversationSubjectRouteResolver,
    ProductInstallationKey, ProductInstallationScope, StaticProductActorUserResolver,
    StaticProductInstallationResolver,
};
pub use error::{AuthContinuationRejectionKind, ProductWorkflowError};
#[cfg(any(test, feature = "test-support"))]
pub use fakes::{
    FakeBeforeInboundPolicy, FakeConversationBindingService, FakeIdempotencyLedger,
    FakeInboundTurnService, rejecting_reborn_services_error,
};
pub use in_memory_ledger::InMemoryIdempotencyLedger;
pub use inbound_turn::{
    DefaultInboundTurnService, InboundTurnOutcome, InboundTurnService, InboundUserMessageDispatch,
};
pub use ledger::{IdempotencyDecision, IdempotencyLedger};
pub use lifecycle::{
    LifecycleBlockerRef, LifecycleCommandKind, LifecycleExtensionCredentialRequirement,
    LifecycleExtensionCredentialSetup, LifecycleExtensionOnboarding, LifecycleExtensionRuntimeKind,
    LifecycleExtensionSource, LifecycleExtensionSummary, LifecycleInstalledExtensionSummary,
    LifecyclePackageId, LifecyclePackageKind, LifecyclePackageRef, LifecyclePhase,
    LifecycleProductAction, LifecycleProductContext, LifecycleProductFacade,
    LifecycleProductPayload, LifecycleProductResponse, LifecycleProductSurfaceContext,
    LifecycleReadinessBlocker, UnsupportedLifecycleProductFacade,
};
// Product hosts use this outbound orchestration seam to wire outbound policy
// decisions to adapter rendering without reaching into module internals.
pub use outbound_delivery::{
    ProductOutboundDeliveryError, ProductOutboundDeliveryOutcome, ProductOutboundDeliveryRequest,
    ProductOutboundStatusUpdateFailure, ProductOutboundTargetResolver,
    VerifiedProductOutboundTargetMetadata, prepare_and_render_product_outbound,
};
pub use pg_safety_config_store::PgSafetyConfigStore;
pub use policy::{
    BeforeInboundPolicy, BeforeInboundPolicyOutcome, BeforeInboundPolicyRequest,
    NoopBeforeInboundPolicy,
};
pub use reborn_services::CapabilityPermissionStore;
pub use reborn_services::PureApprovalStore;
pub use reborn_services::{
    ActivatePrefixAcceptanceRequest, CapturePrefixModelRequest, ImportPrefixGenerationRequest,
    InterceptorConfigService, InterceptorConfigServiceError, InterceptorConfigSnapshot,
    MeasurePrefixRequest, PREFIX_SETUP_MAX_EXACT_INTEGER, PrefixAcceptanceDecision,
    PrefixAcceptanceReceipt, PrefixAcceptanceSelection, PrefixAcceptanceView, PrefixDesignProposal,
    PrefixEntry, PrefixGenerationDetail, PrefixGenerationSummary, PrefixJobDetail,
    PrefixJobMetadata, PrefixJobTarget, PrefixListResponse, PrefixModelArtifactDetail,
    PrefixModelArtifactFile, PrefixModelArtifactSet, PrefixModelDesignCatalogue,
    PrefixModelSetupDraft, PrefixModelSetupEdit, PrefixModelSetupField, PrefixModelSetupOrigin,
    PrefixModelSetupValue, PrefixModelSpecification, PrefixModelTarget,
    PrefixPairAcceptanceDecision, PrefixPairAcceptanceEvidence, PrefixPairAcceptanceReceipt,
    PrefixPairAcceptanceReference, PrefixPairAcceptanceSelection, PrefixPairAcceptanceView,
    PrefixPairCasePacket, PrefixPairConstructionProposal, PrefixRegenerateResponse,
    PrefixSourceInventory, PrefixSourceRegistration, PrefixTargetBindingReceipt, PrefixUsedSource,
    RegisterPrefixSourceRequest, RetainPrefixDesignProposalRequest,
    RetainPrefixModelArtifactsRequest, UpdateInterceptorConfigRequest,
    UpdatePrefixModelSetupDraftRequest, interceptor_config_unavailable,
    map_interceptor_config_error,
};
pub use recipes::{
    ActivateCatalogueRequest, ApproveAssociationRequest, AssociationApprovalResponse,
    AssociationReviewSelection, AssociationReviewView, CatalogueActivationReceipt,
    CatalogueActivationStatus, CataloguePublicationStatus, CatalogueRecipeSelection,
    CatalogueSourceComponent, CatalogueSourceExport, CatalogueWorkflowClass, ComponentAuditStatus,
    ComponentDeploymentPlan, ComponentFunctionReviewPartner, ComponentFunctionReviewPartnerReceipt,
    ComponentHumanReviewGates, ComponentHumanReviewQueueStatus, ComponentHumanReviewStatus,
    ComponentHumanReviewView, ComponentHumanReviewer, ComponentReviewDecision,
    ComponentReviewDecisionReceipt, ComponentReviewDecisionRequest,
    ComponentReviewSubmissionReceipt, ComponentReviewSubmissionView, ComponentRevisionHeadView,
    ComponentRevisionSelection, DeploymentSubjectPin, OriginalPureCaseReadiness,
    OriginalPureCaseStatus, OriginalPureCaseView, OriginalReviewBindingState,
    OriginalReviewBindingView, OutcomeKind, PostTurnReviewInspection, PostTurnReviewList,
    PostTurnReviewSummary, PrepareComponentDeploymentRequest, RecipeDeploymentSubject,
    RecipeDetail, RecipeKind, RecipeListRequest, RecipeListResponse, RecipeStore, RecipeStoreError,
    RecipeSummary, RecordOutcomeRequest, RecordOutcomeResponse, ReviewCheckerPrerequisiteView,
    ReviewDispositionReceipt, ReviewDispositionRequest, ReviewDispositionView,
    ReviewPhasePreparationView, ReviewPhaseQualificationStatus, ReviewPhaseQualificationView,
    ReviewPhaseWorkStatus, ReviewPhaseWorkView, ReviewQualificationOrigin,
    ReviewQualificationReference, ReviewQueueBindingStatus, ReviewReconciliationReceipt,
    ReviewReconciliationRequest, ReviewWorkStatus, ReviewWorkView, SubmitComponentReviewRequest,
    SubmitOriginalPureCaseRequest, ToolSkillDetail, ToolSkillListResponse, ToolSkillSummary,
    UpdateValidationStatusRequest, UpdateValidationStatusResponse, ValidationQueueCountResponse,
    ValidationQueueFilter, ValidationQueueItem, ValidationQueueListResponse, ValidationStatusValue,
};
pub use reduction_rules::{
    AuthorReductionRuleRequest, AuthorReductionRuleResponse, REDUCTION_RULES_MAX_PER_USER,
    ReductionRuleConfigTyped, ReductionRuleConfigView, ReductionRuleStore, ReductionRuleStoreError,
    ReductionRuleValidationError, ReductionRulesRequest, ReductionRulesResponse, RuleType,
    sort_for_storage,
};
pub use safety_config::{SafetyConfigResponse, SafetyEntry, UpdateSafetyConfigRequest};
pub use safety_config_store::{SafetyCategory, SafetyConfigStore};
pub use settings::{
    CONFIG_ALLOWED_PREFIXES, ChatPreferenceStore, ConfigStore, ConfigStoreError,
    DEFAULT_MONTY_HEAP_BYTES, IntentInputListResponse, IntentInputRow, IntentInputsStore,
    McpServerActionResponse, McpServerService, McpServerServiceError, McpServerSettings,
    McpServerSettingsResponse, McpServerStartRequest, McpServerState, McpServerStatusResponse,
    MontyBudgetUptake, MontyExecutionLimitsStatus, MontyMemoryBudgetStatus, MontyMemoryMode,
    MontyMemoryPolicy, MontyRecipeBudgetStatus, MontyTaskBudgetStatus, MontyVmRestartRequest,
    MontyVmRestartResponse, MontyVmSettings, MontyVmSettingsError, MontyVmSettingsResponse,
    MontyVmSettingsStore, MontyVmState, MontyVmStatusResponse, SecuritySettingsError,
    SecuritySettingsStore, SettingsComponentDetail, SettingsComponentGraph,
    SettingsComponentGraphEdge, SettingsComponentGraphNode, SettingsComponentSummary,
    SettingsComponentType, SettingsConfigResponse, SettingsListResponse, SettingsListingError,
    SettingsListingService, UpdateChatPreferenceRequest, UpdateChatPreferenceResponse,
    UpdateMcpServerSettingsRequest, UpdateMontyVmSettingsRequest, UpdateSettingRequest,
    UpdateSettingResponse, UpsertIntentInputRequest, default_monty_vm_settings,
};
pub use token_settings::{TokenSettingsResponse, UpdateTokenSettingsRequest};
pub use token_settings_store::TokenSettingsStore;
// Projection/event types that route handlers need to thread through SSE
// (parse the resume cursor, render browser-safe event payloads). Re-exported
// so `brassclaw_webui_v2` consumes them via the facade crate and does not need
// a direct dependency on `brassclaw_product_adapters` — the single-facade
// boundary is enforced by `brassclaw_architecture`.
pub use brassclaw_llm::ProviderRole;
// The security-settings wire DTO is turns-native (`SecurityModeConfig`), but
// `brassclaw_webui_v2` consumes turns types through this facade crate (it only
// depends on `brassclaw_turns` as a dev-dependency). Re-export so the route
// handler can name the same type the `RebornServicesApi` methods return.
pub use brassclaw_product_adapters::{
    AuthPromptView, CapabilityActivityStatusView, CapabilityActivityView,
    CapabilityDisplayPreviewView, FinalReplyView, GatePromptView, ProductOutboundEnvelope,
    ProductOutboundPayload, ProductProjectionItem, ProductProjectionState, ProductWorkSummaryPhase,
    ProgressKind, ProgressUpdateView, ProjectionCursor,
};
pub use brassclaw_turns::run_profile::SecurityModeConfig;
pub use reborn_services::{
    AUTOMATION_LIST_DEFAULT_PAGE_SIZE, AUTOMATION_LIST_MAX_PAGE_SIZE, AutomationProductFacade,
    AutomationStateAction, CodexLoginDisposition, CodexLoginStart, CodexLoginStatus,
    ConnectableChannelsProductFacade, DocusItem, DocusListResponse, DocusStore,
    ExtensionCredentialPrepareRequest, ExtensionCredentialReferenceRequest,
    ExtensionCredentialSetupService, ExtensionCredentialStatusRequest,
    ExtensionCredentialSubmitRequest, ExtensionCredentialTarget, ExtensionManualTokenCompletion,
    ExtensionManualTokenOriginal, ExtensionManualTokenSetupReceipt, LlmActiveSelection,
    LlmConfigService, LlmConfigServiceError, LlmConfigSnapshot, LlmModelsResult, LlmProbeRequest,
    LlmProbeResult, LlmProviderView, NativeAccessLifetime, NativeAccessStatus, NativeAccountStatus,
    NativeAuthCapability, NativeProviderAuthStatus, NativeRefreshOriginalStatus,
    NativeRefreshStatus, NativeRegistrationStatus, NearAiAuthProvider, NearAiLoginRequest,
    NearAiLoginStart, NearAiWalletLoginRequest, NearAiWalletLoginResult, NearAiWalletLoginStart,
    NearAiWalletLoginStartRequest, OutboundPreferencesProductFacade, ProductAgentBoundCaller,
    ProviderMutationReceipt, ProviderTokenBudgetView, RebornAutomationInfo,
    RebornAutomationRunHistoryResponse, RebornAutomationRunRecord, RebornAutomationRunStatus,
    RebornAutomationSource, RebornAutomationState, RebornCancelRunResponse, RebornCapabilityInfo,
    RebornChannelConnectAction, RebornChannelConnectStrategy, RebornConnectableChannelInfo,
    RebornConnectableChannelListResponse, RebornCreateAutomationResponse,
    RebornCreateThreadResponse, RebornDeleteAutomationResponse, RebornDeleteThreadRequest,
    RebornDeleteThreadResponse, RebornExtensionActionResponse, RebornExtensionCredentialSetup,
    RebornExtensionInfo, RebornExtensionListResponse, RebornExtensionOnboardingPayload,
    RebornExtensionOnboardingState, RebornExtensionRegistryEntry, RebornExtensionRegistryResponse,
    RebornExtensionSetupField, RebornExtensionSetupSecret, RebornFireAutomationNowResponse,
    RebornGetAutomationResponse, RebornGetRunStateRequest, RebornGetRunStateResponse,
    RebornListAutomationsResponse, RebornListCapabilitiesResponse, RebornListThreadsResponse,
    RebornOutboundDeliveryModality, RebornOutboundDeliveryTargetCapabilities,
    RebornOutboundDeliveryTargetChannel, RebornOutboundDeliveryTargetDescription,
    RebornOutboundDeliveryTargetDisplayName, RebornOutboundDeliveryTargetId,
    RebornOutboundDeliveryTargetListResponse, RebornOutboundDeliveryTargetOption,
    RebornOutboundDeliveryTargetSummary, RebornOutboundPreferencesResponse,
    RebornResolveGateResponse, RebornResumeGateResponse, RebornServices, RebornServicesApi,
    RebornServicesError, RebornServicesErrorCode, RebornServicesErrorKind,
    RebornSetOutboundPreferencesRequest, RebornSetupExtensionResponse, RebornStreamEventsRequest,
    RebornStreamEventsResponse, RebornSubmitTurnResponse, RebornTimelineRequest,
    RebornTimelineResponse, RebornUpdateAutomationResponse,
    RebornUpdateCapabilityPermissionRequest, RebornUpdateCapabilityPermissionResponse,
    SetActiveLlmRequest, StaticConnectableChannelsProductFacade,
    UnsupportedAutomationProductFacade, UnsupportedOutboundPreferencesProductFacade,
    UpdateDocusRequest, UpsertLlmProviderRequest, WebUiCreateAutomationRequest,
    WebUiExtensionManualTokenReferenceRequest, WebUiExtensionManualTokenSetupRequest,
    WebUiExtensionManualTokenSubmitRequest, WebUiSetAutomationStateRequest,
    WebUiUpdateAutomationRequest, extension_manual_token_label,
};

pub use webui_inbound::{
    WebUiAuthenticatedCaller, WebUiCancelReason, WebUiCancelRunRequest, WebUiCreateThreadRequest,
    WebUiExtensionSetupPayload, WebUiGateResolution, WebUiInboundCommand,
    WebUiInboundValidationCode, WebUiInboundValidationError, WebUiListAutomationsRequest,
    WebUiListThreadsRequest, WebUiResolveGateRequest, WebUiSendMessageRequest,
    WebUiSetupExtensionRequest,
};
pub use workflow::DefaultProductWorkflow;
