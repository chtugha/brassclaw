//! Actual native Source and its journal reads. No replacement native answers,
//! candidate verdicts, metadata rows or connection implementations are supplied.
use super::*;
use crate::validator_inventory_review::{NativeReadProjection, read_native_original_for_test};

async fn runtime_with_one_connection(
    rig: &crate::runtime::test_pg::PgRig,
    home: &std::path::Path,
) -> (
    RebornRuntime,
    Arc<brassclaw_pg::PgPool>,
    TestObservationFrame,
) {
    rig.configure_runtime_memory(brassclaw_product_workflow::MontyMemoryMode::Manual)
        .await;
    let pool =
        Arc::new(brassclaw_pg::pool::build_pool_with_max_size(rig.url.expose_secret(), 1).unwrap());
    let runtime = Box::pin(crate::build_reborn_runtime(
        crate::RebornRuntimeInput::from_services(
            crate::RebornBuildInput::postgres_with_reborn_home(
                "native-original-read",
                (*pool).clone(),
                rig.url.clone(),
                home.to_owned(),
            )
            .with_runtime_policy(crate::local_dev_runtime_policy().unwrap()),
        ),
    ))
    .await
    .unwrap();
    let frame = TestObservationFrame::capture(&runtime).await;
    (runtime, pool, frame)
}

async fn blocked_backend(
    runtime: &RebornRuntime,
    frame: &TestObservationFrame,
    rig: &crate::runtime::test_pg::PgRig,
    id: Uuid,
    projection: NativeReadProjection,
) -> (i32, String) {
    watchdog(runtime, frame, id, "actual native original SELECT is blocked", async {
        let client = rig.pool.get().await.unwrap();
        loop {
            if let Some(row) = client.query_opt(
                "SELECT pid,extract(epoch FROM backend_start)::text FROM pg_stat_activity WHERE datname=current_database() AND query=$1 AND wait_event_type='Lock'",
                &[&projection.sql()],
            ).await.unwrap() {
                break (row.get(0), row.get(1));
            }
            tokio::task::yield_now().await;
        }
    }).await
}

async fn backend_ended(
    runtime: &RebornRuntime,
    frame: &TestObservationFrame,
    rig: &crate::runtime::test_pg::PgRig,
    id: Uuid,
    pid: i32,
    started: &str,
) {
    watchdog(
        runtime,
        frame,
        id,
        "original backend actually ended",
        wait_backend_ended(rig, pid, started),
    )
    .await;
}

async fn wait_backend_ended(rig: &crate::runtime::test_pg::PgRig, pid: i32, started: &str) {
    let client = rig.pool.get().await.unwrap();
    loop {
        let exists: bool = client.query_one(
            "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE pid=$1 AND extract(epoch FROM backend_start)::text=$2)",
            &[&pid, &started],
        ).await.unwrap().get(0);
        if !exists {
            break;
        }
        tokio::task::yield_now().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_original_read_keeps_accepted_deadline_and_same_root_after_timeout() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let (runtime, pool, frame) = runtime_with_one_connection(&rig, home.path()).await;
    let root = runtime.global_monty_owner.client().root_identity();
    let (id, component) = (Uuid::new_v4(), Uuid::new_v4());
    let probe = test_probe::observe(id);
    let gate = probe.pause_native_read();
    let waiter = runtime
        .monty_test_controls
        .0
        .private_completion_waiter(brassclaw_turns::TurnRunId::from_uuid(id))
        .unwrap();
    submit(&runtime, &frame, request(id, component, false))
        .await
        .unwrap();
    let accepted = watchdog(
        &runtime,
        &frame,
        id,
        "native answer before original read",
        gate.reached(),
    )
    .await;
    let initial = runtime
        .webui_monty_settings_store()
        .get("default", "default")
        .await
        .unwrap();
    assert_eq!(
        accepted.timeout.as_millis(),
        u128::from(initial.execution_limits.resource_store_timeout_millis)
    );
    let mut reduced = initial.execution_limits;
    reduced.resource_store_timeout_millis = reduced
        .resource_store_timeout_millis
        .checked_div(2)
        .unwrap();
    assert!(reduced.resource_store_timeout_millis > 0);
    execution_settings(&runtime, reduced).await;
    let changed = runtime
        .installed_catalogue
        .resource_store_settings
        .snapshot()
        .unwrap();
    assert!(changed.revision > accepted.revision && changed.timeout < accepted.timeout);

    let mut locker = rig.pool.get().await.unwrap();
    let lock = locker.transaction().await.unwrap();
    lock.batch_execute("LOCK TABLE brassclaw_monty_tool_invocations IN ACCESS EXCLUSIVE MODE")
        .await
        .unwrap();
    let read_started = std::time::Instant::now();
    gate.release();
    let (pid, started) = blocked_backend(
        &runtime,
        &frame,
        &rig,
        id,
        NativeReadProjection::Verification,
    )
    .await;
    backend_ended(&runtime, &frame, &rig, id, pid, &started).await;
    assert!(
        read_started.elapsed() >= accepted.timeout,
        "a later smaller setting must not retime the accepted original read"
    );
    // Settlement also inspects invocation metadata. Release only this test's
    // lock after the cancelled SELECT's physical session has actually ended.
    lock.rollback().await.unwrap();
    drop(locker);
    let outcome = watchdog(
        &runtime,
        &frame,
        id,
        "same original fails without native replay",
        waiter.wait(),
    )
    .await;
    assert!(matches!(outcome,
        Err(brassclaw_turns::run_profile::AgentLoopDriverError::Failed { reason_kind })
            if reason_kind == "validator_inventory_storage_unavailable"));
    assert!(!runtime.global_monty_owner.ownership_check().is_closed());
    let client = rig.pool.get().await.unwrap();
    assert_eq!(client.query_one("SELECT count(*) FROM reborn_component_review_work_confirmations WHERE submission_id=$1", &[&id]).await.unwrap().get::<_,i64>(0), 0);
    assert_eq!(
        client
            .query_one(
                "SELECT count(*) FROM reborn_validator_q1_runs WHERE submission_id=$1",
                &[&id]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        0
    );
    assert_eq!(
        client
            .query_one(
                "SELECT attempt_count FROM brassclaw_monty_tool_invocations WHERE run_id=$1",
                &[&id]
            )
            .await
            .unwrap()
            .get::<_, i16>(0),
        1
    );
    drop(client);
    let follow_up = Uuid::new_v4();
    let next_component = Uuid::new_v4();
    let next_frame = TestObservationFrame::capture(&runtime).await;
    let mut review = OriginalReview::new(&runtime, &next_frame, follow_up);
    submit(
        &runtime,
        &next_frame,
        request(follow_up, next_component, false),
    )
    .await
    .unwrap();
    assert_scope(&runtime, &next_frame, &mut review, next_component, true).await;
    assert_eq!(runtime.global_monty_owner.client().root_identity(), root);
    runtime.shutdown().await.unwrap();
    pool.close();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_original_read_shutdown_joins_abandoned_exchange() {
    for projection in [
        NativeReadProjection::Verification,
        NativeReadProjection::Journal,
    ] {
        shutdown_abandoned_projection(projection).await;
    }
}

async fn shutdown_abandoned_projection(projection: NativeReadProjection) {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let (runtime, pool, frame) = runtime_with_one_connection(&rig, home.path()).await;
    let (id, component) = (Uuid::new_v4(), Uuid::new_v4());
    let mut review = OriginalReview::new(&runtime, &frame, id);
    submit(&runtime, &frame, request(id, component, false))
        .await
        .unwrap();
    assert_scope(&runtime, &frame, &mut review, component, true).await;
    crate::runtime::test_pg::stop_worker_for_state_fixture(&runtime).await;
    let row = rig
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT recipe_id,step_id FROM brassclaw_monty_tool_invocations WHERE run_id=$1",
            &[&id],
        )
        .await
        .unwrap();
    let recipe: Uuid = row.get(0);
    let step: String = row.get(1);
    let io = runtime.installed_catalogue.confirmation_io.clone();
    let storage = runtime.installed_catalogue.resource_store_settings.clone();
    io.recover(storage.as_ref()).await.unwrap();
    let mut locker = rig.pool.get().await.unwrap();
    let lock = locker.transaction().await.unwrap();
    lock.batch_execute("LOCK TABLE brassclaw_monty_tool_invocations IN ACCESS EXCLUSIVE MODE")
        .await
        .unwrap();
    let read_pool = pool.clone();
    let read_io = io.clone();
    let read = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        read_native_original_for_test(
            &read_pool,
            storage.as_ref(),
            &read_io,
            id,
            recipe,
            &step,
            projection,
        )
        .await
    }));
    let (pid, started) = blocked_backend(&runtime, &frame, &rig, id, projection).await;
    read.abort_handle().abort();
    assert!(read.await.unwrap_err().is_cancelled());
    assert_eq!(
        io.retained_exchanges(),
        1,
        "SQL caller ended; physical cleanup remains owned"
    );
    // Do not invoke explicit recovery. The actual runtime must drain this
    // original retirement after its own worker/service callers have joined.
    let shutdown = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(runtime.shutdown()));
    tokio::time::timeout(frame.duration(), wait_backend_ended(&rig, pid, &started))
        .await
        .expect("shutdown must acknowledge the original physical session");
    lock.rollback().await.unwrap();
    drop(locker);
    tokio::time::timeout(frame.duration(), shutdown)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(io.retained_exchanges(), 0);
    let row = rig
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT attempt_count FROM brassclaw_monty_tool_invocations WHERE run_id=$1",
            &[&id],
        )
        .await
        .unwrap();
    assert_eq!(
        row.get::<_, i16>(0),
        1,
        "shutdown cannot repeat native work"
    );
    pool.close();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_original_read_cancellation_and_late_physical_ack_preserve_original() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let (runtime, pool, frame) = runtime_with_one_connection(&rig, home.path()).await;
    let (id, component) = (Uuid::new_v4(), Uuid::new_v4());
    let probe = test_probe::observe(id);
    let mut review = OriginalReview::new(&runtime, &frame, id);
    submit(&runtime, &frame, request(id, component, false))
        .await
        .unwrap();
    assert_scope(&runtime, &frame, &mut review, component, true).await;
    crate::runtime::test_pg::stop_worker_for_state_fixture(&runtime).await;
    let address = rig
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT recipe_id,step_id FROM brassclaw_monty_tool_invocations WHERE run_id=$1",
            &[&id],
        )
        .await
        .unwrap();
    let recipe: Uuid = address.get(0);
    let step: String = address.get(1);
    let io = runtime.installed_catalogue.confirmation_io.clone();
    let storage = runtime.installed_catalogue.resource_store_settings.clone();
    io.recover(storage.as_ref()).await.unwrap();
    for projection in [
        NativeReadProjection::Verification,
        NativeReadProjection::Journal,
    ] {
        for before_checkout in [true, false] {
            let gate = before_checkout.then(|| probe.pause_native_read());
            let held = if before_checkout {
                Some(pool.get().await.unwrap())
            } else {
                None
            };
            let mut locker = rig.pool.get().await.unwrap();
            let lock = locker.transaction().await.unwrap();
            if !before_checkout {
                lock.batch_execute(
                    "LOCK TABLE brassclaw_monty_tool_invocations IN ACCESS EXCLUSIVE MODE",
                )
                .await
                .unwrap();
            }
            let original_pool = pool.clone();
            let original_storage = storage.clone();
            let original_io = io.clone();
            let original_step = step.clone();
            let job = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
                read_native_original_for_test(
                    &original_pool,
                    original_storage.as_ref(),
                    &original_io,
                    id,
                    recipe,
                    &original_step,
                    projection,
                )
                .await
            }));
            let backend = if let Some(gate) = &gate {
                watchdog(
                    &runtime,
                    &frame,
                    id,
                    "registered before checkout",
                    gate.reached(),
                )
                .await;
                assert!(io.recover(storage.as_ref()).await.is_err());
                io.recover_abandoned(storage.as_ref()).await.unwrap();
                assert_eq!(io.retained_exchanges(), 1);
                None
            } else {
                Some(blocked_backend(&runtime, &frame, &rig, id, projection).await)
            };
            job.abort_handle().abort();
            assert!(job.await.unwrap_err().is_cancelled());
            drop(gate);
            drop(held);
            io.recover(storage.as_ref()).await.unwrap();
            if let Some((pid, started)) = backend {
                backend_ended(&runtime, &frame, &rig, id, pid, &started).await;
            }
            assert_eq!(io.retained_exchanges(), 0);
            lock.rollback().await.unwrap();
        }
    }

    // Real observer failure: this dedicated database refuses NEW sessions.
    // The existing direct inspector remains connected and restores the flag.
    // No original application query or native execution is repeated on recovery.
    let policy = storage.snapshot().unwrap();
    let scope = io.register(&pool, policy).unwrap();
    let retirement = scope.retirement.clone();
    let client = retirement.acquire().await.unwrap();
    retirement.capture_backend(&client).await.unwrap();
    let identity = client.query_one(
        "SELECT pg_backend_pid(),extract(epoch FROM backend_start)::text FROM pg_stat_activity WHERE pid=pg_backend_pid()", &[],
    ).await.unwrap();
    let pid: i32 = identity.get(0);
    let started: String = identity.get(1);
    let direct = rig.pool.get().await.unwrap();
    let databases = direct
        .query_one(
            "SELECT quote_ident(current_database()), (SELECT datname FROM pg_database WHERE datname<>current_database() AND datallowconn AND NOT datistemplate ORDER BY datname LIMIT 1)",
            &[],
        )
        .await
        .unwrap();
    let database: String = databases.get(0);
    let maintenance: String = databases
        .get::<_, Option<String>>(1)
        .expect("the dedicated native instance has a separate maintenance database");
    let mut administrative_url = url::Url::parse(rig.url.expose_secret()).unwrap();
    administrative_url.set_path(&format!("/{maintenance}"));
    let administrative_pool =
        brassclaw_pg::pool::build_pool_with_max_size(administrative_url.as_str(), 1).unwrap();
    let administrator = administrative_pool.get().await.unwrap();
    // PostgreSQL forbids disallowing the current database. The administrator
    // addresses another actual database on THIS same dedicated fixture server;
    // the original direct inspector stays connected to the subject database.
    administrator
        .batch_execute(&format!(
            "ALTER DATABASE {database} ALLOW_CONNECTIONS false"
        ))
        .await
        .unwrap();
    drop(client);
    let first = retirement.join().await;
    administrator
        .batch_execute(&format!("ALTER DATABASE {database} ALLOW_CONNECTIONS true"))
        .await
        .unwrap();
    drop(administrator);
    administrative_pool.close();
    assert!(
        first.is_err(),
        "the actual first retirement observer must fail"
    );
    assert!(!retirement.is_confirmed());
    drop(scope);
    io.recover(storage.as_ref()).await.unwrap();
    assert!(retirement.is_confirmed());
    assert!(
        retirement.join().await.is_err(),
        "first observer failure remains original history"
    );
    assert_eq!(io.retained_exchanges(), 0);
    backend_ended(&runtime, &frame, &rig, id, pid, &started).await;
    let recovered = pool.get().await.unwrap();
    assert_ne!(
        recovered
            .query_one("SELECT pg_backend_pid()", &[])
            .await
            .unwrap()
            .get::<_, i32>(0),
        pid
    );
    drop(recovered);
    assert_eq!(
        direct
            .query_one(
                "SELECT attempt_count FROM brassclaw_monty_tool_invocations WHERE run_id=$1",
                &[&id]
            )
            .await
            .unwrap()
            .get::<_, i16>(0),
        1
    );
    drop(direct);
    runtime.shutdown().await.unwrap();
    pool.close();
}
