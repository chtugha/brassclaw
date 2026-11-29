//! Real BEGIN cancellation on the original private admission/catalogue owners.
//! No native task is submitted and no claim or completion is fabricated.
use super::*;
use crate::global_task_factory::MontyCatalogueProvider;
use brassclaw_pg::test_support::{AckBoundary, AckCutRule, AckCutTransport, AckHoldEnd};
use brassclaw_turns::{
    TurnLeaseToken, TurnRunnerId,
    private_work::{ClaimedWork, WorkHeartbeat, WorkHeartbeatRequest},
    runner::{ClaimRunRequest, TurnRunTransitionPort},
};
use secrecy::ExposeSecret;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_private_preparation_cancellation_discards_unacknowledged_begin() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    rig.configure_runtime_memory(MontyMemoryMode::Manual).await;
    let id = Uuid::new_v4();
    let reservation_marker = format!("private-reservation-BEGIN:{id}");
    let original_marker = format!("private-original-BEGIN:{id}");
    let transport = AckCutTransport::start(
        rig.url.expose_secret(),
        vec![
            AckCutRule::after_bind(
                1,
                vec![reservation_marker.as_bytes().to_vec()],
                vec![],
                AckBoundary::Begin,
            )
            .following_query(b"START TRANSACTION\0".to_vec())
            .hold(),
            AckCutRule::after_bind(
                2,
                vec![original_marker.as_bytes().to_vec()],
                vec![],
                AckBoundary::Begin,
            )
            .following_query(
                b"START TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY\0".to_vec(),
            )
            .hold(),
        ],
    )
    .await
    .unwrap();
    let home = tempfile::tempdir().unwrap();
    let runtime = Box::pin(build_reborn_runtime(RebornRuntimeInput::from_services(
        crate::input::RebornBuildInput::postgres_with_reborn_home(
            "private-preparation-custody",
            transport.pool.as_ref().clone(),
            rig.url.clone(),
            home.path().to_owned(),
        )
        .with_runtime_policy(local_dev_runtime_policy()),
    )))
    .await
    .unwrap();
    let frame = TestObservationFrame::capture(&runtime)
        .await
        .with_independent_diagnostic_pool(rig.pool.clone());
    crate::runtime::test_pg::stop_worker_for_state_fixture(&runtime).await;
    transport.pool.resize(1);
    submit(&runtime, &frame, request(id, Uuid::new_v4(), false))
        .await
        .unwrap();
    let Some(ClaimedWork::Private(claimed)) = runtime
        .turn_runner_store
        .claim_next_work(ClaimRunRequest {
            runner_id: TurnRunnerId::new(),
            lease_token: TurnLeaseToken::new(),
            scope_filter: None,
        })
        .await
        .unwrap()
    else {
        panic!("the real state driver must claim the original private Work");
    };
    assert_eq!(claimed.request().work_id(), id);
    let (host, admission) = runtime
        .monty_task_factory
        .test_private_preparation_owner(claimed.attempt())
        .unwrap();
    let original_selection = selection_bytes(&runtime, &frame, id).await;
    for (rule, marker, phase, capture) in [
        (1, &reservation_marker, "reservation_begin_started", false),
        (2, &original_marker, "original_begin_started", true),
    ] {
        assert!(matches!(
            runtime
                .turn_runner_store
                .heartbeat_work(WorkHeartbeatRequest::Private(claimed.clone()))
                .await
                .unwrap(),
            WorkHeartbeat::Current
        ));
        let first_pid = faults::backend(&transport.pool).await;
        let mut ticket = transport.arm_hold(rule, first_pid).unwrap();
        {
            let client = transport.pool.get().await.unwrap();
            let primed = client
                .query_one("SELECT $1::text, pg_backend_pid()", &[marker])
                .await
                .unwrap();
            assert_eq!(primed.get::<_, &str>(0), marker.as_str());
            assert_eq!(primed.get::<_, i32>(1), first_pid);
        }
        let mut producer = {
            let catalogue = runtime.installed_catalogue.clone();
            let host = host.clone();
            let admission = admission.clone();
            tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
                if capture {
                    catalogue.capture_private(host, admission).await.map(|_| ())
                } else {
                    admission.persist_reservation().await
                }
            }))
        };
        let held = watchdog(
            &runtime,
            &frame,
            id,
            "private preparation BEGIN held",
            async {
                tokio::select! {
                    held = ticket.wait_held() => held,
                    result = &mut producer => panic!(
                        "private preparation returned before its BEGIN ACK was held: rule={rule}, result={result:?}, observation={}, ticket={:?}, progress={:?}",
                        admission.test_private_intent_observation(), ticket.status(), ticket.progress(),
                    ),
                }
            },
        )
        .await
        .unwrap();
        assert_eq!(held.backend_pid, first_pid);
        assert!(held.following_query_observed);
        assert_eq!(
            admission.test_private_intent_observation()["preparation_phase"],
            phase,
            "the intended original owner, not another pool user, reached BEGIN"
        );
        producer.abort();
        assert!(
            watchdog(
                &runtime,
                &frame,
                id,
                "private preparation caller cancellation joins",
                producer,
            )
            .await
            .unwrap_err()
            .is_cancelled()
        );
        assert_eq!(
            watchdog(
                &runtime,
                &frame,
                id,
                "cancelled preparation connection closes",
                ticket.wait_closed(),
            )
            .await
            .unwrap(),
            AckHoldEnd::PeerClosed
        );
        assert!(ticket.release().await.is_err());
        let replacement = watchdog(
            &runtime,
            &frame,
            id,
            "cancelled preparation frees original pool slot",
            faults::backend(&transport.pool),
        )
        .await;
        assert_ne!(replacement, first_pid);
        assert_eq!(transport.pool.status().max_size, 1);
        assert_eq!(
            selection_bytes(&runtime, &frame, id).await,
            original_selection
        );
    }
    admission.persist_reservation().await.unwrap();
    let captured = runtime
        .installed_catalogue
        .capture_private(host.clone(), admission.clone())
        .await
        .unwrap();
    assert_eq!(
        captured.definition.checksum(),
        claimed.definition_checksum()
    );
    let original = rig
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT private_request_checksum,private_definition_checksum
             FROM brassclaw_turns WHERE work_id=$1 AND record_kind='private_work'",
            &[&id],
        )
        .await
        .unwrap();
    assert_eq!(
        original.get::<_, Vec<u8>>(0).as_slice(),
        claimed.request_checksum()
    );
    assert_eq!(
        original.get::<_, Vec<u8>>(1).as_slice(),
        claimed.definition_checksum()
    );
    let row = rig
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT a.phase,
        a.private_submission_intent_at IS NOT NULL,
        (SELECT count(*) FROM brassclaw_monty_tool_invocations WHERE run_id=$1),
        (SELECT count(*) FROM brassclaw_monty_private_terminals WHERE work_id=$1),
        (SELECT count(*) FROM brassclaw_monty_private_deliveries WHERE work_id=$1)
        FROM brassclaw_monty_task_admissions a WHERE a.run_id=$1",
            &[&id],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, &str>(0), "reserved");
    assert!(!row.get::<_, bool>(1));
    for column in 2..5 {
        assert_eq!(row.get::<_, i64>(column), 0);
    }
    runtime
        .turn_runner_store
        .fence_private_work(&claimed)
        .await
        .unwrap();
    drop(captured);
    drop(host);
    drop(admission);
    runtime.shutdown().await.unwrap();
    transport.shutdown().await.unwrap();
}
