//! Actual PostgreSQL representation/rollback checks, not native completion or
//! approval evidence. The runtime supplies acknowledged policy; the temporary
//! table contains no Work, claim, TaskReceipt or candidate verdict.
use super::*;
use brassclaw_turns::run_profile::AgentLoopDriverError;

const HEADER: &str = "SELECT octet_length(value::text)::bigint+1,
    NULL::bigint,NULL::bigint,NULL::bigint,NULL::bigint,NULL::bigint,NULL::bigint
    FROM private_transfer_capacity_fixture WHERE slot=$1";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn private_result_transfer_uses_actual_jsonb_size_and_rolls_back_over_limit() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let (runtime, _) = start(&rig, home.path()).await;
    let settings = runtime.webui_monty_settings_store();
    let mut limits = settings
        .get("default", "default")
        .await
        .unwrap()
        .execution_limits;
    // Keep actual source/output allowances, using their acknowledged capacity
    // for this resource fixture instead of allocating at a huge wire default.
    limits.max_ipc_frame_bytes = limits.max_source_bytes.max(limits.max_stdout_bytes);
    limits.max_value_bytes = limits.max_value_bytes.min(limits.max_ipc_frame_bytes);
    execution_settings(&runtime, limits).await;
    let original = runtime
        .installed_catalogue
        .capture_task_preparation()
        .await
        .unwrap();
    let capacity = original.policy().max_ipc_frame_bytes;
    assert_eq!(capacity, limits.max_ipc_frame_bytes);
    let mut client = rig.pool.get().await.unwrap();
    client
        .batch_execute(
            "CREATE TEMP TABLE private_transfer_capacity_fixture(slot integer PRIMARY KEY,value jsonb NOT NULL)",
        )
        .await
        .unwrap();
    for document in [
        json!({"escape":"λ\\\"\n\t", "numbers":[-7,1.25e-8,123.125], "object":{"值":null}}),
        json!([true,null,{"array":[1,2,3],"text":"ß / 🔎"}]),
    ] {
        client
            .batch_execute("TRUNCATE private_transfer_capacity_fixture")
            .await
            .unwrap();
        // Ask this actual server for its representation overhead. Only an ASCII
        // filler length changes afterwards; no JSONB renderer or multiplier.
        let overhead: i64 = client
            .query_one(
                "SELECT octet_length(jsonb_build_array($1::jsonb,repeat('x',0))::text)::bigint+1",
                &[&document],
            )
            .await
            .unwrap()
            .get(0);
        let filler = capacity
            .checked_sub(u64::try_from(overhead).unwrap())
            .unwrap();
        for delta in [0_u64, 1] {
            let slot = i32::try_from(delta).unwrap();
            let length = i32::try_from(filler.checked_add(delta).unwrap()).unwrap();
            let tx = client.transaction().await.unwrap();
            tx.execute(
                "INSERT INTO private_transfer_capacity_fixture(slot,value) VALUES($1,jsonb_build_array($2::jsonb,repeat('x',$3)))",
                &[&slot,&document,&length],
            )
            .await
            .unwrap();
            let header = tx.query_one(HEADER, &[&slot]).await.unwrap();
            assert_eq!(
                u64::try_from(header.get::<_, i64>(0)).unwrap(),
                capacity + delta,
                "measure PostgreSQL's actual binary JSONB payload, including its version byte"
            );
            let checked =
                crate::pg_monty_admission::PgMontyAdmission::check_private_transfer_for_test(
                    &header, &original, true,
                );
            if delta == 0 {
                checked.unwrap();
                tx.commit().await.unwrap();
            } else {
                assert!(matches!(checked,
                    Err(AgentLoopDriverError::Failed { reason_kind })
                    if reason_kind == "private_result_resource_limit"));
                // A NULL-profile original has no replacement operational wire
                // quota. Intrinsic PG representation is still checked.
                crate::pg_monty_admission::PgMontyAdmission::check_private_transfer_for_test(
                    &header, &original, false,
                )
                .unwrap();
                tx.rollback().await.unwrap();
            }
            let count: i64 = client
                .query_one(
                    "SELECT count(*) FROM private_transfer_capacity_fixture",
                    &[],
                )
                .await
                .unwrap()
                .get(0);
            assert_eq!(count, 1, "the over-limit write must never commit");
        }
        let stored: Value = client
            .query_one(
                "SELECT value FROM private_transfer_capacity_fixture WHERE slot=0",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(stored[0], document);
    }
    // Actual later settings cannot retime/relabel the already captured guard.
    limits.max_ipc_frame_bytes = capacity.checked_div(2).unwrap();
    limits.max_source_bytes = limits.max_source_bytes.min(limits.max_ipc_frame_bytes);
    limits.max_stdout_bytes = limits.max_stdout_bytes.min(limits.max_ipc_frame_bytes);
    limits.max_value_bytes = limits.max_value_bytes.min(limits.max_ipc_frame_bytes);
    execution_settings(&runtime, limits).await;
    let smaller = runtime
        .installed_catalogue
        .capture_task_preparation()
        .await
        .unwrap();
    assert!(smaller.original().revision() > original.original().revision());
    let header = client.query_one(HEADER, &[&0_i32]).await.unwrap();
    crate::pg_monty_admission::PgMontyAdmission::check_private_transfer_for_test(
        &header, &original, true,
    )
    .unwrap();
    assert!(matches!(
        crate::pg_monty_admission::PgMontyAdmission::check_private_transfer_for_test(&header, &smaller, true),
        Err(AgentLoopDriverError::Failed { reason_kind }) if reason_kind == "private_result_resource_limit"
    ));
    drop(client);
    runtime.shutdown().await.unwrap();
}
