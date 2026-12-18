//! Actual tracked upgrade and predecessor predicate parity; no approval evidence.
use super::*;
use brassclaw_host_api::{
    MontyExecutionLimits,
    task_preparation::{PreparationOrigin, RetainedPreparation},
};
use brassclaw_skills::review_submission_store::PgReviewSubmissionStore;
use sha2::{Digest, Sha256};

#[tokio::test]
async fn native_review_subject_single_parse_preserves_predecessor_checks_and_originals() {
    let rig = crate::runtime::test_pg::native_pg::NativePostgres::start_schema(Some(230)).await;
    let id = Uuid::new_v4();
    let component = Uuid::new_v4();
    let candidate = ComponentRevisionDraft::from_json(
        &json!({"format":"component-revision/1","uuid":component,"class_code":23,
            "document":{"payload":"original quoted \\\" bytes"},"dependencies":[],"association":null})
            .to_string(),
    )
    .unwrap();
    let store = PgReviewSubmissionStore::new(rig.pool.clone());
    let before = store
        .submit(&ReviewSubmissionDraft::new(id, "parse-upgrade", candidate, None, vec![]).unwrap())
        .await
        .unwrap();
    let client = rig.pool.get().await.unwrap();
    let rows = client.query("SELECT pg_get_expr(conbin,conrelid) FROM pg_constraint WHERE conrelid='reborn_component_review_submissions'::regclass AND contype='c' AND pg_get_constraintdef(oid) LIKE '%subject_bytes%jsonb%' ORDER BY conname", &[]).await.unwrap();
    assert_eq!(rows.len(), 9);
    let old_expression = rows
        .iter()
        .map(|row| format!("({})", row.get::<_, String>(0)))
        .collect::<Vec<_>>()
        .join(" AND ");
    let retained_sql =
        "SELECT to_jsonb(s) FROM reborn_component_review_submissions s WHERE submission_id=$1";
    let history_sql = "SELECT jsonb_agg(to_jsonb(h) ORDER BY version) FROM refinery_schema_history h WHERE version<=230";
    let guard_sql = "SELECT jsonb_agg(jsonb_build_array(oid::bigint,pg_get_constraintdef(oid),convalidated) ORDER BY oid) FROM pg_constraint WHERE conrelid='reborn_component_review_submissions'::regclass AND NOT (contype='c' AND pg_get_constraintdef(oid) LIKE '%subject_bytes%jsonb%') AND conname<>'review_subject_fields'";
    let trigger_sql = "SELECT jsonb_agg(to_jsonb(t) ORDER BY oid) FROM pg_trigger t WHERE tgrelid='reborn_component_review_submissions'::regclass";
    let original_row: Value = client.query_one(retained_sql, &[&id]).await.unwrap().get(0);
    let history: Value = client.query_one(history_sql, &[]).await.unwrap().get(0);
    let guards: Value = client.query_one(guard_sql, &[]).await.unwrap().get(0);
    let triggers: Value = client.query_one(trigger_sql, &[]).await.unwrap().get(0);
    drop(client);
    brassclaw_pg::migrations::run_migrations(&rig.pool)
        .await
        .unwrap();
    brassclaw_pg::migrations::run_migrations(&rig.pool)
        .await
        .unwrap();
    let after = store.read(id).await.unwrap().unwrap();
    assert_eq!(before.subject_bytes, after.subject_bytes);
    assert_eq!(before.checksum, after.checksum);
    let client = rig.pool.get().await.unwrap();
    for (sql, expected) in [
        (history_sql, history),
        (guard_sql, guards),
        (trigger_sql, triggers),
    ] {
        assert_eq!(
            client.query_one(sql, &[]).await.unwrap().get::<_, Value>(0),
            expected
        );
    }
    assert_eq!(
        client
            .query_one(retained_sql, &[&id])
            .await
            .unwrap()
            .get::<_, Value>(0),
        original_row
    );
    let old_query = format!(
        "SELECT ({old_expression}) IS TRUE FROM (SELECT $1::text AS subject_bytes,$2::uuid AS submission_id,$3::text AS actor,$4::uuid AS component_id,$5::bigint AS candidate_version,$6::bigint AS base_version) original"
    );
    let new_query = "SELECT brassclaw_review_subject_fields($1,$2,$3,$4,$5,$6)";
    let preparation = RetainedPreparation::encode(
        1,
        PreparationOrigin::AcknowledgedStartup,
        MontyExecutionLimits::default(),
    )
    .unwrap();
    let original: Value = serde_json::from_str(&before.subject_bytes).unwrap();
    let mut cases = Vec::new();
    for format in 1..=4 {
        let mut valid = original.clone();
        valid["format"] = json!(format!("component-review-submission/{format}"));
        if format >= 2 {
            valid["expected_previous_version"] = json!(0);
        }
        if format == 3 {
            valid["function_partner"] = json!({});
        }
        if format == 4 {
            valid["preparation_bytes"] = json!(preparation.bytes());
            valid["preparation_checksum"] = json!(preparation.checksum());
        }
        cases.push((valid.clone(), true));
        for (field, invalid) in [
            ("submission_id", json!(Uuid::new_v4())),
            ("actor", json!("foreign")),
            ("candidate", json!({"uuid":Uuid::new_v4(),"version":1})),
            ("candidate_bytes", Value::Null),
            ("dependencies", json!({})),
            ("base", json!({"uuid":component,"version":1})),
        ] {
            let mut changed = valid.clone();
            changed[field] = invalid;
            cases.push((changed, false));
            let mut missing = valid.clone();
            missing.as_object_mut().unwrap().remove(field);
            cases.push((missing, false));
        }
        if format >= 2 {
            for value in [
                json!(-1),
                json!(0.5),
                json!("0"),
                Value::Null,
                json!(9223372036854775807_u64),
            ] {
                let mut changed = valid.clone();
                changed["expected_previous_version"] = value;
                cases.push((changed, false));
            }
        }
        if format == 4 {
            let mut changed = valid.clone();
            changed["preparation_checksum"] = json!("0".repeat(64));
            cases.push((changed, false));
        }
    }
    for (index, (case, expected)) in cases.into_iter().enumerate() {
        let bytes = case.to_string();
        let version = 1_i64;
        let base: Option<i64> = None;
        let parameters: &[&(dyn tokio_postgres::types::ToSql + Sync)] =
            &[&bytes, &id, &"parse-upgrade", &component, &version, &base];
        let mut outcomes = Vec::new();
        for sql in [old_query.as_str(), new_query] {
            match client.query_one(sql, parameters).await {
                Ok(row) => outcomes.push(row.get::<_, bool>(0)),
                Err(error) if error.code().is_some() => outcomes.push(false),
                Err(_) => panic!("predicate comparison transport failed at case {index}"),
            }
        }
        assert_eq!(
            outcomes,
            vec![expected, expected],
            "predecessor equivalence at case {index}"
        );
    }
    // The replacement is an actual INSERT constraint, not just a callable helper.
    let mut invalid = original;
    let new_id = Uuid::new_v4();
    invalid["submission_id"] = json!(new_id);
    invalid["actor"] = json!("foreign");
    let bytes = invalid.to_string();
    let checksum = hex::encode(Sha256::digest(bytes.as_bytes()));
    let error = client.execute("INSERT INTO reborn_component_review_submissions(submission_id,actor,component_id,candidate_version,base_version,subject_bytes,checksum) VALUES($1,$2,$3,1,NULL,$4,$5)", &[&new_id,&"parse-upgrade",&component,&bytes,&checksum]).await.unwrap_err();
    assert_eq!(
        error.as_db_error().and_then(|e| e.constraint()),
        Some("review_subject_fields")
    );
    assert!(!client.query_one("SELECT EXISTS(SELECT 1 FROM reborn_component_review_submissions WHERE submission_id=$1)", &[&new_id]).await.unwrap().get::<_, bool>(0));
}
