//! Native passive-phase regression, attached to real single/joint Source
//! workflows. Reusing their graph as preparation does not qualify full Q1.
use super::*;
use brassclaw_engine::{
    executor::{retained_recipe::RetainedProgram, retained_source::InspectedRetainedProgram},
    memory::retained_validator::RetainedValidatorCoverage,
};
use brassclaw_skills::review_submission_store::{
    SubmissionStoreError, selection::ReviewSelectionPhase,
};
use sha2::Digest;
use std::sync::Arc;

pub(super) async fn assert_separate_passive_phase(runtime: &RebornRuntime, id: Uuid) {
    let pool = &runtime.installed_catalogue.pool;
    let captured = runtime
        .installed_catalogue
        .capture_task_preparation()
        .await
        .unwrap();
    let mut client =
        crate::pg_transaction_client::TransactionClient::from_client(pool.get().await.unwrap());
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    let original = selection::read_preparation_in_transaction(&tx, id, REVISION_LIMITS)
        .await
        .unwrap()
        .unwrap();
    let subject =
        PgReviewSubmissionStore::read_validator_subject_in_transaction(&tx, id, REVISION_LIMITS)
            .await
            .unwrap()
            .unwrap();
    let confirmation: String = tx.query_one("SELECT confirmation_bytes FROM reborn_component_review_work_confirmations WHERE submission_id=$1", &[&id])
        .await.unwrap().get(0);
    tx.commit().await.unwrap();
    client.recycle_after_commit();
    drop(client);

    let program = RetainedValidatorCoverage::restore_preparation(&original).unwrap();
    let inspected = InspectedRetainedProgram::inspect_with_limits(
        RetainedProgram::Tools(Arc::new(program)),
        &runtime.installed_catalogue.worker_image.path(),
        captured.limits(),
    )
    .await
    .unwrap();
    let bytes = RetainedValidatorCoverage::phase_preparation_bytes(
        &subject,
        &inspected,
        captured.original(),
    )
    .unwrap();
    let mut wire: Value = serde_json::from_str(&bytes).unwrap();
    assert_eq!(wire["scope"], "phase-preparation-only");
    assert_eq!(wire["phase"], "q1");
    assert!(wire.get("qualification").is_none());

    let mut client =
        crate::pg_transaction_client::TransactionClient::from_client(pool.get().await.unwrap());
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
        .start()
        .await
        .unwrap();
    assert!(
        selection::read_phase_in_transaction(&tx, id, ReviewSelectionPhase::Q1, REVISION_LIMITS)
            .await
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        selection::retain_in_transaction(&tx, &bytes, original.parsing_limits()).await,
        Err(SubmissionStoreError::Invalid)
    ));
    assert!(matches!(
        selection::retain_phase_in_transaction(
            &tx,
            ReviewSelectionPhase::Original,
            &bytes,
            captured.original()
        )
        .await,
        Err(SubmissionStoreError::Invalid)
    ));

    // Different identity, malformed contract and digest changes are rejected
    // before persistence. No invalid phase can replace the original slot.
    for field in [
        "format",
        "scope",
        "phase",
        "submission_id",
        "subject_checksum",
        "preparation_checksum",
        "validator_selection_checksum",
    ] {
        let mut changed = wire.clone();
        changed[field] = json!("invalid");
        assert!(
            matches!(
                selection::retain_phase_in_transaction(
                    &tx,
                    ReviewSelectionPhase::Q1,
                    &changed.to_string(),
                    captured.original()
                )
                .await,
                Err(SubmissionStoreError::Invalid)
            ),
            "{field}"
        );
    }
    for field in ["qualification", "unknown", "q1_qualified"] {
        let mut changed = wire.clone();
        changed[field] = json!(true);
        assert!(
            matches!(
                selection::retain_phase_in_transaction(
                    &tx,
                    ReviewSelectionPhase::Q1,
                    &changed.to_string(),
                    captured.original()
                )
                .await,
                Err(SubmissionStoreError::Invalid)
            ),
            "{field}"
        );
    }
    let mut other_candidate = wire.clone();
    other_candidate["candidate"]["uuid"] = json!(Uuid::new_v4());
    assert!(matches!(
        selection::retain_phase_in_transaction(
            &tx,
            ReviewSelectionPhase::Q1,
            &other_candidate.to_string(),
            captured.original()
        )
        .await,
        Err(SubmissionStoreError::Invalid)
    ));
    let mut other_graph = wire.clone();
    let mut graph: Value =
        serde_json::from_str(wire["validator_selection_bytes"].as_str().unwrap()).unwrap();
    graph["recipe"]["checksum"] = json!("0".repeat(64));
    let graph = graph.to_string();
    other_graph["validator_selection_checksum"] =
        json!(hex::encode(sha2::Sha256::digest(graph.as_bytes())));
    other_graph["validator_selection_bytes"] = json!(graph);
    assert!(
        selection::retain_phase_in_transaction(
            &tx,
            ReviewSelectionPhase::Q1,
            &other_graph.to_string(),
            captured.original()
        )
        .await
        .is_err()
    );
    for field in [
        "preparation_bytes",
        "candidate",
        "validator_selection_bytes",
    ] {
        let mut changed = wire.clone();
        changed.as_object_mut().unwrap().remove(field);
        assert!(
            selection::retain_phase_in_transaction(
                &tx,
                ReviewSelectionPhase::Q1,
                &changed.to_string(),
                captured.original()
            )
            .await
            .is_err()
        );
        wire[field] = Value::Null;
        assert!(
            selection::retain_phase_in_transaction(
                &tx,
                ReviewSelectionPhase::Q1,
                &wire.to_string(),
                captured.original()
            )
            .await
            .is_err()
        );
        wire = serde_json::from_str(&bytes).unwrap();
    }
    let duplicate = format!("{{\"phase\":\"q1\",{}", &bytes[1..]);
    assert!(matches!(
        selection::retain_phase_in_transaction(
            &tx,
            ReviewSelectionPhase::Q1,
            &duplicate,
            captured.original()
        )
        .await,
        Err(SubmissionStoreError::Invalid)
    ));
    for _ in 0..2 {
        selection::retain_phase_in_transaction(
            &tx,
            ReviewSelectionPhase::Q1,
            &bytes,
            captured.original(),
        )
        .await
        .unwrap();
    }
    assert!(matches!(
        selection::retain_phase_in_transaction(
            &tx,
            ReviewSelectionPhase::Q1,
            &(bytes.clone() + "\n"),
            captured.original()
        )
        .await,
        Err(SubmissionStoreError::Conflict)
    ));
    let saved =
        selection::read_phase_in_transaction(&tx, id, ReviewSelectionPhase::Q1, REVISION_LIMITS)
            .await
            .unwrap()
            .unwrap();
    assert_eq!(saved.phase(), ReviewSelectionPhase::Q1);
    assert_eq!(saved.bytes(), bytes);
    assert_eq!(saved.validator_bytes(), original.validator_bytes());
    assert_eq!(saved.phase_preparation().unwrap().bytes(), captured.bytes());
    assert!(saved.source_qualification().is_none());
    let inspected_phase =
        crate::review_phase_inspection::inspect(&tx, id, Some(&runtime.installed_catalogue))
            .await
            .unwrap()
            .unwrap();
    assert!(
        inspected_phase.checker_prerequisite.is_none(),
        "Catalogue qualification must not qualify a Pure or function Source graph"
    );
    assert!(
        runtime
            .installed_catalogue
            .require_source_selection(&tx, &saved)
            .await
            .is_err()
    );
    let still_original = selection::read_phase_in_transaction(
        &tx,
        id,
        ReviewSelectionPhase::Original,
        REVISION_LIMITS,
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(still_original.bytes(), original.bytes());
    assert_eq!(still_original.phase(), ReviewSelectionPhase::Original);
    assert!(still_original.phase_preparation().is_none());
    let count: i64 = tx
        .query_one(
            "SELECT count(*) FROM reborn_component_validator_selections WHERE submission_id=$1",
            &[&id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 2);
    tx.commit().await.unwrap();
    client.recycle_after_commit();
    drop(client);

    // Change the actual acknowledged settings after retention. Restoration of
    // this phase must keep its own captured policy, independently of both the
    // original submission and a later effective settings revision.
    let settings = runtime.monty_settings_owner.store();
    let before = settings.get("default", "default").await.unwrap();
    let mut limits = before.execution_limits;
    limits.response_timeout_millis = limits.response_timeout_millis.checked_add(1).unwrap();
    let update = serde_json::from_value(
        json!({"expected_revision":before.revision,"execution_limits":limits}),
    )
    .unwrap();
    settings
        .upsert("default", "default", &update)
        .await
        .unwrap();
    let current = runtime
        .installed_catalogue
        .capture_task_preparation()
        .await
        .unwrap();
    assert_ne!(current.checksum(), captured.checksum());
    let mut client =
        crate::pg_transaction_client::TransactionClient::from_client(pool.get().await.unwrap());
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    let restored =
        selection::read_phase_in_transaction(&tx, id, ReviewSelectionPhase::Q1, REVISION_LIMITS)
            .await
            .unwrap()
            .unwrap();
    assert_eq!(
        restored.phase_preparation().unwrap().checksum(),
        captured.checksum()
    );
    assert_eq!(restored.bytes(), bytes);
    let historical_fk: bool = tx.query_one("SELECT EXISTS (SELECT 1 FROM pg_constraint WHERE conrelid='reborn_original_pure_cases'::regclass AND confrelid='reborn_component_validator_selections'::regclass AND contype='f')", &[]).await.unwrap().get(0);
    assert!(
        historical_fk,
        "V211 exact case foreign key must survive V218"
    );
    tx.commit().await.unwrap();
    client.recycle_after_commit();
    drop(client);

    // Public Source admission still resolves its exact original. Preparing Q1
    // never creates another private Work or rewrites delivered Source evidence.
    runtime
        .installed_catalogue
        .read_source_submission(id)
        .await
        .unwrap();
    let client = pool.get().await.unwrap();
    assert_eq!(client.query_one("SELECT confirmation_bytes FROM reborn_component_review_work_confirmations WHERE submission_id=$1", &[&id])
        .await.unwrap().get::<_, String>(0), confirmation);
    assert_eq!(
        client
            .query_one(
                "SELECT count(*) FROM brassclaw_turns WHERE validator_submission_id=$1",
                &[&id]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
}
