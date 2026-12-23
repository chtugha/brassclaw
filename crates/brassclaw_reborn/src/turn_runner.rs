//! Concrete Reborn turn-runner worker composition.
//!
//! This module owns the worker lifecycle that claims queued/resumed turn runs,
//! heartbeats the runner lease, selects a registered loop driver, constructs a
//! per-run `AgentLoopDriverHost`, invokes the driver, and applies the returned
//! `LoopExit` through trusted transition ports.
//!
//! # Architecture boundary
//!
//! `brassclaw_turns` owns `TurnRunTransitionPort`, claim/heartbeat/transition
//! DTOs, state-machine invariants, and the trusted `LoopExitApplier`.
//!
//! This module owns the concrete worker loop, driver registry lookup, host
//! factory, readiness/config, and worker lifecycle.

use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::{FutureExt, StreamExt, stream::FuturesUnordered};
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;
use tracing::{debug, error, warn};

use brassclaw_turns::{
    AgentLoopDriverError, AgentLoopDriverRunRequest, LoopExit, SanitizedFailure, TurnError,
    TurnLeaseToken, TurnRunId, TurnRunWake, TurnRunWakeNotifier, TurnRunWakeNotifyError,
    TurnRunnerId, TurnScope, TurnStatus,
    private_work::{ClaimedWork, WorkHeartbeat, WorkHeartbeatRequest},
    run_profile::MontyTurnDriverPort,
    runner::{
        ClaimRunRequest, ClaimedTurnRun, RecordRunnerFailureRequest, RecoverExpiredLeasesRequest,
        RelinquishRunRequest, TurnRunTransitionPort,
    },
};

use crate::{
    failure_categories::MODEL_CREDITS_EXHAUSTED_CATEGORY, loop_exit_applier::LoopExitApplier,
};

/// Create a `SanitizedFailure` from a known-valid static category.
///
/// All categories used here are lowercase ASCII with underscores, satisfying
/// validation invariants. Returning `None` is only possible if a static literal
/// is changed to an invalid category.
fn sanitized_failure(category: &'static str) -> Option<SanitizedFailure> {
    match SanitizedFailure::new(category) {
        Ok(failure) => Some(failure),
        Err(error) => {
            error!(category, %error, "invalid static recovery failure category");
            match SanitizedFailure::new("unknown_failure") {
                Ok(fallback) => Some(fallback),
                Err(fallback_error) => {
                    error!(%fallback_error, "fallback recovery failure category invalid");
                    None
                }
            }
        }
    }
}

fn sanitized_driver_failure(reason_kind: &str) -> Option<SanitizedFailure> {
    if reason_kind == MODEL_CREDITS_EXHAUSTED_CATEGORY {
        return match SanitizedFailure::new(reason_kind.to_string()) {
            Ok(failure) => Some(failure),
            Err(error) => {
                debug!(
                    reason_kind,
                    %error,
                    "model credit exhaustion failure category failed validation; using generic driver failure"
                );
                sanitized_failure("driver_failed")
            }
        };
    }
    sanitized_failure("driver_failed")
}

/// Configuration for the turn-runner worker.
#[derive(Debug, Clone)]
pub struct TurnRunnerWorkerConfig {
    /// How often to send heartbeats for an active run lease.
    pub heartbeat_interval: Duration,

    /// Fallback poll interval when no wake signal arrives.
    pub poll_interval: Duration,

    /// Optional scope filter to restrict which runs this worker claims.
    pub scope_filter: Option<TurnScope>,

    /// Optional technical deadline for the entire driver invocation, including
    /// external waits. Default None. This is independent of active task compute
    /// and must never be populated from `MontyVmSettings.max_duration_secs`.
    /// Deadline failure still requires bounded exact-attempt stop acknowledgement
    /// before the worker may claim another run; dropping its future is not a stop.
    pub max_driver_wall_time: Option<Duration>,
}

impl Default for TurnRunnerWorkerConfig {
    fn default() -> Self {
        Self {
            heartbeat_interval: Duration::from_secs(10),
            poll_interval: Duration::from_secs(5),
            scope_filter: None,
            max_driver_wall_time: None,
        }
    }
}

/// Factory trait for constructing a per-run `AgentLoopDriverHost`.
///
/// The host is created once per claimed run and provides the driver with access
/// to model, transcript, checkpoint, input, capabilities, and progress services.
#[async_trait]
pub trait HostFactory: Send + Sync {
    /// Construct a host for the given claimed run.
    ///
    /// The returned host must be valid for the entire duration of the driver
    /// invocation. Errors here result in a terminal failed/cancelled transition.
    async fn create_host(
        &self,
        claimed: &ClaimedTurnRun,
    ) -> Result<
        Box<dyn brassclaw_turns::run_profile::AgentLoopDriverHost + Send + Sync>,
        HostFactoryError,
    >;
}

/// Error returned when host construction fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostFactoryError {
    pub reason: String,
}

impl HostFactoryError {
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }
}

impl std::fmt::Display for HostFactoryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "host factory error: {}", self.reason)
    }
}

impl std::error::Error for HostFactoryError {}

/// Wake signal receiver for the turn-runner worker.
///
/// The worker uses wake-driven execution with fallback polling. Wake delivery
/// is best-effort: safe to duplicate or miss.
#[derive(Debug, Clone)]
pub struct TurnRunnerWakeReceiver {
    notify: Arc<Notify>,
}

impl TurnRunnerWakeReceiver {
    pub fn new() -> (TurnRunnerWakeSender, Self) {
        let notify = Arc::new(Notify::new());
        (
            TurnRunnerWakeSender {
                notify: Arc::clone(&notify),
            },
            Self { notify },
        )
    }

    /// Wait for a wake signal or timeout.
    async fn wait_or_timeout(&self, timeout: Duration) {
        tokio::select! {
            () = self.notify.notified() => {}
            () = tokio::time::sleep(timeout) => {}
        }
    }
}

impl Default for TurnRunnerWakeReceiver {
    fn default() -> Self {
        Self::new().1
    }
}

/// Sender half for wake signals.
///
/// This can be integrated with `TurnRunWakeNotifier` to forward queued-run
/// wakes into the worker.
#[derive(Debug, Clone)]
pub struct TurnRunnerWakeSender {
    notify: Arc<Notify>,
}

impl TurnRunnerWakeSender {
    /// Signal the worker that there may be new work available.
    pub fn wake(&self) {
        self.notify.notify_one();
    }
}

impl TurnRunWakeNotifier for TurnRunnerWakeSender {
    fn notify_queued_run(&self, _wake: TurnRunWake) -> Result<(), TurnRunWakeNotifyError> {
        self.wake();
        Ok(())
    }
}

/// The concrete Reborn turn-runner worker.
///
/// Claims one run at a time, heartbeats the lease, invokes the matched driver,
/// and applies the returned `LoopExit` through the trusted transition port.
///
/// All claimed runs are dispatched through
/// [`MontyTurnDriverPort::drive_turn`] when the driver is set via
/// [`TurnRunnerWorker::with_monty_driver`] (C.6 slice 4d — C6-1=B). The
/// legacy `driver_registry` path was retired in C.6 slice 5.
pub struct TurnRunnerWorker {
    runner_id: TurnRunnerId,
    config: TurnRunnerWorkerConfig,
    transition_port: Arc<dyn TurnRunTransitionPort>,
    loop_exit_applier: Arc<LoopExitApplier>,
    host_factory: Arc<dyn HostFactory>,
    wake_receiver: TurnRunnerWakeReceiver,
    /// Cross-turn-persistent Monty orchestrator driver (C.6 slice 4d).
    monty_driver: Option<Arc<dyn MontyTurnDriverPort>>,
}

impl TurnRunnerWorker {
    pub fn new(
        config: TurnRunnerWorkerConfig,
        transition_port: Arc<dyn TurnRunTransitionPort>,
        loop_exit_applier: Arc<LoopExitApplier>,
        host_factory: Arc<dyn HostFactory>,
        wake_receiver: TurnRunnerWakeReceiver,
    ) -> Self {
        let runner_id = TurnRunnerId::new();
        debug!(runner_id = ?runner_id, "turn runner worker created");
        Self {
            runner_id,
            config,
            transition_port,
            loop_exit_applier,
            host_factory,
            wake_receiver,
            monty_driver: None,
        }
    }

    /// Set the cross-turn-persistent Monty driver (C.6 slice 4d).
    ///
    /// When set, [`TurnRunnerWorker`] dispatches every claimed run through
    /// [`MontyTurnDriverPort::drive_turn`] directly, bypassing the
    /// `driver_registry` / host-factory / canonical-stage path.
    pub fn with_monty_driver(mut self, driver: Arc<dyn MontyTurnDriverPort>) -> Self {
        self.monty_driver = Some(driver);
        self
    }

    /// Returns the stable runner identity for this worker instance.
    pub fn runner_id(&self) -> TurnRunnerId {
        self.runner_id
    }

    /// Run the worker claim loop until the cancellation token fires.
    ///
    /// This is the main entry point. It loops:
    /// 1. Sweep expired leases so crashed workers do not strand runs
    /// 2. Claim and run queued work until the queue is empty
    /// 3. Wait for a wake signal or fallback poll tick when no work remains
    /// 4. Repeat until cancelled
    pub async fn run(&self, cancel: CancellationToken) {
        debug!(runner_id = ?self.runner_id, "turn runner worker started");

        loop {
            if cancel.is_cancelled() {
                debug!(runner_id = ?self.runner_id, "turn runner worker shutting down");
                break;
            }

            if let Err(err) = self.recover_expired_leases().await {
                warn!(
                    runner_id = ?self.runner_id,
                    error = %err,
                    "expired lease recovery failed"
                );
            }

            while !cancel.is_cancelled() {
                match self.try_claim_and_run(&cancel).await {
                    Ok(true) => continue,
                    Ok(false) => break,
                    Err(err) => {
                        warn!(
                            runner_id = ?self.runner_id,
                            error = %err,
                            "claim-and-run cycle failed"
                        );
                        break;
                    }
                }
            }

            if cancel.is_cancelled() {
                continue;
            }

            tokio::select! {
                () = cancel.cancelled() => {
                    debug!(runner_id = ?self.runner_id, "turn runner worker shutting down");
                    break;
                }
                () = self.wake_receiver.wait_or_timeout(self.config.poll_interval) => {}
            }
        }

        debug!(runner_id = ?self.runner_id, "turn runner worker stopped");
    }

    /// Multiplex ordinary admitted turns while their one shared Monty service
    /// waits on external work. The host supplies a live transport-claim bound;
    /// Monty's independent admission/resource checks still apply to every task.
    /// Every future retains its exact lease and heartbeat. Shutdown drains
    /// cancellation acknowledgement rather than dropping active driver futures.
    pub async fn run_with_admission_capacity(
        &self,
        cancel: CancellationToken,
        capacity: impl Fn() -> usize,
    ) {
        let mut active = FuturesUnordered::new();
        let mut queue_empty = false;
        if let Err(error) = self.recover_expired_leases().await {
            warn!(%error, "expired lease recovery failed");
        }
        while !cancel.is_cancelled() {
            if !queue_empty && active.len() < capacity().max(1) {
                // Claiming can commit before its response is collected. Keep
                // this exact future while other executions complete; dropping
                // it can orphan an already committed claim before its driver
                // (and heartbeat) has ever been polled. Cancellation is checked
                // by claim_run before claiming. Once storage is in flight,
                // collect its result and drain that same claim under cancellation.
                let claiming = self.claim_run(&cancel);
                tokio::pin!(claiming);
                loop {
                    tokio::select! {
                        Some(()) = active.next(), if !active.is_empty() => {},
                        claimed = &mut claiming => {
                            match claimed {
                                Ok(Some(claimed)) => active.push(self.execute_claimed_run(claimed, &cancel)),
                                Ok(None) => queue_empty = true,
                                Err(error) => {
                                    warn!(%error, "ordinary turn claim failed");
                                    queue_empty = true;
                                }
                            }
                            break;
                        }
                    }
                }
            } else {
                tokio::select! {
                    () = cancel.cancelled() => break,
                    Some(()) = active.next(), if !active.is_empty() => queue_empty = false,
                    () = self.wake_receiver.wait_or_timeout(self.config.poll_interval) => {
                        queue_empty = false;
                        // Active executions are futures owned by this loop,
                        // not independently scheduled tasks. Recovery can need
                        // a pooled connection held by one of them. Keep polling
                        // those executions while retaining this one recovery
                        // future; awaiting recovery alone deadlocks a size-one
                        // pool and also stops driver heartbeats/cancellation.
                        let recovery = self.recover_expired_leases();
                        tokio::pin!(recovery);
                        loop {
                            tokio::select! {
                                result = &mut recovery => {
                                    if let Err(error) = result {
                                        warn!(%error, "expired lease recovery failed");
                                    }
                                    break;
                                }
                                Some(()) = active.next(), if !active.is_empty() => {}
                            }
                        }
                    }
                }
            }
        }
        while active.next().await.is_some() {}
    }

    async fn recover_expired_leases(&self) -> Result<(), TurnError> {
        let response = self
            .transition_port
            .recover_expired_leases(RecoverExpiredLeasesRequest {
                now: crate::clock::now().map_err(|reason| TurnError::Unavailable {
                    reason: reason.into(),
                })?,
                scope_filter: self.config.scope_filter.clone(),
            })
            .await?;
        if !response.recovered.is_empty() {
            debug!(
                runner_id = ?self.runner_id,
                recovered = response.recovered.len(),
                "expired turn-run leases recovered"
            );
        }
        Ok(())
    }

    /// Attempt one claim-and-run cycle.
    async fn try_claim_and_run(&self, cancel: &CancellationToken) -> Result<bool, TurnRunnerError> {
        let Some(claimed) = self.claim_run(cancel).await? else {
            return Ok(false);
        };
        self.execute_claimed_run(claimed, cancel).await;
        Ok(true)
    }

    async fn claim_run(
        &self,
        cancel: &CancellationToken,
    ) -> Result<Option<ClaimedWork>, TurnRunnerError> {
        if let Some(driver) = &self.monty_driver {
            let result = tokio::select! {
                biased;
                ()=cancel.cancelled()=>return Ok(None),
                result=driver.reconcile_private_originals()=>result,
            };
            if let Err(error) = result {
                // Failure to inspect an original is not permission to replay it or
                // to hide independent ready work. The durable owner retains it.
                warn!(%error, "private original reconciliation remains unresolved");
            }
        }
        if cancel.is_cancelled() {
            return Ok(None);
        }
        let lease_token = TurnLeaseToken::new();
        let request = ClaimRunRequest {
            runner_id: self.runner_id,
            lease_token,
            scope_filter: self.config.scope_filter.clone(),
        };

        let claimed = self
            .transition_port
            .claim_next_work(request)
            .await
            .map_err(TurnRunnerError::ClaimFailed)?;

        let Some(claimed) = claimed else {
            debug!(runner_id = ?self.runner_id, "no runs available to claim");
            return Ok(None);
        };

        debug!(runner_id=?self.runner_id,run_id=?claimed.attempt().run_id,
            private=matches!(&claimed,ClaimedWork::Private(_)),"claimed work");
        Ok(Some(claimed))
    }

    /// Execute a claimed run: heartbeat, invoke driver, apply exit.
    async fn execute_claimed_run(&self, claimed: ClaimedWork, cancel: &CancellationToken) {
        let attempt = claimed.attempt();
        let run_id = attempt.run_id;
        let runner_id = attempt.runner_id;
        let lease_token = attempt.lease_token;

        let exit_result = {
            let heartbeat_cancel = CancellationToken::new();
            let heartbeat = heartbeat_loop(
                Arc::clone(&self.transition_port),
                claimed.heartbeat_request(),
                attempt,
                self.config.heartbeat_interval,
                heartbeat_cancel.clone(),
            );
            tokio::pin!(heartbeat);

            // Resolve driver from registry and invoke it. Driver panics indicate
            // unknown partial state, so fail the active run with a sanitized category.
            let driver = AssertUnwindSafe(self.invoke_work_driver(&claimed)).catch_unwind();
            tokio::pin!(driver);

            let exit_result = tokio::select! {
                result = &mut driver => match result {
                    Ok(result) => result,
                    Err(_) => Err(DriverInvocationError::DriverPanic),
                },
                heartbeat_result = &mut heartbeat => match heartbeat_result {
                    Ok(()) => Err(DriverInvocationError::HeartbeatStopped),
                    Err(err) => Err(DriverInvocationError::HeartbeatFailed(err)),
                },
                () = cancel.cancelled() => Err(DriverInvocationError::WorkerCancelled),
                // Explicit host-liveness deadline, independent of VM task compute.
                // When None, `pending()` never resolves so the branch is inert.
                () = async {
                    match self.config.max_driver_wall_time {
                        Some(d) => tokio::time::sleep(d).await,
                        None => std::future::pending::<()>().await,
                    }
                } => Err(DriverInvocationError::TurnTimeout),
            };

            heartbeat_cancel.cancel();
            exit_result
        };
        // Keep heartbeat scoped above so a losing heartbeat future is dropped
        // before exit application re-enters the same turn-state store.

        // The producer commits message linkage immediately after admission.
        // Waking before that commit must not fail an otherwise valid run or
        // start effects. Relinquish only this explicit pre-execution condition;
        // other driver errors may have partial effects and are never retried.
        // A crashed producer leaves a visible failure after a bounded grace.
        let exit_result = match exit_result {
            Err(DriverInvocationError::DriverError(
                AgentLoopDriverError::InputAdmissionPending,
            )) => match &claimed {
                ClaimedWork::Chat(chat) => match crate::clock::now() {
                    Ok(now)
                        if now.signed_duration_since(chat.state.received_at)
                            >= time::SignedDuration::seconds(30) =>
                    {
                        Err(DriverInvocationError::DriverError(
                            AgentLoopDriverError::Unavailable {
                                reason: "accepted input admission did not commit within 30 seconds"
                                    .to_owned(),
                            },
                        ))
                    }
                    Err(reason) => Err(DriverInvocationError::DriverError(
                        AgentLoopDriverError::Unavailable {
                            reason: reason.into(),
                        },
                    )),
                    Ok(_) => Err(DriverInvocationError::DriverError(
                        AgentLoopDriverError::InputAdmissionPending,
                    )),
                },
                ClaimedWork::Private(_) => Err(DriverInvocationError::DriverError(
                    AgentLoopDriverError::InputAdmissionPending,
                )),
            },
            other => other,
        };

        // Apply the exit or fail/cancel the claimed run through the compatibility transition.
        match exit_result {
            Ok(WorkDriverExit::Chat(exit)) => {
                if let ClaimedWork::Chat(chat) = &claimed {
                    self.apply_exit(chat, exit).await;
                }
            }
            Ok(WorkDriverExit::Private) => {}
            Err(err) => {
                let mut stop_unacknowledged = false;
                if let Some(monty) = self.monty_driver.as_ref() {
                    // The adapter fences this exact attempt and owns the bounded
                    // wait using its captured, acknowledged cancellation policy.
                    // A second timer here would shorten that live policy and
                    // drop its settlement future before the owner reports it.
                    let stop_result = monty
                        .stop_attempt(brassclaw_turns::run_profile::MontyTaskAttempt {
                            run_id,
                            runner_id,
                            lease_token,
                        })
                        .await;
                    if let Err(stop_error) = stop_result {
                        stop_unacknowledged = true;
                        error!(?run_id, error = %stop_error,
                            "Monty cancellation failed; stopping worker admission");
                        cancel.cancel();
                    }
                }
                warn!(
                    runner_id = ?runner_id,
                    run_id = ?run_id,
                    error = %err,
                    "driver invocation stopped; applying claimed-run recovery"
                );
                let recovery_error = if stop_unacknowledged {
                    DriverInvocationError::MontyStopUnacknowledged
                } else {
                    err
                };
                match &claimed {
                    ClaimedWork::Chat(_) => {
                        self.record_terminal_failure(
                            run_id,
                            runner_id,
                            lease_token,
                            &recovery_error,
                        )
                        .await
                    }
                    ClaimedWork::Private(private) => {
                        if let Err(error) = self.transition_port.fence_private_work(private).await {
                            error!(?run_id,error=%error,"private Work reconciliation fencing failed");
                            cancel.cancel();
                        }
                        if let Some(monty) = self.monty_driver.as_ref() {
                            monty.private_attempt_stopped(private.attempt());
                        }
                    }
                }
            }
        }
    }

    async fn invoke_work_driver(
        &self,
        claimed: &ClaimedWork,
    ) -> Result<WorkDriverExit, DriverInvocationError> {
        match claimed {
            ClaimedWork::Chat(chat) => self.invoke_driver(chat).await.map(WorkDriverExit::Chat),
            ClaimedWork::Private(private) => {
                let monty = self.monty_driver.as_ref().ok_or_else(|| {
                    DriverInvocationError::DriverError(AgentLoopDriverError::Unavailable {
                        reason: "global Monty driver is unavailable".into(),
                    })
                })?;
                monty
                    .drive_private(private.clone())
                    .await
                    .map(|()| WorkDriverExit::Private)
                    .map_err(DriverInvocationError::DriverError)
            }
        }
    }

    /// Invoke the Monty turn driver for the claimed run (C.6 slice 5 — only
    /// the Monty path remains; the pre-C.6 `driver_registry` path is retired).
    async fn invoke_driver(
        &self,
        claimed: &ClaimedTurnRun,
    ) -> Result<LoopExit, DriverInvocationError> {
        let monty = self.monty_driver.as_ref().ok_or_else(|| {
            DriverInvocationError::DriverError(AgentLoopDriverError::Unavailable {
                reason: "no MontyTurnDriverPort wired; call with_monty_driver before running"
                    .to_string(),
            })
        })?;
        let host = self
            .host_factory
            .create_host(claimed)
            .await
            .map_err(|err| DriverInvocationError::HostCreationFailed { reason: err.reason })?;
        let request = AgentLoopDriverRunRequest {
            turn_id: claimed.state.turn_id,
            run_id: claimed.state.run_id,
            resolved_run_profile: claimed.resolved_run_profile.clone(),
        };
        let handoff = brassclaw_turns::run_profile::MontyTaskHandoff::new_claimed(
            request,
            Arc::new(claimed.clone()),
            Arc::from(host),
        )
        .map_err(DriverInvocationError::DriverError)?;
        monty
            .drive_turn(handoff)
            .await
            .map_err(DriverInvocationError::DriverError)
    }

    /// Apply a `LoopExit` through the trusted applier.
    async fn apply_exit(&self, claimed: &ClaimedTurnRun, exit: LoopExit) {
        let run_id = claimed.state.run_id;
        let runner_id = claimed.runner_id;
        let lease_token = claimed.lease_token;

        match self.loop_exit_applier.apply(claimed, exit).await {
            Ok(state) => {
                debug!(
                    runner_id = ?runner_id,
                    run_id = ?run_id,
                    status = ?state.status,
                    "loop exit applied successfully"
                );
            }
            Err(err) => {
                error!(
                    runner_id = ?runner_id,
                    run_id = ?run_id,
                    error = %err,
                    "failed to apply loop exit"
                );
                // If exit application fails, try recording terminal failure through
                // the compatibility transition.
                let Some(failure) = sanitized_failure("exit_application_failed") else {
                    return;
                };
                let failure_request = RecordRunnerFailureRequest {
                    run_id,
                    runner_id,
                    lease_token,
                    failure,
                };
                if let Err(record_err) = self
                    .transition_port
                    .record_runner_failure(failure_request)
                    .await
                {
                    log_runner_failure_record_error(
                        runner_id,
                        run_id,
                        &record_err,
                        "failed to record terminal failure after exit application failure",
                    );
                }
            }
        }
    }

    /// Handle a failed driver invocation.
    ///
    /// Only explicitly uncommitted input admission can relinquish the lease.
    /// Stopping a driver does not prove that effects are absent or replay-safe;
    /// worker shutdown and heartbeat interruption retain a terminal failure and
    /// the original Monty effect/settlement evidence rather than re-queueing.
    async fn record_terminal_failure(
        &self,
        run_id: TurnRunId,
        runner_id: TurnRunnerId,
        lease_token: TurnLeaseToken,
        error: &DriverInvocationError,
    ) {
        // Errors that warrant relinquish (re-queue) rather than terminal failure.
        let relinquish = matches!(
            error,
            DriverInvocationError::DriverError(AgentLoopDriverError::InputAdmissionPending)
        );

        if relinquish {
            let request = RelinquishRunRequest {
                run_id,
                runner_id,
                lease_token,
            };
            if let Err(err) = self.transition_port.relinquish_run(request).await {
                log_runner_failure_record_error(
                    runner_id,
                    run_id,
                    &err,
                    "failed to relinquish run",
                );
            }
            return;
        }

        let failure = match error {
            DriverInvocationError::DriverError(AgentLoopDriverError::Failed { reason_kind }) => {
                sanitized_driver_failure(reason_kind)
            }
            other => {
                let category = match other {
                    DriverInvocationError::HostCreationFailed { .. } => "host_creation_failed",
                    DriverInvocationError::DriverError(AgentLoopDriverError::InvalidRequest {
                        ..
                    }) => "driver_invalid_request",
                    DriverInvocationError::DriverError(AgentLoopDriverError::Unavailable {
                        ..
                    }) => "driver_unavailable",
                    // DriverError(Failed) is destructured in the outer arm and dispatched
                    // through sanitized_driver_failure before this branch is reached.
                    DriverInvocationError::DriverError(AgentLoopDriverError::Failed { .. }) => {
                        unreachable!("failed driver errors handled above")
                    }
                    DriverInvocationError::DriverPanic => "driver_panic",
                    DriverInvocationError::HeartbeatFailed(_) => "heartbeat_failed",
                    DriverInvocationError::TurnTimeout => "turn_timeout",
                    DriverInvocationError::MontyStopUnacknowledged => "monty_stop_unacknowledged",
                    DriverInvocationError::WorkerCancelled => "worker_cancelled",
                    DriverInvocationError::HeartbeatStopped => "heartbeat_stopped",
                    // Only this explicit pre-execution condition is replay-safe.
                    DriverInvocationError::DriverError(
                        AgentLoopDriverError::InputAdmissionPending,
                    ) => {
                        unreachable!("relinquish branch handles these")
                    }
                };
                sanitized_failure(category)
            }
        };

        let Some(failure) = failure else {
            return;
        };
        let request = RecordRunnerFailureRequest {
            run_id,
            runner_id,
            lease_token,
            failure,
        };

        if let Err(err) = self.transition_port.record_runner_failure(request).await {
            log_runner_failure_record_error(
                runner_id,
                run_id,
                &err,
                "failed to record terminal failure",
            );
        }
    }
}

fn log_runner_failure_record_error(
    runner_id: TurnRunnerId,
    run_id: TurnRunId,
    error: &TurnError,
    message: &'static str,
) {
    if runner_failure_rejection_is_expected(error) {
        debug!(
            runner_id = ?runner_id,
            run_id = ?run_id,
            error = %error,
            message
        );
    } else {
        error!(
            runner_id = ?runner_id,
            run_id = ?run_id,
            error = %error,
            message
        );
    }
}

fn runner_failure_rejection_is_expected(error: &TurnError) -> bool {
    matches!(error, TurnError::LeaseMismatch)
        || matches!(
            error,
            TurnError::InvalidTransition {
                from: TurnStatus::Completed
                    | TurnStatus::Cancelled
                    | TurnStatus::Failed
                    | TurnStatus::BlockedApproval
                    | TurnStatus::BlockedAuth
                    | TurnStatus::BlockedResource
                    | TurnStatus::RecoveryRequired,
                to: TurnStatus::Failed,
            }
        )
}

async fn heartbeat_loop(
    port: Arc<dyn TurnRunTransitionPort>,
    request: WorkHeartbeatRequest,
    attempt: brassclaw_turns::run_profile::MontyTaskAttempt,
    interval: Duration,
    cancel: CancellationToken,
) -> Result<(), TurnError> {
    let run_id = attempt.run_id;
    let runner_id = attempt.runner_id;
    let interval = if interval.is_zero() {
        Duration::from_millis(1)
    } else {
        interval
    };
    let mut tick = tokio::time::interval(interval);
    // Skip the first immediate tick
    tick.tick().await;

    loop {
        tokio::select! {
            () = cancel.cancelled() => {
                debug!(
                    runner_id = ?runner_id,
                    run_id = ?run_id,
                    "heartbeat loop stopped"
                );
                return Ok(());
            }
            _ = tick.tick() => {
                match port.heartbeat_work(request.clone()).await {
                    Ok(WorkHeartbeat::CancellationRequested)=>return Err(TurnError::Unavailable {
                        reason:"private Work cancellation requested".into(),
                    }),
                    Ok(WorkHeartbeat::OriginalSettled) => {
                        // The exact claim has ended; stop renewal while the
                        // existing driver delivers its native completion. The
                        // outer Worker cancellation remains independently live.
                        cancel.cancelled().await;
                        return Ok(());
                    }
                    Ok(WorkHeartbeat::Current) => {
                        debug!(
                            runner_id = ?runner_id,
                            run_id = ?run_id,
                            "heartbeat sent"
                        );
                    }
                    Err(err) => {
                        warn!(
                            runner_id = ?runner_id,
                            run_id = ?run_id,
                            error = %err,
                            "heartbeat failed"
                        );
                        return Err(err);
                    }
                }
            }
        }
    }
}

enum WorkDriverExit {
    Chat(LoopExit),
    Private,
}

/// Internal error type for a single claim-and-run cycle.
#[derive(Debug)]
enum TurnRunnerError {
    ClaimFailed(TurnError),
}

impl std::fmt::Display for TurnRunnerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ClaimFailed(err) => write!(f, "claim failed: {err}"),
        }
    }
}

/// Error during driver invocation (before `LoopExit` is returned).
#[derive(Debug)]
enum DriverInvocationError {
    HostCreationFailed {
        reason: String,
    },
    DriverError(AgentLoopDriverError),
    DriverPanic,
    HeartbeatFailed(TurnError),
    HeartbeatStopped,
    WorkerCancelled,
    /// Turn exceeded the configured `max_driver_wall_time` wall-clock budget.
    TurnTimeout,
    /// Service ownership is unclear: stop admission and require reconciliation.
    MontyStopUnacknowledged,
}

impl std::fmt::Display for DriverInvocationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::HostCreationFailed { reason } => write!(f, "host creation failed: {reason}"),
            Self::DriverError(err) => write!(f, "driver error: {err}"),
            Self::DriverPanic => write!(f, "driver panicked before returning loop exit"),
            Self::HeartbeatFailed(err) => write!(f, "heartbeat failed: {err}"),
            Self::HeartbeatStopped => write!(f, "heartbeat stopped before driver completed"),
            Self::WorkerCancelled => write!(f, "worker cancelled before driver completed"),
            Self::TurnTimeout => write!(f, "turn exceeded the configured wall-clock budget"),
            Self::MontyStopUnacknowledged => write!(f, "Monty attempt stop was not acknowledged"),
        }
    }
}

#[cfg(test)]
mod tests;
