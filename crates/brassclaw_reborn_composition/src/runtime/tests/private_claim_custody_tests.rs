//! A sibling completion must not discard an in-flight original PostgreSQL claim.
use super::*;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_private_claim_survives_sibling_completion_during_commit() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let runtime = start(&rig, home.path()).await;
    let (submission, _) = original_source(&runtime).await;
    let first = Uuid::new_v4();
    let second = Uuid::new_v4();
    let driver = &runtime.monty_test_controls.0;
    let first_wait = driver
        .private_completion_waiter(TurnRunId::from_uuid(first))
        .unwrap();
    let second_wait = driver
        .private_completion_waiter(TurnRunId::from_uuid(second))
        .unwrap();
    let pause = driver.pause_private_publish(TurnRunId::from_uuid(first));
    submit_case(
        &runtime,
        first,
        submission,
        "return_value",
        &json!({"text":"first"}),
    )
    .await
    .unwrap();
    tokio::time::timeout(WATCHDOG, pause.reached.notified())
        .await
        .unwrap();

    // This private fixture's deferred trigger blocks the real second COMMIT,
    // after its claim/admission writes. It never supplies a claim or a result.
    let blocker = rig.pool.get().await.unwrap();
    blocker
        .query_one("SELECT pg_advisory_lock(1325,1)", &[])
        .await
        .unwrap();
    blocker
        .batch_execute(&format!(
            "CREATE FUNCTION hold_original_claim_commit() RETURNS trigger LANGUAGE plpgsql AS $$
             BEGIN PERFORM pg_advisory_xact_lock(1325,1); RETURN NEW; END $$;
             CREATE CONSTRAINT TRIGGER hold_original_claim_commit
             AFTER UPDATE ON brassclaw_turns DEFERRABLE INITIALLY DEFERRED FOR EACH ROW
             WHEN (NEW.record_kind='private_work' AND NEW.status='claimed' AND NEW.work_id='{second}')
             EXECUTE FUNCTION hold_original_claim_commit();"
        ))
        .await
        .unwrap();
    submit_case(
        &runtime,
        second,
        submission,
        "return_value",
        &json!({"text":"second"}),
    )
    .await
    .unwrap();
    tokio::time::timeout(WATCHDOG, async {
        loop {
            let waiting: bool = blocker
                .query_one(
                    "SELECT EXISTS(SELECT 1 FROM pg_locks l JOIN pg_stat_activity a USING(pid)
                     WHERE l.locktype='advisory' AND l.classid=1325 AND l.objid=1
                     AND NOT l.granted AND a.datname=current_database() AND a.query='COMMIT')",
                    &[],
                )
                .await
                .unwrap()
                .get(0);
            if waiting {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the actual claim transaction must reach its deferred COMMIT lock");

    // The existing first producer now completes while the second claim future
    // is still pending. Releasing SQL lets that same transaction finish; there
    // is no replacement claim, reconstructed lease, or execution replay.
    pause.release.notify_one();
    tokio::time::timeout(WATCHDOG, first_wait.wait())
        .await
        .unwrap()
        .unwrap();
    let pending: bool = blocker
        .query_one(
            "SELECT EXISTS(SELECT 1 FROM pg_locks WHERE locktype='advisory'
             AND classid=1325 AND objid=1 AND NOT granted)",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert!(
        pending,
        "the sibling completed before the claim COMMIT was released"
    );
    let unlocked: bool = blocker
        .query_one("SELECT pg_advisory_unlock(1325,1)", &[])
        .await
        .unwrap()
        .get(0);
    assert!(unlocked);
    drop(blocker);
    let completed = tokio::time::timeout(Duration::from_secs(60), second_wait.wait()).await;
    if completed.is_err() {
        crate::runtime::test_pg::describe_private_timeout(&rig.pool, &[first, second]).await;
    }
    completed.unwrap().unwrap();
    for (id, expected) in [(first, "first"), (second, "second")] {
        tokio::time::timeout(WATCHDOG, async {
            loop {
                let view = product_api(&runtime)
                    .get_original_pure_case(caller(&runtime), &id.to_string())
                    .await
                    .unwrap();
                if view.status == OriginalPureCaseStatus::Settled {
                    let observation: Value =
                        serde_json::from_str(view.observation_bytes.as_ref().unwrap()).unwrap();
                    assert_eq!(observation["outcome"]["value"], expected);
                    break;
                }
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
    }
    let client = rig.pool.get().await.unwrap();
    let rows = client
        .query(
            "SELECT w.work_id,w.status,w.private_claim_attempts,w.private_claim_generation,
             (SELECT count(*) FROM brassclaw_monty_tool_invocations i WHERE i.run_id=w.execution_run_id),
             EXISTS(SELECT 1 FROM brassclaw_monty_private_deliveries d WHERE d.work_id=w.work_id)
             FROM brassclaw_turns w WHERE w.work_id=ANY($1)",
            &[&vec![first, second]],
        )
        .await
        .unwrap();
    assert_eq!(rows.len(), 2);
    for row in rows {
        assert_eq!(row.get::<_, &str>(1), "settled");
        assert_eq!(row.get::<_, i64>(2), 1);
        assert_eq!(row.get::<_, i64>(3), 1);
        assert_eq!(row.get::<_, i64>(4), 1);
        assert!(row.get::<_, bool>(5));
    }
    drop(client);
    runtime.shutdown().await.unwrap();
}
