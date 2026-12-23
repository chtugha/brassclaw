use std::{sync::Arc, time::Instant};

use async_trait::async_trait;
use brassclaw_extensions::{CapabilityManifest, ExtensionError};
use brassclaw_host_api::Timestamp;
use brassclaw_host_api::{
    CapabilityId, EffectKind, HostApiError, PermissionMode, ResourceScope, ResourceUsage,
    RuntimeDispatchErrorKind,
};
use brassclaw_triggers::{
    TriggerCompletionPolicy, TriggerError, TriggerId, TriggerRecord, TriggerRepository,
    TriggerRunRecord, TriggerSchedule, TriggerSourceKind, TriggerState, TriggerUpdatePatch,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    FirstPartyCapabilityError, FirstPartyCapabilityHandler, FirstPartyCapabilityRegistry,
    FirstPartyCapabilityRequest, FirstPartyCapabilityResult,
};

use super::{
    FIRST_PARTY_MAX_OUTPUT_BYTES, bounded_input_size, bounded_output_bytes,
    first_party_capability_manifest, input_error, resource_profile,
};

const TRIGGER_LIST_LIMIT: usize = 100;

pub const TRIGGER_CREATE_CAPABILITY_ID: &str = "builtin.trigger_create";
pub const TRIGGER_LIST_CAPABILITY_ID: &str = "builtin.trigger_list";
pub const TRIGGER_REMOVE_CAPABILITY_ID: &str = "builtin.trigger_remove";
pub const TRIGGER_GET_CAPABILITY_ID: &str = "builtin.trigger_get";
pub const TRIGGER_UPDATE_CAPABILITY_ID: &str = "builtin.trigger_update";
pub const TRIGGER_SET_STATE_CAPABILITY_ID: &str = "builtin.trigger_set_state";
pub const TRIGGER_RUN_HISTORY_CAPABILITY_ID: &str = "builtin.trigger_run_history";

pub(super) fn manifests() -> Result<Vec<CapabilityManifest>, ExtensionError> {
    Ok(vec![
        first_party_capability_manifest(
            TRIGGER_CREATE_CAPABILITY_ID,
            "Create a caller-scoped scheduled trigger",
            vec![EffectKind::DispatchCapability, EffectKind::ExternalWrite],
            PermissionMode::Ask,
            resource_profile(),
        )?,
        first_party_capability_manifest(
            TRIGGER_LIST_CAPABILITY_ID,
            "List scheduled triggers owned by the current caller scope",
            vec![EffectKind::DispatchCapability],
            PermissionMode::Allow,
            resource_profile(),
        )?,
        first_party_capability_manifest(
            TRIGGER_REMOVE_CAPABILITY_ID,
            "Remove a caller-scoped scheduled trigger",
            vec![EffectKind::DispatchCapability, EffectKind::ExternalWrite],
            PermissionMode::Ask,
            resource_profile(),
        )?,
        first_party_capability_manifest(
            TRIGGER_GET_CAPABILITY_ID,
            "Get a caller-scoped scheduled trigger by ID",
            vec![EffectKind::DispatchCapability],
            PermissionMode::Allow,
            resource_profile(),
        )?,
        first_party_capability_manifest(
            TRIGGER_UPDATE_CAPABILITY_ID,
            "Update a caller-scoped scheduled trigger",
            vec![EffectKind::DispatchCapability, EffectKind::ExternalWrite],
            PermissionMode::Ask,
            resource_profile(),
        )?,
        first_party_capability_manifest(
            TRIGGER_SET_STATE_CAPABILITY_ID,
            "Pause or resume a caller-scoped scheduled trigger",
            vec![EffectKind::DispatchCapability, EffectKind::ExternalWrite],
            PermissionMode::Ask,
            resource_profile(),
        )?,
        first_party_capability_manifest(
            TRIGGER_RUN_HISTORY_CAPABILITY_ID,
            "Get run history for a caller-scoped scheduled trigger",
            vec![EffectKind::DispatchCapability],
            PermissionMode::Allow,
            resource_profile(),
        )?,
    ])
}

pub(super) fn insert_handlers(
    registry: &mut FirstPartyCapabilityRegistry,
    repository: Arc<dyn TriggerRepository>,
) -> Result<(), HostApiError> {
    insert_handlers_with_create_hook(registry, repository, Arc::new(NoopTriggerCreateHook))
}

pub(super) fn insert_handlers_with_create_hook(
    registry: &mut FirstPartyCapabilityRegistry,
    repository: Arc<dyn TriggerRepository>,
    create_hook: Arc<dyn TriggerCreateHook>,
) -> Result<(), HostApiError> {
    insert_trigger_handlers(
        registry,
        Arc::new(TriggerManagementToolHandler {
            repository,
            create_hook,
            clock: Arc::new(SystemTriggerManagementClock),
        }),
    )
}

#[cfg(any(test, feature = "test-support"))]
pub(super) fn insert_handlers_with_clock(
    registry: &mut FirstPartyCapabilityRegistry,
    repository: Arc<dyn TriggerRepository>,
    clock: Arc<dyn TriggerManagementClock>,
) -> Result<(), HostApiError> {
    insert_trigger_handlers(
        registry,
        Arc::new(TriggerManagementToolHandler {
            repository,
            create_hook: Arc::new(NoopTriggerCreateHook),
            clock,
        }),
    )
}

fn insert_trigger_handlers(
    registry: &mut FirstPartyCapabilityRegistry,
    handler: Arc<TriggerManagementToolHandler>,
) -> Result<(), HostApiError> {
    registry.insert_handler(
        CapabilityId::new(TRIGGER_CREATE_CAPABILITY_ID)?,
        handler.clone(),
    );
    registry.insert_handler(
        CapabilityId::new(TRIGGER_LIST_CAPABILITY_ID)?,
        handler.clone(),
    );
    registry.insert_handler(
        CapabilityId::new(TRIGGER_REMOVE_CAPABILITY_ID)?,
        handler.clone(),
    );
    registry.insert_handler(
        CapabilityId::new(TRIGGER_GET_CAPABILITY_ID)?,
        handler.clone(),
    );
    registry.insert_handler(
        CapabilityId::new(TRIGGER_UPDATE_CAPABILITY_ID)?,
        handler.clone(),
    );
    registry.insert_handler(
        CapabilityId::new(TRIGGER_SET_STATE_CAPABILITY_ID)?,
        handler.clone(),
    );
    registry.insert_handler(
        CapabilityId::new(TRIGGER_RUN_HISTORY_CAPABILITY_ID)?,
        handler,
    );
    Ok(())
}

#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub trait TriggerManagementClock: Send + Sync {
    fn now(&self) -> Result<Timestamp, FirstPartyCapabilityError>;
}

#[cfg(not(any(test, feature = "test-support")))]
trait TriggerManagementClock: Send + Sync {
    fn now(&self) -> Result<Timestamp, FirstPartyCapabilityError>;
}

#[async_trait]
pub trait TriggerCreateHook: Send + Sync {
    async fn after_trigger_persisted(&self, record: &TriggerRecord) -> Result<(), TriggerError>;
}

#[derive(Debug)]
struct NoopTriggerCreateHook;

#[async_trait]
impl TriggerCreateHook for NoopTriggerCreateHook {
    async fn after_trigger_persisted(&self, _record: &TriggerRecord) -> Result<(), TriggerError> {
        Ok(())
    }
}

#[derive(Debug)]
struct SystemTriggerManagementClock;

impl TriggerManagementClock for SystemTriggerManagementClock {
    fn now(&self) -> Result<Timestamp, FirstPartyCapabilityError> {
        crate::clock::now()
            .ok_or_else(|| FirstPartyCapabilityError::new(RuntimeDispatchErrorKind::Backend))
    }
}

struct TriggerManagementToolHandler {
    repository: Arc<dyn TriggerRepository>,
    create_hook: Arc<dyn TriggerCreateHook>,
    clock: Arc<dyn TriggerManagementClock>,
}

#[async_trait]
impl FirstPartyCapabilityHandler for TriggerManagementToolHandler {
    async fn dispatch(
        &self,
        request: FirstPartyCapabilityRequest,
    ) -> Result<FirstPartyCapabilityResult, FirstPartyCapabilityError> {
        bounded_input_size(request.capability_id.as_str(), &request.input)?;
        let started = Instant::now();
        let output = match request.capability_id.as_str() {
            TRIGGER_CREATE_CAPABILITY_ID => {
                create_trigger(
                    &*self.repository,
                    &*self.create_hook,
                    &request.scope,
                    request.input,
                    self.clock.now()?,
                )
                .await?
            }
            TRIGGER_LIST_CAPABILITY_ID => {
                list_triggers(&*self.repository, &request.scope, request.input).await?
            }
            TRIGGER_REMOVE_CAPABILITY_ID => {
                remove_trigger(&*self.repository, &request.scope, request.input).await?
            }
            TRIGGER_GET_CAPABILITY_ID => {
                get_trigger(&*self.repository, &request.scope, request.input).await?
            }
            TRIGGER_UPDATE_CAPABILITY_ID => {
                update_trigger(&*self.repository, &request.scope, request.input).await?
            }
            TRIGGER_SET_STATE_CAPABILITY_ID => {
                set_trigger_state(&*self.repository, &request.scope, request.input).await?
            }
            TRIGGER_RUN_HISTORY_CAPABILITY_ID => {
                run_history(&*self.repository, &request.scope, request.input).await?
            }
            _ => {
                return Err(FirstPartyCapabilityError::new(
                    RuntimeDispatchErrorKind::UndeclaredCapability,
                ));
            }
        };
        let output_bytes = bounded_output_bytes(&output, FIRST_PARTY_MAX_OUTPUT_BYTES)?;
        Ok(FirstPartyCapabilityResult::new(
            output,
            elapsed_usage_with_bytes(started, output_bytes),
        ))
    }
}

#[derive(Deserialize)]
struct TriggerCreateInput {
    name: String,
    prompt: String,
    cron: String,
    #[serde(default)]
    completion_policy: Option<String>,
}

#[derive(Deserialize)]
struct TriggerGetInput {
    trigger_id: String,
}

#[derive(Deserialize)]
struct TriggerUpdateInput {
    trigger_id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    cron: Option<String>,
    #[serde(default)]
    prompt: Option<String>,
    #[serde(default)]
    completion_policy: Option<String>,
}

#[derive(Deserialize)]
struct TriggerSetStateInput {
    trigger_id: String,
    state: String,
}

#[derive(Deserialize)]
struct TriggerRunHistoryInput {
    trigger_id: String,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Deserialize)]
struct TriggerRemoveInput {
    trigger_id: String,
}

#[derive(Deserialize)]
struct TriggerListInput {
    limit: Option<usize>,
}

async fn create_trigger(
    repository: &dyn TriggerRepository,
    create_hook: &dyn TriggerCreateHook,
    scope: &ResourceScope,
    input: Value,
    now: Timestamp,
) -> Result<Value, FirstPartyCapabilityError> {
    let input: TriggerCreateInput = serde_json::from_value(input).map_err(|_| input_error())?;
    let schedule = TriggerSchedule::cron(input.cron).map_err(trigger_input_error)?;
    let next_run_at = next_run_at_for_schedule(&schedule, now)?;
    let completion_policy = match input.completion_policy.as_deref() {
        Some("complete_after_first_fire") => TriggerCompletionPolicy::CompleteAfterFirstFire,
        _ => TriggerCompletionPolicy::Recurring,
    };
    let record = TriggerRecord {
        trigger_id: TriggerId::new(),
        tenant_id: scope.tenant_id.clone(),
        creator_user_id: scope.user_id.clone(),
        agent_id: scope.agent_id.clone(),
        project_id: scope.project_id.clone(),
        name: input.name,
        source: TriggerSourceKind::Schedule,
        schedule,
        completion_policy,
        prompt: input.prompt,
        state: TriggerState::Scheduled,
        next_run_at,
        last_run_at: None,
        last_fired_slot: None,
        last_status: None,
        active_fire_slot: None,
        active_run_ref: None,
        created_at: now,
    };
    record.validate().map_err(trigger_input_error)?;
    repository
        .upsert_trigger(record.clone())
        .await
        .map_err(|error| trigger_repository_error("upsert_trigger", error))?;
    if let Err(error) = create_hook.after_trigger_persisted(&record).await {
        let hook_error = trigger_create_hook_error("after_trigger_persisted", error);
        if let Err(remove_error) = repository
            .remove_trigger(record.tenant_id.clone(), record.trigger_id)
            .await
        {
            return Err(trigger_create_rollback_error(
                "remove_trigger",
                remove_error,
            ));
        }
        return Err(hook_error);
    }
    Ok(json!({
        "trigger": trigger_output(&record),
    }))
}

async fn list_triggers(
    repository: &dyn TriggerRepository,
    scope: &ResourceScope,
    input: Value,
) -> Result<Value, FirstPartyCapabilityError> {
    let input: TriggerListInput = serde_json::from_value(input).map_err(|_| input_error())?;
    let limit = input
        .limit
        .unwrap_or(TRIGGER_LIST_LIMIT)
        .min(TRIGGER_LIST_LIMIT);
    let records = repository
        .list_scoped_triggers(
            scope.tenant_id.clone(),
            scope.user_id.clone(),
            scope.agent_id.clone(),
            scope.project_id.clone(),
            limit,
        )
        .await
        .map_err(|error| trigger_repository_error("list_scoped_triggers", error))?
        .into_iter()
        .map(|record| trigger_output(&record))
        .collect::<Vec<_>>();
    Ok(json!({ "triggers": records }))
}

async fn remove_trigger(
    repository: &dyn TriggerRepository,
    scope: &ResourceScope,
    input: Value,
) -> Result<Value, FirstPartyCapabilityError> {
    let input: TriggerRemoveInput = serde_json::from_value(input).map_err(|_| input_error())?;
    let trigger_id = TriggerId::parse(&input.trigger_id).map_err(trigger_input_error)?;
    let removed = repository
        .remove_scoped_trigger(
            scope.tenant_id.clone(),
            scope.user_id.clone(),
            scope.agent_id.clone(),
            scope.project_id.clone(),
            trigger_id,
        )
        .await
        .map_err(|error| trigger_repository_error("remove_scoped_trigger", error))?;
    Ok(json!({
        "removed": removed.is_some(),
        "trigger": removed.as_ref().map(trigger_remove_output),
    }))
}

fn trigger_output(record: &TriggerRecord) -> Value {
    json!({
        "trigger_id": record.trigger_id.to_string(),
        "agent_id": record.agent_id.as_ref().map(|id| id.as_str()),
        "project_id": record.project_id.as_ref().map(|id| id.as_str()),
        "name": record.name,
        "prompt": record.prompt,
        "source": record.source,
        "schedule": record.schedule,
        "completion_policy": record.completion_policy,
        "state": record.state,
        "next_run_at": record.next_run_at,
        "last_run_at": record.last_run_at,
        "last_status": record.last_status,
        "is_active": record.has_active_fire(),
        "created_at": record.created_at,
    })
}

async fn get_trigger(
    repository: &dyn TriggerRepository,
    scope: &ResourceScope,
    input: Value,
) -> Result<Value, FirstPartyCapabilityError> {
    let input: TriggerGetInput = serde_json::from_value(input).map_err(|_| input_error())?;
    let trigger_id = TriggerId::parse(&input.trigger_id).map_err(trigger_input_error)?;
    let record = repository
        .get_trigger(scope.tenant_id.clone(), trigger_id)
        .await
        .map_err(|error| trigger_repository_error("get_trigger", error))?;
    match record {
        Some(record) => Ok(json!({ "trigger": trigger_output(&record) })),
        None => Ok(json!({ "trigger": null })),
    }
}

async fn update_trigger(
    repository: &dyn TriggerRepository,
    scope: &ResourceScope,
    input: Value,
) -> Result<Value, FirstPartyCapabilityError> {
    let input: TriggerUpdateInput = serde_json::from_value(input).map_err(|_| input_error())?;
    let trigger_id = TriggerId::parse(&input.trigger_id).map_err(trigger_input_error)?;

    let schedule = input
        .cron
        .map(TriggerSchedule::cron)
        .transpose()
        .map_err(trigger_input_error)?;

    let completion_policy = input.completion_policy.as_deref().map(|s| match s {
        "complete_after_first_fire" => TriggerCompletionPolicy::CompleteAfterFirstFire,
        _ => TriggerCompletionPolicy::Recurring,
    });

    let patch = TriggerUpdatePatch {
        name: input.name,
        schedule,
        prompt: input.prompt,
        completion_policy,
    };
    patch.validate().map_err(trigger_input_error)?;

    match repository
        .update_trigger(scope.tenant_id.clone(), trigger_id, patch)
        .await
        .map_err(|error| trigger_repository_error("update_trigger", error))?
    {
        Some(record) => Ok(json!({ "found": true, "trigger": trigger_output(&record) })),
        None => Ok(json!({ "found": false })),
    }
}

async fn set_trigger_state(
    repository: &dyn TriggerRepository,
    scope: &ResourceScope,
    input: Value,
) -> Result<Value, FirstPartyCapabilityError> {
    let input: TriggerSetStateInput = serde_json::from_value(input).map_err(|_| input_error())?;
    let trigger_id = TriggerId::parse(&input.trigger_id).map_err(trigger_input_error)?;
    let state = match input.state.as_str() {
        "paused" => TriggerState::Paused,
        "scheduled" => TriggerState::Scheduled,
        _ => return Err(input_error()),
    };

    match repository
        .set_trigger_state(scope.tenant_id.clone(), trigger_id, state)
        .await
        .map_err(|error| trigger_repository_error("set_trigger_state", error))?
    {
        Some(record) => Ok(json!({ "found": true, "trigger": trigger_output(&record) })),
        None => Ok(json!({ "found": false })),
    }
}

async fn run_history(
    repository: &dyn TriggerRepository,
    scope: &ResourceScope,
    input: Value,
) -> Result<Value, FirstPartyCapabilityError> {
    const MAX_RUN_HISTORY_LIMIT: usize = 50;
    let input: TriggerRunHistoryInput = serde_json::from_value(input).map_err(|_| input_error())?;
    let trigger_id = TriggerId::parse(&input.trigger_id).map_err(trigger_input_error)?;
    let limit = input.limit.unwrap_or(20).min(MAX_RUN_HISTORY_LIMIT);
    let runs: Vec<Value> = repository
        .list_trigger_runs(scope.tenant_id.clone(), trigger_id, limit)
        .await
        .map_err(|error| trigger_repository_error("list_trigger_runs", error))?
        .into_iter()
        .map(run_record_output)
        .collect();
    Ok(json!({ "runs": runs }))
}

fn run_record_output(record: TriggerRunRecord) -> Value {
    json!({
        "run_id": record.run_id,
        "fire_slot": record.fire_slot,
        "started_at": record.started_at,
        "finished_at": record.finished_at,
        "status": record.status,
    })
}

fn trigger_remove_output(record: &TriggerRecord) -> Value {
    json!({
        "trigger_id": record.trigger_id.to_string(),
        "name": record.name,
    })
}

fn next_run_at_for_schedule(
    schedule: &TriggerSchedule,
    now: Timestamp,
) -> Result<Timestamp, FirstPartyCapabilityError> {
    schedule
        .next_slot_after(now)
        .map_err(trigger_input_error)?
        .ok_or_else(input_error)
}

fn trigger_input_error(error: TriggerError) -> FirstPartyCapabilityError {
    tracing::debug!(
        runtime_dispatch_error_kind = %RuntimeDispatchErrorKind::InputEncode,
        trigger_error_kind = trigger_error_kind(&error),
        "trigger management capability input validation failed"
    );
    input_error()
}

fn trigger_repository_error(
    repository_operation: &'static str,
    error: TriggerError,
) -> FirstPartyCapabilityError {
    tracing::debug!(
        runtime_dispatch_error_kind = %RuntimeDispatchErrorKind::Backend,
        repository_operation,
        trigger_error_kind = trigger_error_kind(&error),
        "trigger management capability repository operation failed"
    );
    FirstPartyCapabilityError::new(RuntimeDispatchErrorKind::Backend)
}

fn trigger_create_hook_error(
    hook_operation: &'static str,
    error: TriggerError,
) -> FirstPartyCapabilityError {
    tracing::debug!(
        runtime_dispatch_error_kind = %RuntimeDispatchErrorKind::Backend,
        hook_operation,
        trigger_error_kind = trigger_error_kind(&error),
        "trigger management capability create hook failed"
    );
    FirstPartyCapabilityError::new(RuntimeDispatchErrorKind::Backend)
}

fn trigger_create_rollback_error(
    repository_operation: &'static str,
    error: TriggerError,
) -> FirstPartyCapabilityError {
    tracing::warn!(
        runtime_dispatch_error_kind = %RuntimeDispatchErrorKind::Backend,
        repository_operation,
        trigger_error_kind = trigger_error_kind(&error),
        error_kind = "trigger_create_rollback_failed",
        "trigger management capability create hook rollback failed"
    );
    FirstPartyCapabilityError::with_safe_summary(
        RuntimeDispatchErrorKind::Backend,
        "trigger create rollback failed after hook error",
    )
}

fn trigger_error_kind(error: &TriggerError) -> &'static str {
    match error {
        TriggerError::InvalidTriggerId { .. } => "invalid_trigger_id",
        TriggerError::InvalidFireIdentityComponent { .. } => "invalid_fire_identity_component",
        TriggerError::InvalidRecord { .. } => "invalid_record",
        TriggerError::InvalidPollerConfig { .. } => "invalid_poller_config",
        TriggerError::InvalidSchedule { .. } => "invalid_schedule",
        TriggerError::InvalidMaterialization { .. } => "invalid_materialization",
        TriggerError::Backend { .. } => "backend",
        TriggerError::NotFound => "not_found",
    }
}

fn elapsed_usage_with_bytes(started: Instant, output_bytes: u64) -> ResourceUsage {
    ResourceUsage {
        wall_clock_ms: started.elapsed().as_millis().try_into().unwrap_or(u64::MAX),
        output_bytes,
        ..ResourceUsage::default()
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn next_run_at_for_schedule_rejects_schedule_with_no_future_slot() {
        let future_year = crate::clock::now().unwrap().as_utc().year() + 1;
        let schedule = TriggerSchedule::cron(format!("0 0 8 * * * {future_year}"))
            .expect("future finite schedule is valid");
        let after_schedule_expires = format!("{}-01-01T00:00:00Z", future_year + 1)
            .parse()
            .unwrap();

        let error = next_run_at_for_schedule(&schedule, after_schedule_expires)
            .expect_err("exhausted schedule rejected");

        assert!(matches!(
            error,
            FirstPartyCapabilityError::Dispatch {
                kind: RuntimeDispatchErrorKind::InputEncode,
                ..
            }
        ));
    }
}
