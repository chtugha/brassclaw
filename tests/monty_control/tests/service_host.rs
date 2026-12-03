//! Actual instance service, worker, file I/O and cancellation boundaries.
//! The fixture ports perform real reads/writes; they do not synthesize provider,
//! composition or Tool results and do not establish production kernel acceptance.
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use brassclaw_monty_host::{
    process::TaskHandle,
    service::{PortFailure, ServiceFailure, ServiceOwner, TaskInput, TaskOutcome, TaskPorts},
    transport_actor::{ActorLimits, StopKind, TransportClient},
};
use futures::{FutureExt, future::BoxFuture};
use serde_json::{Value, json};
use tokio::sync::Notify;

#[path = "support/runtime.rs"]
mod support;
use support::{boot, limits, worker};

const FILE_ROOT: &str = r#"
import asyncio
async def worker(worker_id):
    while True:
        task = await host.await_next_task(worker_id)
        if task is None:
            return
        token = task['task_token']
        outcome = {'status': 'failed', 'reply_ref': None, 'reason_kind': 'task_execution_failed'}
        try:
            host.enter_task(token)
            value = await host.read_file(token, {
                'conversation_id': task['conversation_id'], 'message_id': task['message_id'],
                'turn_id': task['turn_id'], 'run_id': task['run_id'],
                'user_input': task['user_input'], 'history': task['history']
            })
            reference = await host.post_reply(token, value)
            outcome = {'status': 'completed', 'reply_ref': reference, 'reason_kind': None}
        except Exception as error:
            if str(error) == 'task_cancelled':
                outcome['reason_kind'] = 'task_cancelled'
        await host.finish_task(token, outcome)
        task = None
        token = None
        value = None
        reference = None
        outcome = None
await asyncio.gather(*[worker(i) for i in range(worker_count)])
None
"#;

struct HeldChild {
    task: TaskHandle,
    parent: brassclaw_monty_host::process::RecipeContextId,
    transport: TransportClient,
}

struct FilePorts {
    input: PathBuf,
    reply: PathBuf,
    expected: Value,
    fenced: AtomicBool,
    reads: AtomicUsize,
    completed_reads: AtomicUsize,
    writes: AtomicUsize,
    reply_calls: AtomicUsize,
    started: Notify,
    release: Notify,
    pause_read: bool,
    panic_after_read: bool,
    refuse_finish: bool,
    completion_storage_failure:
        Option<brassclaw_monty_host::service::ReviewCompletionStorageFailure>,
    unclassified_storage_failure: bool,
    pause_finish: bool,
    finish_started: Notify,
    finish_release: Notify,
    finish_returned: AtomicBool,
    finish_calls: AtomicUsize,
    retain_child_heap: bool,
    retained_vm_bytes: AtomicUsize,
    resume_child_after_edit: bool,
    child_resumed: AtomicBool,
    child_opened: Option<tokio::sync::mpsc::Sender<HeldChild>>,
}
impl FilePorts {
    fn new(root: &std::path::Path, label: &str, pause_read: bool) -> Arc<Self> {
        let input = root.join(format!("input-{label}"));
        std::fs::write(&input, format!("actual file content {label}: Ü {{values}}"))
            .expect("actual source file");
        Arc::new(Self {
            input,
            reply: root.join(format!("reply-{label}")),
            expected: json!({
                "conversation_id": format!("opaque conversation {label}"),
                "message_id": format!("message {label}"), "turn_id": format!("turn {label}"),
                "run_id": format!("run {label}"), "user_input": "'quoted' Ü {{values}}",
                "history": [{"role": "user", "content": "prior typed history"}]
            }),
            fenced: AtomicBool::new(false),
            reads: AtomicUsize::new(0),
            completed_reads: AtomicUsize::new(0),
            writes: AtomicUsize::new(0),
            reply_calls: AtomicUsize::new(0),
            started: Notify::new(),
            release: Notify::new(),
            pause_read,
            panic_after_read: false,
            refuse_finish: false,
            completion_storage_failure: None,
            unclassified_storage_failure: false,
            pause_finish: false,
            finish_started: Notify::new(),
            finish_release: Notify::new(),
            finish_returned: AtomicBool::new(false),
            finish_calls: AtomicUsize::new(0),
            retain_child_heap: false,
            retained_vm_bytes: AtomicUsize::new(0),
            resume_child_after_edit: false,
            child_resumed: AtomicBool::new(false),
            child_opened: None,
        })
    }
    fn retained_input(&self) -> Value {
        let mut input = self.expected.clone();
        input["entry"] = json!({"kind":"chat"});
        input
    }
    fn input(&self) -> TaskInput {
        TaskInput {
            entry: brassclaw_monty_host::service::TaskEntry::Chat,
            conversation_id: self.expected["conversation_id"].as_str().unwrap().into(),
            message_id: self.expected["message_id"].as_str().unwrap().into(),
            turn_id: self.expected["turn_id"].as_str().unwrap().into(),
            run_id: self.expected["run_id"].as_str().unwrap().into(),
            user_input: self.expected["user_input"].as_str().unwrap().into(),
            history: self.expected["history"].as_array().unwrap().clone(),
        }
    }

    async fn run_retained_child(
        &self,
        transport: &TransportClient,
        task: TaskHandle,
        content: String,
    ) -> Result<String, PortFailure> {
        use brassclaw_monty_host::process::{
            RecipeBoundary, RecipeCommand, RecipeEvent, SelectedPython, WorkerCommand,
        };
        use sha2::{Digest, Sha256};

        let exchange = async |command| {
            transport
                .try_submit(WorkerCommand::Recipe { command })
                .map_err(|_| failure("child_transport_failed"))?
                .wait()
                .await
                .map_err(|_| failure("child_transport_failed"))?
                .outcome
                .map_err(|_| failure("child_transport_failed"))
        };
        let opened = exchange(RecipeCommand::Open { task, parent: None }).await?;
        let Some(RecipeEvent::Opened { context, .. }) = opened.recipe else {
            return Err(failure("child_transport_failed"));
        };
        if let Some(observer) = &self.child_opened {
            observer
                .send(HeldChild {
                    task,
                    parent: context,
                    transport: transport.clone(),
                })
                .await
                .map_err(|_| failure("child_transport_failed"))?;
        }
        // The returned file content is small, while the child keeps actual
        // interpreter storage until the service closes this completed task.
        let source = "held = 'x' * 2097152\nresult = inputs['content']";
        let mut progress = exchange(RecipeCommand::Start {
            context,
            selected: SelectedPython {
                source: source.into(),
                checksum: Sha256::digest(source.as_bytes()).into(),
                aliases: Default::default(),
            },
            inputs: json!({"content": content}),
        })
        .await?;
        loop {
            match progress.recipe {
                Some(RecipeEvent::Progress {
                    boundary: RecipeBoundary::ControlYield { key },
                    ..
                }) => {
                    progress = exchange(RecipeCommand::ResumeControl { context, key }).await?;
                }
                Some(RecipeEvent::Progress {
                    boundary:
                        RecipeBoundary::Complete {
                            value: Value::String(content),
                        },
                    ..
                }) => {
                    self.retained_vm_bytes
                        .store(progress.vm_live_bytes, Ordering::Release);
                    if self.resume_child_after_edit {
                        self.started.notify_one();
                        self.release.notified().await;
                        let followup =
                            "result = inputs['content'] if len(held) == 2097152 else 'lost state'";
                        let mut next = exchange(RecipeCommand::Start {
                            context,
                            selected: SelectedPython {
                                source: followup.into(),
                                checksum: Sha256::digest(followup.as_bytes()).into(),
                                aliases: Default::default(),
                            },
                            inputs: json!({"content": content}),
                        })
                        .await?;
                        loop {
                            match next.recipe {
                                Some(RecipeEvent::Progress {
                                    boundary: RecipeBoundary::ControlYield { key },
                                    ..
                                }) => {
                                    next = exchange(RecipeCommand::ResumeControl { context, key })
                                        .await?;
                                }
                                Some(RecipeEvent::Progress {
                                    boundary:
                                        RecipeBoundary::Complete {
                                            value: Value::String(value),
                                        },
                                    ..
                                }) => {
                                    self.child_resumed.store(true, Ordering::Release);
                                    // A third feed must fail: the live reduction must not
                                    // reset the first feed already consumed by this child.
                                    let exhausted = transport
                                        .try_submit(WorkerCommand::Recipe {
                                            command: RecipeCommand::Start {
                                                context,
                                                selected: SelectedPython {
                                                    source: followup.into(),
                                                    checksum: Sha256::digest(followup.as_bytes())
                                                        .into(),
                                                    aliases: Default::default(),
                                                },
                                                inputs: json!({"content": "must never execute"}),
                                            },
                                        })
                                        .unwrap()
                                        .wait()
                                        .await
                                        .unwrap();
                                    assert!(matches!(
                                        exhausted.outcome,
                                        Err(brassclaw_monty_host::process::ProcessError {
                                            kind: brassclaw_monty_host::process::ProcessFailure::Vm(
                                                brassclaw_monty_host::VmFailure::SourceLimit
                                            ),
                                            ..
                                        })
                                    ));
                                    return Ok(value);
                                }
                                _ => return Err(failure("child_execution_failed")),
                            }
                        }
                    }
                    return Ok(content);
                }
                _ => return Err(failure("child_execution_failed")),
            }
        }
    }
}
fn failure(reason: &str) -> PortFailure {
    PortFailure::new(reason).unwrap()
}
impl TaskPorts for FilePorts {
    fn call(
        self: Arc<Self>,
        task: TaskHandle,
        transport: TransportClient,
        name: String,
        args: Vec<Value>,
        kwargs: BTreeMap<String, Value>,
    ) -> BoxFuture<'static, Result<Value, PortFailure>> {
        async move {
            if self.fenced.load(Ordering::Acquire) {
                return Err(failure("task_cancelled"));
            }
            if args.len() != 1 || !kwargs.is_empty() {
                return Err(failure("invalid_file_input"));
            }
            match name.as_str() {
                "read_file" => {
                    if args[0] != self.expected {
                        return Err(failure("wrong_task_input"));
                    }
                    self.reads.fetch_add(1, Ordering::AcqRel);
                    let child_value = if self.retain_child_heap {
                        let value = tokio::fs::read_to_string(&self.input)
                            .await
                            .map_err(|_| failure("file_read_failed"))?;
                        Some(self.run_retained_child(&transport, task, value).await?)
                    } else {
                        None
                    };
                    self.started.notify_one();
                    if self.pause_read {
                        self.release.notified().await;
                    }
                    let value = match child_value {
                        Some(value) => value,
                        None => tokio::fs::read_to_string(&self.input)
                            .await
                            .map_err(|_| failure("file_read_failed"))?,
                    };
                    assert!(!self.panic_after_read, "actual port panic after file read");
                    self.completed_reads.fetch_add(1, Ordering::AcqRel);
                    Ok(Value::String(value))
                }
                "post_reply" => {
                    self.reply_calls.fetch_add(1, Ordering::AcqRel);
                    let value = args[0].as_str().ok_or_else(|| failure("invalid_reply"))?;
                    tokio::fs::write(&self.reply, value.as_bytes())
                        .await
                        .map_err(|_| failure("file_write_failed"))?;
                    self.writes.fetch_add(1, Ordering::AcqRel);
                    Ok(Value::String(format!(
                        "msg:{}",
                        self.expected["message_id"].as_str().unwrap()
                    )))
                }
                _ => Err(failure("unknown_file_port")),
            }
        }
        .boxed()
    }
    fn finish(
        self: Arc<Self>,
        outcome: TaskOutcome,
    ) -> BoxFuture<'static, Result<TaskOutcome, PortFailure>> {
        async move {
            self.finish_calls.fetch_add(1, Ordering::AcqRel);
            if let TaskOutcome::Completed { reply_ref } = &outcome {
                if reply_ref != &format!("msg:{}", self.expected["message_id"].as_str().unwrap()) {
                    return Err(failure("wrong_reply_reference"));
                }
                let actual = tokio::fs::read_to_string(&self.reply)
                    .await
                    .map_err(|_| failure("reply_not_persisted"))?;
                let source = tokio::fs::read_to_string(&self.input)
                    .await
                    .map_err(|_| failure("file_read_failed"))?;
                if actual != source {
                    return Err(failure("wrong_reply_content"));
                }
                if self.pause_finish {
                    self.finish_started.notify_one();
                    self.finish_release.notified().await;
                }
                self.finish_returned.store(true, Ordering::Release);
                if let Some(kind) = self.completion_storage_failure {
                    return Err(PortFailure::review_completion_storage(kind));
                }
                if self.unclassified_storage_failure {
                    return Err(failure("validator_inventory_storage_unavailable"));
                }
            }
            if self.refuse_finish {
                return Err(failure("completion_refused"));
            }
            Ok(outcome)
        }
        .boxed()
    }
    fn fence(&self) {
        self.fenced.store(true, Ordering::Release);
    }
}

async fn start(source: &str) -> ServiceOwner {
    start_with_capacity(source, 4).await
}
async fn start_with_capacity(source: &str, queue_capacity: usize) -> ServiceOwner {
    let mut boot = boot(source);
    boot.aliases
        .extend(["read_file".into(), "post_reply".into()]);
    ServiceOwner::start(
        worker(),
        boot,
        limits(),
        ActorLimits {
            max_unclaimed: 8,
            max_reserved_frame_bytes: limits().max_frame_bytes * 16,
            max_control_unclaimed: 8,
            max_control_reserved_frame_bytes: limits().max_frame_bytes * 16,
        },
        queue_capacity,
    )
    .await
    .unwrap()
}
async fn graceful(owner: &mut ServiceOwner) {
    owner.request_shutdown();
    let exit = tokio::time::timeout(Duration::from_secs(10), owner.join())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        exit.failure,
        None,
        "failed exchange kinds: {:?}; lifecycle: {:?}; outstanding: {}",
        exit.failed_exchanges
            .iter()
            .map(|receipt| receipt.outcome.as_ref().err().map(|error| error.kind))
            .collect::<Vec<_>>(),
        exit.last_snapshot.lifecycle,
        exit.last_snapshot.outstanding.len()
    );
    assert!(exit.tasks.is_empty());
    assert!(exit.pending_admission.is_none());
    assert!(exit.queued_admissions.is_empty());
    assert!(exit.failed_exchanges.is_empty());
    assert!(exit.rejected_commands.is_empty());
    assert!(exit.transport_inbox.outstanding().unwrap().is_empty());
    let transport = exit.transport.unwrap();
    assert_eq!(transport.kind, StopKind::Graceful);
    assert!(transport.exit_status.unwrap().success());
    assert!(transport.containment_error.is_none());
    assert!(transport.reap_error.is_none());
}

#[tokio::test]
async fn idle_native_worker_death_closes_service_without_a_new_task_or_control_rpc() {
    let mut owner = start(FILE_ROOT).await;
    let client = owner.client();
    let pid = owner.worker_process_id().unwrap();
    assert!(
        tokio::process::Command::new("/bin/kill")
            .args(["-KILL", &pid.to_string()])
            .status()
            .await
            .unwrap()
            .success()
    );
    let exit = tokio::time::timeout(Duration::from_secs(2), owner.join())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(exit.failure, Some(ServiceFailure::Transport));
    assert!(exit.tasks.is_empty());
    assert!(exit.pending_admission.is_none());
    assert!(exit.failed_exchanges.is_empty());
    assert!(exit.transport_inbox.outstanding().unwrap().is_empty());
    let transport = exit.transport.unwrap();
    assert_eq!(transport.kind, StopKind::TransportFailed);
    assert!(!transport.exit_status.unwrap().success());
    assert!(transport.containment_error.is_none());
    assert!(transport.reap_error.is_none());
    let directory = tempfile::tempdir().unwrap();
    let ports = FilePorts::new(directory.path(), "after-exit", false);
    assert!(matches!(
        client.submit(ports.input(), ports),
        Err(ServiceFailure::Closed)
    ));
}

#[tokio::test]
async fn worker_death_during_real_wait_fences_and_retains_late_io_before_service_settlement() {
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start(FILE_ROOT).await;
    let ports = FilePorts::new(directory.path(), "dying", true);
    let ticket = owner.client().submit(ports.input(), ports.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), ports.started.notified())
        .await
        .unwrap();
    let pid = owner.worker_process_id().unwrap();
    assert!(
        tokio::process::Command::new("/bin/kill")
            .args(["-KILL", &pid.to_string()])
            .status()
            .await
            .unwrap()
            .success()
    );
    tokio::time::timeout(Duration::from_secs(2), async {
        while !ports.fenced.load(Ordering::Acquire) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert_eq!(ports.writes.load(Ordering::Acquire), 0);
    assert_eq!(
        ticket.control().stopped(Duration::from_millis(20)).await,
        Err(ServiceFailure::Deadline)
    );
    ports.release.notify_one();
    let exit = tokio::time::timeout(Duration::from_secs(2), owner.join())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(exit.failure, Some(ServiceFailure::Transport));
    assert_eq!(exit.tasks.len(), 1);
    assert_eq!(
        exit.tasks[0].host_results,
        [json!(
            tokio::fs::read_to_string(&ports.input).await.unwrap()
        )]
    );
    assert!(exit.tasks[0].reported_outcome.is_none());
    assert!(!ports.reply.exists());
    assert!(matches!(
        ticket.wait().await,
        Err(ServiceFailure::Transport)
    ));
    assert_eq!(exit.transport.unwrap().kind, StopKind::TransportFailed);
}

#[tokio::test]
async fn live_adapter_reserve_preserves_heap_identity_and_waiting_task_accounting() {
    use brassclaw_monty_host::{process::TaskSettings, service::ServiceHostingLimits};
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start(FILE_ROOT).await;
    let client = owner.client();
    let identity = client.root_identity();
    let heap = client.heap_observation().status;
    let ports = FilePorts::new(directory.path(), "reserve", true);
    let ticket = client.submit(ports.input(), ports.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), ports.started.notified())
        .await
        .unwrap();
    let settings = |revision| TaskSettings {
        revision,
        max_compute_time: Duration::from_secs(600),
        token_budgets_enabled: false,
    };
    let hosting = |reserve| ServiceHostingLimits {
        max_workers: None,
        max_pending_host_calls: None,
        max_frame_bytes: None,
        adapter_reserve_bytes: Some(reserve),
        admission: client.admission_observation().limits,
        max_pending_settings: client.settings_capacity().limit,
        max_retained_attempts: client.retained_attempts().limit,
        actor: None,
        deadlines: None,
    };
    let grown = client
        .publish_control_settings(
            1,
            settings(2),
            client.vm_bounds(),
            8,
            hosting(8 * 1024 * 1024),
        )
        .await
        .unwrap();
    let reduced = client
        .publish_control_settings(2, settings(3), client.vm_bounds(), 8, hosting(0))
        .await
        .unwrap();
    assert_eq!(grown.allocator.adapter_reserve_bytes, 8 * 1024 * 1024);
    assert_eq!(reduced.allocator.adapter_reserve_bytes, 0);
    assert_eq!(
        reduced.allocator.non_vm_reserve_bytes,
        2 * limits().max_frame_bytes
    );
    assert_eq!(
        reduced.allocator.memory_budget_bytes,
        heap.effective.unwrap().max_vm_bytes + 2 * limits().max_frame_bytes
    );
    assert_eq!(client.heap_observation().status, heap);
    assert_eq!(client.root_identity(), identity);
    assert_eq!(grown.accounting.len(), 1);
    assert_eq!(reduced.accounting.len(), 1);
    assert_eq!(grown.accounting[0].task, reduced.accounting[0].task);
    assert_eq!(reduced.accounting[0].effective_revision, 3);
    assert!(
        reduced.accounting[0].compute_time.unwrap() >= grown.accounting[0].compute_time.unwrap()
    );
    assert_eq!(
        client
            .publish_control_settings(1, settings(4), client.vm_bounds(), 8, hosting(4096))
            .await
            .err(),
        Some(ServiceFailure::SettingsConflict)
    );
    assert_eq!(
        client
            .publish_control_settings(3, settings(4), client.vm_bounds(), 8, hosting(usize::MAX))
            .await
            .err(),
        Some(ServiceFailure::InvalidLimits)
    );
    assert_eq!(client.allocator_status(), reduced.allocator);
    ports.release.notify_one();
    let result = tokio::time::timeout(Duration::from_secs(5), ticket.wait())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(result.outcome, TaskOutcome::Completed { .. }));
    assert_eq!(ports.reads.load(Ordering::Acquire), 1);
    assert_eq!(ports.writes.load(Ordering::Acquire), 1);
    graceful(&mut owner).await;
}

#[tokio::test]
async fn boot_is_idle_and_original_opaque_ids_reach_real_ports() {
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start(FILE_ROOT).await;
    let ports = FilePorts::new(directory.path(), "A", false);
    assert_eq!(ports.reads.load(Ordering::Acquire), 0);
    assert_eq!(ports.writes.load(Ordering::Acquire), 0);
    let ticket = owner.client().submit(ports.input(), ports.clone()).unwrap();
    let receipt = tokio::time::timeout(Duration::from_secs(10), ticket.wait())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        receipt.outcome,
        TaskOutcome::Completed {
            reply_ref: "msg:message A".into()
        }
    );
    assert!(receipt.withheld.is_empty());
    assert_eq!(ports.reads.load(Ordering::Acquire), 1);
    assert_eq!(ports.writes.load(Ordering::Acquire), 1);
    // Another task uses this already-parked instance, never another root boot.
    let next = FilePorts::new(directory.path(), "B", false);
    let next_ticket = owner.client().submit(next.input(), next.clone()).unwrap();
    let next_receipt = tokio::time::timeout(Duration::from_secs(10), next_ticket.wait())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        next_receipt.outcome,
        TaskOutcome::Completed {
            reply_ref: "msg:message B".into()
        }
    );
    graceful(&mut owner).await;
}

#[tokio::test]
async fn dropped_waiter_retains_actual_read_and_other_task_progress() {
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start(FILE_ROOT).await;
    let ports = FilePorts::new(directory.path(), "A", true);
    let ticket = owner.client().submit(ports.input(), ports.clone()).unwrap();
    let control = ticket.control();
    tokio::time::timeout(Duration::from_secs(10), ports.started.notified())
        .await
        .unwrap();
    drop(ticket);
    assert_eq!(
        control.stopped(Duration::from_millis(20)).await,
        Err(ServiceFailure::Deadline)
    );
    let other = FilePorts::new(directory.path(), "B", false);
    let ticket = owner.client().submit(other.input(), other.clone()).unwrap();
    let receipt = tokio::time::timeout(Duration::from_secs(10), ticket.wait())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(receipt.outcome, TaskOutcome::Completed { .. }));
    assert_eq!(other.writes.load(Ordering::Acquire), 1);
    assert_eq!(ports.writes.load(Ordering::Acquire), 0);
    ports.release.notify_one();
    let cancelled = tokio::time::timeout(Duration::from_secs(10), control.wait())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        cancelled.outcome,
        TaskOutcome::Failed {
            reason_kind: "task_cancelled".into()
        }
    );
    assert_eq!(cancelled.withheld.len(), 1);
    match &cancelled.withheld[0].answer {
        brassclaw_monty_host::HostAnswer::Return(value) => assert_eq!(
            value.as_str().unwrap(),
            std::fs::read_to_string(&ports.input).unwrap()
        ),
        _ => panic!("retain the actual completed read, not a simulated cancellation result"),
    }
    control.stopped(Duration::from_secs(1)).await.unwrap();
    assert!(!ports.reply.exists());
    graceful(&mut owner).await;
}

#[tokio::test]
async fn live_backlog_limits_preserve_debt_grow_past_channel_size_and_wake_closed_waiters() {
    use brassclaw_monty_host::{process::TaskSettings, service::AdmissionLimits};
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start_with_capacity(FILE_ROOT, 2).await;
    let client = owner.client();
    let identity = client.root_identity();
    let mut busy = Vec::new();
    for label in ["backlog-busy-a", "backlog-busy-b"] {
        let ports = FilePorts::new(directory.path(), label, true);
        let ticket = client.submit(ports.input(), ports.clone()).unwrap();
        tokio::time::timeout(Duration::from_secs(10), ports.started.notified())
            .await
            .unwrap();
        busy.push((ports, ticket));
    }
    let mut queued = Vec::new();
    for label in ["backlog-owned-a", "backlog-owned-b"] {
        let ports = FilePorts::new(directory.path(), label, false);
        let ticket = client.submit(ports.input(), ports.clone()).unwrap();
        queued.push((ports, ticket));
    }
    let before = client.admission_observation();
    assert_eq!(before.tasks, 2);
    assert!(before.bytes > 0);
    let settings = |revision| TaskSettings {
        revision,
        max_compute_time: Duration::from_secs(600),
        token_budgets_enabled: false,
    };
    let reduced = client
        .publish_hosting_settings(
            1,
            settings(2),
            client.vm_bounds(),
            8,
            AdmissionLimits {
                max_tasks: 1,
                max_bytes: before.bytes - 1,
            },
        )
        .await
        .unwrap();
    assert_eq!(reduced.admission.tasks, 2);
    assert_eq!(reduced.admission.bytes, before.bytes);
    assert!(reduced.admission.over_capacity());
    assert_eq!(client.root_identity(), identity);
    let waiting = FilePorts::new(directory.path(), "backlog-waiter", false);
    assert!(matches!(
        client.submit(waiting.input(), waiting.clone()),
        Err(ServiceFailure::Backpressure)
    ));
    let mut abandoned = Box::pin(client.submit_when_available(waiting.input(), waiting.clone()));
    assert!(
        tokio::time::timeout(Duration::from_millis(20), &mut abandoned)
            .await
            .is_err()
    );
    drop(abandoned);
    assert_eq!(client.admission_observation(), reduced.admission);
    let waiter_client = client.clone();
    let waiter_ports = waiting.clone();
    let mut waiter = tokio::spawn(async move {
        waiter_client
            .submit_when_available(waiter_ports.input(), waiter_ports)
            .await
    });
    assert!(
        tokio::time::timeout(Duration::from_millis(20), &mut waiter)
            .await
            .is_err()
    );
    client
        .publish_hosting_settings(
            2,
            settings(3),
            client.vm_bounds(),
            8,
            AdmissionLimits {
                max_tasks: 70,
                max_bytes: before.bytes - 1,
            },
        )
        .await
        .unwrap();
    // Count growth alone cannot override byte ownership.
    assert!(
        tokio::time::timeout(Duration::from_millis(20), &mut waiter)
            .await
            .is_err()
    );
    assert_eq!(client.admission_observation().bytes, before.bytes);
    client
        .publish_hosting_settings(
            3,
            settings(4),
            client.vm_bounds(),
            8,
            AdmissionLimits {
                max_tasks: 70,
                max_bytes: 1024 * 1024,
            },
        )
        .await
        .unwrap();
    let waiting_ticket = tokio::time::timeout(Duration::from_secs(2), waiter)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    queued.push((waiting, waiting_ticket));
    for ordinal in 3..70 {
        let ports = FilePorts::new(
            directory.path(),
            &format!("backlog-growth-{ordinal}"),
            false,
        );
        let ticket = client.submit(ports.input(), ports.clone()).unwrap();
        queued.push((ports, ticket));
    }
    let full = client.admission_observation();
    assert_eq!(full.tasks, 70);
    assert!(!full.over_capacity());
    assert!(full.bytes > before.bytes);
    let closed_waiter = FilePorts::new(directory.path(), "backlog-close", false);
    let mut closed =
        Box::pin(client.submit_when_available(closed_waiter.input(), closed_waiter.clone()));
    assert!(
        tokio::time::timeout(Duration::from_millis(20), &mut closed)
            .await
            .is_err()
    );
    assert!(matches!(
        client
            .publish_hosting_settings(
                2,
                settings(5),
                client.vm_bounds(),
                8,
                AdmissionLimits {
                    max_tasks: 1,
                    max_bytes: 1
                }
            )
            .await,
        Err(ServiceFailure::SettingsConflict)
    ));
    assert_eq!(client.admission_observation(), full);
    client.close_admission();
    assert!(matches!(
        tokio::time::timeout(Duration::from_secs(2), &mut closed)
            .await
            .unwrap(),
        Err(ServiceFailure::Closed)
    ));
    drop(closed);
    for (ports, ticket) in &queued {
        ticket.control().cancel();
        let receipt = tokio::time::timeout(Duration::from_secs(2), ticket.wait())
            .await
            .unwrap()
            .unwrap();
        assert!(receipt.accounting.is_none());
        assert_eq!(
            receipt.outcome,
            TaskOutcome::Failed {
                reason_kind: "task_cancelled".into()
            }
        );
        assert_eq!(ports.reads.load(Ordering::Acquire), 0);
        assert_eq!(ports.writes.load(Ordering::Acquire), 0);
    }
    assert_eq!(client.admission_observation().tasks, 0);
    assert_eq!(client.admission_observation().bytes, 0);
    assert_eq!(closed_waiter.reads.load(Ordering::Acquire), 0);
    for (ports, ticket) in &busy {
        ports.release.notify_one();
        let receipt = tokio::time::timeout(Duration::from_secs(10), ticket.wait())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(receipt.root, identity);
        assert!(matches!(receipt.outcome, TaskOutcome::Completed { .. }));
        assert_eq!(ports.reads.load(Ordering::Acquire), 1);
        assert_eq!(ports.writes.load(Ordering::Acquire), 1);
    }
    graceful(&mut owner).await;
}

#[tokio::test]
async fn queued_cancellation_passes_fifo_front_without_a_free_worker_or_capacity_growth() {
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start_with_capacity(FILE_ROOT, 2).await;
    let client = owner.client();
    let a = FilePorts::new(directory.path(), "busy-a", true);
    let a_ticket = client.submit(a.input(), a.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), a.started.notified())
        .await
        .unwrap();
    let b = FilePorts::new(directory.path(), "busy-b", true);
    let b_ticket = client.submit(b.input(), b.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), b.started.notified())
        .await
        .unwrap();
    let front = FilePorts::new(directory.path(), "queued-front", false);
    let front_ticket = client.submit(front.input(), front.clone()).unwrap();
    let tail = FilePorts::new(directory.path(), "queued-tail", false);
    let tail_ticket = client.submit(tail.input(), tail.clone()).unwrap();
    tail_ticket.control().cancel();
    let receipt = tokio::time::timeout(Duration::from_secs(2), tail_ticket.wait())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        receipt.outcome,
        TaskOutcome::Failed {
            reason_kind: "task_cancelled".into()
        }
    );
    let queued_root = receipt.root;
    assert_eq!(queued_root.source_checksum(), boot(FILE_ROOT).checksum);
    assert!(receipt.accounting.is_none());
    assert!(receipt.withheld.is_empty());
    assert!(tail.fenced.load(Ordering::Acquire));
    assert_eq!(tail.reads.load(Ordering::Acquire), 0);
    assert!(!tail.reply.exists());
    assert_eq!(front.reads.load(Ordering::Acquire), 0);
    assert!(matches!(
        front_ticket
            .control()
            .stopped(Duration::from_millis(20))
            .await,
        Err(ServiceFailure::Deadline)
    ));
    let replacement = FilePorts::new(directory.path(), "queue-replacement", false);
    let replacement_ticket = client
        .submit(replacement.input(), replacement.clone())
        .unwrap();
    let excess = FilePorts::new(directory.path(), "queue-excess", false);
    assert!(matches!(
        client.submit(excess.input(), excess.clone()),
        Err(ServiceFailure::Backpressure)
    ));
    for ticket in [&front_ticket, &replacement_ticket] {
        ticket.control().cancel();
        let receipt = tokio::time::timeout(Duration::from_secs(2), ticket.wait())
            .await
            .unwrap()
            .unwrap();
        assert!(receipt.accounting.is_none());
        assert_eq!(
            receipt.outcome,
            TaskOutcome::Failed {
                reason_kind: "task_cancelled".into()
            }
        );
    }
    a.release.notify_one();
    b.release.notify_one();
    for ticket in [&a_ticket, &b_ticket] {
        let receipt = tokio::time::timeout(Duration::from_secs(10), ticket.wait())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(receipt.root, queued_root);
        assert!(matches!(receipt.outcome, TaskOutcome::Completed { .. }));
        assert!(receipt.accounting.is_some());
    }
    graceful(&mut owner).await;
}

#[tokio::test]
async fn memory_pressure_holds_admission_without_blocking_controls_or_active_results() {
    async fn cancel_waiting(
        client: &brassclaw_monty_host::service::ServiceClient,
        ports: Arc<FilePorts>,
    ) {
        use brassclaw_monty_host::service::TaskSubmission;
        let before = client.admission_observation();
        let cancellation = Notify::new();
        let owner: Arc<dyn TaskPorts> = ports.clone();
        let run = ports.input().run_id;
        let mut waiting = Box::pin(client.submit_unless_cancelled(
            ports.input(),
            owner.clone(),
            cancellation.notified(),
        ));
        assert!(
            tokio::time::timeout(Duration::from_millis(20), waiting.as_mut())
                .await
                .is_err()
        );
        cancellation.notify_one();
        let result = tokio::time::timeout(Duration::from_secs(2), waiting.as_mut())
            .await
            .unwrap()
            .unwrap();
        let TaskSubmission::Cancelled(proof) = result else {
            panic!("never queued");
        };
        drop(waiting);
        assert!(proof.matches(client.root_identity(), &run, &owner));
        assert!(!proof.matches(client.root_identity(), "different-run", &owner));
        let wrong_owner: Arc<dyn TaskPorts> =
            FilePorts::new(ports.input.parent().unwrap(), "different-owner", false);
        assert!(!proof.matches(client.root_identity(), &run, &wrong_owner));
        assert!(ports.fenced.load(Ordering::Acquire));
        assert_eq!(ports.reads.load(Ordering::Acquire), 0);
        assert_eq!(ports.writes.load(Ordering::Acquire), 0);
        assert_eq!(client.admission_observation(), before);
    }
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start_with_capacity(FILE_ROOT, 1).await;
    let pid = owner.worker_process_id();
    let client = owner.client();
    let root = client.root_identity();
    let a = FilePorts::new(directory.path(), "pressure-active-a", true);
    let a_ticket = client.submit(a.input(), a.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), a.started.notified())
        .await
        .unwrap();
    let b = FilePorts::new(directory.path(), "pressure-active-b", true);
    let b_ticket = client.submit(b.input(), b.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), b.started.notified())
        .await
        .unwrap();
    let queued = FilePorts::new(directory.path(), "pressure-queued", false);
    let queued_ticket = client.submit(queued.input(), queued.clone()).unwrap();

    let mut abandoned = Box::pin(client.publish_memory_backpressure(0, true));
    assert!(matches!(
        futures::poll!(abandoned.as_mut()),
        std::task::Poll::Pending
    ));
    drop(abandoned);
    // FIFO control ownership retains the accepted pause after its waiter drops.
    assert_eq!(
        client.publish_memory_backpressure(0, false).await,
        Err(ServiceFailure::SettingsConflict)
    );
    assert!(client.memory_admission_policy().backpressure);
    assert_eq!(client.memory_admission_policy().revision, 1);
    a.release.notify_one();
    let completed = tokio::time::timeout(Duration::from_secs(10), a_ticket.wait())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(completed.outcome, TaskOutcome::Completed { .. }));
    assert_eq!(completed.root, root);
    assert_eq!(queued.reads.load(Ordering::Acquire), 0);
    assert_eq!(
        queued_ticket
            .control()
            .stopped(Duration::from_millis(20))
            .await,
        Err(ServiceFailure::Deadline)
    );

    let waiting = FilePorts::new(directory.path(), "pressure-waiting", false);
    let mut pending = Box::pin(client.submit_when_available(waiting.input(), waiting.clone()));
    // The sole queue credit is held by queued_ticket, not silently expanded.
    assert!(
        tokio::time::timeout(Duration::from_millis(20), pending.as_mut())
            .await
            .is_err()
    );
    cancel_waiting(
        &client,
        FilePorts::new(directory.path(), "cancel-full-queue", false),
    )
    .await;
    queued_ticket.control().cancel();
    let cancelled = tokio::time::timeout(Duration::from_secs(2), queued_ticket.wait())
        .await
        .unwrap()
        .unwrap();
    assert!(cancelled.accounting.is_none());
    assert_eq!(
        cancelled.outcome,
        TaskOutcome::Failed {
            reason_kind: "task_cancelled".into()
        }
    );
    // Its credit is now available, but pressure still prevents VM admission.
    assert!(
        tokio::time::timeout(Duration::from_millis(20), pending.as_mut())
            .await
            .is_err()
    );
    assert_eq!(waiting.reads.load(Ordering::Acquire), 0);
    drop(pending);
    cancel_waiting(
        &client,
        FilePorts::new(directory.path(), "cancel-memory-wait", false),
    )
    .await;

    let current = client.live_task_settings().current();
    client
        .publish_settings(
            current.revision,
            brassclaw_monty_host::process::TaskSettings {
                revision: current.revision + 1,
                max_compute_time: Duration::from_secs(90),
                token_budgets_enabled: current.limits.token_budgets_enabled,
            },
        )
        .await
        .unwrap();
    assert_eq!(
        client.live_task_settings().current().revision,
        current.revision + 1
    );
    let clear = client.publish_memory_backpressure(1, false).await.unwrap();
    assert!(!clear.backpressure);
    assert_eq!(clear.revision, 2);
    // Dropping the parked submission returned its credit. The original input
    // executes once after capacity returns, on the same root and worker process.
    let ticket = tokio::time::timeout(
        Duration::from_secs(2),
        client.submit_when_available(waiting.input(), waiting.clone()),
    )
    .await
    .unwrap()
    .unwrap();
    let completed = tokio::time::timeout(Duration::from_secs(10), ticket.wait())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(completed.root, root);
    assert!(matches!(completed.outcome, TaskOutcome::Completed { .. }));
    assert_eq!(waiting.reads.load(Ordering::Acquire), 1);
    assert_eq!(waiting.writes.load(Ordering::Acquire), 1);
    assert_eq!(owner.worker_process_id(), pid);

    client.publish_memory_backpressure(2, true).await.unwrap();
    let closed = FilePorts::new(directory.path(), "pressure-closed", false);
    let mut pending = Box::pin(client.submit_when_available(closed.input(), closed.clone()));
    assert!(matches!(
        futures::poll!(pending.as_mut()),
        std::task::Poll::Pending
    ));
    client.close_admission();
    assert!(matches!(
        tokio::time::timeout(Duration::from_secs(2), pending.as_mut())
            .await
            .unwrap(),
        Err(ServiceFailure::Closed)
    ));
    drop(pending);
    assert_eq!(closed.reads.load(Ordering::Acquire), 0);
    b.release.notify_one();
    let completed = tokio::time::timeout(Duration::from_secs(10), b_ticket.wait())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(completed.outcome, TaskOutcome::Completed { .. }));
    graceful(&mut owner).await;
}

#[tokio::test]
async fn fatal_worker_exit_fences_and_retains_queued_inputs_before_held_io_finishes() {
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start_with_capacity(FILE_ROOT, 2).await;
    let client = owner.client();
    let a = FilePorts::new(directory.path(), "fatal-busy-a", true);
    let a_ticket = client.submit(a.input(), a.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), a.started.notified())
        .await
        .unwrap();
    let b = FilePorts::new(directory.path(), "fatal-busy-b", true);
    let b_ticket = client.submit(b.input(), b.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), b.started.notified())
        .await
        .unwrap();
    let c = FilePorts::new(directory.path(), "fatal-queued-c", false);
    let c_ticket = client.submit(c.input(), c.clone()).unwrap();
    let d = FilePorts::new(directory.path(), "fatal-queued-d", false);
    let d_ticket = client.submit(d.input(), d.clone()).unwrap();
    assert!(
        tokio::process::Command::new("/bin/kill")
            .args(["-KILL", &owner.worker_process_id().unwrap().to_string()])
            .status()
            .await
            .unwrap()
            .success()
    );
    for ticket in [&c_ticket, &d_ticket] {
        assert!(matches!(
            tokio::time::timeout(Duration::from_secs(2), ticket.wait())
                .await
                .unwrap(),
            Err(ServiceFailure::Transport)
        ));
    }
    for ports in [&c, &d] {
        assert!(ports.fenced.load(Ordering::Acquire));
        assert_eq!(ports.reads.load(Ordering::Acquire), 0);
        assert!(!ports.reply.exists());
    }
    assert!(matches!(
        client.submit(c.input(), c.clone()),
        Err(ServiceFailure::Closed)
    ));
    assert!(
        tokio::time::timeout(Duration::from_millis(20), owner.join())
            .await
            .is_err()
    );
    a.release.notify_one();
    b.release.notify_one();
    let exit = tokio::time::timeout(Duration::from_secs(10), owner.join())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(exit.failure, Some(ServiceFailure::Transport));
    assert!(exit.pending_admission.is_none());
    assert_eq!(exit.queued_admissions.len(), 2);
    assert_eq!(exit.queued_admissions[0].input, c.retained_input());
    assert_eq!(exit.queued_admissions[1].input, d.retained_input());
    assert_eq!(exit.tasks.len(), 2);
    for ticket in [&a_ticket, &b_ticket] {
        assert!(matches!(
            ticket.wait().await,
            Err(ServiceFailure::Transport)
        ));
    }
    let transport = exit.transport.unwrap();
    assert_eq!(transport.kind, StopKind::TransportFailed);
    assert!(transport.exit_status.is_some());
    assert!(transport.containment_error.is_none());
    assert!(transport.reap_error.is_none());
}

fn review_storage_root() -> String {
    let original = "        await host.finish_task(token, outcome)";
    assert_eq!(FILE_ROOT.matches(original).count(), 1);
    FILE_ROOT.replace(original, r#"        try:
            await host.finish_task(token, outcome)
        except RuntimeError as error:
            reason = str(error)
            if reason not in ['validator_receipt_structural_review_persist_failed',
                              'validator_receipt_evidence_persist_failed',
                              'validator_inventory_storage_unavailable']:
                raise
            await host.finish_task(token, {'status': 'failed', 'reply_ref': None, 'reason_kind': reason})"#)
}

#[tokio::test]
async fn typed_review_storage_failure_reaches_python_without_replaying_actual_file_effects() {
    use brassclaw_monty_host::{heap::HeapSettings, service::ReviewCompletionStorageFailure};
    // Controlled hosting fixture, not a production review/storage receipt. The
    // production Source regression separately injects a real PostgreSQL fault.
    let source = review_storage_root();
    for (kind, reason) in [
        (
            ReviewCompletionStorageFailure::StructuralReview,
            "validator_receipt_structural_review_persist_failed",
        ),
        (
            ReviewCompletionStorageFailure::ComponentEvidence,
            "validator_receipt_evidence_persist_failed",
        ),
        (
            ReviewCompletionStorageFailure::SourceObservation,
            "validator_inventory_storage_unavailable",
        ),
    ] {
        for held_publication in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            let mut owner = start(&source).await;
            let client = owner.client();
            let identity = client.root_identity();
            let mut ports = FilePorts::new(directory.path(), "review-storage", false);
            let fixture = Arc::get_mut(&mut ports).unwrap();
            fixture.completion_storage_failure = Some(kind);
            fixture.pause_finish = held_publication;
            let ticket = client.submit(ports.input(), ports.clone()).unwrap();
            let mut publication = None;
            let mut committed_file = None;
            let release = Arc::new(Notify::new());
            if held_publication {
                tokio::time::timeout(Duration::from_secs(10), ports.finish_started.notified())
                    .await
                    .unwrap();
                let entered = Arc::new(Notify::new());
                let initial = client.heap_observation().status.effective.unwrap();
                let publishing = client.clone();
                let entered_call = entered.clone();
                let release_call = release.clone();
                let commit_path = directory.path().join("actual-heap-settings.json");
                let committing_path = commit_path.clone();
                let next_heap = HeapSettings {
                    revision: initial.revision.checked_add(1).unwrap(),
                    max_vm_bytes: initial.max_vm_bytes,
                };
                let heap_bytes = serde_json::to_vec(&next_heap).unwrap();
                committed_file = Some((commit_path, heap_bytes.clone()));
                publication = Some(tokio_util::task::AbortOnDropHandle::new(tokio::spawn(
                    async move {
                        publishing
                            .publish_heap_transaction(
                                initial.revision,
                                next_heap,
                                Box::pin(async move {
                                    entered_call.notify_one();
                                    release_call.notified().await;
                                    use std::io::Write;
                                    let written = std::fs::OpenOptions::new()
                                        .write(true)
                                        .create_new(true)
                                        .open(committing_path)
                                        .and_then(|mut file| {
                                            file.write_all(&heap_bytes)?;
                                            file.sync_all()
                                        });
                                    if written.is_ok() {
                                        brassclaw_monty_host::service::HeapCommitOutcome::Committed
                                    } else {
                                        brassclaw_monty_host::service::HeapCommitOutcome::Unknown
                                    }
                                }),
                            )
                            .await
                    },
                )));
                tokio::time::timeout(Duration::from_secs(10), entered.notified())
                    .await
                    .unwrap();
                ports.finish_release.notify_one();
                // This flag is set by the actual future's final poll. During
                // the held publication only with_host_progress can poll it.
                tokio::time::timeout(Duration::from_secs(10), async {
                    while !ports.finish_returned.load(Ordering::Acquire) {
                        tokio::task::yield_now().await;
                    }
                })
                .await
                .unwrap();
                assert!(ticket.control().receipt().is_none());
                release.notify_one();
            }
            if let Some(publication) = publication {
                tokio::time::timeout(Duration::from_secs(10), publication)
                    .await
                    .unwrap()
                    .unwrap()
                    .unwrap();
            }
            if let Some((path, expected)) = committed_file {
                assert_eq!(std::fs::read(path).unwrap(), expected);
            }
            let receipt = tokio::time::timeout(Duration::from_secs(10), ticket.wait())
                .await
                .unwrap()
                .unwrap();
            assert_eq!(
                receipt.outcome,
                TaskOutcome::Failed {
                    reason_kind: reason.into()
                }
            );
            assert!(receipt.withheld.is_empty());
            assert_eq!(ports.finish_calls.load(Ordering::Acquire), 2);
            assert_eq!(ports.reads.load(Ordering::Acquire), 1);
            assert_eq!(ports.writes.load(Ordering::Acquire), 1);
            assert_eq!(
                std::fs::read(&ports.reply).unwrap(),
                std::fs::read(&ports.input).unwrap()
            );
            let next = FilePorts::new(directory.path(), "after-review-storage", false);
            let next = client.submit(next.input(), next).unwrap();
            assert!(matches!(
                tokio::time::timeout(Duration::from_secs(10), next.wait())
                    .await
                    .unwrap()
                    .unwrap()
                    .outcome,
                TaskOutcome::Completed { .. }
            ));
            assert_eq!(client.root_identity(), identity);
            graceful(&mut owner).await;
        }
    }
}

#[tokio::test]
async fn review_storage_failure_cannot_retry_success_or_reopen_effect_ports() {
    use brassclaw_monty_host::service::ReviewCompletionStorageFailure;
    let failed_finish = "await host.finish_task(token, {'status': 'failed', 'reply_ref': None, 'reason_kind': reason})";
    for (replacement, expected) in [
        (
            "await host.finish_task(token, outcome)",
            ServiceFailure::InvalidPortResult,
        ),
        (
            "await host.post_reply(token, 'must not publish again')",
            ServiceFailure::Transport,
        ),
    ] {
        let directory = tempfile::tempdir().unwrap();
        let source = review_storage_root();
        assert_eq!(source.matches(failed_finish).count(), 1);
        let source = source.replace(failed_finish, replacement);
        let mut owner = start(&source).await;
        let client = owner.client();
        let mut ports = FilePorts::new(directory.path(), "review-storage-fenced", false);
        Arc::get_mut(&mut ports).unwrap().completion_storage_failure =
            Some(ReviewCompletionStorageFailure::SourceObservation);
        let ticket = client.submit(ports.input(), ports.clone()).unwrap();
        assert!(
            matches!(tokio::time::timeout(Duration::from_secs(10), ticket.wait()).await.unwrap(),
            Err(error) if error == expected)
        );
        let exit = tokio::time::timeout(Duration::from_secs(10), owner.join())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(exit.failure, Some(expected));
        assert_eq!(ports.finish_calls.load(Ordering::Acquire), 1);
        assert_eq!(ports.reads.load(Ordering::Acquire), 1);
        assert_eq!(ports.writes.load(Ordering::Acquire), 1);
        assert_eq!(exit.tasks.len(), 1);
        assert!(exit.tasks[0].reported_outcome.is_none());
    }
}

#[tokio::test]
async fn unclassified_finish_error_cannot_enter_review_storage_recovery_by_its_reason() {
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start(&review_storage_root()).await;
    let client = owner.client();
    let mut ports = FilePorts::new(directory.path(), "unclassified-review-storage", false);
    Arc::get_mut(&mut ports)
        .unwrap()
        .unclassified_storage_failure = true;
    let ticket = client.submit(ports.input(), ports.clone()).unwrap();
    assert!(matches!(
        tokio::time::timeout(Duration::from_secs(10), ticket.wait())
            .await
            .unwrap(),
        Err(ServiceFailure::InvalidPortResult)
    ));
    let exit = tokio::time::timeout(Duration::from_secs(10), owner.join())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(exit.failure, Some(ServiceFailure::InvalidPortResult));
    assert_eq!(ports.finish_calls.load(Ordering::Acquire), 1);
    assert_eq!(ports.reads.load(Ordering::Acquire), 1);
    assert_eq!(ports.writes.load(Ordering::Acquire), 1);
    assert_eq!(exit.tasks.len(), 1);
    assert!(exit.tasks[0].reported_outcome.is_none());
}

#[tokio::test]
async fn refused_completion_preserves_confirmed_reply_and_fences_queued_work_without_replay() {
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start_with_capacity(FILE_ROOT, 2).await;
    let client = owner.client();
    let mut completed = FilePorts::new(directory.path(), "refused-completion", true);
    Arc::get_mut(&mut completed).unwrap().refuse_finish = true;
    let completed_ticket = client.submit(completed.input(), completed.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), completed.started.notified())
        .await
        .unwrap();
    let held = FilePorts::new(directory.path(), "refused-held", true);
    let held_ticket = client.submit(held.input(), held.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), held.started.notified())
        .await
        .unwrap();
    let queued = FilePorts::new(directory.path(), "refused-queued", false);
    let queued_ticket = client.submit(queued.input(), queued.clone()).unwrap();
    completed.release.notify_one();
    assert!(matches!(
        tokio::time::timeout(Duration::from_secs(10), queued_ticket.wait())
            .await
            .unwrap(),
        Err(ServiceFailure::InvalidPortResult)
    ));
    assert!(queued.fenced.load(Ordering::Acquire));
    assert_eq!(queued.reads.load(Ordering::Acquire), 0);
    assert_eq!(queued.writes.load(Ordering::Acquire), 0);
    assert!(
        tokio::time::timeout(Duration::from_millis(20), owner.join())
            .await
            .is_err()
    );
    held.release.notify_one();
    let exit = tokio::time::timeout(Duration::from_secs(10), owner.join())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(exit.failure, Some(ServiceFailure::InvalidPortResult));
    assert_eq!(exit.tasks.len(), 2);
    assert!(
        exit.tasks
            .iter()
            .all(|task| task.reported_outcome.is_none())
    );
    assert_eq!(exit.queued_admissions.len(), 1);
    assert_eq!(exit.queued_admissions[0].input, queued.retained_input());
    for ticket in [&completed_ticket, &held_ticket] {
        assert!(matches!(
            ticket.wait().await,
            Err(ServiceFailure::InvalidPortResult)
        ));
    }
    assert_eq!(completed.reads.load(Ordering::Acquire), 1);
    assert_eq!(completed.writes.load(Ordering::Acquire), 1);
    assert_eq!(
        tokio::fs::read(&completed.reply).await.unwrap(),
        tokio::fs::read(&completed.input).await.unwrap()
    );
    assert!(completed.fenced.load(Ordering::Acquire));
    assert!(held.fenced.load(Ordering::Acquire));
}

#[tokio::test]
async fn actual_fatal_admission_retains_issued_handle_and_original_work() {
    let directory = tempfile::tempdir().unwrap();
    let source = "import asyncio\nasync def worker(i):\n    task = await host.await_next_task(i)\n    if task is not None:\n        raise RuntimeError('fatal root')\nawait asyncio.gather(*[worker(i) for i in range(worker_count)])";
    let mut owner = start(source).await;
    let ports = FilePorts::new(directory.path(), "A", false);
    let ticket = owner.client().submit(ports.input(), ports.clone()).unwrap();
    assert!(matches!(
        tokio::time::timeout(Duration::from_secs(10), ticket.wait())
            .await
            .unwrap(),
        Err(ServiceFailure::Transport)
    ));
    assert!(
        ticket.control().unsubmitted_rejection().is_none(),
        "an uncertain Admit must never issue no-VM rejection proof"
    );
    let exit = owner.join().await.unwrap();
    assert_eq!(exit.failure, Some(ServiceFailure::Transport));
    let pending = exit
        .pending_admission
        .expect("retain admission even before a first port");
    assert_eq!(pending.input, ports.retained_input());
    assert_eq!(exit.failed_exchanges.len(), 1);
    let failed = exit.failed_exchanges[0].outcome.as_ref().err().unwrap();
    assert!(failed.snapshot.as_ref().unwrap().admitted_task.is_some());
    assert_eq!(failed.snapshot.as_ref().unwrap().task_accounting.len(), 1);
    assert!(ports.fenced.load(Ordering::Acquire));
    assert_eq!(ports.reads.load(Ordering::Acquire), 0);
    assert_eq!(ports.writes.load(Ordering::Acquire), 0);
    assert_eq!(exit.transport.unwrap().kind, StopKind::InstanceFailed);
}

#[tokio::test]
async fn port_panic_contains_instance_and_preserves_task_for_reconciliation() {
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start(FILE_ROOT).await;
    let mut ports = FilePorts::new(directory.path(), "A", false);
    Arc::get_mut(&mut ports).unwrap().panic_after_read = true;
    let ticket = owner.client().submit(ports.input(), ports.clone()).unwrap();
    assert!(matches!(
        tokio::time::timeout(Duration::from_secs(10), ticket.wait())
            .await
            .unwrap(),
        Err(ServiceFailure::InvalidPortResult)
    ));
    let exit = owner.join().await.unwrap();
    assert_eq!(exit.failure, Some(ServiceFailure::InvalidPortResult));
    assert_eq!(exit.tasks.len(), 1);
    assert_eq!(ports.reads.load(Ordering::Acquire), 1);
    assert_eq!(ports.writes.load(Ordering::Acquire), 0);
    assert!(ports.fenced.load(Ordering::Acquire));
    assert!(!exit.last_snapshot.outstanding.is_empty());
    assert!(exit.transport.unwrap().exit_status.is_some());
}

#[tokio::test]
async fn port_panic_during_durable_publication_fences_and_retains_the_owned_write() {
    use brassclaw_monty_host::{
        process::WorkerCommand,
        service::{DurableSettingsCommit, HeapCommitOutcome, ServiceHostingLimits},
    };
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start(FILE_ROOT).await;
    let client = owner.client();
    let initial = client.live_task_settings().current();
    let mut ports = FilePorts::new(directory.path(), "publication-panic", true);
    Arc::get_mut(&mut ports).unwrap().panic_after_read = true;
    let task = client.submit(ports.input(), ports.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(2), ports.started.notified())
        .await
        .unwrap();
    let written = Arc::new(Notify::new());
    let release = Arc::new(Notify::new());
    let path = directory.path().join("settings-before-host-panic");
    let settings = brassclaw_monty_host::process::TaskSettings {
        revision: initial.revision + 1,
        ..initial.into()
    };
    let hosting = ServiceHostingLimits {
        max_workers: None,
        max_pending_host_calls: None,
        max_frame_bytes: None,
        adapter_reserve_bytes: None,
        admission: client.admission_observation().limits,
        max_pending_settings: client.settings_capacity().limit,
        max_retained_attempts: client.retained_attempts().limit,
        actor: None,
        deadlines: None,
    };
    let publication = tokio::spawn({
        let client = client.clone();
        let path = path.clone();
        let written = written.clone();
        let release = release.clone();
        async move {
            client
                .publish_control_settings_transaction(
                    initial.revision,
                    settings,
                    client.vm_bounds(),
                    8,
                    hosting,
                    DurableSettingsCommit {
                        heap_update: None,
                        timeout: Duration::from_secs(2),
                        future: Box::pin(async move {
                            use std::io::Write;
                            let mut file = std::fs::OpenOptions::new()
                                .write(true)
                                .create_new(true)
                                .open(path)
                                .unwrap();
                            file.write_all(settings.revision.to_string().as_bytes())
                                .unwrap();
                            file.sync_all().unwrap();
                            written.notify_one();
                            release.notified().await;
                            HeapCommitOutcome::Committed
                        }),
                    },
                )
                .await
        }
    });
    tokio::time::timeout(Duration::from_secs(2), written.notified())
        .await
        .unwrap();
    ports.release.notify_one();
    assert!(matches!(
        tokio::time::timeout(Duration::from_millis(500), publication)
            .await
            .unwrap()
            .unwrap(),
        Err(ServiceFailure::InvalidPortResult)
    ));
    assert!(ports.fenced.load(Ordering::Acquire));
    let next = FilePorts::new(directory.path(), "after-publication-panic", false);
    assert!(matches!(
        client.submit(next.input(), next),
        Err(ServiceFailure::Closed)
    ));
    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        settings.revision.to_string()
    );
    // Containment must still observe the independently owned durable operation.
    // A disappearing RPC waiter does not undo its actual synchronized write.
    let mut joining = Box::pin(owner.join());
    assert!(
        tokio::time::timeout(Duration::from_millis(20), &mut joining)
            .await
            .is_err()
    );
    release.notify_one();
    let exit = tokio::time::timeout(Duration::from_secs(2), joining)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(exit.failure, Some(ServiceFailure::InvalidPortResult));
    assert_eq!(exit.tasks.len(), 1);
    assert_eq!(ports.reads.load(Ordering::Acquire), 1);
    assert_eq!(ports.writes.load(Ordering::Acquire), 0);
    assert!(!ports.reply.exists());
    assert!(matches!(
        task.wait().await,
        Err(ServiceFailure::InvalidPortResult)
    ));
    let outstanding = exit.transport_inbox.outstanding().unwrap();
    assert_eq!(outstanding.len(), 1);
    let receipt = exit.transport_inbox.try_take(outstanding[0]).unwrap();
    assert!(receipt.transport_started);
    assert!(matches!(receipt.original_command().unwrap(),
        WorkerCommand::Recipe {
            command: brassclaw_monty_host::process::RecipeCommand::UpdateRuntimeSettings {
                max_pending_host_calls: None,
                max_workers: None,
                settings: retained, ..
            }
        } if retained == settings));
    let snapshot = match &receipt.outcome {
        Ok(snapshot) => snapshot,
        Err(error) => error.snapshot.as_deref().unwrap(),
    };
    assert_eq!(
        snapshot.effective_task_settings.unwrap().revision,
        settings.revision
    );
    let transport = exit.transport.unwrap();
    assert!(transport.exit_status.is_some());
    assert!(transport.containment_error.is_none());
    assert!(transport.reap_error.is_none());
}

#[tokio::test]
async fn settings_publication_preserves_active_task_consumption_and_rejects_stale_edits() {
    use brassclaw_monty_host::process::TaskSettings;
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start(FILE_ROOT).await;
    let client = owner.client();
    let live = client.live_task_settings();
    let ports = FilePorts::new(directory.path(), "live-settings", true);
    let ticket = client.submit(ports.input(), ports.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), ports.started.notified())
        .await
        .unwrap();
    let first = client
        .publish_settings(
            1,
            TaskSettings {
                revision: 2,
                max_compute_time: Duration::from_secs(7200),
                token_budgets_enabled: true,
            },
        )
        .await
        .unwrap();
    assert_eq!(first.effective_settings.revision, 2);
    assert_eq!(
        first.effective_settings.max_compute_time,
        Duration::from_secs(7200)
    );
    assert_eq!(live.current().revision, 2);
    assert_eq!(first.accounting.len(), 1);
    let usage = first.accounting[0].compute_time.unwrap();
    assert!(usage > Duration::ZERO);
    assert_eq!(first.accounting[0].effective_revision, 2);
    let stale = client
        .publish_settings(
            1,
            TaskSettings {
                revision: 3,
                max_compute_time: Duration::from_secs(600),
                token_budgets_enabled: false,
            },
        )
        .await;
    assert!(matches!(stale, Err(ServiceFailure::SettingsConflict)));
    assert_eq!(live.current().revision, 2);
    let second = client
        .publish_settings(
            2,
            TaskSettings {
                revision: 3,
                max_compute_time: Duration::from_secs(1),
                token_budgets_enabled: false,
            },
        )
        .await
        .unwrap();
    assert_eq!(second.effective_settings.revision, 3);
    assert_eq!(
        second.effective_settings.max_compute_time,
        Duration::from_secs(1)
    );
    assert_eq!(live.current().revision, 3);
    assert_eq!(
        second.accounting[0].compute_time.unwrap(),
        usage,
        "host waiting and settings transport do not debit or reset task compute time"
    );
    ports.release.notify_one();
    let receipt = tokio::time::timeout(Duration::from_secs(10), ticket.wait())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(receipt.outcome, TaskOutcome::Completed { .. }));
    let accounting = receipt.accounting.as_ref().unwrap();
    assert_eq!(accounting.effective_revision, 3);
    assert!(accounting.compute_time.unwrap() >= usage);
    assert!(accounting.failure.is_none());
    graceful(&mut owner).await;
}

#[tokio::test]
async fn owned_heap_edits_reject_unsafe_limits_and_survive_dropped_waiter_during_real_io() {
    use brassclaw_monty_host::heap::HeapSettings;
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start(FILE_ROOT).await;
    let client = owner.client();
    let initial = client.heap_observation();
    assert!(initial.vm_live_bytes > 0);
    assert_eq!(initial.status.effective.unwrap().revision, 1);
    let ports = FilePorts::new(directory.path(), "live-heap", true);
    let ticket = client.submit(ports.input(), ports.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), ports.started.notified())
        .await
        .unwrap();
    assert_eq!(
        client
            .publish_heap(
                1,
                HeapSettings {
                    revision: 2,
                    max_vm_bytes: 1
                },
                false
            )
            .await,
        Err(ServiceFailure::UnsafeHeapReduction)
    );
    assert_eq!(client.heap_observation().status, initial.status);
    assert_eq!(
        client
            .publish_heap(
                1,
                HeapSettings {
                    revision: 2,
                    max_vm_bytes: 0
                },
                false
            )
            .await,
        Err(ServiceFailure::InvalidLimits)
    );
    let mut abandoned = Box::pin(client.publish_heap(
        1,
        HeapSettings {
            revision: 2,
            max_vm_bytes: 32 * 1024 * 1024,
        },
        false,
    ));
    assert!(matches!(
        futures::poll!(abandoned.as_mut()),
        std::task::Poll::Pending
    ));
    drop(abandoned);
    // FIFO admission of control requests establishes that revision 2 was
    // actually applied despite its waiter being dropped, before revision 3.
    let third = client
        .publish_heap(
            2,
            HeapSettings {
                revision: 3,
                max_vm_bytes: 16 * 1024 * 1024,
            },
            false,
        )
        .await
        .unwrap();
    assert_eq!(third.status.effective.unwrap().revision, 3);
    assert_eq!(client.heap_observation(), third);
    assert_eq!(client.live_task_settings().current().revision, 1);
    assert_eq!(
        ports.writes.load(Ordering::Acquire),
        0,
        "waiting I/O was not replayed or completed by the edit"
    );
    ports.release.notify_one();
    let receipt = tokio::time::timeout(Duration::from_secs(10), ticket.wait())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(receipt.outcome, TaskOutcome::Completed { .. }));
    assert_eq!(ports.reads.load(Ordering::Acquire), 1);
    assert_eq!(ports.writes.load(Ordering::Acquire), 1);
    graceful(&mut owner).await;
}

#[tokio::test]
async fn normal_completion_releases_child_heap_before_receipt_and_keeps_global_root() {
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start(FILE_ROOT).await;
    let client = owner.client();
    let initial = client.heap_observation();
    let mut ports = FilePorts::new(directory.path(), "completed-memory", true);
    Arc::get_mut(&mut ports).unwrap().retain_child_heap = true;
    let ticket = client.submit(ports.input(), ports.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), ports.started.notified())
        .await
        .unwrap();
    let occupied = ports.retained_vm_bytes.load(Ordering::Acquire);
    assert!(occupied >= initial.vm_live_bytes + 2 * 1024 * 1024);
    ports.release.notify_one();
    let receipt = tokio::time::timeout(Duration::from_secs(10), ticket.wait())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(receipt.outcome, TaskOutcome::Completed { .. }));
    let released = client.heap_observation();
    assert!(
        released.vm_live_bytes + 2 * 1024 * 1024 <= occupied,
        "completion must publish the post-release observation, including while idle"
    );
    assert_eq!(released.status, initial.status);
    assert_eq!(ports.reads.load(Ordering::Acquire), 1);
    assert_eq!(ports.writes.load(Ordering::Acquire), 1);
    // Retain the first ticket/receipt to catch service-side context leaks. A
    // completed caller retaining its receipt must not retain the child VM.
    let next = FilePorts::new(directory.path(), "after-completion", false);
    let next_ticket = client.submit(next.input(), next.clone()).unwrap();
    let next_receipt = tokio::time::timeout(Duration::from_secs(10), next_ticket.wait())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(next_receipt.root, receipt.root);
    assert!(matches!(
        next_receipt.outcome,
        TaskOutcome::Completed { .. }
    ));
    assert_eq!(next.reads.load(Ordering::Acquire), 1);
    assert_eq!(next.writes.load(Ordering::Acquire), 1);
    graceful(&mut owner).await;
}

#[tokio::test]
async fn live_bounds_reach_retained_children_without_resetting_feeds_or_recipe_locals() {
    use brassclaw_monty_host::process::TaskSettings;
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start(FILE_ROOT).await;
    let pid = owner.worker_process_id();
    let client = owner.client();
    let mut ports = FilePorts::new(directory.path(), "live-child-limits", false);
    let port = Arc::get_mut(&mut ports).unwrap();
    port.retain_child_heap = true;
    port.resume_child_after_edit = true;
    let ticket = client.submit(ports.input(), ports.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), ports.started.notified())
        .await
        .unwrap();
    let mut bounds = client.vm_bounds();
    bounds.max_feeds = 2;
    bounds.execution_slice = Duration::from_millis(1);
    let update = client
        .publish_runtime_settings(
            1,
            TaskSettings {
                revision: 2,
                max_compute_time: Duration::from_secs(30),
                token_budgets_enabled: false,
            },
            bounds,
        )
        .await
        .unwrap();
    assert_eq!(client.vm_bounds(), bounds);
    assert_eq!(update.accounting.len(), 1);
    assert!(update.accounting[0].compute_time.unwrap() > Duration::ZERO);
    assert_eq!(owner.worker_process_id(), pid);
    let mut invalid = bounds;
    invalid.max_source_bytes = 1;
    assert!(matches!(
        client
            .publish_runtime_settings(
                2,
                TaskSettings {
                    revision: 3,
                    max_compute_time: Duration::from_secs(30),
                    token_budgets_enabled: false,
                },
                invalid
            )
            .await,
        Err(ServiceFailure::InvalidLimits)
    ));
    assert_eq!(client.live_task_settings().current().revision, 2);
    assert_eq!(client.vm_bounds(), bounds);
    ports.release.notify_one();
    let receipt = tokio::time::timeout(Duration::from_secs(10), ticket.wait())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(receipt.outcome, TaskOutcome::Completed { .. }));
    assert_eq!(
        std::fs::read(&ports.reply).unwrap(),
        std::fs::read(&ports.input).unwrap()
    );
    graceful(&mut owner).await;
}

#[tokio::test]
async fn live_child_capacity_drains_owned_contexts_and_keeps_their_original_state() {
    use brassclaw_monty_host::process::{
        ProcessFailure, RecipeCommand, RecipeEvent, TaskSettings, WorkerCommand,
    };
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start(FILE_ROOT).await;
    let client = owner.client();
    let identity = client.root_identity();
    let (opened_tx, mut opened_rx) = tokio::sync::mpsc::channel(2);
    let mut children = Vec::new();
    for label in ["context-capacity-a", "context-capacity-b"] {
        let mut ports = FilePorts::new(directory.path(), label, false);
        let writable = Arc::get_mut(&mut ports).unwrap();
        writable.retain_child_heap = true;
        writable.resume_child_after_edit = true;
        writable.child_opened = Some(opened_tx.clone());
        let ticket = client.submit(ports.input(), ports.clone()).unwrap();
        tokio::time::timeout(Duration::from_secs(10), ports.started.notified())
            .await
            .unwrap();
        children.push((ports, ticket));
    }
    let HeldChild {
        task,
        parent,
        transport,
    } = opened_rx.recv().await.unwrap();
    let before = client.recipe_context_capacity();
    assert_eq!(before.active, 2);
    let mut bounds = client.vm_bounds();
    bounds.max_feeds = 2;
    let reduced = client
        .publish_execution_settings(
            1,
            TaskSettings {
                revision: 2,
                max_compute_time: Duration::from_secs(30),
                token_budgets_enabled: false,
            },
            bounds,
            1,
        )
        .await
        .unwrap();
    assert_eq!(reduced.recipe_context_capacity.limit, 1);
    assert_eq!(reduced.recipe_context_capacity.active, 2);
    assert_eq!(reduced.accounting.len(), 2);
    assert!(reduced.accounting.iter().all(|account| {
        account
            .compute_time
            .is_some_and(|elapsed| elapsed > Duration::ZERO)
    }));
    let denied = transport
        .try_submit(WorkerCommand::Recipe {
            command: RecipeCommand::Open {
                task,
                parent: Some(parent),
            },
        })
        .unwrap()
        .wait()
        .await
        .unwrap();
    assert!(matches!(
        denied.outcome,
        Err(brassclaw_monty_host::process::ProcessError {
            kind: ProcessFailure::Vm(brassclaw_monty_host::VmFailure::ResourceLimit),
            ..
        })
    ));
    assert_eq!(client.recipe_context_capacity().active, 2);
    let grown = client
        .publish_execution_settings(
            2,
            TaskSettings {
                revision: 3,
                max_compute_time: Duration::from_secs(30),
                token_budgets_enabled: false,
            },
            bounds,
            3,
        )
        .await
        .unwrap();
    assert_eq!(grown.recipe_context_capacity.limit, 3);
    let opened = transport
        .try_submit(WorkerCommand::Recipe {
            command: RecipeCommand::Open {
                task,
                parent: Some(parent),
            },
        })
        .unwrap()
        .wait()
        .await
        .unwrap()
        .outcome
        .unwrap();
    assert!(matches!(opened.recipe, Some(RecipeEvent::Opened { .. })));
    assert_eq!(client.recipe_context_capacity().active, 3);
    for (ports, ticket) in children {
        ports.release.notify_one();
        let receipt = tokio::time::timeout(Duration::from_secs(10), ticket.wait())
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(receipt.outcome, TaskOutcome::Completed { .. }));
        assert_eq!(receipt.root, identity);
        assert!(ports.child_resumed.load(Ordering::Acquire));
        assert_eq!(
            std::fs::read(&ports.reply).unwrap(),
            std::fs::read(&ports.input).unwrap()
        );
        assert_eq!(ports.writes.load(Ordering::Acquire), 1);
    }
    assert_eq!(client.recipe_context_capacity().active, 0);
    assert_eq!(client.root_identity(), identity);
    graceful(&mut owner).await;
}

#[tokio::test]
async fn reduced_value_limit_preserves_completed_host_result_and_fails_only_its_task() {
    use brassclaw_monty_host::{HostAnswer, process::TaskSettings};
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start(FILE_ROOT).await;
    let pid = owner.worker_process_id();
    let client = owner.client();
    let ports = FilePorts::new(directory.path(), "large-result", true);
    let content = "actual file payload Ü".repeat(512);
    std::fs::write(&ports.input, &content).unwrap();
    let ticket = client.submit(ports.input(), ports.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), ports.started.notified())
        .await
        .unwrap();
    let mut bounds = client.vm_bounds();
    bounds.max_value_bytes = 1024;
    client
        .publish_runtime_settings(
            1,
            TaskSettings {
                revision: 2,
                max_compute_time: Duration::from_secs(30),
                token_budgets_enabled: false,
            },
            bounds,
        )
        .await
        .unwrap();
    ports.release.notify_one();
    let receipt = tokio::time::timeout(Duration::from_secs(10), ticket.wait())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(receipt.outcome, TaskOutcome::Failed { .. }));
    assert_eq!(receipt.withheld.len(), 1);
    assert!(
        matches!(&receipt.withheld[0].answer, HostAnswer::Return(value) if value.as_str() == Some(content.as_str()))
    );
    assert_eq!(ports.reads.load(Ordering::Acquire), 1);
    assert_eq!(ports.writes.load(Ordering::Acquire), 0);
    let next = FilePorts::new(directory.path(), "bounded-next", false);
    let next_ticket = client.submit(next.input(), next.clone()).unwrap();
    let next_receipt = tokio::time::timeout(Duration::from_secs(10), next_ticket.wait())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        next_receipt.outcome,
        TaskOutcome::Completed { .. }
    ));
    assert_eq!(next_receipt.root, receipt.root);
    assert_eq!(owner.worker_process_id(), pid);
    graceful(&mut owner).await;
}

#[tokio::test]
async fn reduced_outgoing_value_limits_refuse_only_the_authenticated_task_before_dispatch() {
    use brassclaw_monty_host::process::TaskSettings;
    for (label, expression) in [
        ("bytes", "'x' * 2048"),
        ("nodes", "[0 for i in range(256)]"),
        ("depth", "[[[[[[[[[[0]]]]]]]]]]"),
    ] {
        let source = FILE_ROOT
            .replace(
                "            reference = await host.post_reply(token, value)",
                &format!(
                    "            if task['user_input'] == 'oversized outbound':\n                value = {expression}\n            reference = await host.post_reply(token, value)"
                ),
            )
            .replace(
                "if str(error) == 'task_cancelled':\n                outcome['reason_kind'] = 'task_cancelled'",
                "if str(error) in ('task_cancelled', 'task_value_limit'):\n                outcome['reason_kind'] = str(error)",
            );
        let directory = tempfile::tempdir().unwrap();
        let mut owner = start(&source).await;
        let pid = owner.worker_process_id();
        let client = owner.client();
        let mut ports = FilePorts::new(directory.path(), label, true);
        Arc::get_mut(&mut ports).unwrap().expected["user_input"] = json!("oversized outbound");
        let ticket = client.submit(ports.input(), ports.clone()).unwrap();
        tokio::time::timeout(Duration::from_secs(10), ports.started.notified())
            .await
            .unwrap();
        let mut bounds = client.vm_bounds();
        match label {
            "bytes" => bounds.max_value_bytes = 1024,
            "nodes" => bounds.max_value_nodes = 128,
            "depth" => bounds.max_value_depth = 8,
            _ => unreachable!(),
        }
        client
            .publish_runtime_settings(
                1,
                TaskSettings {
                    revision: 2,
                    max_compute_time: Duration::from_secs(30),
                    token_budgets_enabled: false,
                },
                bounds,
            )
            .await
            .unwrap();
        ports.release.notify_one();
        let receipt = tokio::time::timeout(Duration::from_secs(10), ticket.wait())
            .await
            .unwrap()
            .unwrap();
        assert!(
            matches!(&receipt.outcome, TaskOutcome::Failed { reason_kind } if reason_kind == "task_value_limit"),
            "{label}: {:?}",
            receipt.outcome
        );
        assert!(
            receipt.withheld.is_empty(),
            "the actual small read was delivered"
        );
        assert_eq!(ports.reads.load(Ordering::Acquire), 1);
        assert_eq!(ports.completed_reads.load(Ordering::Acquire), 1);
        assert_eq!(ports.reply_calls.load(Ordering::Acquire), 0);
        assert_eq!(ports.writes.load(Ordering::Acquire), 0);
        assert!(!ports.reply.exists());
        assert_eq!(ports.finish_calls.load(Ordering::Acquire), 1);
        let next = FilePorts::new(directory.path(), "bounded-outgoing-next", false);
        let next_receipt = client
            .submit(next.input(), next.clone())
            .unwrap()
            .wait()
            .await
            .unwrap();
        assert!(matches!(
            next_receipt.outcome,
            TaskOutcome::Completed { .. }
        ));
        assert_eq!(
            std::fs::read(&next.reply).unwrap(),
            std::fs::read(&next.input).unwrap()
        );
        assert_eq!(next.reply_calls.load(Ordering::Acquire), 1);
        assert_eq!(next.writes.load(Ordering::Acquire), 1);
        assert_eq!(next_receipt.root, receipt.root);
        assert_eq!(owner.worker_process_id(), pid);
        graceful(&mut owner).await;
    }
}

#[tokio::test]
async fn queued_input_is_rechecked_after_live_reduction_without_truncation_or_instance_failure() {
    use brassclaw_monty_host::process::TaskSettings;
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start(FILE_ROOT).await;
    let client = owner.client();
    let first = FilePorts::new(directory.path(), "queued-first", true);
    let second = FilePorts::new(directory.path(), "queued-second", true);
    let a = client.submit(first.input(), first.clone()).unwrap();
    let b = client.submit(second.input(), second.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), async {
        first.started.notified().await;
        second.started.notified().await;
    })
    .await
    .unwrap();
    let mut large = FilePorts::new(directory.path(), "queued-large", false);
    Arc::get_mut(&mut large).unwrap().expected["user_input"] = json!("queued original".repeat(256));
    let queued = client.submit(large.input(), large.clone()).unwrap();
    let mut bounds = client.vm_bounds();
    bounds.max_value_bytes = 1024;
    client
        .publish_runtime_settings(
            1,
            TaskSettings {
                revision: 2,
                max_compute_time: Duration::from_secs(30),
                token_budgets_enabled: false,
            },
            bounds,
        )
        .await
        .unwrap();
    first.release.notify_one();
    second.release.notify_one();
    for ticket in [a, b] {
        let receipt = tokio::time::timeout(Duration::from_secs(10), ticket.wait())
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(receipt.outcome, TaskOutcome::Completed { .. }));
    }
    let rejected = tokio::time::timeout(Duration::from_secs(10), queued.wait())
        .await
        .unwrap();
    assert!(matches!(rejected, Err(ServiceFailure::InvalidInput)));
    let proof = queued
        .control()
        .unsubmitted_rejection()
        .expect("explicit pre-Admit proof");
    assert_eq!(
        proof.reason(),
        brassclaw_monty_host::service::UnsubmittedReason::Rejected(ServiceFailure::InvalidInput)
    );
    let original: Arc<dyn TaskPorts> = large.clone();
    assert!(proof.matches(client.root_identity(), &large.input().run_id, &original));
    assert_eq!(large.reads.load(Ordering::Acquire), 0);
    assert_eq!(large.writes.load(Ordering::Acquire), 0);
    let next = FilePorts::new(directory.path(), "queue-next", false);
    let receipt = client
        .submit(next.input(), next)
        .unwrap()
        .wait()
        .await
        .unwrap();
    assert!(matches!(receipt.outcome, TaskOutcome::Completed { .. }));
    graceful(&mut owner).await;
}

#[tokio::test]
async fn live_settings_capacity_retains_accepted_edits_and_grows_beyond_eight() {
    use brassclaw_monty_host::{
        heap::HeapSettings,
        process::TaskSettings,
        service::{HeapCommitOutcome, HeapObservation, ServiceClient, ServiceHostingLimits},
    };
    async fn held_commit(
        client: ServiceClient,
        path: std::path::PathBuf,
    ) -> (
        Arc<Notify>,
        tokio::task::JoinHandle<Result<HeapObservation, ServiceFailure>>,
    ) {
        let entered = Arc::new(Notify::new());
        let release = Arc::new(Notify::new());
        let expected = client.heap_observation().status.desired_revision();
        let next = HeapSettings {
            revision: expected + 1,
            max_vm_bytes: client
                .heap_observation()
                .status
                .effective
                .unwrap()
                .max_vm_bytes
                + 1024,
        };
        let publication = tokio::spawn({
            let entered = entered.clone();
            let release = release.clone();
            async move {
                client
                    .publish_heap_transaction(
                        expected,
                        next,
                        Box::pin(async move {
                            entered.notify_one();
                            release.notified().await;
                            use std::io::Write;
                            match std::fs::OpenOptions::new()
                                .create_new(true)
                                .write(true)
                                .open(path)
                            {
                                Ok(mut file) => match file
                                    .write_all(next.max_vm_bytes.to_string().as_bytes())
                                    .and_then(|()| file.sync_all())
                                {
                                    Ok(()) => HeapCommitOutcome::Committed,
                                    Err(_) => HeapCommitOutcome::Unknown,
                                },
                                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                                    HeapCommitOutcome::Rejected
                                }
                                Err(_) => HeapCommitOutcome::Unknown,
                            }
                        }),
                    )
                    .await
            }
        });
        tokio::time::timeout(Duration::from_secs(2), entered.notified())
            .await
            .unwrap();
        (release, publication)
    }
    let directory = tempfile::tempdir().unwrap();
    let mut owner = start(FILE_ROOT).await;
    let client = owner.client();
    let identity = client.root_identity();
    assert_eq!(client.settings_capacity().limit, 8);
    let first_path = directory.path().join("first-committed-settings");
    let (release, commit) = held_commit(client.clone(), first_path.clone()).await;
    let hosting = |limit| ServiceHostingLimits {
        max_workers: None,
        max_pending_host_calls: None,
        max_frame_bytes: None,
        adapter_reserve_bytes: None,
        admission: client.admission_observation().limits,
        max_pending_settings: limit,
        max_retained_attempts: 256,
        actor: None,
        deadlines: None,
    };
    let settings = |revision| TaskSettings {
        revision,
        max_compute_time: Duration::from_secs(600),
        token_budgets_enabled: false,
    };
    let mut reduction = Box::pin(client.publish_control_settings(
        1,
        settings(2),
        client.vm_bounds(),
        8,
        hosting(2),
    ));
    assert!(
        tokio::time::timeout(Duration::from_millis(10), &mut reduction)
            .await
            .is_err()
    );
    let mut abandoned = Vec::new();
    for expected_pending in 3..=8 {
        let mut edit = Box::pin(client.publish_memory_backpressure(0, false));
        assert!(
            tokio::time::timeout(Duration::from_millis(10), &mut edit)
                .await
                .is_err()
        );
        assert_eq!(client.settings_capacity().pending, expected_pending);
        abandoned.push(edit);
    }
    assert_eq!(
        client.publish_memory_backpressure(0, false).await,
        Err(ServiceFailure::Backpressure)
    );
    drop(abandoned);
    assert_eq!(
        client.settings_capacity().pending,
        8,
        "dropped waiters retain accepted edits"
    );
    release.notify_one();
    let committed = commit.await.unwrap().unwrap();
    let reduced = tokio::time::timeout(Duration::from_secs(2), reduction)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(reduced.settings_capacity.limit, 2);
    assert_eq!(reduced.settings_capacity.pending, 7);
    assert!(reduced.settings_capacity.over_capacity());
    tokio::time::timeout(Duration::from_secs(2), async {
        while client.settings_capacity().pending != 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert_eq!(
        client.memory_admission_policy().revision,
        1,
        "accepted first edit survived; stale successors failed CAS"
    );
    assert_eq!(
        std::fs::read_to_string(first_path).unwrap(),
        committed.status.effective.unwrap().max_vm_bytes.to_string()
    );
    let grown = client
        .publish_control_settings(2, settings(3), client.vm_bounds(), 8, hosting(20))
        .await
        .unwrap();
    assert_eq!(grown.settings_capacity.limit, 20);
    assert_eq!(client.root_identity(), identity);
    let second_path = directory.path().join("second-committed-settings");
    let (release, commit) = held_commit(client.clone(), second_path.clone()).await;
    let mut queued = Vec::new();
    for expected_pending in 2..=20 {
        let mut edit = Box::pin(client.publish_memory_backpressure(1, false));
        assert!(
            tokio::time::timeout(Duration::from_millis(10), &mut edit)
                .await
                .is_err()
        );
        assert_eq!(client.settings_capacity().pending, expected_pending);
        queued.push(edit);
    }
    assert_eq!(
        client.publish_memory_backpressure(1, false).await,
        Err(ServiceFailure::Backpressure)
    );
    owner.request_shutdown();
    assert_eq!(
        client.publish_memory_backpressure(1, false).await,
        Err(ServiceFailure::Closed)
    );
    release.notify_one();
    let committed = commit.await.unwrap().unwrap();
    for edit in queued {
        assert_eq!(edit.await, Err(ServiceFailure::Closed));
    }
    let exit = owner.join().await.unwrap();
    assert!(exit.failure.is_none());
    assert_eq!(client.settings_capacity().pending, 0);
    assert_eq!(client.memory_admission_policy().revision, 1);
    assert_eq!(client.root_identity(), identity);
    assert_eq!(
        std::fs::read_to_string(second_path).unwrap(),
        committed.status.effective.unwrap().max_vm_bytes.to_string()
    );
    assert_eq!(exit.transport.unwrap().kind, StopKind::Graceful);
}

#[tokio::test]
async fn manual_heap_commit_barrier_holds_direct_child_execution_and_rolls_back_safely() {
    use brassclaw_monty_host::{heap::HeapSettings, service::HeapCommitOutcome};
    let directory = tempfile::tempdir().unwrap();
    let mut root = boot(FILE_ROOT);
    root.aliases.insert("read_file".into());
    root.bounds.values.max_feeds = 2;
    let mut owner = ServiceOwner::start(
        worker(),
        root,
        limits(),
        ActorLimits {
            max_unclaimed: 8,
            max_reserved_frame_bytes: 4 * 1024 * 1024,
            max_control_unclaimed: 8,
            max_control_reserved_frame_bytes: 4 * 1024 * 1024,
        },
        2,
    )
    .await
    .unwrap();
    let client = owner.client();
    let identity = client.root_identity();
    let initial = client.heap_observation().status.effective.unwrap();
    for (label, committed) in [("rollback", false), ("commit", true)] {
        let mut ports = FilePorts::new(directory.path(), label, false);
        let port = Arc::get_mut(&mut ports).unwrap();
        port.retain_child_heap = true;
        port.resume_child_after_edit = true;
        let task = client.submit(ports.input(), ports.clone()).unwrap();
        tokio::time::timeout(Duration::from_secs(2), ports.started.notified())
            .await
            .unwrap();
        if !committed {
            let expected = client.heap_observation().status.desired_revision();
            client
                .publish_heap(
                    expected,
                    HeapSettings {
                        revision: expected + 1,
                        max_vm_bytes: 1,
                    },
                    true,
                )
                .await
                .unwrap();
            assert!(client.heap_observation().status.pending_reduction);
        }
        let entered = Arc::new(Notify::new());
        let release = Arc::new(Notify::new());
        let expected = client.heap_observation().status.desired_revision();
        let next = HeapSettings {
            revision: expected + 1,
            max_vm_bytes: initial.max_vm_bytes + 8 * 1024 * 1024,
        };
        let commit_path = directory.path().join(format!("heap-config-{label}"));
        if !committed {
            std::fs::write(&commit_path, "existing configuration").unwrap();
        }
        let publication = tokio::spawn({
            let commit_path = commit_path.clone();
            let client = client.clone();
            let entered = entered.clone();
            let release = release.clone();
            async move {
                client
                    .publish_heap_transaction(
                        expected,
                        next,
                        Box::pin(async move {
                            entered.notify_one();
                            release.notified().await;
                            use std::io::Write;
                            match std::fs::OpenOptions::new()
                                .write(true)
                                .create_new(true)
                                .open(commit_path)
                            {
                                Ok(mut file) => {
                                    if file
                                        .write_all(next.max_vm_bytes.to_string().as_bytes())
                                        .and_then(|()| file.sync_all())
                                        .is_ok()
                                    {
                                        HeapCommitOutcome::Committed
                                    } else {
                                        HeapCommitOutcome::Unknown
                                    }
                                }
                                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                                    HeapCommitOutcome::Rejected
                                }
                                Err(_) => HeapCommitOutcome::Unknown,
                            }
                        }),
                    )
                    .await
            }
        });
        tokio::time::timeout(Duration::from_secs(2), entered.notified())
            .await
            .unwrap();
        ports.release.notify_one();
        tokio::time::sleep(Duration::from_millis(25)).await;
        assert!(
            !ports.child_resumed.load(Ordering::Acquire),
            "direct child must stay queued until commit settles"
        );
        assert_eq!(
            client
                .heap_observation()
                .status
                .effective
                .unwrap()
                .max_vm_bytes,
            initial.max_vm_bytes
        );
        if committed {
            publication.abort();
        } // accepted operation retains ownership
        release.notify_one();
        if committed {
            assert!(publication.await.unwrap_err().is_cancelled());
        } else {
            assert_eq!(
                publication.await.unwrap(),
                Err(ServiceFailure::SettingsConflict)
            );
            let heap = client.heap_observation().status;
            assert!(heap.pending_reduction);
            assert_eq!(heap.desired.unwrap().max_vm_bytes, 1);
            assert_eq!(heap.effective.unwrap().max_vm_bytes, initial.max_vm_bytes);
            // Restore the operator's finite value before the next admission.
            let expected = heap.desired_revision();
            client
                .publish_heap(
                    expected,
                    HeapSettings {
                        revision: expected + 1,
                        max_vm_bytes: initial.max_vm_bytes,
                    },
                    false,
                )
                .await
                .unwrap();
        }
        let receipt = tokio::time::timeout(Duration::from_secs(2), task.wait())
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(receipt.outcome, TaskOutcome::Completed { .. }));
        assert!(ports.child_resumed.load(Ordering::Acquire));
        assert_eq!(ports.reads.load(Ordering::Acquire), 1);
        assert_eq!(ports.writes.load(Ordering::Acquire), 1);
        assert_eq!(client.root_identity(), identity);
        if !committed {
            assert_eq!(
                client
                    .heap_observation()
                    .status
                    .effective
                    .unwrap()
                    .max_vm_bytes,
                initial.max_vm_bytes
            );
        } else {
            assert_eq!(
                std::fs::read_to_string(commit_path).unwrap(),
                next.max_vm_bytes.to_string()
            );
            assert_eq!(client.heap_observation().status.effective, Some(next));
        }
    }
    // Unsafe reductions must not even poll the persistence future.
    let polled = Arc::new(AtomicBool::new(false));
    let expected = client.heap_observation().status.desired_revision();
    let receipt = client
        .publish_heap_transaction(
            expected,
            HeapSettings {
                revision: expected + 1,
                max_vm_bytes: 1,
            },
            Box::pin({
                let polled = polled.clone();
                async move {
                    polled.store(true, Ordering::Release);
                    HeapCommitOutcome::Committed
                }
            }),
        )
        .await;
    assert_eq!(receipt, Err(ServiceFailure::UnsafeHeapReduction));
    assert!(!polled.load(Ordering::Acquire));
    owner.request_shutdown();
    let exit = owner.join().await.unwrap();
    assert!(exit.failure.is_none());
    assert_eq!(exit.transport.unwrap().kind, StopKind::Graceful);
}
#[tokio::test]
async fn durable_runtime_settings_hold_children_until_commit_and_survive_lost_waiter() {
    use brassclaw_monty_host::service::{
        DurableSettingsCommit, HeapCommitOutcome, ServiceHostingLimits,
    };
    let directory = tempfile::tempdir().unwrap();
    let mut root = boot(FILE_ROOT);
    root.aliases.insert("read_file".into());
    root.bounds.values.max_feeds = 2;
    let mut owner = ServiceOwner::start(
        worker(),
        root,
        limits(),
        ActorLimits {
            max_unclaimed: 8,
            max_reserved_frame_bytes: 4 * 1024 * 1024,
            max_control_unclaimed: 8,
            max_control_reserved_frame_bytes: 4 * 1024 * 1024,
        },
        2,
    )
    .await
    .unwrap();
    let client = owner.client();
    let identity = client.root_identity();
    let initial = client.live_task_settings().current();
    let heap = client.heap_observation().status.effective;
    for (label, committed) in [("rejected-settings", false), ("committed-settings", true)] {
        let mut ports = FilePorts::new(directory.path(), label, false);
        let port = Arc::get_mut(&mut ports).unwrap();
        port.retain_child_heap = true;
        port.resume_child_after_edit = true;
        let task = client.submit(ports.input(), ports.clone()).unwrap();
        tokio::time::timeout(Duration::from_secs(2), ports.started.notified())
            .await
            .unwrap();
        let other = FilePorts::new(directory.path(), &format!("buffered-{label}"), true);
        let other_task = client.submit(other.input(), other.clone()).unwrap();
        tokio::time::timeout(Duration::from_secs(2), other.started.notified())
            .await
            .unwrap();
        let entered = Arc::new(Notify::new());
        let release = Arc::new(Notify::new());
        let path = directory.path().join(format!("settings-{label}"));
        if !committed {
            std::fs::write(&path, "previous configuration").unwrap();
        }
        let previous = client.live_task_settings().current();
        let mut settings: brassclaw_monty_host::process::TaskSettings = previous.into();
        settings.revision += 1;
        settings.max_compute_time = Duration::from_secs(701);
        let next_heap = brassclaw_monty_host::heap::HeapUpdate {
            expected_revision: client.heap_observation().status.desired_revision(),
            settings: brassclaw_monty_host::heap::HeapSettings {
                revision: client.heap_observation().status.desired_revision() + 1,
                max_vm_bytes: heap.unwrap().max_vm_bytes + 8 * 1024 * 1024,
            },
        };
        let hosting = ServiceHostingLimits {
            max_workers: None,
            max_pending_host_calls: None,
            max_frame_bytes: Some(8 * 1024 * 1024),
            adapter_reserve_bytes: Some(0),
            admission: client.admission_observation().limits,
            max_pending_settings: client.settings_capacity().limit,
            max_retained_attempts: client.retained_attempts().limit,
            actor: Some(ActorLimits {
                max_unclaimed: 8,
                max_reserved_frame_bytes: 32 * 1024 * 1024,
                max_control_unclaimed: 8,
                max_control_reserved_frame_bytes: 32 * 1024 * 1024,
            }),
            deadlines: None,
        };
        let publication = tokio::spawn({
            let client = client.clone();
            let path = path.clone();
            let entered = entered.clone();
            let release = release.clone();
            async move {
                client
                    .publish_control_settings_transaction(
                        previous.revision,
                        settings,
                        client.vm_bounds(),
                        8,
                        hosting,
                        DurableSettingsCommit {
                            heap_update: Some(next_heap),
                            timeout: Duration::from_secs(2),
                            future: Box::pin(async move {
                                entered.notify_one();
                                release.notified().await;
                                use std::io::Write;
                                match std::fs::OpenOptions::new()
                                    .write(true)
                                    .create_new(true)
                                    .open(path)
                                {
                                    Ok(mut file) => match file
                                        .write_all(settings.revision.to_string().as_bytes())
                                        .and_then(|()| file.sync_all())
                                    {
                                        Ok(()) => HeapCommitOutcome::Committed,
                                        Err(_) => HeapCommitOutcome::Unknown,
                                    },
                                    Err(error)
                                        if error.kind() == std::io::ErrorKind::AlreadyExists =>
                                    {
                                        HeapCommitOutcome::Rejected
                                    }
                                    Err(_) => HeapCommitOutcome::Unknown,
                                }
                            }),
                        },
                    )
                    .await
            }
        });
        tokio::time::timeout(Duration::from_secs(2), entered.notified())
            .await
            .unwrap();
        ports.release.notify_one();
        other.release.notify_one();
        // Existing host futures must keep progressing during the real durable
        // write barrier. The child queues its old-bound feed; the other read
        // finishes actual file I/O, but its root answer is held until publication.
        tokio::time::timeout(Duration::from_secs(1), async {
            loop {
                let capacity = client.actor_capacity().unwrap();
                if capacity.ordinary_requests > 0
                    && other.completed_reads.load(Ordering::Acquire) == 1
                {
                    assert!(capacity.control_requests > 0);
                    assert_eq!(capacity.max_retained_frame_bytes, limits().max_frame_bytes);
                    break;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
        assert!(!ports.child_resumed.load(Ordering::Acquire));
        assert_eq!(other.writes.load(Ordering::Acquire), 0);
        assert!(!other.reply.exists());
        assert_eq!(client.live_task_settings().current(), previous);
        assert_eq!(client.heap_observation().status.effective, heap);
        assert_eq!(
            client.worker_memory_status().frame.configured_frame_bytes,
            limits().max_frame_bytes
        );
        if committed {
            publication.abort();
        }
        release.notify_one();
        if committed {
            match publication.await {
                Err(error) => assert!(error.is_cancelled()),
                Ok(_) => panic!("publication waiter was aborted"),
            }
        } else {
            assert!(matches!(
                publication.await.unwrap(),
                Err(ServiceFailure::SettingsConflict)
            ));
            assert_eq!(client.live_task_settings().current(), initial);
            assert_eq!(
                std::fs::read_to_string(&path).unwrap(),
                "previous configuration"
            );
        }
        let receipt = tokio::time::timeout(Duration::from_secs(2), task.wait())
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(receipt.outcome, TaskOutcome::Completed { .. }));
        let other_receipt = tokio::time::timeout(Duration::from_secs(2), other_task.wait())
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(
            other_receipt.outcome,
            TaskOutcome::Completed { .. }
        ));
        assert_eq!(other.reads.load(Ordering::Acquire), 1);
        assert_eq!(other.completed_reads.load(Ordering::Acquire), 1);
        assert_eq!(other.writes.load(Ordering::Acquire), 1);
        assert!(ports.child_resumed.load(Ordering::Acquire));
        assert_eq!(ports.reads.load(Ordering::Acquire), 1);
        assert_eq!(ports.writes.load(Ordering::Acquire), 1);
        assert_eq!(client.root_identity(), identity);
        if committed {
            assert_eq!(
                client.heap_observation().status.effective,
                Some(next_heap.settings)
            );
            assert_eq!(
                client.heap_observation().status.desired,
                Some(next_heap.settings)
            );
            assert!(!client.heap_observation().status.pending_reduction);
            assert_eq!(client.allocator_status().adapter_reserve_bytes, 0);
            assert_eq!(
                client.worker_memory_status().frame.configured_frame_bytes,
                8 * 1024 * 1024
            );
            assert_eq!(
                std::fs::read_to_string(&path).unwrap(),
                settings.revision.to_string()
            );
            assert_eq!(
                client.live_task_settings().current().revision,
                settings.revision
            );
            assert_eq!(
                client
                    .live_task_settings()
                    .current()
                    .limits
                    .max_compute_time,
                settings.max_compute_time
            );
        } else {
            assert_eq!(client.heap_observation().status.effective, heap);
        }
    }
    // Reduce frame and actor limits together: these actor byte limits would
    // be invalid against the old 8 MiB policy. The accepted settings exchange
    // still retains its old bound until its receipt is collected.
    let previous = client.live_task_settings().current();
    let reduced = client
        .publish_control_settings(
            previous.revision,
            brassclaw_monty_host::process::TaskSettings {
                revision: previous.revision + 1,
                ..previous.into()
            },
            client.vm_bounds(),
            8,
            ServiceHostingLimits {
                max_workers: None,
                max_pending_host_calls: None,
                max_frame_bytes: Some(65536),
                adapter_reserve_bytes: Some(0),
                admission: client.admission_observation().limits,
                max_pending_settings: client.settings_capacity().limit,
                max_retained_attempts: client.retained_attempts().limit,
                actor: Some(ActorLimits {
                    max_unclaimed: 8,
                    max_reserved_frame_bytes: 131072,
                    max_control_unclaimed: 8,
                    max_control_reserved_frame_bytes: 131072,
                }),
                deadlines: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(reduced.frame.configured_frame_bytes, 65536);
    tokio::time::timeout(Duration::from_secs(2), async {
        while client.worker_memory_status().frame.effective_capacity_bytes != 65536 {
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(client.allocator_status().non_vm_reserve_bytes, 131072);
    assert_eq!(client.root_identity(), identity);
    let next = FilePorts::new(directory.path(), "after-frame-reduction", false);
    let receipt = client
        .submit(next.input(), next.clone())
        .unwrap()
        .wait()
        .await
        .unwrap();
    assert!(matches!(receipt.outcome, TaskOutcome::Completed { .. }));
    assert_eq!(next.reads.load(Ordering::Acquire), 1);
    assert_eq!(next.writes.load(Ordering::Acquire), 1);
    graceful(&mut owner).await;
}

#[tokio::test]
async fn unacknowledged_actual_settings_write_fences_queued_child_and_retains_evidence() {
    use brassclaw_monty_host::service::{DurableSettingsCommit, ServiceHostingLimits};
    let directory = tempfile::tempdir().unwrap();
    let mut root = boot(FILE_ROOT);
    root.aliases.insert("read_file".into());
    root.bounds.values.max_feeds = 2;
    let mut owner = ServiceOwner::start(
        worker(),
        root,
        limits(),
        ActorLimits {
            max_unclaimed: 8,
            max_reserved_frame_bytes: 4 * 1024 * 1024,
            max_control_unclaimed: 8,
            max_control_reserved_frame_bytes: 4 * 1024 * 1024,
        },
        2,
    )
    .await
    .unwrap();
    let client = owner.client();
    let initial = client.live_task_settings().current();
    let mut ports = FilePorts::new(directory.path(), "uncertain-settings", false);
    let port = Arc::get_mut(&mut ports).unwrap();
    port.retain_child_heap = true;
    port.resume_child_after_edit = true;
    let task = client.submit(ports.input(), ports.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(2), ports.started.notified())
        .await
        .unwrap();
    let written = Arc::new(Notify::new());
    let path = directory.path().join("unacknowledged-settings");
    let mut settings: brassclaw_monty_host::process::TaskSettings = initial.into();
    settings.revision += 1;
    let hosting = ServiceHostingLimits {
        max_workers: None,
        max_pending_host_calls: None,
        max_frame_bytes: None,
        adapter_reserve_bytes: Some(0),
        admission: client.admission_observation().limits,
        max_pending_settings: client.settings_capacity().limit,
        max_retained_attempts: client.retained_attempts().limit,
        actor: None,
        deadlines: None,
    };
    let publication = tokio::spawn({
        let client = client.clone();
        let path = path.clone();
        let written = written.clone();
        async move {
            client
                .publish_control_settings_transaction(
                    initial.revision,
                    settings,
                    client.vm_bounds(),
                    8,
                    hosting,
                    DurableSettingsCommit {
                        heap_update: None,
                        timeout: Duration::from_millis(200),
                        future: Box::pin(async move {
                            use std::io::Write;
                            let mut file = std::fs::OpenOptions::new()
                                .write(true)
                                .create_new(true)
                                .open(path)
                                .unwrap();
                            file.write_all(settings.revision.to_string().as_bytes())
                                .unwrap();
                            file.sync_all().unwrap();
                            written.notify_one();
                            // The actual write exists, but its future provides no
                            // acknowledgment. A timeout cannot prove no effect.
                            std::future::pending().await
                        }),
                    },
                )
                .await
        }
    });
    tokio::time::timeout(Duration::from_secs(2), written.notified())
        .await
        .unwrap();
    ports.release.notify_one();
    assert!(matches!(
        publication.await.unwrap(),
        Err(ServiceFailure::Transport)
    ));
    let exit = tokio::time::timeout(Duration::from_secs(2), owner.join())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(exit.failure, Some(ServiceFailure::Transport));
    assert_eq!(
        std::fs::read_to_string(path).unwrap(),
        settings.revision.to_string()
    );
    assert_eq!(client.live_task_settings().current(), initial);
    assert!(!ports.child_resumed.load(Ordering::Acquire));
    assert_eq!(ports.reads.load(Ordering::Acquire), 1);
    assert_eq!(ports.writes.load(Ordering::Acquire), 0);
    assert!(ports.fenced.load(Ordering::Acquire));
    assert_eq!(exit.tasks.len(), 1);
    assert_eq!(exit.failed_exchanges.len(), 1);
    let error = exit.failed_exchanges[0].outcome.as_ref().err().unwrap();
    let snapshot = error
        .snapshot
        .as_ref()
        .expect("retain actual pre-commit worker observation");
    assert_eq!(
        snapshot.effective_task_settings.unwrap().revision,
        initial.revision
    );
    assert_eq!(snapshot.recipe_context_capacity.unwrap().active, 1);
    assert!(snapshot.vm_live_bytes >= 2 * 1024 * 1024);
    assert_eq!(
        error.diagnostic.as_deref(),
        Some("durable settings outcome requires reconciliation")
    );
    assert!(matches!(task.wait().await, Err(ServiceFailure::Transport)));
    let transport = exit.transport.unwrap();
    assert_eq!(transport.kind, StopKind::TransportFailed);
    assert!(transport.exit_status.is_some());
    assert!(transport.containment_error.is_none());
    assert!(transport.reap_error.is_none());
}

#[tokio::test]
async fn live_retention_capacity_preserves_owned_credits_and_grows_beyond_256() {
    use brassclaw_monty_host::{process::TaskSettings, service::ServiceHostingLimits};
    let mut owner = start(FILE_ROOT).await;
    let client = owner.client();
    let root = client.root_identity();
    assert_eq!(client.retained_attempts().limit, 256);
    let mut retained = (0..256)
        .map(|_| client.try_retain_attempt().unwrap())
        .collect::<Vec<_>>();
    assert!(matches!(
        client.try_retain_attempt(),
        Err(ServiceFailure::Backpressure)
    ));
    let publish = |expected, revision, limit| {
        let client = client.clone();
        async move {
            client
                .publish_control_settings(
                    expected,
                    TaskSettings {
                        revision,
                        max_compute_time: Duration::from_secs(600),
                        token_budgets_enabled: false,
                    },
                    client.vm_bounds(),
                    8,
                    ServiceHostingLimits {
                        max_workers: None,
                        max_pending_host_calls: None,
                        max_frame_bytes: None,
                        adapter_reserve_bytes: None,
                        admission: client.admission_observation().limits,
                        max_pending_settings: client.settings_capacity().limit,
                        max_retained_attempts: limit,
                        actor: None,
                        deadlines: None,
                    },
                )
                .await
                .unwrap()
        }
    };
    let grown = publish(1, 2, 257).await;
    assert_eq!(grown.effective_settings.revision, 2);
    assert_eq!(grown.retained_attempts.limit, 257);
    retained.push(client.try_retain_attempt().unwrap());
    assert_eq!(client.retained_attempts().retained, 257);
    let reduced = publish(2, 3, 1).await;
    assert!(reduced.retained_attempts.over_capacity());
    assert_eq!(reduced.retained_attempts.retained, 257);
    assert_eq!(client.live_task_settings().current().revision, 3);
    assert!(matches!(
        client.try_retain_attempt(),
        Err(ServiceFailure::Backpressure)
    ));
    retained.truncate(1);
    assert_eq!(client.retained_attempts().retained, 1);
    assert!(matches!(
        client.try_retain_attempt(),
        Err(ServiceFailure::Backpressure)
    ));
    retained.clear();
    let final_credit = client.try_retain_attempt().unwrap();
    assert_eq!(client.root_identity(), root);
    graceful(&mut owner).await;
    assert!(matches!(
        client.try_retain_attempt(),
        Err(ServiceFailure::Closed)
    ));
    assert_eq!(client.retained_attempts().retained, 1);
    drop(final_credit);
    assert_eq!(client.retained_attempts().retained, 0);
}

#[tokio::test]
async fn actor_policy_is_published_with_the_worker_settings_revision() {
    use brassclaw_monty_host::{process::TaskSettings, service::ServiceHostingLimits};
    let mut owner = start(FILE_ROOT).await;
    let client = owner.client();
    let root = client.root_identity();
    let initial = client.actor_capacity().unwrap().limits;
    let limits = ActorLimits {
        max_unclaimed: 2048,
        max_control_unclaimed: 2049,
        ..initial
    };
    let hosting = |actor| ServiceHostingLimits {
        max_workers: None,
        max_pending_host_calls: None,
        max_frame_bytes: None,
        adapter_reserve_bytes: None,
        admission: client.admission_observation().limits,
        max_pending_settings: client.settings_capacity().limit,
        max_retained_attempts: client.retained_attempts().limit,
        actor: Some(actor),
        deadlines: None,
    };
    let settings = TaskSettings {
        revision: 2,
        max_compute_time: Duration::from_secs(600),
        token_budgets_enabled: false,
    };
    let invalid = ActorLimits {
        max_control_reserved_frame_bytes: 1,
        ..limits
    };
    assert!(matches!(
        client
            .publish_control_settings(1, settings, client.vm_bounds(), 8, hosting(invalid))
            .await,
        Err(ServiceFailure::InvalidLimits)
    ));
    assert_eq!(client.live_task_settings().current().revision, 1);
    assert_eq!(client.actor_capacity().unwrap().limits, initial);
    let receipt = client
        .publish_control_settings(1, settings, client.vm_bounds(), 8, hosting(limits))
        .await
        .unwrap();
    assert_eq!(receipt.effective_settings.revision, 2);
    assert_eq!(receipt.actor_capacity.limits, limits);
    assert_eq!(client.actor_capacity().unwrap().limits, limits);
    assert_eq!(client.live_task_settings().current().revision, 2);
    assert!(matches!(
        client
            .publish_control_settings(1, settings, client.vm_bounds(), 8, hosting(initial))
            .await,
        Err(ServiceFailure::SettingsConflict)
    ));
    assert_eq!(client.actor_capacity().unwrap().limits, limits);
    let settings = TaskSettings {
        revision: 3,
        ..settings
    };
    let reduced = ActorLimits {
        max_unclaimed: 1,
        max_control_unclaimed: 1,
        ..initial
    };
    let receipt = client
        .publish_control_settings(2, settings, client.vm_bounds(), 8, hosting(reduced))
        .await
        .unwrap();
    assert_eq!(receipt.actor_capacity.limits, reduced);
    assert_eq!(client.root_identity(), root);
    graceful(&mut owner).await;
}

#[tokio::test]
async fn live_hosting_deadlines_share_revision_and_preserve_global_root() {
    use brassclaw_monty_host::{
        process::TaskSettings, service::ServiceHostingLimits, transport_actor::HostingDeadlines,
    };
    let mut owner = start(FILE_ROOT).await;
    let client = owner.client();
    let root = client.root_identity();
    let initial = client.hosting_deadlines().unwrap();
    let policy = |deadlines| ServiceHostingLimits {
        max_workers: None,
        max_pending_host_calls: None,
        max_frame_bytes: None,
        adapter_reserve_bytes: None,
        admission: client.admission_observation().limits,
        max_pending_settings: client.settings_capacity().limit,
        max_retained_attempts: client.retained_attempts().limit,
        actor: None,
        deadlines: Some(deadlines),
    };
    let settings = TaskSettings {
        revision: 2,
        max_compute_time: Duration::from_secs(600),
        token_budgets_enabled: false,
    };
    let grown = HostingDeadlines {
        startup_timeout: Duration::from_secs(2),
        response_timeout: Duration::from_secs(8),
    };
    let mut unsafe_slice = client.vm_bounds();
    unsafe_slice.execution_slice = initial.response_timeout;
    // A bigger future deadline does not extend already accepted old requests.
    assert!(matches!(
        client
            .publish_control_settings(1, settings, unsafe_slice, 8, policy(grown))
            .await,
        Err(ServiceFailure::Backpressure)
    ));
    assert_eq!(client.hosting_deadlines().unwrap(), initial);
    assert_eq!(client.live_task_settings().current().revision, 1);
    let receipt = client
        .publish_control_settings(1, settings, client.vm_bounds(), 8, policy(grown))
        .await
        .unwrap();
    assert_eq!(receipt.effective_settings.revision, 2);
    assert_eq!(receipt.hosting_deadlines, grown);
    assert_eq!(client.hosting_deadlines().unwrap(), grown);
    assert!(matches!(
        client
            .publish_control_settings(1, settings, client.vm_bounds(), 8, policy(initial))
            .await,
        Err(ServiceFailure::InvalidLimits)
    ));
    assert!(matches!(
        client
            .publish_control_settings(
                1,
                settings,
                client.vm_bounds(),
                8,
                policy(HostingDeadlines {
                    startup_timeout: Duration::from_secs(1),
                    response_timeout: Duration::from_secs(4)
                })
            )
            .await,
        Err(ServiceFailure::SettingsConflict)
    ));
    // The fixture's original 10 s startup / 5 s IPC pair is a legacy direct
    // transport boot; new coordinated settings require the safe relationship.
    assert_eq!(client.hosting_deadlines().unwrap(), grown);
    let settings = TaskSettings {
        revision: 3,
        ..settings
    };
    let reduced = HostingDeadlines {
        response_timeout: Duration::from_secs(3),
        ..grown
    };
    let receipt = client
        .publish_control_settings(2, settings, client.vm_bounds(), 8, policy(reduced))
        .await
        .unwrap();
    assert_eq!(receipt.hosting_deadlines, reduced);
    assert_eq!(client.live_task_settings().current().revision, 3);
    assert_eq!(client.root_identity(), root);
    // The actor now publishes Rust inside the worker ACK boundary. Validate
    // a combined slice/deadline reduction against the ACK's new bounds, not
    // the still-unpublished watch containing the old two-second slice.
    let mut large_slice = client.vm_bounds();
    large_slice.execution_slice = Duration::from_secs(2);
    let settings = TaskSettings {
        revision: 4,
        ..settings
    };
    client
        .publish_control_settings(3, settings, large_slice, 8, policy(reduced))
        .await
        .unwrap();
    let mut small_slice = large_slice;
    small_slice.execution_slice = Duration::from_millis(5);
    let shorter = HostingDeadlines {
        startup_timeout: Duration::from_millis(100),
        response_timeout: Duration::from_secs(1),
    };
    let settings = TaskSettings {
        revision: 5,
        ..settings
    };
    let receipt = client
        .publish_control_settings(4, settings, small_slice, 8, policy(shorter))
        .await
        .unwrap();
    assert_eq!(receipt.hosting_deadlines, shorter);
    assert_eq!(client.vm_bounds(), small_slice);
    assert_eq!(client.live_task_settings().current().revision, 5);
    assert_eq!(client.root_identity(), root);
    graceful(&mut owner).await;
}

#[tokio::test]
async fn live_service_pool_reduction_preserves_busy_tasks_then_releases_and_drains() {
    use brassclaw_monty_host::{process::TaskSettings, service::ServiceHostingLimits};
    let pool_tail = r#"
async def coordinator():
    while True:
        update = await host.await_pool_update()
        if update is None:
            return
        active = set(update['active_ids'])
        for worker_id in range(update['workers']):
            if worker_id not in active:
                asyncio._replace_sibling(worker_id + 1, worker(worker_id))
async def main():
    await asyncio.gather(coordinator(), *[worker(i) for i in range(worker_count)])
asyncio.run(main())
None
"#;
    let source = FILE_ROOT.replace(
        "            reference = await host.post_reply(token, value)",
        "            if task['user_input'] == 'cpu-until-budget-update':\n                counter = 0\n                while True:\n                    counter += 1\n            reference = await host.post_reply(token, value)",
    ).replace(
        "await asyncio.gather(*[worker(i) for i in range(worker_count)])\nNone\n",
        pool_tail,
    );
    assert!(source.contains("async def coordinator"));
    let mut configuration = boot(&source);
    configuration
        .aliases
        .extend(["read_file".into(), "await_pool_update".into()]);
    let mut owner = ServiceOwner::start(
        worker(),
        configuration,
        limits(),
        ActorLimits {
            max_unclaimed: 8,
            max_reserved_frame_bytes: limits().max_frame_bytes * 16,
            max_control_unclaimed: 8,
            max_control_reserved_frame_bytes: limits().max_frame_bytes * 16,
        },
        8,
    )
    .await
    .unwrap();
    let client = owner.client();
    let identity = client.root_identity();
    let pid = client.worker_process_id();
    let settings = |revision| TaskSettings {
        revision,
        max_compute_time: Duration::from_secs(600),
        token_budgets_enabled: false,
    };
    let hosting = |workers| ServiceHostingLimits {
        max_workers: Some(workers),
        max_pending_host_calls: Some(8),
        max_frame_bytes: None,
        adapter_reserve_bytes: None,
        admission: client.admission_observation().limits,
        max_pending_settings: client.settings_capacity().limit,
        max_retained_attempts: client.retained_attempts().limit,
        actor: None,
        deadlines: None,
    };
    use brassclaw_monty_host::service::{DurableSettingsCommit, HeapCommitOutcome};
    let directory = tempfile::tempdir().unwrap();
    let rejected_path = directory.path().join("must-not-write-infeasible-pool");
    let rejected = client
        .publish_control_settings_transaction(
            1,
            settings(2),
            client.vm_bounds(),
            8,
            hosting(8),
            DurableSettingsCommit {
                heap_update: None,
                timeout: Duration::from_secs(2),
                future: Box::pin({
                    let path = rejected_path.clone();
                    async move {
                        tokio::fs::write(path, b"must not be polled").await.unwrap();
                        HeapCommitOutcome::Committed
                    }
                }),
            },
        )
        .await;
    assert!(matches!(rejected, Err(ServiceFailure::InvalidLimits)));
    assert!(!rejected_path.exists());
    assert_eq!(client.live_task_settings().current().revision, 1);
    assert_eq!(client.worker_pool().unwrap().capacity.desired, 2);
    let committed_path = directory.path().join("committed-pool-revision");
    let grown = client
        .publish_control_settings_transaction(
            1,
            settings(2),
            client.vm_bounds(),
            8,
            hosting(4),
            DurableSettingsCommit {
                heap_update: None,
                timeout: Duration::from_secs(2),
                future: Box::pin({
                    let path = committed_path.clone();
                    async move {
                        use std::io::Write;
                        let mut file = std::fs::OpenOptions::new()
                            .write(true)
                            .create_new(true)
                            .open(path)
                            .unwrap();
                        file.write_all(b"revision=2 workers=4").unwrap();
                        file.sync_all().unwrap();
                        HeapCommitOutcome::Committed
                    }
                }),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        std::fs::read(committed_path).unwrap(),
        b"revision=2 workers=4"
    );
    assert_eq!(client.live_task_settings().current().revision, 2);
    assert!(grown.worker_pool.as_ref().unwrap().capacity.settled());
    assert_eq!(client.worker_pool().unwrap().capacity.effective, 4);
    let rejection_file = directory.path().join("reject-pool-revision");
    std::fs::write(&rejection_file, b"existing durable revision").unwrap();
    let rejected = client
        .publish_control_settings_transaction(
            2,
            settings(3),
            client.vm_bounds(),
            8,
            hosting(1),
            DurableSettingsCommit {
                heap_update: None,
                timeout: Duration::from_secs(2),
                future: Box::pin(async move {
                    let error = std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(rejection_file)
                        .unwrap_err();
                    assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists);
                    HeapCommitOutcome::Rejected
                }),
            },
        )
        .await;
    assert!(matches!(rejected, Err(ServiceFailure::SettingsConflict)));
    assert_eq!(client.live_task_settings().current().revision, 2);
    assert_eq!(client.worker_pool().unwrap().capacity.desired, 4);
    let directory = tempfile::tempdir().unwrap();
    let mut running = Vec::new();
    for index in 0..4 {
        let mut ports = FilePorts::new(directory.path(), &format!("pool-{index}"), true);
        if index == 3 {
            Arc::get_mut(&mut ports).unwrap().retain_child_heap = true;
        }
        let ticket = client.submit(ports.input(), ports.clone()).unwrap();
        tokio::time::timeout(Duration::from_secs(5), ports.started.notified())
            .await
            .unwrap();
        running.push((ports, ticket));
    }
    let reduced = client
        .publish_control_settings(2, settings(3), client.vm_bounds(), 8, hosting(1))
        .await
        .unwrap();
    let pool = reduced.worker_pool.as_ref().unwrap();
    assert_eq!((pool.capacity.desired, pool.capacity.effective), (1, 4));
    assert!(!pool.capacity.settled());
    assert_eq!(reduced.accounting.len(), 4);
    let queued = FilePorts::new(directory.path(), "pool-queued", false);
    let queued_ticket = client.submit(queued.input(), queued.clone()).unwrap();
    // Completing slot zero does not admit more work while three old tasks
    // still exceed the new target. No busy future is answered by resizing.
    let (first, first_ticket) = running.remove(0);
    first.release.notify_one();
    tokio::time::timeout(Duration::from_secs(5), first_ticket.wait())
        .await
        .unwrap()
        .unwrap();
    assert!(
        tokio::time::timeout(Duration::from_millis(30), queued.started.notified())
            .await
            .is_err()
    );
    assert_eq!(queued.reads.load(Ordering::Acquire), 0);
    let mut pool_changes = client.live_worker_pool();
    for (ports, ticket) in running {
        ports.release.notify_one();
        let receipt = tokio::time::timeout(Duration::from_secs(5), ticket.wait())
            .await
            .unwrap()
            .unwrap();
        assert!(receipt.accounting.is_some());
        assert_eq!(ports.reads.load(Ordering::Acquire), 1);
        assert_eq!(ports.writes.load(Ordering::Acquire), 1);
        assert_eq!(
            tokio::fs::read_to_string(&ports.reply).await.unwrap(),
            tokio::fs::read_to_string(&ports.input).await.unwrap()
        );
    }
    tokio::time::timeout(Duration::from_secs(5), queued_ticket.wait())
        .await
        .unwrap()
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if pool_changes
                .borrow_and_update()
                .as_ref()
                .is_some_and(|pool| pool.capacity.settled())
            {
                break;
            }
            pool_changes.changed().await.unwrap();
        }
    })
    .await
    .unwrap();
    assert_eq!(client.worker_pool().unwrap().capacity.active_ids, [0]);
    assert_eq!(client.recipe_context_capacity().active, 0);
    assert_eq!(client.root_identity(), identity);
    assert_eq!(client.worker_process_id(), pid);
    // Regrowing reuses the same root and graceful shutdown closes the actual
    // four workers plus coordinator rather than the boot-time pair.
    client
        .publish_control_settings(3, settings(4), client.vm_bounds(), 8, hosting(4))
        .await
        .unwrap();
    assert_eq!(client.worker_pool().unwrap().capacity.effective, 4);
    let mut cpu = FilePorts::new(directory.path(), "pool-cpu", false);
    Arc::get_mut(&mut cpu).unwrap().expected["user_input"] = json!("cpu-until-budget-update");
    let ticket = client.submit(cpu.input(), cpu.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), cpu.started.notified())
        .await
        .unwrap();
    // Three idle workers plus coordinator: the read has actually returned and
    // the fourth coroutine is executing CPU code, with no outstanding port.
    tokio::time::timeout(Duration::from_secs(5), async {
        while client.pending_call_capacity().pending != 4 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    let mut reduced_compute = settings(5);
    reduced_compute.max_compute_time = Duration::from_secs(1);
    let receipt = tokio::time::timeout(
        Duration::from_secs(5),
        client.publish_control_settings(4, reduced_compute, client.vm_bounds(), 8, hosting(4)),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(receipt.effective_settings, reduced_compute);
    let completed = tokio::time::timeout(Duration::from_secs(5), ticket.wait())
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(completed.outcome, TaskOutcome::Failed { .. }));
    let account = completed.accounting.as_ref().unwrap();
    assert_eq!(account.effective_revision, 5);
    assert_eq!(
        account.failure,
        Some(brassclaw_resources::MontyTaskBudgetError::ComputeExceeded.to_string())
    );
    // A terminal budget check reports its explicit failure, never a fabricated
    // zero measurement. The pre-terminal settings receipt retains real usage.
    assert!(account.compute_time.is_none());
    assert!(receipt.accounting.iter().any(|account| {
        account
            .compute_time
            .is_some_and(|used| used > Duration::ZERO)
    }));
    assert_eq!(cpu.reads.load(Ordering::Acquire), 1);
    assert_eq!(cpu.writes.load(Ordering::Acquire), 0);
    assert_eq!(client.root_identity(), identity);
    graceful(&mut owner).await;
}

struct DependentFilePorts {
    file: Arc<FilePorts>,
    parent: Arc<dyn TaskPorts>,
}
impl TaskPorts for DependentFilePorts {
    fn dependency_parent(&self) -> Option<Arc<dyn TaskPorts>> {
        Some(self.parent.clone())
    }
    fn call(
        self: Arc<Self>,
        task: TaskHandle,
        transport: TransportClient,
        name: String,
        args: Vec<Value>,
        kwargs: BTreeMap<String, Value>,
    ) -> BoxFuture<'static, Result<Value, PortFailure>> {
        self.file.clone().call(task, transport, name, args, kwargs)
    }
    fn finish(
        self: Arc<Self>,
        outcome: TaskOutcome,
    ) -> BoxFuture<'static, Result<TaskOutcome, PortFailure>> {
        self.file.clone().finish(outcome)
    }
    fn fence(&self) {
        self.file.fence();
    }
}
fn dependent_file(root: &std::path::Path, label: &str) -> Arc<FilePorts> {
    let mut file = FilePorts::new(root, label, true);
    Arc::get_mut(&mut file).unwrap().expected["run_id"] = json!(uuid::Uuid::new_v4().to_string());
    file
}
async fn dependent_service(pending: usize) -> ServiceOwner {
    dependent_service_with_queue(pending, 8).await
}
async fn dependent_service_with_queue(pending: usize, queued: usize) -> ServiceOwner {
    let source = FILE_ROOT.replace(
        "await asyncio.gather(*[worker(i) for i in range(worker_count)])\nNone\n",
        r#"async def coordinator():
    while True:
        update = await host.await_pool_update()
        if update is None:
            return
        active = set(update['active_ids'])
        for worker_id in list(range(update['workers'])) + update['borrowed_ids']:
            if worker_id not in active:
                asyncio._replace_sibling(worker_id + 1, worker(worker_id))
                active.add(worker_id)
async def main():
    await asyncio.gather(coordinator(), *[worker(i) for i in range(worker_count)])
asyncio.run(main())
None
"#,
    );
    let mut config = boot(&source);
    config.bounds.workers = 1;
    config.bounds.max_pending_calls = pending;
    config
        .aliases
        .extend(["read_file".into(), "await_pool_update".into()]);
    ServiceOwner::start(
        worker(),
        config,
        limits(),
        ActorLimits {
            max_unclaimed: 8,
            max_reserved_frame_bytes: limits().max_frame_bytes * 16,
            max_control_unclaimed: 8,
            max_control_reserved_frame_bytes: limits().max_frame_bytes * 16,
        },
        queued,
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn dependent_service_slots_retain_parent_answers_until_nested_children_settle() {
    let directory = tempfile::tempdir().unwrap();
    let mut owner = dependent_service(8).await;
    let client = owner.client();
    let identity = client.root_identity();
    let parent = dependent_file(directory.path(), "nested-parent");
    let parent_ticket = client.submit(parent.input(), parent.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), parent.started.notified())
        .await
        .unwrap();
    let child = dependent_file(directory.path(), "nested-child");
    let child_ports = Arc::new(DependentFilePorts {
        file: child.clone(),
        parent: parent.clone(),
    });
    let child_ticket = client.submit(child.input(), child_ports.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), child.started.notified())
        .await
        .unwrap();
    let grandchild = dependent_file(directory.path(), "nested-grandchild");
    let grandchild_ticket = client
        .submit(
            grandchild.input(),
            Arc::new(DependentFilePorts {
                file: grandchild.clone(),
                parent: child_ports,
            }),
        )
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), grandchild.started.notified())
        .await
        .unwrap();
    let pool = client.worker_pool().unwrap();
    assert_eq!(pool.capacity.desired, 1);
    assert_eq!(pool.capacity.borrowed_ids, [1, 2]);
    assert_eq!(pool.dependents.len(), 2);
    parent.release.notify_one();
    assert!(
        tokio::time::timeout(Duration::from_millis(50), parent_ticket.control().wait())
            .await
            .is_err()
    );
    assert!(!parent.reply.exists());
    grandchild.release.notify_one();
    let grandchild_result =
        tokio::time::timeout(Duration::from_secs(5), grandchild_ticket.wait()).await;
    if !matches!(grandchild_result, Ok(Ok(_))) {
        child.release.notify_one();
        parent.release.notify_one();
        owner.request_shutdown();
        let exit = tokio::time::timeout(Duration::from_secs(10), owner.join())
            .await
            .unwrap()
            .unwrap();
        panic!(
            "grandchild settlement failed: failure={:?}; boundary={:?}; exchanges={:?}",
            exit.failure,
            serde_json::to_string(&exit.last_snapshot.boundary).unwrap(),
            exit.failed_exchanges
                .iter()
                .map(|receipt| receipt
                    .outcome
                    .as_ref()
                    .err()
                    .map(|error| (&error.kind, &error.diagnostic)))
                .collect::<Vec<_>>()
        );
    }
    let grandchild_receipt = grandchild_result.unwrap().unwrap();
    assert!(matches!(
        grandchild_receipt.outcome,
        TaskOutcome::Completed { .. }
    ));
    assert!(grandchild_receipt.accounting.is_some());
    assert_eq!(client.worker_pool().unwrap().dependents.len(), 1);
    child.release.notify_one();
    for ticket in [child_ticket, parent_ticket] {
        let receipt = tokio::time::timeout(Duration::from_secs(5), ticket.wait())
            .await
            .unwrap()
            .unwrap();
        assert!(matches!(receipt.outcome, TaskOutcome::Completed { .. }));
        assert!(receipt.accounting.is_some());
    }
    for file in [&parent, &child, &grandchild] {
        assert_eq!(file.writes.load(Ordering::Acquire), 1);
        assert_eq!(
            std::fs::read(&file.reply).unwrap(),
            std::fs::read(&file.input).unwrap()
        );
    }
    assert!(client.worker_pool().unwrap().dependents.is_empty());
    assert_eq!(client.root_identity(), identity);
    graceful(&mut owner).await;
}

#[tokio::test]
async fn dependent_service_cancellation_fences_children_and_retains_started_reads() {
    let directory = tempfile::tempdir().unwrap();
    let mut owner = dependent_service(8).await;
    let client = owner.client();
    let parent = dependent_file(directory.path(), "cancel-parent");
    let parent_ticket = client.submit(parent.input(), parent.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), parent.started.notified())
        .await
        .unwrap();
    let child = dependent_file(directory.path(), "cancel-child");
    let child_ticket = client
        .submit(
            child.input(),
            Arc::new(DependentFilePorts {
                file: child.clone(),
                parent: parent.clone(),
            }),
        )
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), child.started.notified())
        .await
        .unwrap();
    parent_ticket.control().cancel();
    tokio::time::timeout(Duration::from_secs(5), async {
        while !child.fenced.load(Ordering::Acquire) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(child_ticket.control().receipt().is_none());
    parent.release.notify_one();
    child.release.notify_one();
    for ticket in [child_ticket, parent_ticket] {
        let result = tokio::time::timeout(Duration::from_secs(5), ticket.wait()).await;
        if !matches!(result, Ok(Ok(_))) {
            owner.request_shutdown();
            let exit = tokio::time::timeout(Duration::from_secs(10), owner.join())
                .await
                .unwrap()
                .unwrap();
            panic!(
                "cancelled child settlement failed: failure={:?}; boundary={:?}; exchanges={:?}",
                exit.failure,
                serde_json::to_string(&exit.last_snapshot.boundary).unwrap(),
                exit.failed_exchanges
                    .iter()
                    .map(|receipt| receipt
                        .outcome
                        .as_ref()
                        .err()
                        .map(|error| (&error.kind, &error.diagnostic)))
                    .collect::<Vec<_>>()
            );
        }
        let receipt = result.unwrap().unwrap();
        assert!(
            matches!(&receipt.outcome, TaskOutcome::Failed { reason_kind } if reason_kind == "task_cancelled")
        );
    }
    for file in [&parent, &child] {
        assert_eq!(file.completed_reads.load(Ordering::Acquire), 1);
        assert_eq!(file.writes.load(Ordering::Acquire), 0);
        assert!(!file.reply.exists());
    }
    assert!(client.worker_pool().unwrap().dependents.is_empty());
    graceful(&mut owner).await;
}

#[tokio::test]
async fn dependent_service_resource_denial_preserves_parent_and_instance() {
    let directory = tempfile::tempdir().unwrap();
    let mut owner = dependent_service(2).await;
    let client = owner.client();
    let identity = client.root_identity();
    let parent = dependent_file(directory.path(), "capacity-parent");
    let parent_ticket = client.submit(parent.input(), parent.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), parent.started.notified())
        .await
        .unwrap();
    let child = dependent_file(directory.path(), "capacity-child");
    let child_ticket = client
        .submit(
            child.input(),
            Arc::new(DependentFilePorts {
                file: child.clone(),
                parent: parent.clone(),
            }),
        )
        .unwrap();
    assert!(matches!(
        tokio::time::timeout(Duration::from_secs(5), child_ticket.wait())
            .await
            .unwrap(),
        Err(ServiceFailure::Backpressure)
    ));
    assert_eq!(child.reads.load(Ordering::Acquire), 0);
    assert!(client.worker_pool().unwrap().dependents.is_empty());
    parent.release.notify_one();
    assert!(matches!(
        tokio::time::timeout(Duration::from_secs(5), parent_ticket.wait())
            .await
            .unwrap()
            .unwrap()
            .outcome,
        TaskOutcome::Completed { .. }
    ));
    assert_eq!(client.root_identity(), identity);
    graceful(&mut owner).await;
}

#[tokio::test]
async fn dependent_service_admission_pause_rejects_waiting_sibling_without_pausing_active_work() {
    let directory = tempfile::tempdir().unwrap();
    let mut owner = dependent_service(8).await;
    let client = owner.client();
    let parent = dependent_file(directory.path(), "paused-parent");
    let parent_ticket = client.submit(parent.input(), parent.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), parent.started.notified())
        .await
        .unwrap();
    let child = dependent_file(directory.path(), "active-child");
    let child_ticket = client
        .submit(
            child.input(),
            Arc::new(DependentFilePorts {
                file: child.clone(),
                parent: parent.clone(),
            }),
        )
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), child.started.notified())
        .await
        .unwrap();
    let sibling = dependent_file(directory.path(), "paused-sibling");
    let sibling_ticket = client
        .submit(
            sibling.input(),
            Arc::new(DependentFilePorts {
                file: sibling.clone(),
                parent: parent.clone(),
            }),
        )
        .unwrap();
    client.publish_memory_backpressure(0, true).await.unwrap();
    assert!(matches!(
        tokio::time::timeout(Duration::from_secs(5), sibling_ticket.wait())
            .await
            .unwrap(),
        Err(ServiceFailure::Backpressure)
    ));
    assert_eq!(sibling.reads.load(Ordering::Acquire), 0);
    parent.release.notify_one();
    child.release.notify_one();
    for ticket in [child_ticket, parent_ticket] {
        assert!(matches!(
            tokio::time::timeout(Duration::from_secs(5), ticket.wait())
                .await
                .unwrap()
                .unwrap()
                .outcome,
            TaskOutcome::Completed { .. }
        ));
    }
    assert!(client.worker_pool().unwrap().dependents.is_empty());
    assert!(client.memory_admission_policy().backpressure);
    client.publish_memory_backpressure(1, false).await.unwrap();
    graceful(&mut owner).await;
}

#[tokio::test]
async fn dependent_service_full_sibling_queue_cannot_block_nested_submission() {
    let directory = tempfile::tempdir().unwrap();
    let mut owner = dependent_service_with_queue(8, 1).await;
    let client = owner.client();
    let parent = dependent_file(directory.path(), "credit-parent");
    let parent_ticket = client.submit(parent.input(), parent.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), parent.started.notified())
        .await
        .unwrap();
    let child = dependent_file(directory.path(), "credit-child");
    let child_ports = Arc::new(DependentFilePorts {
        file: child.clone(),
        parent: parent.clone(),
    });
    let child_ticket = client.submit(child.input(), child_ports.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), child.started.notified())
        .await
        .unwrap();
    let sibling = dependent_file(directory.path(), "credit-sibling");
    let sibling_ticket = client
        .submit(
            sibling.input(),
            Arc::new(DependentFilePorts {
                file: sibling.clone(),
                parent: parent.clone(),
            }),
        )
        .unwrap();
    let grandchild = dependent_file(directory.path(), "credit-grandchild");
    let grandchild_ports: Arc<dyn TaskPorts> = Arc::new(DependentFilePorts {
        file: grandchild.clone(),
        parent: child_ports,
    });
    let submission = tokio::time::timeout(
        Duration::from_secs(5),
        client.submit_unless_cancelled(
            grandchild.input(),
            grandchild_ports.clone(),
            std::future::pending(),
        ),
    )
    .await
    .unwrap();
    let Ok(brassclaw_monty_host::service::TaskSubmission::Rejected(proof)) = submission else {
        panic!("bounded rejection needs sealed non-cancellation proof");
    };
    assert_eq!(
        proof.reason(),
        brassclaw_monty_host::service::UnsubmittedReason::Rejected(ServiceFailure::Backpressure)
    );
    assert!(proof.matches(
        client.root_identity(),
        &grandchild.input().run_id,
        &grandchild_ports
    ));
    assert_eq!(grandchild.reads.load(Ordering::Acquire), 0);
    child.release.notify_one();
    tokio::time::timeout(Duration::from_secs(5), child_ticket.wait())
        .await
        .unwrap()
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), sibling.started.notified())
        .await
        .unwrap();
    sibling.release.notify_one();
    tokio::time::timeout(Duration::from_secs(5), sibling_ticket.wait())
        .await
        .unwrap()
        .unwrap();
    parent.release.notify_one();
    tokio::time::timeout(Duration::from_secs(5), parent_ticket.wait())
        .await
        .unwrap()
        .unwrap();
    assert!(client.worker_pool().unwrap().dependents.is_empty());
    graceful(&mut owner).await;
}

#[tokio::test]
async fn dependent_service_parent_panic_contains_before_waiting_for_child_completion() {
    let directory = tempfile::tempdir().unwrap();
    let mut owner = dependent_service(8).await;
    let client = owner.client();
    let mut parent = dependent_file(directory.path(), "panic-parent");
    Arc::get_mut(&mut parent).unwrap().panic_after_read = true;
    let parent_ticket = client.submit(parent.input(), parent.clone()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), parent.started.notified())
        .await
        .unwrap();
    let child = dependent_file(directory.path(), "panic-child");
    let child_ticket = client
        .submit(
            child.input(),
            Arc::new(DependentFilePorts {
                file: child.clone(),
                parent: parent.clone(),
            }),
        )
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), child.started.notified())
        .await
        .unwrap();
    parent.release.notify_one();
    // A blocked parent result must not hide a panic from instance containment.
    // Probe the real control lane while the actual child read remains held.
    tokio::time::timeout(Duration::from_secs(5), async {
        let mut revision = 0;
        loop {
            match client.publish_memory_backpressure(revision, false).await {
                Ok(next) => revision = next.revision,
                Err(ServiceFailure::Closed) => break,
                Err(error) => panic!("unexpected control result: {error:?}"),
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        while !child.fenced.load(Ordering::Acquire) {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert!(child_ticket.control().receipt().is_none());
    child.release.notify_one();
    let exit = tokio::time::timeout(Duration::from_secs(5), owner.join())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(exit.failure, Some(ServiceFailure::InvalidPortResult));
    assert_eq!(exit.tasks.len(), 2);
    assert_eq!(child.completed_reads.load(Ordering::Acquire), 1);
    let actual = std::fs::read_to_string(&child.input).unwrap();
    assert!(exit.tasks.iter().any(|task| {
        task.host_results
            .iter()
            .any(|value| value.as_str() == Some(actual.as_str()))
    }));
    assert!(!parent.reply.exists());
    assert!(!child.reply.exists());
    drop((parent_ticket, child_ticket));
}
