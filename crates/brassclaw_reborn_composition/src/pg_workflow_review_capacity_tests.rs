#![cfg(test)]

//! Actual native source facts and previous-schema rows, never approval fixtures.
use super::*;
use brassclaw_skills::{
    association_contract::ComponentRevisionRef,
    component_revision::{ComponentRevisionDraft, REVISION_LIMITS},
};

async fn inspect_snapshot(
    pool: &Arc<PgPool>,
    references: &[ComponentRevisionRef],
    root: Uuid,
    variant: &str,
    preparation: Option<&PreparationCapture>,
) -> Arc<InspectedRetainedProgram> {
    let snapshot = PgComponentRevisionStore::new(pool.clone())
        .read_exact(
            &[root],
            references,
            preparation.map_or_else(SnapshotReadLimits::legacy_graph, |p| {
                SnapshotReadLimits::captured(p.original()).unwrap()
            }),
        )
        .await
        .unwrap();
    let program = RetainedProgram::Tools(Arc::new(
        prepare_retained_tool_program(
            compile_retained_recipe(
                Arc::new(snapshot),
                root,
                variant,
                WorkflowClass::Deterministic,
            )
            .unwrap(),
        )
        .unwrap(),
    ));
    let worker = brassclaw_monty_host::process::installed_worker().unwrap();
    Arc::new(match preparation {
        Some(p) => InspectedRetainedProgram::inspect_with_limits(program, &worker, p.limits())
            .await
            .unwrap(),
        None => InspectedRetainedProgram::inspect(program, &worker)
            .await
            .unwrap(),
    })
}

/// A private test Recipe reuses the real presence/collector/aggregate/receipt
/// interfaces. Repeated static pure steps produce genuine native source facts.
/// It has a new identity and makes no validator-coverage or approval claim.
fn repeated_recipe(
    template: &ComponentRevisionDraft,
    id: Uuid,
    code: Uuid,
    repetitions: usize,
    preparation: &PreparationCapture,
) -> ComponentRevisionDraft {
    let old = template.document();
    let variant = old["variants"][0]["variant_key"].as_str().unwrap();
    let original_steps = old["step_descriptions"][0]["steps"].as_array().unwrap();
    assert_eq!(original_steps.len(), 4);
    let mut steps = Vec::new();
    let mut bindings = serde_json::Map::new();
    let mut invocations = serde_json::Map::new();
    for index in 1..=repetitions {
        let mut step = original_steps[0].clone();
        step["stepnumber"] = json!(index);
        step["include"] = json!([code]);
        steps.push(step);
        bindings.insert(
            format!("0:{index}"),
            old["input_layouts"][variant]["steps"]["0:1"].clone(),
        );
        invocations.insert(
            format!("0:{index}"),
            old["invocations"][variant]["0:1"].clone(),
        );
    }
    fn remap(value: &mut Value, offset: usize) {
        match value {
            Value::Object(fields) => {
                if fields.get("kind").and_then(Value::as_str) == Some("result") {
                    let original = fields["step_id"]
                        .as_str()
                        .unwrap()
                        .strip_prefix("0:")
                        .unwrap()
                        .parse::<usize>()
                        .unwrap();
                    fields.insert("step_id".into(), json!(format!("0:{}", original + offset)));
                }
                for child in fields.values_mut() {
                    remap(child, offset);
                }
            }
            Value::Array(values) => {
                for child in values {
                    remap(child, offset);
                }
            }
            _ => {}
        }
    }
    for (index, original) in original_steps.iter().enumerate().skip(1) {
        let mut step = original.clone();
        step["stepnumber"] = json!(repetitions + index);
        steps.push(step);
        let old_id = format!("0:{}", index + 1);
        let new_id = format!("0:{}", repetitions + index);
        let mut inputs = old["input_layouts"][variant]["steps"][&old_id].clone();
        remap(&mut inputs, repetitions - 1);
        bindings.insert(new_id.clone(), inputs);
        invocations.insert(new_id, old["invocations"][variant][&old_id].clone());
    }
    let mut document = old.clone();
    let fields = document.as_object_mut().unwrap();
    fields.remove("validator_coverage");
    fields.remove("validates_class_code");
    document["name"] = json!("private-workflow-metadata-capacity");
    document["description"] =
        json!("Private capacity acceptance workflow; no class Q1 or activation.");
    document["step_descriptions"][0]["steps"] = json!(steps);
    document["variants"] = json!([{"variant_key":"metadata-capacity","step_link":"0:1-0:E","intent_examples":[],"variable_patterns":[]}]);
    document["input_layouts"] = json!({"metadata-capacity":{"format":"recipe-input-layout/1","task_inputs":old["input_layouts"][variant]["task_inputs"],"steps":bindings}});
    document["invocations"] = json!({"metadata-capacity":invocations});
    let old_code = original_steps[0]["include"][0]
        .as_str()
        .unwrap()
        .parse::<Uuid>()
        .unwrap();
    let dependencies: Vec<_> = template
        .dependencies()
        .iter()
        .map(|dependency| {
            if *dependency == old_code {
                code
            } else {
                *dependency
            }
        })
        .collect();
    ComponentRevisionDraft::from_json_with_preparation(&json!({"format":"component-revision/1","uuid":id,"class_code":21,"document":document,"dependencies":dependencies,"association":null}).to_string(),Some(preparation.original())).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn captured_workflow_capacity_retains_large_native_facts_after_settings_change() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    rig.configure_runtime_memory(MontyMemoryMode::Manual).await;
    let home = tempfile::tempdir().unwrap();
    let runtime = Box::pin(crate::build_reborn_runtime(
        crate::RebornRuntimeInput::from_services(
            rig.build_input("workflow-captured-capacity", home.path())
                .with_runtime_policy(crate::local_dev_runtime_policy().unwrap()),
        ),
    ))
    .await
    .unwrap();
    crate::runtime::test_pg::stop_worker_for_state_fixture(&runtime).await;
    let settings = runtime.webui_monty_settings_store();
    let initial = settings.get("default", "default").await.unwrap();
    let mut limits = initial.execution_limits;
    // Test configuration isolates record capacity from the independent SQL I/O
    // deadline; production defaults and native execution deadlines are unchanged.
    limits.resource_store_timeout_millis = 10_000;
    settings
        .upsert(
            "default",
            "default",
            &serde_json::from_value(
                json!({"expected_revision":initial.revision,"execution_limits":limits}),
            )
            .unwrap(),
        )
        .await
        .unwrap();
    let preparation = runtime
        .installed_catalogue
        .capture_task_preparation()
        .await
        .unwrap();
    assert!(preparation.policy().max_value_bytes > REVISION_LIMITS.max_bytes as u64);
    let drafts = crate::builtin_bootstrap::validator_recipe_drafts_for_class(22).unwrap();
    let template = drafts.iter().find(|d| d.class_code() == 21).unwrap();
    let presence = drafts
        .iter()
        .find(|d| d.document()["preload"]["default_export"] == "check_structural_presence")
        .unwrap();
    let code = Uuid::new_v4();
    let mut outer: Value = serde_json::from_str(presence.exact_bytes()).unwrap();
    outer["uuid"] = json!(code);
    let mut source = presence.document()["content"].as_str().unwrap().to_owned();
    // These are real, fully declared pure private functions; no fabricated
    // observation or caller-provided success flag supplies the large report.
    for index in 0..500 {
        let symbol = format!("_workflow_capacity_helper_{index}");
        source.push_str(&format!("\ndef {symbol}(inputs):\n    return inputs\n"));
        outer["document"]["preload"]["private_functions"][symbol] = json!(["inputs"]);
    }
    outer["document"]["content"] = json!(source);
    let code_draft = ComponentRevisionDraft::from_json_with_preparation(
        &outer.to_string(),
        Some(preparation.original()),
    )
    .unwrap();
    let store = PgComponentRevisionStore::new(rig.pool.clone());
    let mut references = vec![store.stage(&code_draft, 0).await.unwrap()];
    for draft in drafts
        .iter()
        .filter(|d| d.uuid() != presence.uuid() && d.class_code() != 21)
    {
        references.push(store.retain_packaged_draft(draft).await.unwrap());
    }
    let root = Uuid::new_v4();
    let small = repeated_recipe(template, root, code, 1, &preparation);
    let small_ref = store.stage(&small, 0).await.unwrap();
    references.push(small_ref);
    let inspected = inspect_snapshot(
        &rig.pool,
        &references,
        root,
        "metadata-capacity",
        Some(&preparation),
    )
    .await;
    let actual_unit=json!({"python_code_uuid":code,"observations":inspected.source_checks()[&code].observations()}).to_string().len();
    let repetitions = REVISION_LIMITS.max_bytes / actual_unit + 1;
    let large = repeated_recipe(template, root, code, repetitions, &preparation);
    references.pop();
    references.push(store.stage(&large, small_ref.version).await.unwrap());
    let inspected = inspect_snapshot(
        &rig.pool,
        &references,
        root,
        "metadata-capacity",
        Some(&preparation),
    )
    .await;
    let review = Arc::new(
        WorkflowReview::structural_captured(inspected.clone(), preparation.clone()).unwrap(),
    );
    assert!(review.bytes.len() > REVISION_LIMITS.max_bytes);
    assert!(review.bytes.len() <= usize::try_from(preparation.policy().max_value_bytes).unwrap());
    let current = settings.get("default", "default").await.unwrap();
    limits.max_value_bytes = REVISION_LIMITS.max_bytes as u64;
    settings
        .upsert(
            "default",
            "default",
            &serde_json::from_value(
                json!({"expected_revision":current.revision,"execution_limits":limits}),
            )
            .unwrap(),
        )
        .await
        .unwrap();
    let reduced = runtime
        .installed_catalogue
        .capture_task_preparation()
        .await
        .unwrap();
    assert_eq!(
        reduced.policy().max_value_bytes,
        REVISION_LIMITS.max_bytes as u64
    );
    assert!(WorkflowReview::structural_captured(inspected, reduced.clone()).is_err());
    let policy = runtime.installed_catalogue.resource_store_settings.as_ref();
    persist_workflow_review(&rig.pool, review.clone(), policy)
        .await
        .unwrap();
    persist_workflow_review(&rig.pool, review.clone(), policy)
        .await
        .unwrap();
    let client = rig.pool.get().await.unwrap();
    let row=client.query_one("SELECT evidence_bytes,preparation_bytes,preparation_checksum FROM reborn_workflow_review_evidence WHERE evidence_id=$1",&[&review.id]).await.unwrap();
    assert_eq!(row.get::<_, String>(0), review.bytes);
    assert_eq!(row.get::<_, String>(1), preparation.bytes());
    assert_eq!(row.get::<_, String>(2), preparation.checksum());
    assert_eq!(
        client
            .query_one(
                "SELECT count(*) FROM reborn_workflow_review_evidence WHERE evidence_id=$1",
                &[&review.id]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
    // Real SQL must reject incomplete carriers, corrupted hashes, and an
    // authentic smaller original that cannot carry this complete native report.
    // These are negative storage probes, not minted approval/inspection values.
    for (bytes, hash) in [
        (Some(preparation.bytes()), None),
        (None, Some(preparation.checksum())),
        (Some(preparation.bytes()), Some(reduced.checksum())),
        (Some(reduced.bytes()), Some(reduced.checksum())),
    ] {
        let id = Uuid::new_v4();
        let mut evidence: Value = serde_json::from_str(&review.bytes).unwrap();
        evidence["evidence_id"] = json!(id);
        evidence["report"]["preparation_checksum"] = json!(hash);
        let evidence = evidence.to_string();
        let checksum = digest(&evidence);
        let root = review.inspected.program().inputs().instruction().recipe();
        let version = i64::try_from(root.version).unwrap();
        let error = client
            .execute(
                REVIEW_INSERT,
                &[
                    &id,
                    &root.uuid,
                    &version,
                    &review.selection,
                    &review.selection_checksum,
                    &review.kind,
                    &evidence,
                    &checksum,
                    &bytes,
                    &hash,
                ],
            )
            .await
            .unwrap_err();
        let db = error.as_db_error().expect("actual SQL capacity constraint");
        assert_eq!(db.code(), &tokio_postgres::error::SqlState::CHECK_VIOLATION);
        assert_eq!(db.constraint(), Some("workflow_review_original_capacity"));
    }
    drop(client);
    sql_workflow_boundaries(&runtime, &review).await;
    let current = settings.get("default", "default").await.unwrap();
    settings.upsert("default","default",&serde_json::from_value(json!({"expected_revision":current.revision,"execution_limits":initial.execution_limits})).unwrap()).await.unwrap();
    runtime.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn workflow_capacity_upgrade_preserves_actual_legacy_original() {
    let rig = crate::runtime::test_pg::pg_rig_at_version(218).await;
    let _db = rig.lock_db().await;
    let drafts = crate::builtin_bootstrap::validator_recipe_drafts_for_class(22).unwrap();
    let recipe = drafts.iter().find(|d| d.class_code() == 21).unwrap();
    let store = PgComponentRevisionStore::new(rig.pool.clone());
    let mut references = Vec::new();
    for draft in &drafts {
        references.push(store.retain_packaged_draft(draft).await.unwrap());
    }
    let inspected = inspect_snapshot(
        &rig.pool,
        &references,
        recipe.uuid(),
        recipe.document()["variants"][0]["variant_key"]
            .as_str()
            .unwrap(),
        None,
    )
    .await;
    let original = Arc::new(WorkflowReview::structural(inspected).unwrap());
    let version = i64::try_from(
        original
            .inspected
            .program()
            .inputs()
            .instruction()
            .recipe()
            .version,
    )
    .unwrap();
    let client = rig.pool.get().await.unwrap();
    client.execute("INSERT INTO reborn_workflow_review_evidence(evidence_id,recipe_id,recipe_version,selection_bytes,selection_checksum,evidence_kind,evidence_bytes,checksum) VALUES($1,$2,$3,$4,$5,$6,$7,$8)",&[&original.id,&recipe.uuid(),&version,&original.selection,&original.selection_checksum,&original.kind,&original.bytes,&original.checksum]).await.unwrap();
    let recorded: String = client
        .query_one(
            "SELECT recorded_at::text FROM reborn_workflow_review_evidence WHERE evidence_id=$1",
            &[&original.id],
        )
        .await
        .unwrap()
        .get(0);
    drop(client);
    brassclaw_pg::migrations::run_migrations(&rig.pool)
        .await
        .unwrap();
    let client = rig.pool.get().await.unwrap();
    let row=client.query_one("SELECT selection_bytes,evidence_bytes,checksum,recorded_at::text,preparation_bytes IS NULL AND preparation_checksum IS NULL FROM reborn_workflow_review_evidence WHERE evidence_id=$1",&[&original.id]).await.unwrap();
    assert_eq!(row.get::<_, String>(0), original.selection);
    assert_eq!(row.get::<_, String>(1), original.bytes);
    assert_eq!(row.get::<_, String>(2), original.checksum);
    assert_eq!(row.get::<_, String>(3), recorded);
    assert!(row.get::<_, bool>(4));
    drop(client);
    let policy = crate::resource_store_settings::AcknowledgedResourceStoreSettings::new();
    policy
        .prepare_bootstrap(
            1,
            brassclaw_host_api::MontyExecutionLimits::default().resource_store_timeout_millis,
        )
        .unwrap();
    persist_workflow_review(&rig.pool, original.clone(), &policy)
        .await
        .unwrap();
    assert_eq!(
        rig.pool
            .get()
            .await
            .unwrap()
            .query_one(
                "SELECT count(*) FROM reborn_workflow_review_evidence WHERE evidence_id=$1",
                &[&original.id]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
}

async fn sql_workflow_boundaries(runtime: &crate::RebornRuntime, review: &WorkflowReview) {
    // A real capacity ACK does not grant observation authority. These are
    // explicitly non-native negative SQL fixtures, never sealed workflow facts.
    let mut record: Value = serde_json::from_str(&review.bytes).unwrap();
    record["evidence_id"] = json!(Uuid::new_v4());
    record["succeeded"] = json!(false);
    record["report"]["scope"] = json!("sql-capacity-fixture");
    record["report"]["escaping"] = json!("quoted \"text\", slash \\, newline\n, UTF-8 ß");
    let size = record.to_string().len();
    let settings = runtime.webui_monty_settings_store();
    for (maximum, accepted) in [(size, true), (size - 1, false)] {
        let current = settings.get("default", "default").await.unwrap();
        let mut limits = current.execution_limits;
        limits.max_value_bytes = u64::try_from(maximum).unwrap();
        settings
            .upsert(
                "default",
                "default",
                &serde_json::from_value(
                    json!({"expected_revision":current.revision,"execution_limits":limits}),
                )
                .unwrap(),
            )
            .await
            .unwrap();
        let preparation = runtime
            .installed_catalogue
            .capture_task_preparation()
            .await
            .unwrap();
        let id = Uuid::new_v4();
        record["evidence_id"] = json!(id);
        record["report"]["preparation_checksum"] = json!(preparation.checksum());
        let bytes = record.to_string();
        assert_eq!(bytes.len(), size);
        let checksum = digest(&bytes);
        let recipe = review.inspected.program().inputs().instruction().recipe();
        let version = i64::try_from(recipe.version).unwrap();
        let client = runtime.installed_catalogue.pool.get().await.unwrap();
        let result = client
            .execute(
                REVIEW_INSERT,
                &[
                    &id,
                    &recipe.uuid,
                    &version,
                    &review.selection,
                    &review.selection_checksum,
                    &review.kind,
                    &bytes,
                    &checksum,
                    &preparation.bytes(),
                    &preparation.checksum(),
                ],
            )
            .await;
        if accepted {
            assert_eq!(result.unwrap(), 1);
            assert_eq!(client.query_one("SELECT evidence_bytes FROM reborn_workflow_review_evidence WHERE evidence_id=$1",&[&id]).await.unwrap().get::<_,String>(0),bytes);
        } else {
            let error = result.unwrap_err();
            let db = error.as_db_error().unwrap();
            assert_eq!(db.code(), &tokio_postgres::error::SqlState::CHECK_VIOLATION);
            assert_eq!(db.constraint(), Some("workflow_review_original_capacity"));
        }
    }
}
