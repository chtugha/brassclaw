#![cfg(test)]

//! Real inspected definitions and PostgreSQL faults, without candidate approval.
use super::*;
use brassclaw_engine::{
    executor::retained_recipe::RetainedProgram,
    memory::{
        retained_instruction::{WorkflowClass, compile_retained_recipe},
        retained_tools::prepare_retained_tool_program,
    },
};
use brassclaw_pg::test_support::{AckBoundary, AckCutRule, AckCutTransport};
use brassclaw_product_workflow::MontyMemoryMode;
use brassclaw_skills::revision_store::{PgComponentRevisionStore, SnapshotReadLimits};
use secrecy::ExposeSecret;
use std::time::Duration;

#[path = "pg_workflow_review_capacity_tests.rs"]
mod capacity;

async fn inspected_validator(
    runtime: &crate::RebornRuntime,
    class: i16,
) -> (Arc<InspectedRetainedProgram>, PreparationCapture) {
    let catalogue = &runtime.installed_catalogue;
    let preparation = catalogue.capture_task_preparation().await.unwrap();
    let drafts = crate::builtin_bootstrap::validator_recipe_drafts_for_class(class).unwrap();
    let recipe = drafts
        .iter()
        .find(|draft| draft.class_code() == 21)
        .unwrap();
    let root = recipe.uuid();
    let variant = recipe.document()["variants"][0]["variant_key"]
        .as_str()
        .unwrap();
    let store = PgComponentRevisionStore::new(catalogue.pool.clone());
    let mut references = Vec::new();
    for draft in &drafts {
        references.push(store.retain_packaged_draft(draft).await.unwrap());
    }
    let snapshot = store
        .read_exact(
            &[root],
            &references,
            SnapshotReadLimits::captured(preparation.original()).unwrap(),
        )
        .await
        .unwrap();
    let program = prepare_retained_tool_program(
        compile_retained_recipe(
            Arc::new(snapshot),
            root,
            variant,
            WorkflowClass::Deterministic,
        )
        .unwrap(),
    )
    .unwrap();
    let worker = crate::pg_review_admission_source::verified_worker(
        &catalogue.worker_image,
        preparation.limits().max_native_artifact_bytes,
    )
    .await
    .unwrap();
    (
        Arc::new(
            InspectedRetainedProgram::inspect_with_limits(
                RetainedProgram::Tools(Arc::new(program)),
                &worker.path(),
                preparation.limits(),
            )
            .await
            .unwrap(),
        ),
        preparation,
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_workflow_observation_recovers_commit_ack_and_bounds_locked_readback() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    rig.configure_runtime_memory(MontyMemoryMode::Manual).await;
    let home = tempfile::tempdir().unwrap();
    let runtime = Box::pin(crate::build_reborn_runtime(
        crate::RebornRuntimeInput::from_services(
            rig.build_input("workflow-observation-custody", home.path())
                .with_runtime_policy(crate::local_dev_runtime_policy().unwrap()),
        ),
    ))
    .await
    .unwrap();
    crate::runtime::test_pg::stop_worker_for_state_fixture(&runtime).await;
    let (inspected, preparation) = inspected_validator(&runtime, 22).await;
    let first = Arc::new(
        WorkflowReview::structural_captured(inspected.clone(), preparation.clone()).unwrap(),
    );
    let reconstructed =
        Arc::new(WorkflowReview::structural_captured(inspected, preparation).unwrap());
    assert_eq!(first.id, reconstructed.id);
    assert_eq!(first.bytes, reconstructed.bytes);
    assert_eq!(first.checksum, reconstructed.checksum);
    let policy = runtime.installed_catalogue.resource_store_settings.clone();
    let transport = AckCutTransport::start(
        rig.url.expose_secret(),
        vec![AckCutRule::after_bind(
            1,
            vec![first.id.as_bytes().to_vec()],
            vec![],
            AckBoundary::Commit,
        )],
    )
    .await
    .unwrap();
    let proxy_pool = Arc::new(
        brassclaw_pg::pool::build_pool_with_max_size(transport.connection_string(), 1).unwrap(),
    );
    let first_pid: i32 = proxy_pool
        .get()
        .await
        .unwrap()
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    transport.arm(1).unwrap();
    persist_workflow_review(&proxy_pool, first.clone(), policy.as_ref())
        .await
        .unwrap();
    assert_eq!(
        transport.cut_count(),
        1,
        "actual COMMIT acknowledgement must be cut"
    );
    let replacement_pid: i32 = proxy_pool
        .get()
        .await
        .unwrap()
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    assert_ne!(
        first_pid, replacement_pid,
        "uncertain session must not be recycled"
    );
    persist_workflow_review(&proxy_pool, reconstructed, policy.as_ref())
        .await
        .unwrap();
    let row = rig.pool.get().await.unwrap().query_one(
        "SELECT count(*),min(checksum) FROM reborn_workflow_review_evidence WHERE evidence_id=$1",
        &[&first.id]).await.unwrap();
    assert_eq!(row.get::<_, i64>(0), 1);
    assert_eq!(row.get::<_, String>(1), first.checksum);

    // A different real canonical graph supplies a distinct original. The actual
    // trigger aborts its INSERT; a nontransactional sequence proves it fired.
    let (other_inspected, other_preparation) = inspected_validator(&runtime, 21).await;
    let other =
        Arc::new(WorkflowReview::structural_captured(other_inspected, other_preparation).unwrap());
    assert_ne!(other.id, first.id);
    let mut direct = rig.pool.get().await.unwrap();
    direct.batch_execute(&format!("CREATE SEQUENCE workflow_observation_fault_calls;
        CREATE FUNCTION reject_workflow_observation() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN IF NEW.evidence_id='{}'::uuid THEN PERFORM nextval('workflow_observation_fault_calls');
        RAISE EXCEPTION 'deliberate workflow observation rollback' USING ERRCODE='23514'; END IF; RETURN NEW; END $$;
        CREATE TRIGGER reject_workflow_observation BEFORE INSERT ON reborn_workflow_review_evidence
        FOR EACH ROW EXECUTE FUNCTION reject_workflow_observation()",other.id)).await.unwrap();
    let failure = persist_workflow_review(&proxy_pool, other.clone(), policy.as_ref())
        .await
        .unwrap_err();
    let StructuralReviewFailure::Database(error) = &failure.failure else {
        panic!("expected actual trigger rejection: {failure}");
    };
    assert_eq!(
        error.as_db_error().unwrap().message(),
        "deliberate workflow observation rollback"
    );
    assert_eq!(failure.retained.id, other.id);
    assert_eq!(
        direct
            .query_one(
                "SELECT last_value FROM workflow_observation_fault_calls",
                &[]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
    assert!(
        !direct
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM reborn_workflow_review_evidence WHERE evidence_id=$1)",
                &[&other.id]
            )
            .await
            .unwrap()
            .get::<_, bool>(0)
    );
    direct.batch_execute("DROP TRIGGER reject_workflow_observation ON reborn_workflow_review_evidence; DROP FUNCTION reject_workflow_observation(); DROP SEQUENCE workflow_observation_fault_calls").await.unwrap();
    persist_workflow_review(&proxy_pool, failure.retained, policy.as_ref())
        .await
        .unwrap();

    // Publish an actual acknowledged setting, then block both write and readback
    // with a real table lock. Neither timeout may recycle its uncertain session.
    let settings = runtime.webui_monty_settings_store();
    let initial = settings.get("default", "default").await.unwrap();
    let mut reduced = initial.execution_limits;
    reduced.resource_store_timeout_millis = 50;
    let update = serde_json::from_value(
        json!({"expected_revision":initial.revision,"execution_limits":reduced}),
    )
    .unwrap();
    settings
        .upsert("default", "default", &update)
        .await
        .unwrap();
    assert_eq!(
        policy.snapshot().unwrap().timeout,
        Duration::from_millis(50)
    );
    let lock = direct.transaction().await.unwrap();
    lock.batch_execute("LOCK TABLE reborn_workflow_review_evidence IN ACCESS EXCLUSIVE MODE")
        .await
        .unwrap();
    let unresolved = tokio::time::timeout(
        Duration::from_secs(5),
        persist_workflow_review(&proxy_pool, first.clone(), policy.as_ref()),
    )
    .await
    .expect("both exchanges must be bounded")
    .unwrap_err();
    assert!(matches!(
        unresolved.failure,
        StructuralReviewFailure::Unresolved
    ));
    assert_eq!(unresolved.retained.id, first.id);
    lock.rollback().await.unwrap();
    let current = settings.get("default", "default").await.unwrap();
    let restore = serde_json::from_value(
        json!({"expected_revision":current.revision,"execution_limits":initial.execution_limits}),
    )
    .unwrap();
    settings
        .upsert("default", "default", &restore)
        .await
        .unwrap();
    assert_eq!(
        policy.snapshot().unwrap().timeout,
        Duration::from_millis(initial.execution_limits.resource_store_timeout_millis)
    );
    persist_workflow_review(&proxy_pool, unresolved.retained, policy.as_ref())
        .await
        .unwrap();
    let count: i64 = direct
        .query_one(
            "SELECT count(*) FROM reborn_workflow_review_evidence WHERE evidence_id=ANY($1)",
            &[&vec![first.id, other.id]],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 2, "retry/readback cannot invent another original");
    drop(direct);
    runtime.shutdown().await.unwrap();
    proxy_pool.close();
    transport.shutdown().await.unwrap();
}
