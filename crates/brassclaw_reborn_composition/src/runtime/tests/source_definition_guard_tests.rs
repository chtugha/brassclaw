//! Native guard parity and tracked upgrade using one real pending Source Work.
//! Temporary tables invoke the old/new guards; no test row grants approval.
use super::*;

fn digest(value: &Value) -> Value {
    json!(crate::private_work_definition::checksum(&value.to_string()))
}

async fn guard_result(
    client: &mut deadpool_postgres::Client,
    table: &'static str,
    id: Uuid,
    bytes: &str,
) -> Result<(), (String, String)> {
    let tx = client.transaction().await.unwrap();
    let sql = match table {
        "before" => {
            "INSERT INTO pr3_source_guard_before(work_id,definition_bytes,checksum) VALUES($1,$2,$3)"
        }
        "after" => {
            "INSERT INTO pr3_source_guard_after(work_id,definition_bytes,checksum) VALUES($1,$2,$3)"
        }
        _ => unreachable!(),
    };
    let checksum = crate::private_work_definition::checksum(bytes).to_vec();
    let result = tx.execute(sql, &[&id, &bytes, &checksum]).await;
    let outcome = result.map(|count| assert_eq!(count, 1)).map_err(|error| {
        let error = error.as_db_error().expect("actual native guard refusal");
        (error.code().code().to_owned(), error.message().to_owned())
    });
    tx.rollback().await.unwrap();
    outcome
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_source_domain_metadata_upgrade_preserves_originals_and_guard_refusals() {
    let rig = crate::runtime::test_pg::pg_rig_at_version(236).await;
    let revisions = PgComponentRevisionStore::new(rig.pool.clone());
    let old_draft = revision(Uuid::new_v4(), &[], "original before Source domain upgrade");
    let old_revision = revisions.retain_packaged_draft(&old_draft).await.unwrap();
    let client = rig.pool.get().await.unwrap();
    let history_sql = "SELECT jsonb_agg(to_jsonb(h) ORDER BY version) FROM refinery_schema_history h WHERE version<=236";
    let identity_sql = "SELECT p.oid::bigint,p.provolatile,p.proisstrict,p.prosecdef,l.lanname,
        (SELECT jsonb_agg(to_jsonb(t) ORDER BY t.oid) FROM pg_trigger t WHERE t.tgfoid=p.oid)
        FROM pg_proc p JOIN pg_language l ON l.oid=p.prolang
        WHERE p.oid='verify_private_preparation_original()'::regprocedure";
    let history: Value = client.query_one(history_sql, &[]).await.unwrap().get(0);
    let identity = client.query_one(identity_sql, &[]).await.unwrap();
    let original_identity = (
        identity.get::<_, i64>(0),
        identity.get::<_, i8>(1),
        identity.get::<_, bool>(2),
        identity.get::<_, bool>(3),
        identity.get::<_, String>(4),
        identity.get::<_, Value>(5),
    );
    assert_eq!(
        client
            .query_one("SELECT max(version) FROM refinery_schema_history", &[])
            .await
            .unwrap()
            .get::<_, i32>(0),
        236
    );
    drop(client);
    let home = tempfile::tempdir().unwrap();
    let runtime = start(&rig, home.path()).await;
    crate::runtime::test_pg::stop_worker_for_state_fixture(&runtime).await;
    let id = Uuid::new_v4();
    let pause = runtime.installed_catalogue.pause_source_seal(id).await;
    let code = ComponentRevisionDraft::from_json(&json!({
        "format":"component-revision/1","uuid":Uuid::new_v4(),"class_code":22,
        "dependencies":[],"association":null,
        "document":{"content":"def original_value(inputs):\n    return 'original'",
            "includes":[],"dependency_registry":null,"input_contract":{},
            "result_contract":{"type":"string"},"prior_knowledge_content":"é猫\\\"\n".repeat(4096),
            "preload":{"format":"python-preload/2",
                "exports":{"original_value":{"symbol":"original_value","parameters":["inputs"],"mapping":true}},
                "private_functions":{},"constants":[],"imports":[],"dependencies":[],"default_export":"original_value"}}
    }).to_string()).unwrap();
    let proposal: SubmitComponentReviewRequest =
        serde_json::from_value(request(id, &code, &[])).unwrap();
    let owner = runtime.installed_catalogue.clone();
    let actor = runtime.actor_user_id.to_string();
    let tenant = runtime.thread_scope.tenant_id.to_string();
    let agent = runtime.thread_scope.agent_id.to_string();
    let mut producer = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        crate::pg_review_submission::submit_with_catalogue(
            &owner.pool,
            &actor,
            &tenant,
            &agent,
            proposal,
            &owner,
        )
        .await
    }));
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        tokio::select! {
            () = pause.reached.notified() => {},
            result = &mut producer => panic!("real Source producer ended before its seal pause: {result:?}"),
        }
    }).await.expect("actual producer reaches pre-seal boundary");
    let (bytes, checksum) = pause.definition.lock().await.clone().unwrap();
    assert_eq!(crate::private_work_definition::checksum(&bytes), checksum);
    producer.abort();
    assert!(producer.await.unwrap_err().is_cancelled());

    let client = rig.pool.get().await.unwrap();
    let originals_sql = "SELECT w.private_request_bytes,s.subject_bytes,v.selection_bytes,w.status,
        (SELECT count(*) FROM brassclaw_monty_private_preparations p WHERE p.work_id=w.work_id)
        FROM brassclaw_turns w JOIN reborn_component_review_submissions s ON s.submission_id=w.work_id
        JOIN reborn_component_validator_selections v ON v.submission_id=w.work_id AND v.phase='original'
        WHERE w.work_id=$1 AND w.record_kind='private_work'";
    let row = client.query_one(originals_sql, &[&id]).await.unwrap();
    let original = (
        row.get::<_, String>(0),
        row.get::<_, String>(1),
        row.get::<_, String>(2),
    );
    assert_eq!(row.get::<_, &str>(3), "awaiting_preparation");
    assert_eq!(row.get::<_, i64>(4), 0);
    drop(client);
    brassclaw_pg::migrations::run_migrations(&rig.pool)
        .await
        .unwrap();
    brassclaw_pg::migrations::run_migrations(&rig.pool)
        .await
        .unwrap();
    let old_retained = revisions
        .read_revision(old_revision.uuid, old_revision.version)
        .await
        .unwrap();
    assert_eq!(old_retained.reference(), old_revision);
    assert_eq!(old_retained.draft().exact_bytes(), old_draft.exact_bytes());
    let mut client = rig.pool.get().await.unwrap();
    assert_eq!(
        client
            .query_one(history_sql, &[])
            .await
            .unwrap()
            .get::<_, Value>(0),
        history
    );
    let identity = client.query_one(identity_sql, &[]).await.unwrap();
    assert_eq!(
        (
            identity.get::<_, i64>(0),
            identity.get::<_, i8>(1),
            identity.get::<_, bool>(2),
            identity.get::<_, bool>(3),
            identity.get::<_, String>(4),
            identity.get::<_, Value>(5)
        ),
        original_identity
    );
    assert_eq!(
        client
            .query_one(
                "SELECT count(*) FROM refinery_schema_history WHERE version=237",
                &[]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
    let baseline = include_str!(
        "../../../../brassclaw_pg/migrations/V235__unescaped_structural_capture_original.sql"
    );
    let baseline = baseline.replacen(
        "CREATE OR REPLACE FUNCTION verify_private_preparation_original()",
        "CREATE OR REPLACE FUNCTION pg_temp.pr3_source_guard_before()",
        1,
    );
    client.batch_execute("CREATE TEMP TABLE pr3_source_guard_before(work_id uuid,definition_bytes text,checksum bytea);
        CREATE TEMP TABLE pr3_source_guard_after(work_id uuid,definition_bytes text,checksum bytea);").await.unwrap();
    client.batch_execute(&baseline).await.unwrap();
    client
        .batch_execute(
            "CREATE TRIGGER pr3_guard_before BEFORE INSERT ON pr3_source_guard_before
        FOR EACH ROW EXECUTE FUNCTION pg_temp.pr3_source_guard_before();
        CREATE TRIGGER pr3_guard_after BEFORE INSERT ON pr3_source_guard_after
        FOR EACH ROW EXECUTE FUNCTION public.verify_private_preparation_original();",
        )
        .await
        .unwrap();

    let mut base: Value = serde_json::from_str(&bytes).unwrap();
    // Value serialization orders keys differently. Give that native-only
    // carriage its actual lexical checksum; canonical Rust readers remain separate.
    base["domain"]["capture_checksum"] = digest(&base["domain"]["capture"]);
    let mut cases = vec![
        ("exact original", bytes.clone(), true),
        ("equivalent native carriage", base.to_string(), true),
    ];
    let mut add = |name, value: Value, allowed| cases.push((name, value.to_string(), allowed));
    for (name, path, value) in [
        ("extra envelope field", vec!["extra"], json!(true)),
        ("wrong run id", vec!["run_id"], json!(Uuid::new_v4())),
        (
            "wrong request checksum",
            vec!["request_checksum"],
            json!(vec![0_u8; 32]),
        ),
        (
            "wrong worker",
            vec!["worker_checksum"],
            json!(vec![0_u8; 32]),
        ),
        (
            "wrong root revision",
            vec!["root_revision_version"],
            json!(0),
        ),
        (
            "wrong preparation checksum",
            vec!["preparation_checksum"],
            json!("0".repeat(64)),
        ),
        ("extra domain field", vec!["domain", "extra"], json!(true)),
        (
            "wrong domain checksum",
            vec!["domain", "capture_checksum"],
            json!(vec![0_u8; 32]),
        ),
        ("null capture", vec!["domain", "capture"], Value::Null),
        ("scalar capture", vec!["domain", "capture"], json!(7)),
        (
            "extra capture field",
            vec!["domain", "capture", "extra"],
            json!(true),
        ),
        (
            "wrong submission",
            vec!["domain", "capture", "submission_id"],
            json!(Uuid::new_v4()),
        ),
        (
            "wrong subject",
            vec!["domain", "capture", "subject_checksum"],
            json!("0".repeat(64)),
        ),
        (
            "wrong selection",
            vec!["domain", "capture", "validator_selection_checksum"],
            json!("0".repeat(64)),
        ),
        (
            "wrong input checksum",
            vec!["domain", "capture", "input_checksum"],
            json!("0".repeat(64)),
        ),
        (
            "wrong validator checksum",
            vec!["domain", "capture", "validator_checksum"],
            json!("0".repeat(64)),
        ),
    ] {
        let mut changed = base.clone();
        let mut target = &mut changed;
        for key in &path {
            target = &mut target[*key];
        }
        *target = value;
        if path.get(1) == Some(&"capture") {
            changed["domain"]["capture_checksum"] = digest(&changed["domain"]["capture"]);
        }
        add(name, changed, false);
    }
    let mut missing = base.clone();
    missing.as_object_mut().unwrap().remove("domain");
    add("missing domain", missing, false);
    let capture_bytes = base["domain"]["capture"].to_string();
    let mut legacy = base.clone();
    legacy["domain"] = json!({"purpose":"validator_structural","capture_bytes":capture_bytes,
        "capture_checksum":crate::private_work_definition::checksum(&capture_bytes)});
    add("historical structural carriage", legacy.clone(), true);
    legacy["domain"]["extra"] = json!(true);
    add("historical extra field", legacy, false);
    for (label, bytes, allowed) in &cases {
        let before = guard_result(&mut client, "before", id, bytes).await;
        let after = guard_result(&mut client, "after", id, bytes).await;
        assert_eq!(before, after, "native guard parity: {label}");
        assert_eq!(after.is_ok(), *allowed, "native guard disposition: {label}");
    }
    let row = client.query_one(originals_sql, &[&id]).await.unwrap();
    assert_eq!(
        (
            row.get::<_, String>(0),
            row.get::<_, String>(1),
            row.get::<_, String>(2)
        ),
        original
    );
    assert_eq!(row.get::<_, &str>(3), "awaiting_preparation");
    assert_eq!(row.get::<_, i64>(4), 0);
    drop(client);
    let state = runtime
        .installed_catalogue
        .prepare_source_work(id, None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        state.status,
        brassclaw_turns::private_work::PrivateWorkStatus::Ready
    );
    let client = rig.pool.get().await.unwrap();
    let row = client.query_one("SELECT definition_bytes,checksum FROM brassclaw_monty_private_preparations WHERE work_id=$1", &[&id]).await.unwrap();
    assert_eq!(row.get::<_, &str>(0), bytes);
    assert_eq!(row.get::<_, Vec<u8>>(1), checksum);
    drop(client);
    runtime
        .installed_catalogue
        .read_source_submission(id)
        .await
        .unwrap();
    eprintln!(
        "Native Source guard parity: {} original/mutated carriers, {} actual guard executions; V236 originals, trigger identity and tracked V237 upgrade preserved",
        cases.len(),
        cases.len() * 2
    );
    drop(pause);
    shutdown_shared_runtime(runtime).await.unwrap();
}
