//! Pause a genuine accepted finish callback; every operation and result still
//! comes from the actual private factory, ports, PostgreSQL and native worker.
use super::*;
use async_trait::async_trait;
use brassclaw_monty_host::{
    process::TaskHandle,
    service::{PortFailure, TaskInput, TaskOutcome, TaskPorts, TaskReceipt, UnsubmittedTask},
    transport_actor::TransportClient,
};
use brassclaw_reborn::monty_task_host::MontyTaskHost;
use brassclaw_turns::run_profile::AgentLoopDriverError;
use futures::{FutureExt, future::BoxFuture};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Default)]
struct FinishGate {
    reached: tokio::sync::Notify,
    release: tokio::sync::Notify,
}
struct PausedPorts {
    inner: Arc<dyn TaskPorts>,
    gate: Arc<FinishGate>,
}
impl TaskPorts for PausedPorts {
    fn dependency_parent(&self) -> Option<Arc<dyn TaskPorts>> {
        self.inner.dependency_parent()
    }
    fn call(
        self: Arc<Self>,
        task: TaskHandle,
        transport: TransportClient,
        name: String,
        args: Vec<Value>,
        kwargs: BTreeMap<String, Value>,
    ) -> BoxFuture<'static, Result<Value, PortFailure>> {
        self.inner.clone().call(task, transport, name, args, kwargs)
    }
    fn finish(
        self: Arc<Self>,
        outcome: TaskOutcome,
    ) -> BoxFuture<'static, Result<TaskOutcome, PortFailure>> {
        async move {
            if matches!(outcome, TaskOutcome::InternalCompleted { .. }) {
                self.gate.reached.notify_one();
                self.gate.release.notified().await;
            }
            self.inner.clone().finish(outcome).await
        }
        .boxed()
    }
    fn fence(&self) {
        self.inner.fence();
    }
}
struct PausedFactory {
    inner: Arc<OwnedGlobalTaskFactory>,
    gate: Arc<FinishGate>,
}
#[async_trait]
impl GlobalTaskPortsFactory for PausedFactory {
    fn retention_registry(&self) -> Arc<crate::monty_attempt_retention::AttemptRetentionRegistry> {
        self.inner.retention_registry()
    }
    fn cancellation_acknowledgement(
        &self,
    ) -> Result<crate::global_monty_driver::CancellationAckSettings, AgentLoopDriverError> {
        self.inner.cancellation_acknowledgement()
    }
    async fn build(
        &self,
        host: Arc<MontyTaskHost>,
        input: TaskInput,
    ) -> Result<crate::global_monty_driver::PreparedGlobalTask, AgentLoopDriverError> {
        self.inner.build(host, input).await
    }
    fn private_host(
        &self,
        claim: &ClaimedPrivateWork,
    ) -> Result<Arc<MontyTaskHost>, AgentLoopDriverError> {
        self.inner.private_host(claim)
    }
    async fn build_private(
        &self,
        host: Arc<MontyTaskHost>,
    ) -> Result<crate::global_monty_driver::PreparedGlobalTask, AgentLoopDriverError> {
        let mut prepared = self.inner.build_private(host).await?;
        prepared.ports = Arc::new(PausedPorts {
            inner: prepared.ports,
            gate: self.gate.clone(),
        });
        Ok(prepared)
    }
    async fn join_private_intent(
        &self,
        host: &Arc<MontyTaskHost>,
    ) -> Result<(), AgentLoopDriverError> {
        self.inner.join_private_intent(host).await
    }
    async fn before_submit(&self, host: &Arc<MontyTaskHost>) -> Result<(), AgentLoopDriverError> {
        self.inner.before_submit(host).await
    }
    async fn settle(
        &self,
        host: Arc<MontyTaskHost>,
        receipt: Arc<TaskReceipt>,
    ) -> Result<(), AgentLoopDriverError> {
        self.inner.settle(host, receipt).await
    }
    async fn settle_unsubmitted(
        &self,
        host: Arc<MontyTaskHost>,
        proof: Arc<UnsubmittedTask>,
    ) -> Result<(), AgentLoopDriverError> {
        self.inner.settle_unsubmitted(host, proof).await
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_cancel_during_accepted_finish_keeps_effects_and_same_vm() {
    accepted_finish_cancellation(false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_shutdown_during_accepted_finish_retains_effects_and_joins_original_vm() {
    accepted_finish_cancellation(true).await;
}

async fn accepted_finish_cancellation(shutdown: bool) {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    rig.configure_runtime_memory(brassclaw_product_workflow::MontyMemoryMode::Manual)
        .await;
    let fixture = Fixture::start(&rig, rig.pool.clone()).await;
    let service = fixture.runtime.global_monty_owner.client();
    let root = service.root_identity();
    let work = Uuid::new_v4();
    let original = fixture.original(work).await;
    fixture.ready(work).await;
    let claim = Arc::new(fixture.claim(TurnRunnerId::new()).await.unwrap());
    let host = fixture.reservations.owner.private_host(&claim).unwrap();
    let gate = Arc::new(FinishGate::default());
    let factory = Arc::new(PausedFactory {
        inner: fixture.reservations.owner.clone(),
        gate: gate.clone(),
    });
    let driver = crate::global_monty_driver::GlobalMontyDriver::new(
        service.clone(),
        fixture.runtime.thread_service.clone(),
        factory,
    )
    .unwrap()
    .with_admission_pool(fixture.pool.clone());
    let waiter = driver
        .private_completion_waiter(claim.attempt().run_id)
        .unwrap();
    let cancel = async {
        gate.reached.notified().await;
        // The real Recipe reached finish with all its host operations settled.
        // Capture their exact durable rows before cancelling the accepted finish.
        let effects: Value = fixture.pool.get().await.unwrap().query_one(
            "SELECT jsonb_agg(to_jsonb(i) ORDER BY i.invocation_id) FROM brassclaw_monty_tool_invocations i WHERE run_id=$1",
            &[&work],
        ).await.unwrap().get(0);
        assert_eq!(effects.as_array().unwrap().len(), 5);
        assert!(
            effects
                .as_array()
                .unwrap()
                .iter()
                .all(|effect| effect["phase"] == "answered")
        );
        if shutdown {
            fixture.runtime.global_monty_owner.request_shutdown();
            assert!(
                fixture
                    .runtime
                    .global_monty_owner
                    .ownership_check()
                    .shutdown_requested()
            );
            gate.release.notify_one();
        } else {
            fixture.store.cancel_private_work(work).await.unwrap();
            let stop = driver.stop_attempt(claim.attempt());
            tokio::pin!(stop);
            let early = futures::poll!(stop.as_mut());
            assert!(host.check_dispatch_open().is_err());
            gate.release.notify_one();
            match early {
                std::task::Poll::Ready(result) => result.unwrap(),
                std::task::Poll::Pending => stop.await.unwrap(),
            }
        }
        let retained: Value = fixture.pool.get().await.unwrap().query_one(
            "SELECT jsonb_agg(to_jsonb(i) ORDER BY i.invocation_id) FROM brassclaw_monty_tool_invocations i WHERE run_id=$1",
            &[&work],
        ).await.unwrap().get(0);
        assert!(
            retained == effects,
            "never replay or rewrite confirmed effects"
        );
    };
    let (drive, ()) = tokio::time::timeout(Duration::from_secs(60), async {
        tokio::join!(driver.drive_private(claim.clone()), cancel)
    })
    .await
    .expect("the original cancellation must settle, without replacing the VM");
    drive.unwrap();
    let result = waiter.wait().await.unwrap();
    assert!(matches!(
        result.exit,
        brassclaw_turns::LoopExit::Cancelled(_)
    ));
    assert!(result.internal_completion.is_none());
    assert_eq!(fixture.counts(work).await, ("settled".into(), 1, 1, 1));
    let retained = fixture.definition(work).await;
    assert!(
        retained.program_bytes == original.program_bytes,
        "retain the original program"
    );
    assert!(
        retained.input_bytes == original.input_bytes,
        "retain the original inputs"
    );
    let terminal = fixture.pool.get().await.unwrap().query_one(
        "SELECT outcome->>'status',outcome->>'reason_kind' FROM brassclaw_monty_task_admissions WHERE run_id=$1",
        &[&work],
    ).await.unwrap();
    assert_eq!(
        (terminal.get::<_, String>(0), terminal.get::<_, String>(1)),
        ("failed".into(), "task_cancelled".into())
    );
    assert!(
        driver.drive_private(claim).await.is_err(),
        "no terminal replay"
    );
    drop(driver);
    if !shutdown {
        tokio::select! {
            biased;
            () = service.closed() => panic!("cancellation must not contain the healthy service"),
            () = std::future::ready(()) => {},
        }
        // A genuinely new Work uses the same service and real unwrapped factory.
        let next = Uuid::new_v4();
        fixture.original(next).await;
        fixture.ready(next).await;
        fixture
            .drive(fixture.claim(TurnRunnerId::new()).await.unwrap())
            .await;
        assert_eq!(fixture.counts(next).await, ("settled".into(), 1, 1, 1));
    }
    assert_eq!(service.root_identity(), root);
    drop(service);
    fixture.finish().await;
}
