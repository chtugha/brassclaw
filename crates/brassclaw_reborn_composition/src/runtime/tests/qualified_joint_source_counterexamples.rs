//! Passive preparation is not authority: real retained joint originals may not
//! borrow a changed checker proof or masquerade as a historical single subject.
use super::*;
use brassclaw_skills::{
    association_contract::ComponentRevisionRef,
    review_submission_store::{FunctionReviewPartnerDraft, SubmissionStoreError},
};

pub(super) async fn assert_rejected(
    runtime: &RebornRuntime,
    frame: &TestObservationFrame,
    original_wire: &Value,
    candidate: &ComponentRevisionDraft,
    dependencies: &[ComponentRevisionRef],
    partner: ComponentRevisionRef,
    mut base: ComponentRevisionRef,
) {
    for field in [
        "workflow_proof",
        "prerequisite_proofs",
        "worker_checksum",
        "package_checksum",
        "required_checks_checksum",
    ] {
        let id = Uuid::new_v4();
        watchdog(runtime, frame, id, "joint proof rejection", async {
        let original = PgReviewSubmissionStore::new(runtime.installed_catalogue.pool.clone())
            .submit(
                &ReviewSubmissionDraft::new_function(
                    id,
                    "joint-proof-counterexample",
                    candidate.clone(),
                    Some(base),
                    dependencies.to_vec(),
                    base.version,
                    FunctionReviewPartnerDraft::Context { reference: partner },
                )
                .unwrap(),
            )
            .await
            .unwrap();
        base = original.candidate;
        let mut wire = original_wire.clone();
        wire["submission_id"] = json!(id);
        wire["subject_checksum"] = json!(original.checksum);
        wire["candidate"] = json!({"uuid":base.uuid,"class_code":base.class_code,"version":base.version,"checksum":hex::encode(base.checksum)});
        match field {
            "workflow_proof" => wire["qualification"][field]["checksum"] = json!("0".repeat(64)),
            "prerequisite_proofs" => {
                wire["qualification"][field][0]["checksum"] = json!("0".repeat(64))
            }
            _ => wire["qualification"][field] = json!("0".repeat(64)),
        }
        let mut client = brassclaw_pg::transaction_client::TransactionClient::from_client(
            runtime.installed_catalogue.pool.get().await.unwrap(),
        );
        let tx = client
            .build_transaction()
            .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
            .start()
            .await
            .unwrap();
        // The passive reader deliberately validates structure, not native proof
        // provenance. The opaque runtime owner must reject before any Ready seal.
        selection::retain_in_transaction(&tx, &wire.to_string(), REVISION_LIMITS)
            .await
            .unwrap();
        let retained = selection::read_preparation_in_transaction(&tx, id, REVISION_LIMITS)
            .await
            .unwrap()
            .unwrap();
        assert!(
            matches!(runtime.installed_catalogue.source_review.require_selection(&tx,&retained).await,
            Err(crate::RebornBuildError::InvalidConfig{reason}) if reason=="original qualified Source selection differs"),
            "borrowed {field} must fail the exact qualification binding, not an unrelated infrastructure check"
        );
        let work:i64 = tx.query_one("SELECT count(*) FROM brassclaw_turns WHERE work_id=$1 AND record_kind='private_work'",&[&id]).await.unwrap().get(0);
        assert_eq!(work, 0);
        tx.rollback().await.unwrap();
        }).await;
    }
    let id = Uuid::new_v4();
    watchdog(runtime, frame, id, "joint profile rejection", async {
    let original = PgReviewSubmissionStore::new(runtime.installed_catalogue.pool.clone())
        .submit(
            &ReviewSubmissionDraft::new_function(
                id,
                "joint-profile-counterexample",
                candidate.clone(),
                Some(base),
                dependencies.to_vec(),
                base.version,
                FunctionReviewPartnerDraft::Context { reference: partner },
            )
            .unwrap(),
        )
        .await
        .unwrap();
    let mut wire = original_wire.clone();
    wire["submission_id"] = json!(id);
    wire["subject_checksum"] = json!(original.checksum);
    let root = original.candidate;
    wire["candidate"] = json!({"uuid":root.uuid,"class_code":root.class_code,"version":root.version,"checksum":hex::encode(root.checksum)});
    let mut historical = wire.clone();
    historical["format"] = json!("component-validator-selection/1");
    historical["scope"] = json!("preparation-only");
    historical.as_object_mut().unwrap().remove("qualification");
    let mut pure = wire.clone();
    pure["format"] = json!("component-validator-selection/2");
    pure["scope"] = json!("qualified-pure-source-prerequisite");
    pure["qualification"]["profile"] = json!("pure_source_structure");
    let mut unknown = wire;
    unknown["qualification"]["validation_mode"] = json!("system_seed");
    for malformed in [historical, pure, unknown] {
        let mut client = brassclaw_pg::transaction_client::TransactionClient::from_client(
            runtime.installed_catalogue.pool.get().await.unwrap(),
        );
        let tx = client
            .build_transaction()
            .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
            .start()
            .await
            .unwrap();
        assert!(
            matches!(
                selection::retain_in_transaction(&tx, &malformed.to_string(), REVISION_LIMITS)
                    .await,
                Err(SubmissionStoreError::Invalid)
            ),
            "joint originals cannot be relabeled or self-assert shipped provenance"
        );
        tx.rollback().await.unwrap();
    }
    }).await;
}
