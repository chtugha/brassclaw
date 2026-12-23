use std::{sync::Arc, time::Duration};

use brassclaw_host_api::Timestamp;
use brassclaw_host_api::{
    CapabilityGrant, CapabilityGrantId, CapabilityId, CapabilitySet, CorrelationId, EffectKind,
    ExecutionContext, ExtensionId, GrantConstraints, InvocationId, MountView, NetworkPolicy,
    Principal, ResourceEstimate, ResourceScope, RuntimeKind, TrustClass,
};
use brassclaw_host_runtime::{
    HostRuntime, HostRuntimeError, RuntimeCapabilityFailure, RuntimeCapabilityOutcome,
    RuntimeCapabilityRequest, RuntimeFailureKind, TRIGGER_CREATE_CAPABILITY_ID,
    TRIGGER_GET_CAPABILITY_ID, TRIGGER_LIST_CAPABILITY_ID, TRIGGER_REMOVE_CAPABILITY_ID,
    TRIGGER_RUN_HISTORY_CAPABILITY_ID, TRIGGER_SET_STATE_CAPABILITY_ID,
    TRIGGER_UPDATE_CAPABILITY_ID,
};
use brassclaw_product_workflow::{
    AutomationProductFacade, AutomationStateAction, ProductAgentBoundCaller, RebornAutomationInfo,
    RebornAutomationRunHistoryResponse, RebornAutomationRunRecord, RebornAutomationRunStatus,
    RebornAutomationSource, RebornAutomationState, RebornCreateAutomationResponse,
    RebornDeleteAutomationResponse, RebornFireAutomationNowResponse, RebornGetAutomationResponse,
    RebornServicesError, RebornServicesErrorCode, RebornServicesErrorKind,
    RebornUpdateAutomationResponse, WebUiCreateAutomationRequest, WebUiSetAutomationStateRequest,
    WebUiUpdateAutomationRequest,
};
use brassclaw_triggers::{
    TriggerFire, TriggerFireIdentity, TriggerId, TriggerPromptMaterializer, TriggerRepository,
    TriggerState, TrustedTriggerFireSubmitOutcome, TrustedTriggerFireSubmitter,
    TrustedTriggerSubmitRequest,
};
use brassclaw_trust::{AuthorityCeiling, EffectiveTrustClass, TrustDecision, TrustProvenance};

use serde::Deserialize;
use serde_json::{Value, json};

const AUTOMATION_BACKEND_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone)]
pub struct RebornWebuiAutomationFacade {
    host_runtime: Arc<dyn HostRuntime>,
    trigger_repository: Option<Arc<dyn TriggerRepository>>,
    trusted_submitter: Option<Arc<dyn TrustedTriggerFireSubmitter>>,
    materializer: Option<Arc<dyn TriggerPromptMaterializer>>,
    backend_timeout: Duration,
}

impl std::fmt::Debug for RebornWebuiAutomationFacade {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RebornWebuiAutomationFacade")
            .field("host_runtime", &"Arc<dyn HostRuntime>")
            .field("has_fire_deps", &self.trigger_repository.is_some())
            .finish()
    }
}

impl RebornWebuiAutomationFacade {
    pub(crate) fn new(host_runtime: Arc<dyn HostRuntime>) -> Self {
        Self {
            host_runtime,
            trigger_repository: None,
            trusted_submitter: None,
            materializer: None,
            backend_timeout: AUTOMATION_BACKEND_TIMEOUT,
        }
    }

    pub(crate) fn with_fire_deps(
        mut self,
        trigger_repository: Arc<dyn TriggerRepository>,
        trusted_submitter: Arc<dyn TrustedTriggerFireSubmitter>,
        materializer: Arc<dyn TriggerPromptMaterializer>,
    ) -> Self {
        self.trigger_repository = Some(trigger_repository);
        self.trusted_submitter = Some(trusted_submitter);
        self.materializer = Some(materializer);
        self
    }

    #[cfg(test)]
    fn with_backend_timeout(host_runtime: Arc<dyn HostRuntime>, backend_timeout: Duration) -> Self {
        Self {
            host_runtime,
            trigger_repository: None,
            trusted_submitter: None,
            materializer: None,
            backend_timeout,
        }
    }

    async fn invoke_trigger(
        &self,
        caller: ProductAgentBoundCaller,
        capability_id: &'static str,
        input: Value,
    ) -> Result<Value, RebornServicesError> {
        let context = trigger_execution_context(&caller, capability_id)?;
        let request = RuntimeCapabilityRequest::new(
            context,
            CapabilityId::new(capability_id).map_err(|_| internal_invariant())?,
            ResourceEstimate::default(),
            input,
            trigger_trust_decision()?,
        );

        match tokio::time::timeout(
            self.backend_timeout,
            self.host_runtime.invoke_capability(request),
        )
        .await
        {
            Err(_) => Err(services_error(
                RebornServicesErrorCode::Unavailable,
                RebornServicesErrorKind::ServiceUnavailable,
                503,
                true,
            )),
            Ok(Ok(RuntimeCapabilityOutcome::Completed(completed))) => Ok(completed.output),
            Ok(Ok(RuntimeCapabilityOutcome::ApprovalRequired(_))) => Err(services_error(
                RebornServicesErrorCode::Conflict,
                RebornServicesErrorKind::BlockedApproval,
                409,
                false,
            )),
            Ok(Ok(RuntimeCapabilityOutcome::AuthRequired(gate)))
                if gate.boundary == brassclaw_host_api::AuthDispatchBoundary::BeforeDispatch =>
            {
                Err(services_error(
                    RebornServicesErrorCode::Forbidden,
                    RebornServicesErrorKind::BlockedAuthentication,
                    403,
                    false,
                ))
            }
            // Do not offer account recovery as authorization to repeat a possibly
            // dispatched effect. The original outcome needs reconciliation.
            Ok(Ok(RuntimeCapabilityOutcome::AuthRequired(_))) => Err(services_error(
                RebornServicesErrorCode::Internal,
                RebornServicesErrorKind::Internal,
                500,
                false,
            )),
            Ok(Ok(RuntimeCapabilityOutcome::ResourceBlocked(_))) => Err(services_error(
                RebornServicesErrorCode::Unavailable,
                RebornServicesErrorKind::BlockedResource,
                503,
                true,
            )),
            Ok(Ok(RuntimeCapabilityOutcome::SpawnedProcess(_))) => Err(services_error(
                RebornServicesErrorCode::Unavailable,
                RebornServicesErrorKind::ServiceUnavailable,
                503,
                true,
            )),
            Ok(Ok(RuntimeCapabilityOutcome::Failed(failure))) => Err(map_runtime_failure(failure)),
            Ok(Ok(RuntimeCapabilityOutcome::Unknown(_))) => Err(services_error(
                RebornServicesErrorCode::Internal,
                RebornServicesErrorKind::Internal,
                500,
                false,
            )),
            Ok(Err(error)) => Err(map_host_runtime_error(error)),
        }
    }
}

#[async_trait::async_trait]
impl AutomationProductFacade for RebornWebuiAutomationFacade {
    async fn list_automations(
        &self,
        caller: ProductAgentBoundCaller,
        limit: usize,
    ) -> Result<Vec<RebornAutomationInfo>, RebornServicesError> {
        let output = self
            .invoke_trigger(
                caller,
                TRIGGER_LIST_CAPABILITY_ID,
                json!({
                    "limit": limit,
                }),
            )
            .await?;
        parse_list_automations_output(output)
    }

    async fn create_automation(
        &self,
        caller: ProductAgentBoundCaller,
        request: WebUiCreateAutomationRequest,
    ) -> Result<RebornCreateAutomationResponse, RebornServicesError> {
        let output = self
            .invoke_trigger(
                caller,
                TRIGGER_CREATE_CAPABILITY_ID,
                json!({
                    "name": request.name,
                    "cron": request.cron,
                    "prompt": request.prompt,
                    "completion_policy": request.completion_policy.unwrap_or_else(|| "recurring".to_string()),
                }),
            )
            .await?;
        let info = parse_single_automation_output(output)?;
        Ok(RebornCreateAutomationResponse { automation: info })
    }

    async fn get_automation(
        &self,
        caller: ProductAgentBoundCaller,
        automation_id: String,
    ) -> Result<RebornGetAutomationResponse, RebornServicesError> {
        let output = self
            .invoke_trigger(
                caller,
                TRIGGER_GET_CAPABILITY_ID,
                json!({ "trigger_id": automation_id }),
            )
            .await;
        match output {
            Ok(v) => {
                let info = parse_single_automation_output(v)?;
                Ok(RebornGetAutomationResponse {
                    automation: Some(info),
                })
            }
            Err(e) if e.status_code == 404 => Ok(RebornGetAutomationResponse { automation: None }),
            Err(e) => Err(e),
        }
    }

    async fn update_automation(
        &self,
        caller: ProductAgentBoundCaller,
        automation_id: String,
        request: WebUiUpdateAutomationRequest,
    ) -> Result<RebornUpdateAutomationResponse, RebornServicesError> {
        let mut body = serde_json::Map::new();
        body.insert("trigger_id".to_string(), json!(automation_id));
        if let Some(name) = request.name {
            body.insert("name".to_string(), json!(name));
        }
        if let Some(cron) = request.cron {
            body.insert("cron".to_string(), json!(cron));
        }
        if let Some(prompt) = request.prompt {
            body.insert("prompt".to_string(), json!(prompt));
        }
        if let Some(policy) = request.completion_policy {
            body.insert("completion_policy".to_string(), json!(policy));
        }
        let output = self
            .invoke_trigger(caller, TRIGGER_UPDATE_CAPABILITY_ID, Value::Object(body))
            .await;
        match output {
            Ok(v) => {
                let info = parse_single_automation_output(v)?;
                Ok(RebornUpdateAutomationResponse {
                    automation: Some(info),
                })
            }
            Err(e) if e.status_code == 404 => {
                Ok(RebornUpdateAutomationResponse { automation: None })
            }
            Err(e) => Err(e),
        }
    }

    async fn set_automation_state(
        &self,
        caller: ProductAgentBoundCaller,
        automation_id: String,
        request: WebUiSetAutomationStateRequest,
    ) -> Result<RebornUpdateAutomationResponse, RebornServicesError> {
        let state_str = match request.action {
            AutomationStateAction::Pause => "paused",
            AutomationStateAction::Resume => "scheduled",
        };
        let output = self
            .invoke_trigger(
                caller,
                TRIGGER_SET_STATE_CAPABILITY_ID,
                json!({
                    "trigger_id": automation_id,
                    "state": state_str,
                }),
            )
            .await;
        match output {
            Ok(v) => {
                let info = parse_single_automation_output(v)?;
                Ok(RebornUpdateAutomationResponse {
                    automation: Some(info),
                })
            }
            Err(e) if e.status_code == 404 => {
                Ok(RebornUpdateAutomationResponse { automation: None })
            }
            Err(e) => Err(e),
        }
    }

    async fn delete_automation(
        &self,
        caller: ProductAgentBoundCaller,
        automation_id: String,
    ) -> Result<RebornDeleteAutomationResponse, RebornServicesError> {
        let output = self
            .invoke_trigger(
                caller,
                TRIGGER_REMOVE_CAPABILITY_ID,
                json!({ "trigger_id": automation_id }),
            )
            .await;
        match output {
            Ok(_) => Ok(RebornDeleteAutomationResponse { deleted: true }),
            Err(e) if e.status_code == 404 => Ok(RebornDeleteAutomationResponse { deleted: false }),
            // 409 from has_active_fire propagates as-is
            Err(e) => Err(e),
        }
    }

    async fn fire_automation_now(
        &self,
        caller: ProductAgentBoundCaller,
        trigger_id_str: String,
    ) -> Result<RebornFireAutomationNowResponse, RebornServicesError> {
        let (repo, submitter, materializer) = match (
            &self.trigger_repository,
            &self.trusted_submitter,
            &self.materializer,
        ) {
            (Some(r), Some(s), Some(m)) => (r, s, m),
            _ => {
                return Err(services_error(
                    RebornServicesErrorCode::Unavailable,
                    RebornServicesErrorKind::ServiceUnavailable,
                    503,
                    true,
                ));
            }
        };
        let trigger_id = TriggerId::parse(&trigger_id_str).map_err(|_| {
            services_error(
                RebornServicesErrorCode::NotFound,
                RebornServicesErrorKind::NotFound,
                404,
                false,
            )
        })?;
        let record = repo
            .get_trigger(caller.tenant_id.clone(), trigger_id)
            .await
            .map_err(map_trigger_error)?
            .ok_or_else(|| {
                services_error(
                    RebornServicesErrorCode::NotFound,
                    RebornServicesErrorKind::NotFound,
                    404,
                    false,
                )
            })?;

        if record.state != TriggerState::Scheduled {
            return Err(services_error(
                RebornServicesErrorCode::Conflict,
                RebornServicesErrorKind::Conflict,
                409,
                false,
            ));
        }
        if record.has_active_fire() {
            return Err(services_error(
                RebornServicesErrorCode::Conflict,
                RebornServicesErrorKind::Conflict,
                409,
                false,
            ));
        }

        let fire_slot = crate::clock::observe().ok_or_else(|| {
            services_error(
                RebornServicesErrorCode::Unavailable,
                RebornServicesErrorKind::ServiceUnavailable,
                503,
                true,
            )
        })?;
        let identity = TriggerFireIdentity::new(caller.tenant_id.clone(), trigger_id, fire_slot);
        let fire = TriggerFire {
            identity,
            creator_user_id: caller.user_id.clone(),
            agent_id: Some(caller.agent_id.clone()),
            project_id: caller.project_id.clone(),
            prompt: record.prompt.clone(),
        };
        let materialized = materializer
            .materialize_prompt(fire.clone())
            .await
            .map_err(map_trigger_error)?;

        let request = TrustedTriggerSubmitRequest::new(fire, materialized, fire_slot);
        let outcome = submitter
            .submit_trusted_trigger_fire(request)
            .await
            .map_err(map_trigger_error)?;

        let run_ref = match outcome {
            TrustedTriggerFireSubmitOutcome::Accepted { run_id, .. } => run_id.to_string(),
            TrustedTriggerFireSubmitOutcome::Replayed {
                original_run_id, ..
            } => original_run_id.to_string(),
        };
        Ok(RebornFireAutomationNowResponse { run_ref })
    }

    async fn get_automation_run_history(
        &self,
        caller: ProductAgentBoundCaller,
        automation_id: String,
        limit: Option<u32>,
    ) -> Result<RebornAutomationRunHistoryResponse, RebornServicesError> {
        let effective_limit = limit.unwrap_or(20).min(100) as usize;
        let output = self
            .invoke_trigger(
                caller,
                TRIGGER_RUN_HISTORY_CAPABILITY_ID,
                json!({
                    "trigger_id": automation_id,
                    "limit": effective_limit,
                }),
            )
            .await?;
        parse_run_history_output(output)
    }
}

#[derive(Debug, Deserialize)]
struct RawAutomationListEnvelope {
    triggers: Vec<RawAutomationRecord>,
}

#[derive(Debug, Deserialize)]
struct RawAutomationRecord {
    trigger_id: String,
    name: String,
    schedule: RawAutomationSchedule,
    state: RebornAutomationState,
    #[serde(default)]
    next_run_at: Option<Timestamp>,
    #[serde(default)]
    last_run_at: Option<Timestamp>,
    #[serde(default)]
    last_status: Option<RebornAutomationRunStatus>,
    #[serde(default)]
    is_active: bool,
    #[serde(default)]
    created_at: Option<Timestamp>,
    #[serde(default)]
    prompt: Option<String>,
    #[serde(default)]
    completion_policy: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
enum RawAutomationSchedule {
    Cron {
        expression: String,
    },
    #[serde(other)]
    Unknown,
}

fn parse_list_automations_output(
    mut output: Value,
) -> Result<Vec<RebornAutomationInfo>, RebornServicesError> {
    sanitize_automation_list_output(&mut output);
    let envelope: RawAutomationListEnvelope = serde_json::from_value(output).map_err(|error| {
        tracing::debug!(
            error = %error,
            "malformed automation list output from host runtime"
        );
        internal_invariant()
    })?;
    Ok(envelope
        .triggers
        .into_iter()
        .filter_map(automation_info)
        .collect())
}

fn automation_info(record: RawAutomationRecord) -> Option<RebornAutomationInfo> {
    Some(RebornAutomationInfo {
        automation_id: record.trigger_id,
        name: record.name,
        source: automation_source(record.schedule)?,
        state: record.state,
        next_run_at: record.next_run_at,
        last_run_at: record.last_run_at,
        last_status: record.last_status,
        is_active: record.is_active,
        created_at: record.created_at,
        prompt: record.prompt,
        completion_policy: record.completion_policy,
    })
}

fn automation_source(schedule: RawAutomationSchedule) -> Option<RebornAutomationSource> {
    match schedule {
        RawAutomationSchedule::Cron { expression } => {
            Some(RebornAutomationSource::Schedule { cron: expression })
        }
        RawAutomationSchedule::Unknown => None,
    }
}

fn sanitize_automation_list_output(output: &mut Value) {
    let Some(triggers) = output.get_mut("triggers").and_then(Value::as_array_mut) else {
        return;
    };
    for trigger in triggers {
        let Some(trigger_object) = trigger.as_object_mut() else {
            continue;
        };
        let status = match trigger_object.get("last_status").and_then(Value::as_str) {
            Some("ok") => Value::String("ok".to_string()),
            Some("error") => Value::String("error".to_string()),
            _ => Value::Null,
        };
        let state = match trigger_object.get("state").and_then(Value::as_str) {
            Some(state) => Value::String(state.to_string()),
            None => Value::String("unknown".to_string()),
        };
        trigger_object.insert("last_status".to_string(), status);
        trigger_object.insert("state".to_string(), state);
    }
}

fn parse_single_automation_output(
    mut output: Value,
) -> Result<RebornAutomationInfo, RebornServicesError> {
    // Sanitize state/last_status the same way as the list output.
    if let Some(obj) = output.as_object_mut() {
        let status = match obj.get("last_status").and_then(Value::as_str) {
            Some("ok") => Value::String("ok".to_string()),
            Some("error") => Value::String("error".to_string()),
            _ => Value::Null,
        };
        let state = match obj.get("state").and_then(Value::as_str) {
            Some(state) => Value::String(state.to_string()),
            None => Value::String("unknown".to_string()),
        };
        obj.insert("last_status".to_string(), status);
        obj.insert("state".to_string(), state);
    }
    let record: RawAutomationRecord = serde_json::from_value(output).map_err(|error| {
        tracing::debug!(
            error = %error,
            "malformed single automation output from host runtime"
        );
        internal_invariant()
    })?;
    automation_info(record).ok_or_else(internal_invariant)
}

/// Parses the run history output from `triggers.run_history` capability.
fn parse_run_history_output(
    output: Value,
) -> Result<RebornAutomationRunHistoryResponse, RebornServicesError> {
    #[derive(Debug, serde::Deserialize)]
    struct RawRunHistoryEnvelope {
        runs: Vec<RawRunRecord>,
    }
    #[derive(Debug, serde::Deserialize)]
    struct RawRunRecord {
        run_id: String,
        #[serde(default)]
        fire_slot: Option<String>,
        started_at: String,
        #[serde(default)]
        finished_at: Option<String>,
        status: RebornAutomationRunStatus,
    }
    let envelope: RawRunHistoryEnvelope = serde_json::from_value(output).map_err(|error| {
        tracing::debug!(
            error = %error,
            "malformed run history output from host runtime"
        );
        internal_invariant()
    })?;
    let runs = envelope
        .runs
        .into_iter()
        .map(|r| RebornAutomationRunRecord {
            run_id: r.run_id,
            fire_slot: r.fire_slot,
            started_at: r.started_at,
            finished_at: r.finished_at,
            status: r.status,
        })
        .collect();
    Ok(RebornAutomationRunHistoryResponse { runs })
}

fn map_trigger_error(error: brassclaw_triggers::TriggerError) -> RebornServicesError {
    use brassclaw_triggers::TriggerError;
    match error {
        TriggerError::NotFound => services_error(
            RebornServicesErrorCode::NotFound,
            RebornServicesErrorKind::NotFound,
            404,
            false,
        ),
        TriggerError::InvalidRecord { .. }
        | TriggerError::InvalidTriggerId { .. }
        | TriggerError::InvalidSchedule { .. } => services_error(
            RebornServicesErrorCode::InvalidRequest,
            RebornServicesErrorKind::Validation,
            400,
            false,
        ),
        _ => services_error(
            RebornServicesErrorCode::Unavailable,
            RebornServicesErrorKind::ServiceUnavailable,
            503,
            true,
        ),
    }
}

fn trigger_execution_context(
    caller: &ProductAgentBoundCaller,
    capability_id: &str,
) -> Result<ExecutionContext, RebornServicesError> {
    let extension_id = automation_extension_id()?;
    let invocation_id = InvocationId::new();
    let resource_scope = ResourceScope {
        tenant_id: caller.tenant_id.clone(),
        user_id: caller.user_id.clone(),
        agent_id: Some(caller.agent_id.clone()),
        project_id: caller.project_id.clone(),
        thread_id: None,
        invocation_id,
    };
    let grants = CapabilitySet {
        grants: vec![CapabilityGrant {
            id: CapabilityGrantId::new(),
            capability: CapabilityId::new(capability_id).map_err(|_| internal_invariant())?,
            grantee: Principal::Extension(extension_id.clone()),
            issued_by: Principal::HostRuntime,
            constraints: GrantConstraints {
                allowed_effects: trigger_allowed_effects(),
                mounts: MountView::new(Vec::new()).map_err(|_| internal_invariant())?,
                network: NetworkPolicy::default(),
                secrets: Vec::new(),
                resource_ceiling: None,
                expires_at: None,
                max_invocations: None,
            },
        }],
    };
    let context = ExecutionContext {
        invocation_id,
        correlation_id: CorrelationId::new(),
        process_id: None,
        parent_process_id: None,
        tenant_id: caller.tenant_id.clone(),
        user_id: caller.user_id.clone(),
        agent_id: Some(caller.agent_id.clone()),
        project_id: caller.project_id.clone(),
        thread_id: None,
        extension_id,
        runtime: RuntimeKind::FirstParty,
        trust: TrustClass::UserTrusted,
        grants,
        mounts: MountView::new(Vec::new()).map_err(|_| internal_invariant())?,
        resource_scope,
    };
    context.validate().map_err(|_| internal_invariant())?;
    Ok(context)
}

fn trigger_trust_decision() -> Result<TrustDecision, RebornServicesError> {
    let evaluated_at = crate::clock::observe().ok_or_else(|| {
        services_error(
            RebornServicesErrorCode::Unavailable,
            RebornServicesErrorKind::ServiceUnavailable,
            503,
            true,
        )
    })?;
    Ok(TrustDecision {
        effective_trust: EffectiveTrustClass::user_trusted(),
        authority_ceiling: AuthorityCeiling {
            allowed_effects: trigger_allowed_effects(),
            max_resource_ceiling: None,
        },
        provenance: TrustProvenance::Default,
        evaluated_at,
    })
}

fn trigger_allowed_effects() -> Vec<EffectKind> {
    vec![EffectKind::DispatchCapability]
}

fn map_runtime_failure(failure: RuntimeCapabilityFailure) -> RebornServicesError {
    match failure.kind {
        RuntimeFailureKind::InvalidInput => services_error(
            RebornServicesErrorCode::InvalidRequest,
            RebornServicesErrorKind::Validation,
            400,
            false,
        ),
        RuntimeFailureKind::Authorization | RuntimeFailureKind::PolicyDenied => services_error(
            RebornServicesErrorCode::Forbidden,
            RebornServicesErrorKind::ParticipantDenied,
            403,
            false,
        ),
        RuntimeFailureKind::Cancelled => services_error(
            RebornServicesErrorCode::Conflict,
            RebornServicesErrorKind::Conflict,
            409,
            false,
        ),
        RuntimeFailureKind::Unavailable
        | RuntimeFailureKind::Backend
        | RuntimeFailureKind::Dispatcher
        | RuntimeFailureKind::Internal
        | RuntimeFailureKind::MissingRuntime
        | RuntimeFailureKind::Network
        | RuntimeFailureKind::Process
        | RuntimeFailureKind::Resource
        | RuntimeFailureKind::Transient
        | RuntimeFailureKind::Unknown
        | RuntimeFailureKind::OperationFailed
        | RuntimeFailureKind::OutputTooLarge
        | RuntimeFailureKind::InvalidOutput
        | _ => services_error(
            RebornServicesErrorCode::Unavailable,
            RebornServicesErrorKind::ServiceUnavailable,
            503,
            true,
        ),
    }
}

fn map_host_runtime_error(error: HostRuntimeError) -> RebornServicesError {
    match error {
        HostRuntimeError::InvalidRequest { .. } => services_error(
            RebornServicesErrorCode::Internal,
            RebornServicesErrorKind::Internal,
            500,
            false,
        ),
        HostRuntimeError::Unavailable { .. } => services_error(
            RebornServicesErrorCode::Unavailable,
            RebornServicesErrorKind::ServiceUnavailable,
            503,
            true,
        ),
    }
}

fn automation_extension_id() -> Result<ExtensionId, RebornServicesError> {
    ExtensionId::new("reborn.webui.automation").map_err(|_| internal_invariant())
}

fn services_error(
    code: RebornServicesErrorCode,
    kind: RebornServicesErrorKind,
    status_code: u16,
    retryable: bool,
) -> RebornServicesError {
    RebornServicesError {
        code,
        kind,
        status_code,
        retryable,
        field: None,
        validation_code: None,
    }
}

fn internal_invariant() -> RebornServicesError {
    RebornServicesError {
        code: RebornServicesErrorCode::Internal,
        kind: RebornServicesErrorKind::Internal,
        status_code: 500,
        retryable: false,
        field: None,
        validation_code: None,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use async_trait::async_trait;
    use brassclaw_host_api::{
        AgentId, ApprovalRequestId, ProcessId, ProjectId, SecretHandle, TenantId, TrustClass,
        UserId,
    };
    use brassclaw_host_runtime::{
        HostRuntime, HostRuntimeError, RuntimeApprovalGate, RuntimeAuthGate, RuntimeBlockedReason,
        RuntimeCapabilityCompleted, RuntimeCapabilityFailure, RuntimeCapabilityOutcome,
        RuntimeCapabilityRequest, RuntimeCapabilityUnknown, RuntimeFailureKind, RuntimeGateId,
        RuntimeProcessHandle, RuntimeResourceGate, TRIGGER_LIST_CAPABILITY_ID,
    };
    use brassclaw_product_workflow::{
        AutomationProductFacade, ProductAgentBoundCaller, RebornAutomationRunStatus,
        RebornAutomationSource, RebornAutomationState, RebornServicesErrorCode,
        RebornServicesErrorKind,
    };
    use serde_json::{Value, json};
    use tokio::sync::Mutex;

    use super::RebornWebuiAutomationFacade;

    #[tokio::test]
    async fn automation_facade_preserves_caller_scope_and_capability_path() {
        let runtime = Arc::new(RecordingHostRuntime::default());
        let facade = RebornWebuiAutomationFacade::new(runtime.clone());
        let caller = caller();

        let automations = facade
            .list_automations(caller.clone(), 25)
            .await
            .expect("trigger list output");

        assert_eq!(automations.len(), 1);
        assert_eq!(automations[0].automation_id, "trigger-listed");
        assert_eq!(
            automations[0].source,
            RebornAutomationSource::Schedule {
                cron: "0 9 * * *".to_string()
            }
        );
        assert_eq!(
            automations[0].last_status,
            Some(RebornAutomationRunStatus::Ok)
        );
        let request = runtime
            .requests
            .lock()
            .await
            .pop()
            .expect("runtime request");
        assert_eq!(request.capability_id.as_str(), TRIGGER_LIST_CAPABILITY_ID);
        assert_eq!(request.context.tenant_id, caller.tenant_id);
        assert_eq!(request.context.user_id, caller.user_id);
        assert_eq!(request.context.agent_id, Some(caller.agent_id.clone()));
        assert_eq!(request.context.project_id, caller.project_id);
        assert_eq!(request.context.resource_scope.tenant_id, caller.tenant_id);
        assert_eq!(request.context.resource_scope.user_id, caller.user_id);
        assert_eq!(
            request.context.resource_scope.agent_id,
            Some(caller.agent_id)
        );
        assert_eq!(request.context.resource_scope.project_id, caller.project_id);
        assert_eq!(request.context.trust, TrustClass::UserTrusted);
        assert_eq!(request.input["limit"], 25);
    }

    #[tokio::test]
    async fn automation_facade_rejects_malformed_trigger_list_output() {
        let facade = RebornWebuiAutomationFacade::new(Arc::new(OutputHostRuntime::new(json!({
            "unexpected": true
        }))));

        let error = facade
            .list_automations(caller(), 50)
            .await
            .expect_err("malformed automation output should fail closed");

        assert_eq!(error.code, RebornServicesErrorCode::Internal);
        assert_eq!(error.status_code, 500);
    }

    #[tokio::test]
    async fn automation_facade_rejects_non_array_trigger_list_output() {
        let facade = RebornWebuiAutomationFacade::new(Arc::new(OutputHostRuntime::new(json!({
            "triggers": {
                "trigger_id": "trigger-listed"
            }
        }))));

        let error = facade
            .list_automations(caller(), 50)
            .await
            .expect_err("malformed automation output should fail closed");

        assert_eq!(error.code, RebornServicesErrorCode::Internal);
        assert_eq!(error.status_code, 500);
    }

    #[tokio::test]
    async fn automation_facade_drops_unallowlisted_status_payloads() {
        let mut trigger =
            raw_automation("trigger-listed", "Daily status", "0 9 * * *", Some("error"))
                .as_object()
                .cloned()
                .expect("object trigger");
        trigger.insert(
            "last_status".to_string(),
            json!({"trace": "internal details", "secret": "token"}),
        );
        let facade = RebornWebuiAutomationFacade::new(Arc::new(OutputHostRuntime::new(json!({
            "triggers": [Value::Object(trigger)]
        }))));

        let automations = facade
            .list_automations(caller(), 50)
            .await
            .expect("list automations");

        assert_eq!(automations.len(), 1);
        assert_eq!(automations[0].last_status, None);
    }

    #[tokio::test]
    async fn automation_facade_parses_known_and_unknown_states() {
        let mut paused = raw_automation("trigger-paused", "Paused status", "0 9 * * *", Some("ok"))
            .as_object()
            .cloned()
            .expect("object trigger");
        paused.insert("state".to_string(), json!("paused"));
        let mut scheduled = raw_automation(
            "trigger-scheduled",
            "Scheduled status",
            "0 10 * * *",
            Some("ok"),
        )
        .as_object()
        .cloned()
        .expect("object trigger");
        scheduled.insert("state".to_string(), json!("scheduled"));
        let mut completed = raw_automation(
            "trigger-completed",
            "Completed status",
            "0 11 * * *",
            Some("ok"),
        )
        .as_object()
        .cloned()
        .expect("object trigger");
        completed.insert("state".to_string(), json!("completed"));
        let mut non_string = raw_automation(
            "trigger-non-string",
            "Malformed state",
            "0 12 * * *",
            Some("ok"),
        )
        .as_object()
        .cloned()
        .expect("object trigger");
        non_string.insert("state".to_string(), json!({"raw": "backend-only"}));
        let future = json!({
            "trigger_id": "trigger-future",
            "name": "Future status",
            "schedule": {"kind": "cron", "expression": "0 13 * * *"},
            "state": "future_state",
            "next_run_at": "2026-06-03T09:00:00Z",
            "last_run_at": null,
            "last_status": "ok",
            "is_active": true,
            "created_at": "2026-06-02T18:00:00Z"
        });
        let facade = RebornWebuiAutomationFacade::new(Arc::new(OutputHostRuntime::new(json!({
            "triggers": [
                Value::Object(paused),
                Value::Object(scheduled),
                Value::Object(completed),
                Value::Object(non_string),
                future
            ]
        }))));

        let automations = facade
            .list_automations(caller(), 50)
            .await
            .expect("list automations");

        assert_eq!(automations.len(), 5);
        assert_eq!(automations[0].state, RebornAutomationState::Paused);
        assert_eq!(automations[1].state, RebornAutomationState::Scheduled);
        assert_eq!(automations[2].state, RebornAutomationState::Completed);
        assert_eq!(automations[3].state, RebornAutomationState::Unknown);
        assert_eq!(automations[4].state, RebornAutomationState::Unknown);
    }

    #[tokio::test]
    async fn automation_facade_filters_unknown_future_sources() {
        let facade = RebornWebuiAutomationFacade::new(Arc::new(OutputHostRuntime::new(json!({
            "triggers": [
                raw_automation("trigger-schedule", "Daily status", "0 9 * * *", Some("ok")),
                {
                    "trigger_id": "trigger-webhook",
                    "name": "Future webhook",
                    "schedule": {"kind": "webhook"},
                    "state": "active",
                    "last_status": "ok",
                    "is_active": false
                }
            ]
        }))));

        let automations = facade
            .list_automations(caller(), 50)
            .await
            .expect("list automations");

        assert_eq!(automations.len(), 1);
        assert_eq!(automations[0].automation_id, "trigger-schedule");
    }

    #[tokio::test]
    async fn automation_facade_rejects_malformed_trigger_records() {
        let facade = RebornWebuiAutomationFacade::new(Arc::new(OutputHostRuntime::new(json!({
            "triggers": [{
                "name": "Missing trigger id",
                "schedule": {"kind": "cron", "expression": "0 9 * * *"},
                "state": "active",
                "last_status": "ok",
                "is_active": true
            }]
        }))));

        let error = facade
            .list_automations(caller(), 50)
            .await
            .expect_err("malformed record should fail closed");

        assert_eq!(error.code, RebornServicesErrorCode::Internal);
        assert_eq!(error.status_code, 500);
        assert!(!error.retryable);
    }

    #[tokio::test]
    async fn automation_facade_redacts_runtime_failure_messages() {
        let runtime = Arc::new(FailingHostRuntime::new(RuntimeFailureKind::Internal));
        let facade = RebornWebuiAutomationFacade::new(runtime);
        let caller = caller();

        let error = facade
            .list_automations(caller, 10)
            .await
            .expect_err("runtime failure should map to services error");

        assert_eq!(error.code, RebornServicesErrorCode::Unavailable);
        assert_eq!(error.kind, RebornServicesErrorKind::ServiceUnavailable);
        assert_eq!(error.status_code, 503);
        assert!(error.retryable);
        assert!(!format!("{error:?}").contains("redacted runtime details"));
    }

    #[tokio::test]
    async fn automation_facade_times_out_stalled_runtime() {
        let facade = RebornWebuiAutomationFacade::with_backend_timeout(
            Arc::new(HangingHostRuntime),
            std::time::Duration::from_millis(1),
        );

        let error = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            facade.list_automations(caller(), 10),
        )
        .await
        .expect("facade timeout should complete promptly")
        .expect_err("stalled runtime should time out");

        assert_eq!(error.code, RebornServicesErrorCode::Unavailable);
        assert_eq!(error.kind, RebornServicesErrorKind::ServiceUnavailable);
        assert_eq!(error.status_code, 503);
        assert!(error.retryable);
    }

    #[tokio::test]
    async fn automation_facade_maps_blocked_and_unknown_outcomes() {
        let capability_id =
            brassclaw_host_api::CapabilityId::new(TRIGGER_LIST_CAPABILITY_ID).expect("capability");
        let cases = [
            (
                RuntimeCapabilityOutcome::ApprovalRequired(RuntimeApprovalGate {
                    approval_request_id: ApprovalRequestId::new(),
                    capability_id: capability_id.clone(),
                    reason: RuntimeBlockedReason::ApprovalRequired,
                }),
                RebornServicesErrorCode::Conflict,
                RebornServicesErrorKind::BlockedApproval,
                409,
                false,
            ),
            (
                RuntimeCapabilityOutcome::AuthRequired(RuntimeAuthGate {
                    boundary: brassclaw_host_api::AuthDispatchBoundary::BeforeDispatch,
                    gate_id: RuntimeGateId::new(),
                    capability_id: capability_id.clone(),
                    reason: RuntimeBlockedReason::AuthRequired,
                    required_secrets: vec![SecretHandle::new("automation_token").expect("secret")],
                    credential_requirements: Vec::new(),
                }),
                RebornServicesErrorCode::Forbidden,
                RebornServicesErrorKind::BlockedAuthentication,
                403,
                false,
            ),
            (
                RuntimeCapabilityOutcome::ResourceBlocked(RuntimeResourceGate {
                    gate_id: RuntimeGateId::new(),
                    capability_id: capability_id.clone(),
                    reason: RuntimeBlockedReason::ResourceLimit,
                    estimate: brassclaw_host_api::ResourceEstimate::default(),
                }),
                RebornServicesErrorCode::Unavailable,
                RebornServicesErrorKind::BlockedResource,
                503,
                true,
            ),
            (
                RuntimeCapabilityOutcome::SpawnedProcess(RuntimeProcessHandle {
                    process_id: ProcessId::new(),
                    capability_id: capability_id.clone(),
                }),
                RebornServicesErrorCode::Unavailable,
                RebornServicesErrorKind::ServiceUnavailable,
                503,
                true,
            ),
            (
                RuntimeCapabilityOutcome::Unknown(RuntimeCapabilityUnknown {
                    capability_id,
                    kind: "future_outcome".to_string(),
                    message: Some("internal details".to_string()),
                }),
                RebornServicesErrorCode::Internal,
                RebornServicesErrorKind::Internal,
                500,
                false,
            ),
        ];

        for (outcome, code, kind, status_code, retryable) in cases {
            let facade =
                RebornWebuiAutomationFacade::new(Arc::new(OutcomeHostRuntime::new(outcome)));

            let error = facade
                .list_automations(caller(), 50)
                .await
                .expect_err("outcome should map to services error");

            assert_eq!(error.code, code);
            assert_eq!(error.kind, kind);
            assert_eq!(error.status_code, status_code);
            assert_eq!(error.retryable, retryable);
        }
    }

    #[tokio::test]
    async fn automation_facade_does_not_offer_auth_recovery_for_unresolved_effect() {
        for boundary in [
            brassclaw_host_api::AuthDispatchBoundary::DispatchAttempted,
            brassclaw_host_api::AuthDispatchBoundary::Unproven,
        ] {
            let outcome = RuntimeCapabilityOutcome::AuthRequired(RuntimeAuthGate {
                boundary,
                gate_id: RuntimeGateId::new(),
                capability_id: brassclaw_host_api::CapabilityId::new(TRIGGER_LIST_CAPABILITY_ID)
                    .unwrap(),
                reason: RuntimeBlockedReason::AuthRequired,
                required_secrets: Vec::new(),
                credential_requirements: Vec::new(),
            });
            let facade =
                RebornWebuiAutomationFacade::new(Arc::new(OutcomeHostRuntime::new(outcome)));
            let error = facade.list_automations(caller(), 50).await.unwrap_err();
            assert_eq!(error.code, RebornServicesErrorCode::Internal);
            assert_eq!(error.kind, RebornServicesErrorKind::Internal);
            assert_eq!(error.status_code, 500);
            assert!(!error.retryable);
        }
    }

    #[tokio::test]
    async fn automation_facade_maps_runtime_failure_branches() {
        let cases = [
            (
                RuntimeFailureKind::InvalidInput,
                RebornServicesErrorCode::InvalidRequest,
                RebornServicesErrorKind::Validation,
                400,
                false,
            ),
            (
                RuntimeFailureKind::Authorization,
                RebornServicesErrorCode::Forbidden,
                RebornServicesErrorKind::ParticipantDenied,
                403,
                false,
            ),
            (
                RuntimeFailureKind::PolicyDenied,
                RebornServicesErrorCode::Forbidden,
                RebornServicesErrorKind::ParticipantDenied,
                403,
                false,
            ),
            (
                RuntimeFailureKind::Cancelled,
                RebornServicesErrorCode::Conflict,
                RebornServicesErrorKind::Conflict,
                409,
                false,
            ),
        ];

        for (failure_kind, code, kind, status_code, retryable) in cases {
            let facade =
                RebornWebuiAutomationFacade::new(Arc::new(FailingHostRuntime::new(failure_kind)));

            let error = facade
                .list_automations(caller(), 10)
                .await
                .expect_err("runtime failure should map to services error");

            assert_eq!(error.code, code);
            assert_eq!(error.kind, kind);
            assert_eq!(error.status_code, status_code);
            assert_eq!(error.retryable, retryable);
        }
    }

    #[tokio::test]
    async fn automation_facade_maps_host_runtime_errors() {
        let cases = [
            (
                HostRuntimeError::invalid_request("bad runtime request"),
                RebornServicesErrorCode::Internal,
                RebornServicesErrorKind::Internal,
                500,
                false,
            ),
            (
                HostRuntimeError::unavailable("runtime down"),
                RebornServicesErrorCode::Unavailable,
                RebornServicesErrorKind::ServiceUnavailable,
                503,
                true,
            ),
        ];

        for (host_error, code, kind, status_code, retryable) in cases {
            let facade =
                RebornWebuiAutomationFacade::new(Arc::new(ErrorHostRuntime::new(host_error)));

            let error = facade
                .list_automations(caller(), 10)
                .await
                .expect_err("host runtime error should map to services error");

            assert_eq!(error.code, code);
            assert_eq!(error.kind, kind);
            assert_eq!(error.status_code, status_code);
            assert_eq!(error.retryable, retryable);
        }
    }

    fn caller() -> ProductAgentBoundCaller {
        ProductAgentBoundCaller {
            tenant_id: TenantId::new("tenant-alpha").expect("valid tenant"),
            user_id: UserId::new("user-alpha").expect("valid user"),
            agent_id: AgentId::new("agent-alpha").expect("valid agent"),
            project_id: Some(ProjectId::new("project-alpha").expect("valid project")),
        }
    }

    fn raw_automation(
        trigger_id: &str,
        name: impl Into<String>,
        cron: impl Into<String>,
        last_status: Option<&str>,
    ) -> Value {
        json!({
            "trigger_id": trigger_id,
            "name": name.into(),
            "schedule": {
                "kind": "cron",
                "expression": cron.into()
            },
            "state": "active",
            "next_run_at": "2026-06-03T09:00:00Z",
            "last_run_at": null,
            "last_status": last_status,
            "is_active": true,
            "created_at": "2026-06-02T18:00:00Z"
        })
    }

    struct RecordingHostRuntime {
        requests: Mutex<Vec<RuntimeCapabilityRequest>>,
    }

    impl Default for RecordingHostRuntime {
        fn default() -> Self {
            Self {
                requests: Mutex::new(Vec::new()),
            }
        }
    }

    #[async_trait]
    impl HostRuntime for RecordingHostRuntime {
        async fn invoke_capability(
            &self,
            request: RuntimeCapabilityRequest,
        ) -> Result<RuntimeCapabilityOutcome, HostRuntimeError> {
            self.requests.lock().await.push(request.clone());
            Ok(RuntimeCapabilityOutcome::Completed(Box::new(
                RuntimeCapabilityCompleted {
                    capability_id: request.capability_id,
                    output: json!({
                        "triggers": [
                            raw_automation(
                                "trigger-listed",
                                "Daily status",
                                "0 9 * * *",
                                Some("ok"),
                            )
                        ]
                    }),
                    display_preview: None,
                    usage: brassclaw_host_api::ResourceUsage::default(),
                },
            )))
        }

        async fn resume_capability(
            &self,
            _request: brassclaw_host_runtime::RuntimeCapabilityResumeRequest,
        ) -> Result<RuntimeCapabilityOutcome, HostRuntimeError> {
            unreachable!("resume capability is not used in automation facade tests")
        }

        async fn visible_capabilities(
            &self,
            _request: brassclaw_host_runtime::VisibleCapabilityRequest,
        ) -> Result<brassclaw_host_runtime::VisibleCapabilitySurface, HostRuntimeError> {
            unreachable!("visible capabilities are not used in automation facade tests")
        }

        async fn cancel_work(
            &self,
            _request: brassclaw_host_runtime::CancelRuntimeWorkRequest,
        ) -> Result<brassclaw_host_runtime::CancelRuntimeWorkOutcome, HostRuntimeError> {
            unreachable!("cancel work is not used in automation facade tests")
        }

        async fn runtime_status(
            &self,
            _request: brassclaw_host_runtime::RuntimeStatusRequest,
        ) -> Result<brassclaw_host_runtime::HostRuntimeStatus, HostRuntimeError> {
            unreachable!("runtime status is not used in automation facade tests")
        }

        async fn health(
            &self,
        ) -> Result<brassclaw_host_runtime::HostRuntimeHealth, HostRuntimeError> {
            unreachable!("health is not used in automation facade tests")
        }
    }

    struct OutputHostRuntime {
        output: Value,
    }

    impl OutputHostRuntime {
        fn new(output: Value) -> Self {
            Self { output }
        }
    }

    #[async_trait]
    impl HostRuntime for OutputHostRuntime {
        async fn invoke_capability(
            &self,
            request: RuntimeCapabilityRequest,
        ) -> Result<RuntimeCapabilityOutcome, HostRuntimeError> {
            Ok(RuntimeCapabilityOutcome::Completed(Box::new(
                RuntimeCapabilityCompleted {
                    capability_id: request.capability_id,
                    output: self.output.clone(),
                    display_preview: None,
                    usage: brassclaw_host_api::ResourceUsage::default(),
                },
            )))
        }

        async fn resume_capability(
            &self,
            _request: brassclaw_host_runtime::RuntimeCapabilityResumeRequest,
        ) -> Result<RuntimeCapabilityOutcome, HostRuntimeError> {
            unreachable!("resume capability is not used in automation facade tests")
        }

        async fn visible_capabilities(
            &self,
            _request: brassclaw_host_runtime::VisibleCapabilityRequest,
        ) -> Result<brassclaw_host_runtime::VisibleCapabilitySurface, HostRuntimeError> {
            unreachable!("visible capabilities are not used in automation facade tests")
        }

        async fn cancel_work(
            &self,
            _request: brassclaw_host_runtime::CancelRuntimeWorkRequest,
        ) -> Result<brassclaw_host_runtime::CancelRuntimeWorkOutcome, HostRuntimeError> {
            unreachable!("cancel work is not used in automation facade tests")
        }

        async fn runtime_status(
            &self,
            _request: brassclaw_host_runtime::RuntimeStatusRequest,
        ) -> Result<brassclaw_host_runtime::HostRuntimeStatus, HostRuntimeError> {
            unreachable!("runtime status is not used in automation facade tests")
        }

        async fn health(
            &self,
        ) -> Result<brassclaw_host_runtime::HostRuntimeHealth, HostRuntimeError> {
            unreachable!("health is not used in automation facade tests")
        }
    }

    struct FailingHostRuntime {
        kind: RuntimeFailureKind,
    }

    impl FailingHostRuntime {
        fn new(kind: RuntimeFailureKind) -> Self {
            Self { kind }
        }
    }

    struct OutcomeHostRuntime {
        outcome: RuntimeCapabilityOutcome,
    }

    impl OutcomeHostRuntime {
        fn new(outcome: RuntimeCapabilityOutcome) -> Self {
            Self { outcome }
        }
    }

    #[async_trait]
    impl HostRuntime for OutcomeHostRuntime {
        async fn invoke_capability(
            &self,
            _request: RuntimeCapabilityRequest,
        ) -> Result<RuntimeCapabilityOutcome, HostRuntimeError> {
            Ok(self.outcome.clone())
        }

        async fn resume_capability(
            &self,
            _request: brassclaw_host_runtime::RuntimeCapabilityResumeRequest,
        ) -> Result<RuntimeCapabilityOutcome, HostRuntimeError> {
            unreachable!("resume capability is not used in automation facade tests")
        }

        async fn visible_capabilities(
            &self,
            _request: brassclaw_host_runtime::VisibleCapabilityRequest,
        ) -> Result<brassclaw_host_runtime::VisibleCapabilitySurface, HostRuntimeError> {
            unreachable!("visible capabilities are not used in automation facade tests")
        }

        async fn cancel_work(
            &self,
            _request: brassclaw_host_runtime::CancelRuntimeWorkRequest,
        ) -> Result<brassclaw_host_runtime::CancelRuntimeWorkOutcome, HostRuntimeError> {
            unreachable!("cancel work is not used in automation facade tests")
        }

        async fn runtime_status(
            &self,
            _request: brassclaw_host_runtime::RuntimeStatusRequest,
        ) -> Result<brassclaw_host_runtime::HostRuntimeStatus, HostRuntimeError> {
            unreachable!("runtime status is not used in automation facade tests")
        }

        async fn health(
            &self,
        ) -> Result<brassclaw_host_runtime::HostRuntimeHealth, HostRuntimeError> {
            unreachable!("health is not used in automation facade tests")
        }
    }

    struct ErrorHostRuntime {
        error: HostRuntimeError,
    }

    impl ErrorHostRuntime {
        fn new(error: HostRuntimeError) -> Self {
            Self { error }
        }
    }

    #[async_trait]
    impl HostRuntime for ErrorHostRuntime {
        async fn invoke_capability(
            &self,
            _request: RuntimeCapabilityRequest,
        ) -> Result<RuntimeCapabilityOutcome, HostRuntimeError> {
            Err(self.error.clone())
        }

        async fn resume_capability(
            &self,
            _request: brassclaw_host_runtime::RuntimeCapabilityResumeRequest,
        ) -> Result<RuntimeCapabilityOutcome, HostRuntimeError> {
            unreachable!("resume capability is not used in automation facade tests")
        }

        async fn visible_capabilities(
            &self,
            _request: brassclaw_host_runtime::VisibleCapabilityRequest,
        ) -> Result<brassclaw_host_runtime::VisibleCapabilitySurface, HostRuntimeError> {
            unreachable!("visible capabilities are not used in automation facade tests")
        }

        async fn cancel_work(
            &self,
            _request: brassclaw_host_runtime::CancelRuntimeWorkRequest,
        ) -> Result<brassclaw_host_runtime::CancelRuntimeWorkOutcome, HostRuntimeError> {
            unreachable!("cancel work is not used in automation facade tests")
        }

        async fn runtime_status(
            &self,
            _request: brassclaw_host_runtime::RuntimeStatusRequest,
        ) -> Result<brassclaw_host_runtime::HostRuntimeStatus, HostRuntimeError> {
            unreachable!("runtime status is not used in automation facade tests")
        }

        async fn health(
            &self,
        ) -> Result<brassclaw_host_runtime::HostRuntimeHealth, HostRuntimeError> {
            unreachable!("health is not used in automation facade tests")
        }
    }

    struct HangingHostRuntime;

    #[async_trait]
    impl HostRuntime for HangingHostRuntime {
        async fn invoke_capability(
            &self,
            _request: RuntimeCapabilityRequest,
        ) -> Result<RuntimeCapabilityOutcome, HostRuntimeError> {
            std::future::pending().await
        }

        async fn resume_capability(
            &self,
            _request: brassclaw_host_runtime::RuntimeCapabilityResumeRequest,
        ) -> Result<RuntimeCapabilityOutcome, HostRuntimeError> {
            unreachable!("resume capability is not used in automation facade tests")
        }

        async fn visible_capabilities(
            &self,
            _request: brassclaw_host_runtime::VisibleCapabilityRequest,
        ) -> Result<brassclaw_host_runtime::VisibleCapabilitySurface, HostRuntimeError> {
            unreachable!("visible capabilities are not used in automation facade tests")
        }

        async fn cancel_work(
            &self,
            _request: brassclaw_host_runtime::CancelRuntimeWorkRequest,
        ) -> Result<brassclaw_host_runtime::CancelRuntimeWorkOutcome, HostRuntimeError> {
            unreachable!("cancel work is not used in automation facade tests")
        }

        async fn runtime_status(
            &self,
            _request: brassclaw_host_runtime::RuntimeStatusRequest,
        ) -> Result<brassclaw_host_runtime::HostRuntimeStatus, HostRuntimeError> {
            unreachable!("runtime status is not used in automation facade tests")
        }

        async fn health(
            &self,
        ) -> Result<brassclaw_host_runtime::HostRuntimeHealth, HostRuntimeError> {
            unreachable!("health is not used in automation facade tests")
        }
    }

    #[async_trait]
    impl HostRuntime for FailingHostRuntime {
        async fn invoke_capability(
            &self,
            request: RuntimeCapabilityRequest,
        ) -> Result<RuntimeCapabilityOutcome, HostRuntimeError> {
            Ok(RuntimeCapabilityOutcome::Failed(RuntimeCapabilityFailure {
                capability_id: request.capability_id,
                kind: self.kind,
                message: Some("redacted runtime details".to_string()),
            }))
        }

        async fn resume_capability(
            &self,
            _request: brassclaw_host_runtime::RuntimeCapabilityResumeRequest,
        ) -> Result<RuntimeCapabilityOutcome, HostRuntimeError> {
            unreachable!("resume capability is not used in automation facade tests")
        }

        async fn visible_capabilities(
            &self,
            _request: brassclaw_host_runtime::VisibleCapabilityRequest,
        ) -> Result<brassclaw_host_runtime::VisibleCapabilitySurface, HostRuntimeError> {
            unreachable!("visible capabilities are not used in automation facade tests")
        }

        async fn cancel_work(
            &self,
            _request: brassclaw_host_runtime::CancelRuntimeWorkRequest,
        ) -> Result<brassclaw_host_runtime::CancelRuntimeWorkOutcome, HostRuntimeError> {
            unreachable!("cancel work is not used in automation facade tests")
        }

        async fn runtime_status(
            &self,
            _request: brassclaw_host_runtime::RuntimeStatusRequest,
        ) -> Result<brassclaw_host_runtime::HostRuntimeStatus, HostRuntimeError> {
            unreachable!("runtime status is not used in automation facade tests")
        }

        async fn health(
            &self,
        ) -> Result<brassclaw_host_runtime::HostRuntimeHealth, HostRuntimeError> {
            unreachable!("health is not used in automation facade tests")
        }
    }
}
