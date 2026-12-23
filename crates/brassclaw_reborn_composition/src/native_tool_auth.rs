//! Lifecycle wait before the sole native Tool dispatch, using the existing
//! claimed Turn, original Auth owner and task credential view. No VM restart,
//! checkpoint, new account-head selection or resource/secret reservation.
use std::{
    sync::{Arc, Weak},
    time::{Duration, SystemTime},
};

use brassclaw_auth::{
    AuthFlowStatus, AuthGateRef, AuthProductScope, AuthProviderId, AuthSurface, ProviderScope,
};
use brassclaw_extensions::ExtensionInstallation;
use brassclaw_host_api::{
    AuthDispatchBoundary, ResourceScope, RuntimeCredentialAccountRequirement,
    RuntimeCredentialAccountSetup, RuntimeCredentialAuthRequirement,
    RuntimeCredentialRequirementSource, checked_timestamp_from_system_time,
};
use brassclaw_reborn::monty_task_host::MontyTaskHost;
use brassclaw_turns::run_profile::AgentLoopDriverError;
use brassclaw_turns::{
    GateRef, TurnRunRecord, TurnSpawnTreeStateStore, TurnStateDriverBox, TurnStatus,
    runner::{ClaimedTurnRun, TurnRunTransitionPort, native_auth::BlockNativeAuthRequest},
};

use crate::{
    auth::{RebornAuthCustodyState, RebornProductAuthServices},
    task_tool_credentials::{CapturedToolCredentials, ToolCredentialSourceOwner},
};

#[derive(Clone)]
pub(crate) enum CapturedInstallation {
    Pinned(Box<ExtensionInstallation>),
    Unavailable,
}

pub(crate) struct NativeToolAuthOwner {
    // The final Auth facade routes continuations to this runtime's coordinator.
    // Keep no strong catalogue -> Auth -> coordinator -> catalogue cycle.
    auth: Weak<RebornProductAuthServices>,
    turns: Arc<TurnStateDriverBox>,
    poll: Duration,
}

fn failed() -> AgentLoopDriverError {
    AgentLoopDriverError::Failed {
        reason_kind: "native_tool_auth_unavailable".into(),
    }
}

fn now() -> Result<brassclaw_host_api::Timestamp, AgentLoopDriverError> {
    checked_timestamp_from_system_time(SystemTime::now()).ok_or_else(failed)
}

impl NativeToolAuthOwner {
    pub(crate) fn new(
        auth: &Arc<RebornProductAuthServices>,
        sources: &ToolCredentialSourceOwner,
        turns: Arc<TurnStateDriverBox>,
        poll: Duration,
    ) -> Result<Arc<Self>, AgentLoopDriverError> {
        if auth.custody_status().state != RebornAuthCustodyState::Native
            || !auth.has_native_tool_auth_owner()
            || !sources.belongs_to(auth)
            || poll.is_zero()
        {
            return Err(failed());
        }
        Ok(Arc::new(Self {
            auth: Arc::downgrade(auth),
            turns,
            poll,
        }))
    }

    pub(crate) async fn capture_installation(
        &self,
        requirement: &RuntimeCredentialAccountRequirement,
    ) -> CapturedInstallation {
        let Some(auth) = self.auth.upgrade() else {
            return CapturedInstallation::Unavailable;
        };
        match auth.capture_native_tool_installation(requirement).await {
            Ok(installation) => CapturedInstallation::Pinned(Box::new(installation)),
            // Preserve inability/absence at task preparation. Waiting later
            // must not adopt a newly installed or differently selected package.
            Err(_) => CapturedInstallation::Unavailable,
        }
    }

    pub(crate) async fn check_installation_live(
        &self,
        scope: &AuthProductScope,
        requirement: &RuntimeCredentialAccountRequirement,
        installation: &ExtensionInstallation,
    ) -> Result<(), AgentLoopDriverError> {
        self.auth
            .upgrade()
            .ok_or_else(failed)?
            .check_native_tool_installation_live(scope, requirement, installation)
            .await
            .map_err(|_| failed())
    }

    fn verify_claim(
        record: &TurnRunRecord,
        claimed: &ClaimedTurnRun,
    ) -> Result<(), AgentLoopDriverError> {
        let observed = now()?;
        if record.run_id != claimed.state.run_id
            || record.scope != claimed.state.scope
            || record.runner_id != Some(claimed.runner_id)
            || record.lease_token != Some(claimed.lease_token)
            || record.source_binding_ref != claimed.state.source_binding_ref
            || record.reply_target_binding_ref != claimed.state.reply_target_binding_ref
            || record.checkpoint_id.is_some()
            || record
                .lease_expires_at
                .is_none_or(|expires| expires <= observed)
        {
            return Err(failed());
        }
        Ok(())
    }

    /// Only a still-live original native invocation may enter this wait. The
    /// final kernel call still performs all live policy, resource and secret
    /// checks once authentication has completed.
    pub(crate) async fn authenticate(
        &self,
        host: &Arc<MontyTaskHost>,
        scope: &ResourceScope,
        credentials: &CapturedToolCredentials,
        requirements: &[RuntimeCredentialAuthRequirement],
    ) -> Result<(), AgentLoopDriverError> {
        // The current TurnGate flow has one exact usage. Never partially grant
        // a multi-account requirement through a first-match challenge.
        let [requirement] = requirements else {
            return Err(failed());
        };
        let declared = requirement.requirement.as_ref().ok_or_else(failed)?;
        let RuntimeCredentialRequirementSource::ProductAuthAccount {
            provider,
            setup: RuntimeCredentialAccountSetup::OAuth { scopes },
        } = &declared.requirement().source
        else {
            return Err(failed());
        };
        let claimed = host.claimed_run().ok_or_else(failed)?;
        if claimed
            .state
            .actor
            .as_ref()
            .is_none_or(|actor| actor.user_id != scope.user_id)
            || scope.tenant_id != claimed.state.scope.tenant_id
            || scope.agent_id != claimed.state.scope.agent_id
            || scope.project_id != claimed.state.scope.project_id
            || scope.thread_id.as_ref() != Some(&claimed.state.scope.thread_id)
            // Prompt projection follows an explicit turn subject. This owner
            // has actor-bound credentials, not delegated subject authority.
            || claimed
                .state
                .scope
                .explicit_owner_user_id()
                .is_some_and(|subject| subject != &scope.user_id)
        {
            return Err(failed());
        }
        host.check_dispatch_open().map_err(|_| failed())?;
        // Observe the actual live original before provider preparation, which
        // can already own a DCR registration or private OAuth material. The
        // later block/poll and kernel call retain their own freshness checks.
        let admission = async {
            let record = self
                .turns
                .get_run_record(&claimed.state.scope, claimed.state.run_id)
                .await
                .map_err(|_| failed())?
                .ok_or_else(failed)?;
            Self::verify_claim(&record, claimed)?;
            if record.status != TurnStatus::Running
                || record.gate_ref.is_some()
                || !record.credential_requirements.is_empty()
                || record
                    .native_auth_wait
                    .as_ref()
                    .is_some_and(|wait| wait.is_waiting())
            {
                return Err(failed());
            }
            Ok(())
        }
        .await;
        if admission.is_err() {
            host.fence_dispatch();
        }
        admission?;
        host.check_dispatch_open().map_err(|_| failed())?;
        let gate = GateRef::new(format!("gate:auth:native:{}", scope.invocation_id))
            .map_err(|_| failed())?;
        let auth_gate = AuthGateRef::new(gate.as_str().to_owned()).map_err(|_| failed())?;
        let auth_scope = AuthProductScope::new(scope.clone(), AuthSurface::Api);
        let (setup, installation) = credentials.original_auth_setup(&auth_scope, declared)?;
        let provider = AuthProviderId::new(provider.as_str()).map_err(|_| failed())?;
        let scopes = scopes
            .iter()
            .cloned()
            .map(ProviderScope::new)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| failed())?;
        crate::auth::verify_gate_oauth_requirement(
            &auth_scope,
            Some(requirement),
            Some(&setup),
            &provider,
            &scopes,
        )
        .map_err(|_| failed())?;
        let auth = self.auth.upgrade().ok_or_else(failed)?;
        // This is bounded by the existing provider owner. Do not drop a begun
        // DCR preparation merely because cancellation arrived: retain its real
        // original outcome, then observe the task fence before blocking/dispatch.
        let original = auth
            .prepare_native_tool_oauth_original(
                auth_scope.clone(),
                claimed.state.run_id,
                auth_gate.clone(),
                setup.clone(),
                &installation,
            )
            .await
            .map_err(|_| {
                // A failed Auth preparation may already own a real DCR POST.
                // Keep its original ledger and fence this task: an automatic
                // fallback must not manufacture a fresh registration identity.
                host.fence_dispatch();
                failed()
            })?;
        drop(auth);
        let result = async {
            host.check_dispatch_open().map_err(|_| failed())?;
            if original.scope != auth_scope || original.expires_at <= now()? {
                return Err(failed());
            }
            let blocked = self
                .turns
                .block_native_auth(BlockNativeAuthRequest {
                    scope: claimed.state.scope.clone(),
                    run_id: claimed.state.run_id,
                    runner_id: claimed.runner_id,
                    lease_token: claimed.lease_token,
                    gate_ref: gate.clone(),
                    boundary: AuthDispatchBoundary::BeforeDispatch,
                    credential_requirements: requirements.to_vec(),
                })
                .await;
            // Lost block ACK may be reconciled only from the same actual durable
            // claim/occurrence. Never issue another block mutation or a new gate.
            if blocked.is_err() {
                let record = self
                    .turns
                    .get_run_record(&claimed.state.scope, claimed.state.run_id)
                    .await
                    .map_err(|_| failed())?
                    .ok_or_else(failed)?;
                Self::verify_claim(&record, claimed)?;
                let wait = record.native_auth_wait.as_ref().ok_or_else(failed)?;
                if wait.gate_ref().map_err(|_| failed())? != gate {
                    return Err(failed());
                }
                let waiting = record.status == TurnStatus::BlockedAuth
                    && wait.is_waiting()
                    && record.gate_ref.as_ref() == Some(&gate)
                    && record.credential_requirements == requirements;
                let resolved = record.status == TurnStatus::Running
                    && !wait.is_waiting()
                    && record.gate_ref.is_none()
                    && record.credential_requirements.is_empty();
                if !waiting && !resolved {
                    return Err(failed());
                }
            }
            loop {
                host.check_dispatch_open().map_err(|_| failed())?;
                let record = self
                    .turns
                    .get_run_record(&claimed.state.scope, claimed.state.run_id)
                    .await
                    .map_err(|_| failed())?
                    .ok_or_else(failed)?;
                Self::verify_claim(&record, claimed)?;
                let wait = record.native_auth_wait.as_ref().ok_or_else(failed)?;
                if wait.gate_ref().map_err(|_| failed())? != gate {
                    return Err(failed());
                }
                if record.status == TurnStatus::Running
                    && !wait.is_waiting()
                    && record.gate_ref.is_none()
                    && record.credential_requirements.is_empty()
                {
                    break;
                }
                if record.status != TurnStatus::BlockedAuth
                    || !wait.is_waiting()
                    || record.gate_ref.as_ref() != Some(&gate)
                    || record.credential_requirements != requirements
                    || original.expires_at <= now()?
                {
                    return Err(failed());
                }
                tokio::select! {
                    biased;
                    _ = host.cancellation_requested() => return Err(failed()),
                    () = tokio::time::sleep(self.poll) => {},
                }
            }
            let auth = self.auth.upgrade().ok_or_else(failed)?;
            let flow = auth
                .flow_manager()
                .get_flow(&auth_scope, original.id)
                .await
                .map_err(|_| failed())?
                .ok_or_else(failed)?;
            if flow.scope != original.scope
                || flow.continuation != original.continuation
                || flow.provider != original.provider
                || flow.status != AuthFlowStatus::Completed
            {
                return Err(failed());
            }
            credentials
                .adopt_completed_original(host, auth_scope, original.id, &setup)
                .await
        }
        .await;
        if result.is_err() {
            // Completed/unknown Auth effects stay in their original owner even
            // when the wait, claim or protected-source read cannot finish.
            host.fence_dispatch();
        }
        result
    }
}
