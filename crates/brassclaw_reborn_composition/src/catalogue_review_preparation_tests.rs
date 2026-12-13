//! Actual queue authoring, closed qualification and immutable preparation.
//! Preparation deliberately creates neither Source Work nor a candidate verdict.
#![cfg(test)]

use super::*;
use brassclaw_engine::memory::retrieval_source::ComponentScope;
use brassclaw_product_workflow::{
    MontyMemoryMode, MontyVmSettingsStore, ReviewPhaseQualificationStatus,
};
use brassclaw_skills::{
    component_revision::ComponentRevisionDraft,
    review_submission_store::{PreparedReviewContext, ReviewSubmissionDraft},
};
use brassclaw_turns::run_profile::PrivateWorkReconciliationPort;
use secrecy::ExposeSecret;
use serde_json::{Value, json};
use tokio_postgres::IsolationLevel;

pub(crate) fn scope(
    owner: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
) -> ComponentScope {
    let context = owner.source_work_context().unwrap();
    ComponentScope {
        tenant_id: context.tenant_id.to_string(),
        user_id: context.actor.as_ref().unwrap().user_id.to_string(),
        agent_id: context.agent_id.as_ref().unwrap().to_string(),
        project_id: "catalogue-preparation".into(),
    }
}

pub(crate) fn review_draft(
    preparation: brassclaw_host_api::task_preparation::RetainedPreparation,
) -> ReviewSubmissionDraft {
    review_draft_with_outcome(preparation, true)
}
pub(crate) fn review_draft_with_outcome(
    preparation: brassclaw_host_api::task_preparation::RetainedPreparation,
    valid: bool,
) -> ReviewSubmissionDraft {
    let groups = if valid {
        json!([])
    } else {
        json!([{"group_name":"duplicate"},{"group_name":"duplicate"}])
    };
    let document = json!({"name":format!("q1-original-{}",Uuid::new_v4()),
        "description":"Original catalogue metadata","version":"1.0",
        "overview_doc":"host.forbidden() is literal documentation",
        "task_groups":groups,"child_component_ids":[],"intent_index":{"audit":"original"},
        "prior_knowledge_content":null,"override_prompt_creation":false,
        "consumer_tags":["02:orchestrator"],"intent_examples":null,"dependency_registry":null,
        "similarity_parent_id":null,"replaces_id":null,"parent_version":null,"source":"authored"});
    let candidate = ComponentRevisionDraft::from_json(
        &json!({"format":"component-revision/1",
        "uuid":Uuid::new_v4(),"class_code":23,"document":document,
        "dependencies":[],"association":null})
        .to_string(),
    )
    .unwrap();
    ReviewSubmissionDraft::new_prepared(
        Uuid::new_v4(),
        "catalogue-preparation-author",
        candidate,
        None,
        vec![],
        PreparedReviewContext {
            expected_previous_version: 0,
            partner: None,
            preparation,
        },
    )
    .unwrap()
}

pub(crate) async fn counts(tx: &Transaction<'_>, id: Uuid) -> (i64, i64, i64, i64) {
    let r = tx.query_one("SELECT
        (SELECT count(*) FROM reborn_component_validator_selections WHERE submission_id=$1 AND phase='q1'),
        (SELECT count(*) FROM reborn_component_review_phase_qualifications WHERE submission_id=$1),
        (SELECT count(*) FROM brassclaw_turns WHERE validator_submission_id=$1),
        (SELECT count(*) FROM reborn_validator_q1_runs WHERE submission_id=$1)", &[&id]).await.unwrap();
    (r.get(0), r.get(1), r.get(2), r.get(3))
}

async fn binding_bytes(tx: &Transaction<'_>, id: Uuid) -> String {
    tx.query_one(
        "SELECT binding_bytes FROM reborn_component_review_phase_qualifications
        WHERE submission_id=$1 AND phase='q1'",
        &[&id],
    )
    .await
    .unwrap()
    .get(0)
}

async fn assert_sql_refusals(tx: &Transaction<'_>, id: Uuid) {
    let bytes = binding_bytes(tx, id).await;
    let valid: Value = serde_json::from_str(&bytes).unwrap();
    let mut cases = Vec::new();
    for (field, value) in [
        ("selection_checksum", json!("00".repeat(32))),
        ("preparation_checksum", json!("00".repeat(32))),
        ("subject_checksum", json!("00".repeat(32))),
        ("queue_bindings", json!([])),
        ("extra", json!(true)),
    ] {
        let mut changed = valid.clone();
        changed[field] = value;
        cases.push(changed.to_string());
    }
    // A real existing evidence ID is still the wrong original origin/profile.
    let wrong = tx
        .query_one(
            "SELECT evidence_id,checksum FROM reborn_component_review_evidence
        WHERE evidence_id<>$1 ORDER BY evidence_id LIMIT 1",
            &[&Uuid::parse_str(valid["profile"]["id"].as_str().unwrap()).unwrap()],
        )
        .await
        .unwrap();
    let mut changed = valid.clone();
    changed["profile"] = json!({"id":wrong.get::<_,Uuid>(0),"checksum":wrong.get::<_,String>(1)});
    cases.push(changed.to_string());
    let mut changed = valid.clone();
    let mut profile: Value =
        serde_json::from_str(changed["profile_bytes"].as_str().unwrap()).unwrap();
    profile["contract_bytes"] = json!("{}");
    changed["profile_bytes"] = json!(profile.to_string());
    cases.push(changed.to_string());
    // SQL's recursive unique-key guard must reject duplicate outer members too.
    cases.push(format!("{{\"phase\":\"q1\",{}", &bytes[1..]));
    for changed in cases {
        tx.batch_execute("SAVEPOINT invalid_binding").await.unwrap();
        let value: Value = serde_json::from_str(&changed).unwrap();
        let profile = Uuid::parse_str(value["profile"]["id"].as_str().unwrap()).unwrap();
        let error = tx
            .execute(
                "INSERT INTO reborn_component_review_phase_qualifications
            (submission_id,phase,binding_bytes,checksum,profile_id) VALUES($1,'q1',$2,$3,$4)",
                &[&id, &changed, &checksum(&changed), &profile],
            )
            .await
            .unwrap_err();
        assert_eq!(
            error.code(),
            Some(&tokio_postgres::error::SqlState::CHECK_VIOLATION),
            "{error:?}"
        );
        tx.batch_execute("ROLLBACK TO SAVEPOINT invalid_binding")
            .await
            .unwrap();
    }
    for sql in [
        "UPDATE reborn_component_review_phase_qualifications SET binding_bytes=binding_bytes WHERE submission_id=$1",
        "DELETE FROM reborn_component_review_phase_qualifications WHERE submission_id=$1",
    ] {
        tx.batch_execute("SAVEPOINT immutable_binding")
            .await
            .unwrap();
        let error = tx.execute(sql, &[&id]).await.unwrap_err();
        assert_eq!(
            error.code(),
            Some(&tokio_postgres::error::SqlState::CHECK_VIOLATION),
            "{error:?}"
        );
        tx.batch_execute("ROLLBACK TO SAVEPOINT immutable_binding")
            .await
            .unwrap();
    }
    assert_eq!(binding_bytes(tx, id).await, bytes);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_catalogue_preparation_reconciles_exact_original_without_source_or_verdict() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    rig.configure_runtime_memory(MontyMemoryMode::Manual).await;
    let home = tempfile::tempdir().unwrap();
    let runtime = crate::build_reborn_runtime(crate::RebornRuntimeInput::from_services(
        rig.build_input("catalogue-positive-preparation", home.path())
            .with_runtime_policy(crate::local_dev_runtime_policy().unwrap()),
    ))
    .await
    .unwrap();
    crate::runtime::test_pg::stop_worker_for_state_fixture(&runtime).await;
    let owner = &runtime.installed_catalogue;
    let capture = owner.capture_task_preparation().await.unwrap();
    let draft = review_draft(capture.original().clone());
    let id = draft.submission_id();
    let original = crate::queued_review_submission::create(
        &rig.pool,
        scope(owner),
        &draft,
        &crate::pg_review_submission_io::SubmissionIo::compatibility().unwrap(),
        None,
    )
    .await
    .unwrap();
    // A prior, unqualified structural queue projection is not a phase verdict.
    // Exercise its actual CAS writer without fabricating Work, native evidence
    // or a qualified result; pending original metadata must remain preparable.
    let component_scope = scope(owner);
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .start()
        .await
        .unwrap();
    let candidate =
        crate::validation_queue::ValidationQueueStore::capture_candidate_in_transaction(
            &tx,
            &component_scope,
            draft.candidate().uuid,
        )
        .await
        .unwrap();
    crate::validation_queue::ValidationQueueStore::record_structural_failure_in_transaction(
        &tx,
        &component_scope,
        &candidate,
        &["retained unqualified structural diagnostic".into()],
    )
    .await
    .unwrap();
    let prior = tx
        .query_one(
            "SELECT q1_component_bytes,q1_queue_bytes FROM reborn_validation_queue
        WHERE component_id=$1",
            &[&draft.candidate().uuid],
        )
        .await
        .unwrap();
    let prior = (prior.get::<_, String>(0), prior.get::<_, String>(1));
    tx.commit().await.unwrap();
    drop(client);
    let reconciler = crate::review_work_reconciliation::ReviewWorkReconciler::new(
        rig.pool.clone(),
        owner.clone(),
        owner.source_work_context().unwrap(),
    );
    use brassclaw_pg::test_support::{AckBoundary, AckCutRule, AckCutTransport};
    let wire = AckCutTransport::start(
        rig.url.expose_secret(),
        vec![AckCutRule::after_bind(
            1,
            vec![
                id.as_bytes().to_vec(),
                b"catalogue-q1-preparation-binding/1".to_vec(),
            ],
            vec![],
            AckBoundary::Commit,
        )],
    )
    .await
    .unwrap();
    wire.arm(1).unwrap();
    owner
        .prepare_catalogue_q1_using_write_pool(id, &wire.pool)
        .await
        .unwrap();
    assert_eq!(
        wire.cut_count(),
        1,
        "actual committed binding loses its wire acknowledgement"
    );
    wire.shutdown().await.unwrap();
    reconciler.reconcile_originals().await.unwrap();
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .start()
        .await
        .unwrap();
    assert_eq!(counts(&tx, id).await, (1, 1, 1, 0));
    let bytes = binding_bytes(&tx, id).await;
    let saved =
        selection::read_phase_in_transaction(&tx, id, ReviewSelectionPhase::Q1, REVISION_LIMITS)
            .await
            .unwrap()
            .unwrap();
    let phase_bytes = saved.bytes().to_owned();
    assert!(matches!(
        read(&tx, id, owner).await.unwrap(),
        ReadBinding::Checked(_)
    ));
    let inspection = crate::review_phase_inspection::inspect(&tx, id, Some(owner))
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        inspection.qualification_binding.unwrap().status,
        ReviewPhaseQualificationStatus::CheckedPreparation
    ));
    assert_eq!(
        counts(&tx, id).await,
        (1, 1, 1, 0),
        "inspection writes nothing"
    );
    let row=tx.query_one("SELECT s.subject_bytes,q.state,q.q1_component_bytes,c.validation_status,q.q1_queue_bytes
        FROM reborn_component_review_submissions s JOIN reborn_component_review_queue_bindings b USING(submission_id)
        JOIN reborn_validation_queue q ON q.id=b.queue_id JOIN reborn_extension_catalogues c ON c.id=b.component_id
        WHERE s.submission_id=$1",&[&id]).await.unwrap();
    assert_eq!(row.get::<_, String>(0), original.subject_bytes);
    assert_eq!(row.get::<_, i16>(1), 1);
    assert_eq!(row.get::<_, String>(2), prior.0);
    assert_eq!(row.get::<_, String>(4), prior.1);
    assert_eq!(row.get::<_, &str>(3), "pending");
    assert_sql_refusals(&tx, id).await;
    tx.commit().await.unwrap();
    drop(client);
    let settings = crate::pg_monty_vm_settings::PgMontyVmSettingsStore::new(
        rig.pool.clone(),
        "default",
        "default",
    );
    let before = settings.get("default", "default").await.unwrap();
    let mut smaller = before.execution_limits;
    smaller.max_value_bytes /= 2;
    smaller.validate().unwrap();
    let changed_settings = settings
        .upsert(
            "default",
            "default",
            &serde_json::from_value(
                json!({"expected_revision":before.revision,"execution_limits":smaller}),
            )
            .unwrap(),
        )
        .await
        .unwrap();
    assert!(changed_settings.revision > capture.original().revision());
    let (a, b) = tokio::join!(
        owner.prepare_catalogue_q1(id),
        owner.prepare_catalogue_q1(id)
    );
    a.unwrap();
    b.unwrap();
    reconciler.reconcile_originals().await.unwrap();
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    assert_eq!(binding_bytes(&tx, id).await, bytes);
    assert_eq!(
        selection::read_phase_in_transaction(&tx, id, ReviewSelectionPhase::Q1, REVISION_LIMITS)
            .await
            .unwrap()
            .unwrap()
            .bytes(),
        phase_bytes
    );
    assert_eq!(counts(&tx, id).await, (1, 1, 1, 0));
    tx.commit().await.unwrap();
    drop(client);
    settings
        .upsert(
            "default",
            "default",
            &serde_json::from_value(json!({
        "expected_revision":changed_settings.revision,"execution_limits":before.execution_limits}))
            .unwrap(),
        )
        .await
        .unwrap();
    let standalone = review_draft(
        owner
            .capture_task_preparation()
            .await
            .unwrap()
            .original()
            .clone(),
    );
    PgReviewSubmissionStore::new(rig.pool.clone())
        .submit(&standalone)
        .await
        .unwrap();
    owner
        .prepare_catalogue_q1(standalone.submission_id())
        .await
        .unwrap();
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    assert_eq!(
        counts(&tx, standalone.submission_id()).await,
        (0, 0, 0, 0),
        "standalone original is not vacuously queued Q1"
    );
    tx.commit().await.unwrap();
    drop(client);
    let raced = review_draft(
        owner
            .capture_task_preparation()
            .await
            .unwrap()
            .original()
            .clone(),
    );
    crate::queued_review_submission::create(
        &rig.pool,
        scope(owner),
        &raced,
        &crate::pg_review_submission_io::SubmissionIo::compatibility().unwrap(),
        None,
    )
    .await
    .unwrap();
    let (a, b) = tokio::join!(
        owner.prepare_catalogue_q1(raced.submission_id()),
        reconciler.reconcile_originals()
    );
    a.unwrap();
    b.unwrap();
    owner
        .prepare_catalogue_phase_work(raced.submission_id())
        .await
        .unwrap()
        .unwrap();
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    assert_eq!(counts(&tx, raced.submission_id()).await, (1, 1, 1, 0));
    assert!(matches!(
        read(&tx, raced.submission_id(), owner).await.unwrap(),
        ReadBinding::Checked(_)
    ));
    tx.commit().await.unwrap();
    drop(client);
    // Cancel the real producer while its original writer waits on the actual
    // advisory lock. No test-only success or copied write path participates.
    let interrupted = review_draft(
        owner
            .capture_task_preparation()
            .await
            .unwrap()
            .original()
            .clone(),
    );
    let interrupted_id = interrupted.submission_id();
    crate::queued_review_submission::create(
        &rig.pool,
        scope(owner),
        &interrupted,
        &crate::pg_review_submission_io::SubmissionIo::compatibility().unwrap(),
        None,
    )
    .await
    .unwrap();
    let mut blocker = rig.pool.get().await.unwrap();
    let blocker_pid: i32 = blocker
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    let held = blocker.transaction().await.unwrap();
    held.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended($1,0))",
        &[&format!("brassclaw-validator-original:{interrupted_id}")],
    )
    .await
    .unwrap();
    let producer = {
        let owner = owner.clone();
        tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
            owner.prepare_catalogue_q1(interrupted_id).await
        }))
    };
    tokio::time::timeout(
        std::time::Duration::from_millis(capture.policy().resource_store_timeout_millis),
        async {
            loop {
                let waiting:bool=rig.pool.get().await.unwrap().query_one(
                "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE $1=ANY(pg_blocking_pids(pid)))",
                &[&blocker_pid]).await.unwrap().get(0);
                if waiting {
                    break;
                }
                tokio::task::yield_now().await;
            }
        },
    )
    .await
    .expect("actual preparation reaches its serialized write");
    producer.abort();
    assert!(producer.await.unwrap_err().is_cancelled());
    held.rollback().await.unwrap();
    drop(blocker);
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    assert_eq!(counts(&tx, interrupted_id).await, (0, 0, 0, 0));
    tx.commit().await.unwrap();
    drop(client);
    // A later ordinary wake completes the same original, without a new request
    // identity, artificial Source execution or candidate verdict.
    reconciler.reconcile_originals().await.unwrap();
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    assert_eq!(counts(&tx, interrupted_id).await, (1, 1, 0, 0));
    tx.commit().await.unwrap();
    drop(client);
    // A changed mutable row cannot acquire a fresh positive preparation.
    let changed = review_draft(capture.original().clone());
    crate::queued_review_submission::create(
        &rig.pool,
        scope(owner),
        &changed,
        &crate::pg_review_submission_io::SubmissionIo::compatibility().unwrap(),
        None,
    )
    .await
    .unwrap();
    rig.pool
        .get()
        .await
        .unwrap()
        .execute(
            "UPDATE reborn_extension_catalogues SET overview_doc='changed'
        WHERE id=$1",
            &[&changed.candidate().uuid],
        )
        .await
        .unwrap();
    owner
        .prepare_catalogue_q1(changed.submission_id())
        .await
        .unwrap();
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    assert_eq!(counts(&tx, changed.submission_id()).await, (0, 0, 0, 0));
    tx.commit().await.unwrap();
    drop(client);
    runtime.shutdown().await.unwrap();
}

/// Called only after the existing explicit native qualifier has genuinely
/// completed its function/workflow originals. Its live request is rolled back.
pub(crate) async fn assert_native_rollback_binding(
    owner: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
    profile: &crate::bootstrap_validator_approval::QualifiedCatalogueProfile,
) {
    let capture = owner.capture_task_preparation().await.unwrap();
    let inspected =
        brassclaw_engine::executor::retained_source::InspectedRetainedProgram::inspect_with_limits(
            brassclaw_engine::executor::retained_recipe::RetainedProgram::Tools(profile.program()),
            &owner.worker_image.path(),
            capture.limits(),
        )
        .await
        .unwrap();
    let draft = review_draft(capture.original().clone());
    let d = draft.candidate_document();
    let scope = scope(owner);
    let new = crate::pg_extension_catalogue_store::NewPgExtensionCatalogue {
        tenant_id: scope.tenant_id,
        user_id: scope.user_id,
        agent_id: scope.agent_id,
        project_id: scope.project_id,
        name: d["name"].as_str().unwrap().into(),
        description: d["description"].as_str().unwrap().into(),
        version: d["version"].as_str().unwrap().into(),
        overview_doc: d["overview_doc"].as_str().unwrap().into(),
        task_groups: d["task_groups"].clone(),
        child_component_ids: vec![],
        intent_index: Some(d["intent_index"].clone()),
        prior_knowledge_content: None,
        override_prompt_creation: false,
        consumer_tags: vec!["02:orchestrator".into()],
        intent_examples: Some(Value::Null),
        source: "authored".into(),
        dependency_registry: Some(Value::Null),
    };
    let mut client = crate::bootstrap_evidence::io::acquire(&owner.pool)
        .await
        .unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .start()
        .await
        .unwrap();
    crate::pg_extension_catalogue_store::PgExtensionCatalogueStore::new(owner.pool.clone())
        .create_and_submit_review_in_transaction(
            &tx,
            new,
            &draft,
            &crate::validation_queue::ValidationQueueStore::new(owner.pool.clone()),
        )
        .await
        .unwrap();
    tx.batch_execute("SET CONSTRAINTS ALL IMMEDIATE")
        .await
        .unwrap();
    let id = draft.submission_id();
    let subject = PgReviewSubmissionStore::read_validator_subject_in_transaction(
        &tx,
        id,
        brassclaw_skills::review_submission_store::preparation_value_limits(capture.original())
            .unwrap(),
    )
    .await
    .unwrap()
    .unwrap();
    let bytes = RetainedValidatorCoverage::phase_preparation_bytes(
        &subject,
        &inspected,
        capture.original(),
    )
    .unwrap();
    selection::retain_phase_in_transaction(
        &tx,
        ReviewSelectionPhase::Q1,
        &bytes,
        capture.original(),
    )
    .await
    .unwrap();
    let retained = retain_with_profile(&tx, id, owner, profile).await.unwrap();
    assert_eq!(retained.profile(), &profile.reference());
    assert_eq!(
        retain_with_profile(&tx, id, owner, profile)
            .await
            .unwrap()
            .bytes,
        retained.bytes
    );
    assert_eq!(counts(&tx, id).await, (1, 1, 0, 0));
    assert!(
        matches!(
            read(&tx, id, owner).await.unwrap(),
            ReadBinding::Unsupported { .. }
        ),
        "a different genuine native original is preserved, never replaced with the installed transfer"
    );
    assert_sql_refusals(&tx, id).await;
    tx.rollback().await.unwrap();
    client.recycle_after_commit();
    drop(client);
    let row = owner
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT
        (SELECT count(*) FROM reborn_component_review_submissions WHERE submission_id=$1),
        (SELECT count(*) FROM reborn_component_review_phase_qualifications WHERE submission_id=$1),
        (SELECT count(*) FROM reborn_extension_catalogues WHERE id=$2)",
            &[&id, &draft.candidate().uuid],
        )
        .await
        .unwrap();
    assert_eq!(
        (
            row.get::<_, i64>(0),
            row.get::<_, i64>(1),
            row.get::<_, i64>(2)
        ),
        (0, 0, 0)
    );
}
