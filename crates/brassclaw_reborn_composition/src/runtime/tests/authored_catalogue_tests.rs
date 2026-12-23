//! Actual operator API, PostgreSQL, global Monty and retained native dispatcher.
use super::*;
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use brassclaw_skills::{
    component_revision::ComponentRevisionDraft, revision_store::PgComponentRevisionStore,
};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

#[path = "catalogue_publication_tests.rs"]
mod publication_tests;

#[path = "authored_canonical_coverage_tests.rs"]
mod canonical_coverage_tests;

struct CatalogueOperator;
#[async_trait::async_trait]
impl crate::WebuiAuthenticator for CatalogueOperator {
    async fn authenticate(&self, token: &str) -> Option<UserId> {
        (token == "catalogue-acceptance").then(|| UserId::new("catalogue-operator").unwrap())
    }
    fn allows_operator_webui_config(&self) -> bool {
        true
    }
}
async fn call(
    app: &axum::Router,
    method: &str,
    body: Option<&Value>,
    authenticated: bool,
) -> (StatusCode, Value) {
    let mut req = Request::builder()
        .method(method)
        .uri("/api/webchat/v2/catalogue")
        .header("Content-Type", "application/json");
    if authenticated {
        req = req.header("Authorization", "Bearer catalogue-acceptance");
    }
    let response = app
        .clone()
        .oneshot(
            req.body(body.map_or(Body::empty(), |v| Body::from(v.to_string())))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 64 * 1024 * 1024)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}
fn reference(r: brassclaw_skills::association_contract::ComponentRevisionRef) -> Value {
    json!({"uuid":r.uuid,"class_code":r.class_code,"version":r.version,"checksum":hex::encode(r.checksum)})
}

async fn verify_packaged_pure_boundary(
    catalogue: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
    pool: &brassclaw_pg::PgPool,
    app: &axum::Router,
) {
    let candidate = catalogue._generation_candidates[1]
        .program()
        .inputs()
        .instruction();
    let refs: Vec<_> = candidate
        .snapshot()
        .revisions()
        .values()
        .map(|r| reference(r.reference()))
        .collect();
    let selection = serde_json::from_value(json!({
        "recipe_id":candidate.recipe().uuid,"workflow_class":"deterministic",
        "components":refs,"association_approvals":{}
    }))
    .unwrap();
    let mut client = pool.get().await.unwrap();
    let before: i64 = client
        .query_one("SELECT count(*) FROM brassclaw_monty_tool_invocations", &[])
        .await
        .unwrap()
        .get(0);
    let active = catalogue.active.read().await.generation;
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    let prepared = catalogue
        .prepare_authored(
            &tx,
            &[selection],
            catalogue.preparation_policy().await.unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(prepared.programs.len(), 1);
    // The full canonical bootstrap manifest, exact existing evidence and pinned
    // variant qualify this formatter. UUID membership alone does not.
    catalogue
        .verify_selected_approvals(&tx, &prepared.programs[0])
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let original = &candidate.snapshot().revisions()[&candidate.recipe().uuid];
    let successor_id = Uuid::new_v4();
    let draft = ComponentRevisionDraft::from_json(
        &json!({
            "format":"component-revision/1","uuid":successor_id,"class_code":21,
            "document":original.draft().document(),
            "dependencies":original.draft().dependencies(),"association":null
        })
        .to_string(),
    )
    .unwrap();
    let successor = PgComponentRevisionStore::new(Arc::new(pool.clone()))
        .stage(&draft, 0)
        .await
        .unwrap();
    let mut replaced = refs;
    let root = replaced
        .iter_mut()
        .find(|r| r["uuid"] == candidate.recipe().uuid.to_string())
        .unwrap();
    *root = reference(successor);
    let proposed = json!({
        "recipe_id":successor_id,"workflow_class":"deterministic",
        "components":replaced,"association_approvals":{}
    });
    let selection = serde_json::from_value(proposed.clone()).unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    let rejected = catalogue
        .prepare_authored(
            &tx,
            &[selection],
            catalogue.preparation_policy().await.unwrap(),
        )
        .await;
    assert!(matches!(rejected,
        Err(brassclaw_product_workflow::RecipeStoreError::Invalid(reason))
        if reason=="standalone execution lacks exact pure-component approval"));
    tx.rollback().await.unwrap();
    let activation = Uuid::new_v4();
    let request = json!({"activation_id":activation,"expected_generation":active,
        "recipes":[proposed]});
    assert_eq!(
        call(app, "POST", Some(&request), true).await.0,
        StatusCode::BAD_REQUEST
    );
    assert!(!client.query_one("SELECT EXISTS(SELECT 1 FROM brassclaw_monty_catalogue_activations WHERE activation_id=$1)", &[&activation])
        .await.unwrap().get::<_,bool>(0));
    assert_eq!(
        client
            .query_one(
                "SELECT catalogue_id FROM brassclaw_monty_active_catalogue WHERE singleton",
                &[]
            )
            .await
            .unwrap()
            .get::<_, Uuid>(0),
        active
    );
    assert_eq!(catalogue.active.read().await.generation, active);
    assert_eq!(
        client
            .query_one("SELECT count(*) FROM brassclaw_monty_tool_invocations", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        before,
        "approval preparation/rejection must execute no Recipe effects"
    );
}

#[tokio::test]
async fn native_catalogue_reference_upgrade_preserves_legacy_receipts() {
    use secrecy::ExposeSecret;

    const PIN_VERSION: u32 = 174;
    let rig = super::super::test_pg::pg_rig().await;
    // This is a separate empty database on the fixture's private native server,
    // not a hand-written approximation of an old schema or a shared database.
    let database = format!("catalogue_pin_upgrade_{}", Uuid::new_v4().simple());
    rig.pool
        .get()
        .await
        .unwrap()
        .batch_execute(&format!(
            "CREATE DATABASE \"{database}\" TEMPLATE template0"
        ))
        .await
        .unwrap();
    let mut endpoint = url::Url::parse(rig.url.expose_secret()).unwrap();
    endpoint.set_path(&format!("/{database}"));
    let pool = brassclaw_pg::pool::build_pool(endpoint.as_str()).unwrap();
    let mut client = pool.get().await.unwrap();
    client.batch_execute("SET TIME ZONE 'UTC'").await.unwrap();
    let runner = brassclaw_pg::migrations::migrations::runner();
    let previous = runner
        .get_migrations()
        .iter()
        .map(|migration| migration.version())
        .filter(|version| *version < PIN_VERSION)
        .max()
        .unwrap();
    runner
        .set_target(refinery::Target::Version(previous))
        .run_async(&mut **client)
        .await
        .unwrap();
    let mut runs = Vec::new();
    for index in 0..3_u8 {
        let run = Uuid::new_v4();
        let scope = brassclaw_turns::TurnScope::new_with_owner(
            brassclaw_host_api::TenantId::new("catalogue-upgrade").unwrap(),
            Some(brassclaw_host_api::AgentId::new("upgrade-agent").unwrap()),
            None,
            brassclaw_host_api::ThreadId::new(format!("legacy-{index}")).unwrap(),
            Some(UserId::new("upgrade-owner").unwrap()),
        );
        client
            .execute(
                "INSERT INTO brassclaw_monty_task_admissions
                 (run_id,turn_id,scope,accepted_message_ref,runner_id,claim_checksum,admission_key,phase)
                 VALUES($1,$2,$3,$4,$5,$6,$7,'reserved')",
                &[
                    &run,
                    &Uuid::new_v4(),
                    &serde_json::to_value(scope).unwrap(),
                    &format!("msg:{}", Uuid::new_v4()),
                    &Uuid::new_v4(),
                    &vec![index + 1; 32],
                    &vec![index + 10; 32],
                ],
            )
            .await
            .unwrap();
        if index > 0 {
            client
                .execute(
                    "UPDATE brassclaw_monty_task_admissions
                     SET phase='started',started_at=clock_timestamp() WHERE run_id=$1",
                    &[&run],
                )
                .await
                .unwrap();
        }
        if index == 2 {
            client
                .execute(
                    "UPDATE brassclaw_monty_task_admissions SET phase='settled',
                     settled_at=clock_timestamp(),outcome=$2
                     WHERE run_id=$1",
                    &[
                        &run,
                        &json!({"status":"failed","reason_kind":"task_cancelled"}),
                    ],
                )
                .await
                .unwrap();
        }
        runs.push(run);
    }
    // Hash the full old rows instead of printing private admission keys in a
    // failed assertion. Only the new, explicitly unknown fields are excluded.
    let before: std::collections::BTreeMap<Uuid, String> = client
        .query(
            "SELECT run_id,encode(sha256(convert_to(to_jsonb(a)::text,'UTF8')),'hex')
             FROM brassclaw_monty_task_admissions a",
            &[],
        )
        .await
        .unwrap()
        .into_iter()
        .map(|row| (row.get(0), row.get(1)))
        .collect();
    brassclaw_pg::migrations::migrations::runner()
        .set_target(refinery::Target::Version(PIN_VERSION))
        .run_async(&mut **client)
        .await
        .unwrap();
    let rows = client
        .query(
            "SELECT run_id,catalogue_reference_version,catalogue_id,catalogue_checksum,
                    encode(sha256(convert_to((to_jsonb(a) - ARRAY[
                        'catalogue_reference_version','catalogue_id','catalogue_checksum'])::text,'UTF8')),'hex')
             FROM brassclaw_monty_task_admissions a",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(rows.len(), 3);
    for row in rows {
        assert_eq!(row.get::<_, i16>(1), 0);
        assert_eq!(row.get::<_, Option<Uuid>>(2), None);
        assert_eq!(row.get::<_, Option<String>>(3), None);
        assert_eq!(before[&row.get::<_, Uuid>(0)], row.get::<_, String>(4));
    }
    for run in runs {
        let error = client
            .execute(
                "UPDATE brassclaw_monty_task_admissions
                 SET catalogue_reference_version=1 WHERE run_id=$1",
                &[&run],
            )
            .await
            .unwrap_err();
        assert_eq!(
            error.code(),
            Some(&tokio_postgres::error::SqlState::CHECK_VIOLATION)
        );
    }
    publication_tests::upgrade_publication_records(&mut client).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_authored_catalogue_activates_validated_usage_without_revalidation() {
    let rig = super::super::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    let root = tempfile::tempdir().unwrap();
    use brassclaw_pg::test_support::{AckBoundary, AckCutRule, AckCutTransport};
    use secrecy::ExposeSecret;
    let activation = Uuid::new_v4();
    let transport = AckCutTransport::start(
        rig.url.expose_secret(),
        vec![AckCutRule::after_bind(
            1,
            vec![
                activation.as_bytes().to_vec(),
                b"catalogue-prefix-invalidation/1".to_vec(),
            ],
            vec![],
            AckBoundary::Commit,
        )],
    )
    .await
    .unwrap();
    let pool = transport.pool.clone();
    let model_requests = Arc::new(StdMutex::new(Vec::<HostManagedModelRequest>::new()));
    let input = RebornRuntimeInput::from_services(
        crate::RebornBuildInput::postgres_with_reborn_home(
            "authored-catalogue-owner",
            (*pool).clone(),
            brassclaw_secrets::SecretMaterial::from(transport.connection_string().to_owned()),
            root.path().to_path_buf(),
        )
        .with_runtime_policy(local_dev_runtime_policy()),
    )
    .with_model_gateway_override(Arc::new(RecordingGateway {
        reply: "unmatched reply".into(),
        requests: model_requests.clone(),
    }))
    .with_poll_settings(PollSettings {
        interval: Duration::from_millis(10),
        max_total: RUNTIME_SEND_TIMEOUT,
    });
    let runtime = Arc::new(Box::pin(build_reborn_runtime(input)).await.unwrap());
    let catalogue = runtime.installed_catalogue.clone();
    let installed = catalogue.reply.program().inputs().instruction();
    assert!(
        !installed.association_approvals().is_empty(),
        "trusted usage must be qualified before this test"
    );
    let old = catalogue.active.read().await.clone();
    let new_id = Uuid::new_v4();
    let original = &installed.snapshot().revisions()[&installed.recipe().uuid];
    let mut document = original.draft().document().clone();
    document["name"] = json!("authored-library-reply");
    document["mcp_call"]["name"] = json!("authored_reply");
    document["mcp_call"]["sentence"] = json!("authored reply %");
    for field in ["examples", "negative_examples"] {
        for example in document["mcp_call"][field].as_array_mut().unwrap() {
            *example = json!(
                example
                    .as_str()
                    .unwrap()
                    .replace("publish literal reply", "authored reply")
            );
        }
    }
    for field in ["success_examples", "failure_examples"] {
        for case in document["mcp_qualification"][field].as_array_mut().unwrap() {
            case["command"] = json!(
                case["command"]
                    .as_str()
                    .unwrap()
                    .replace("publish literal reply", "authored reply")
            );
        }
    }
    document["variants"][0]["intent_examples"] = json!(["authored reply %"]);
    let mut alternative = document["variants"][0].clone();
    alternative["variant_key"] = json!("alternative");
    alternative["intent_examples"] = json!(["alternative authored reply %"]);
    document["variants"]
        .as_array_mut()
        .unwrap()
        .push(alternative);
    document["input_layouts"]["alternative"] =
        document["input_layouts"][installed.variant().variant_key.as_str()].clone();
    let draft = ComponentRevisionDraft::from_json(&json!({"format":"component-revision/1","uuid":new_id,"class_code":21,"document":document,"dependencies":original.draft().dependencies(),"association":null}).to_string()).unwrap();
    let revised = PgComponentRevisionStore::new(pool.clone())
        .stage(&draft, 0)
        .await
        .unwrap();
    let mut refs: Vec<_> = installed
        .snapshot()
        .revisions()
        .values()
        .filter(|r| r.reference().uuid != installed.recipe().uuid)
        .map(|r| reference(r.reference()))
        .collect();
    refs.push(reference(revised));
    let api = crate::build_webui_services(runtime.clone(), None)
        .await
        .unwrap();
    let app = crate::webui_v2_app(
        api,
        crate::WebuiServeConfig::new(
            TenantId::new(runtime.webui_tenant_id()).unwrap(),
            Arc::new(CatalogueOperator),
            Vec::new(),
        ),
    )
    .unwrap();
    let (status, initial) = call(&app, "GET", None, true).await;
    assert_eq!(status, StatusCode::OK);
    verify_packaged_pure_boundary(&catalogue, &pool, &app).await;
    // Exact installed Tool usages remain qualified, but adding validator
    // metadata cannot bypass its private coverage contract by omitting the tag.
    // Preparation invokes no Recipe steps and cannot publish either draft.
    for (tagged, empty_variants, expected) in [
        (false, false, "private validator tags required"),
        (true, false, "invalid validator coverage declaration"),
        (true, true, "activated Recipe requires a selected variant"),
    ] {
        let invalid_id = Uuid::new_v4();
        let mut document = draft.document().clone();
        document["validates_class_code"] = json!(22);
        if tagged {
            document["consumer_tags"] = json!(["05:validator"]);
            for variant in document["variants"].as_array_mut().unwrap() {
                variant["intent_examples"] = json!([]);
            }
        } else {
            document.as_object_mut().unwrap().remove("consumer_tags");
        }
        if empty_variants {
            document["variants"] = json!([]);
        }
        let invalid_draft = ComponentRevisionDraft::from_json(
            &json!({
                "format":"component-revision/1","uuid":invalid_id,"class_code":21,
                "document":document,"dependencies":draft.dependencies(),"association":null
            })
            .to_string(),
        )
        .unwrap();
        let invalid_revision = PgComponentRevisionStore::new(pool.clone())
            .stage(&invalid_draft, 0)
            .await
            .unwrap();
        let mut components = refs.clone();
        *components.last_mut().unwrap() = reference(invalid_revision);
        let selection = serde_json::from_value(json!({
            "recipe_id":invalid_id,"workflow_class":"deterministic",
            "components":components,"association_approvals":{}
        }))
        .unwrap();
        let mut client = pool.get().await.unwrap();
        let tx = client
            .build_transaction()
            .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .unwrap();
        let result = catalogue
            .prepare_authored(
                &tx,
                &[selection],
                catalogue.preparation_policy().await.unwrap(),
            )
            .await;
        assert!(
            matches!(result, Err(brassclaw_product_workflow::RecipeStoreError::Invalid(ref reason))
            if reason == expected),
            "validator declaration must fail for its precise contract violation"
        );
        tx.rollback().await.unwrap();
        assert_eq!(catalogue.active.read().await.generation, old.generation);
    }
    let request = json!({"activation_id":activation,"expected_generation":initial["generation"],"recipes":[{"recipe_id":new_id,"workflow_class":"deterministic","components":refs,"association_approvals":{}}]});
    assert_eq!(
        call(&app, "POST", Some(&request), false).await.0,
        StatusCode::UNAUTHORIZED
    );
    let client = pool.get().await.unwrap();
    let evidence_before: i64 = client
        .query_one("SELECT count(*) FROM reborn_component_review_evidence", &[])
        .await
        .unwrap()
        .get(0);
    publication_tests::reject_before_commit(&pool, &catalogue, &app, &request).await;
    transport.arm(1).unwrap();
    let (status, receipt) = call(&app, "POST", Some(&request), true).await;
    assert_eq!(status, StatusCode::OK, "{receipt}");
    assert_eq!(receipt["catalogue_activated"], true);
    assert_eq!(
        transport.cut_count(),
        1,
        "actual activation COMMIT acknowledgement was cut"
    );
    publication_tests::assert_committed(&pool, &app, &request, &receipt).await;
    let mut changed_original = request.clone();
    changed_original["recipes"] = json!([]);
    assert_eq!(
        call(&app, "POST", Some(&changed_original), true).await.0,
        StatusCode::CONFLICT
    );
    let captured = catalogue
        .capture_core_prefix_sources("base-prompt")
        .await
        .unwrap();
    let captured: Value = serde_json::from_str(&captured).unwrap();
    let source_release: Value =
        serde_json::from_str(captured["release"].as_str().unwrap()).unwrap();
    assert_eq!(
        source_release["catalogue_generation"],
        receipt["generation"]
    );

    let discovery = runtime.mcp_recipe_discovery().snapshot().unwrap();
    assert_eq!(json!(discovery.generation()), receipt["generation"]);
    assert_eq!(
        discovery.tools_list(),
        json!({"tools":[]}),
        "new command remains unadvertised pending ordinary full-command evidence"
    );

    assert_eq!(
        client
            .query_one("SELECT count(*) FROM reborn_component_review_evidence", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        evidence_before,
        "activation must reuse approvals, not revalidate usages"
    );
    assert_eq!(
        call(&app, "POST", Some(&request), true).await.1,
        receipt,
        "unknown commit retry is idempotent"
    );
    let effects_at_activation: i64 = client
        .query_one("SELECT count(*) FROM brassclaw_monty_tool_invocations", &[])
        .await
        .unwrap()
        .get(0);
    catalogue.restore_authored().await.unwrap();
    assert_eq!(
        json!(catalogue.active.read().await.generation),
        receipt["generation"],
        "startup restoration reconstructs the exact authored selection"
    );
    assert_eq!(
        client
            .query_one("SELECT count(*) FROM brassclaw_monty_tool_invocations", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        effects_at_activation,
        "restoration must not execute the Recipe"
    );
    publication_tests::failed_build_keeps_invalidation(&pool, &app, &runtime, &request, &receipt)
        .await;
    publication_tests::assert_new_inline_model_context(&runtime, &pool, &model_requests, &old)
        .await;
    let selected = catalogue.active.read().await.clone();
    assert_eq!(old.programs.len(), 0);
    assert_eq!(selected.programs.len(), 2);
    verify_retained_recipe_details(
        &catalogue,
        &pool,
        &app,
        runtime.webui_tenant_id(),
        new_id,
        true,
        false,
    )
    .await;
    let chat = runtime.new_conversation().await.unwrap();
    let reply = runtime
        .send_user_message(&chat, "authored reply quoted ' ü {{literal}}")
        .await
        .unwrap();
    assert_eq!(reply.status, TurnStatus::Completed);
    assert_eq!(reply.text.as_deref(), Some("quoted ' ü {{literal}}"));
    let alternative = runtime
        .send_user_message(&chat, "alternative authored reply second variant")
        .await
        .unwrap();
    assert_eq!(alternative.status, TurnStatus::Completed);
    assert_eq!(alternative.text.as_deref(), Some("second variant"));
    let outcome: Value = client.query_one("SELECT outcome FROM brassclaw_monty_task_admissions WHERE run_id=$1 AND phase='settled'", &[&reply.run_id.as_uuid()]).await.unwrap().get(0);
    assert!(
        outcome.to_string().contains(&new_id.to_string()),
        "actual normal match retains authored selection"
    );
    let effects_before: i64 = client
        .query_one("SELECT count(*) FROM brassclaw_monty_tool_invocations", &[])
        .await
        .unwrap()
        .get(0);
    let mut stale = request.clone();
    stale["activation_id"] = json!(Uuid::new_v4());
    assert!(
        call(&app, "POST", Some(&stale), true)
            .await
            .0
            .is_client_error(),
        "stale catalogue CAS fails"
    );
    let mut forged = request.clone();
    forged["activation_id"] = json!(Uuid::new_v4());
    forged["expected_generation"] = receipt["generation"].clone();
    forged["recipes"][0]["association_approvals"] = json!(std::collections::BTreeMap::from([(
        Uuid::new_v4().to_string(),
        Uuid::new_v4()
    )]));
    assert!(
        call(&app, "POST", Some(&forged), true)
            .await
            .0
            .is_client_error(),
        "unrelated approval cannot activate"
    );
    assert_eq!(
        catalogue.active.read().await.generation,
        selected.generation
    );
    // Admission settings may shrink without rewriting the policy retained by
    // an existing generation or turning a commit retry into a new publication.
    use brassclaw_product_workflow::MontyVmSettingsStore;
    let settings = runtime.monty_settings_owner.store();
    let before = settings.get("default", "default").await.unwrap();
    let mut smaller = before.execution_limits;
    smaller.max_catalogue_recipes = 1;
    smaller.max_catalogue_components_per_recipe = 1;
    smaller.max_catalogue_variants_per_recipe = 1;
    smaller.max_catalogue_bytes = 128;
    smaller.max_catalogue_actor_bytes = 1;
    let update = serde_json::from_value(json!({
        "expected_revision": before.revision, "execution_limits": smaller,
    }))
    .unwrap();
    let edited = settings
        .upsert("default", "default", &update)
        .await
        .unwrap();
    assert_eq!(catalogue.preparation_policy().await.unwrap(), smaller);
    catalogue.restore_authored().await.unwrap();
    assert_eq!(
        catalogue.active.read().await.generation,
        selected.generation
    );
    assert_eq!(
        call(&app, "POST", Some(&request), true).await.1,
        receipt,
        "idempotent retained receipt ignores newer admission caps"
    );
    let fresh = json!({"activation_id":Uuid::new_v4(),"expected_generation":receipt["generation"],"recipes":request["recipes"]});
    assert!(
        call(&app, "POST", Some(&fresh), true)
            .await
            .0
            .is_client_error()
    );
    assert_eq!(
        catalogue.active.read().await.generation,
        selected.generation
    );
    assert_eq!(
        client
            .query_one("SELECT count(*) FROM brassclaw_monty_tool_invocations", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        effects_before,
        "policy edits and restoration execute no Recipe effects"
    );
    let update = serde_json::from_value(json!({
        "expected_revision": edited.revision, "execution_limits": before.execution_limits,
    }))
    .unwrap();
    settings
        .upsert("default", "default", &update)
        .await
        .unwrap();
    let captured = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    *catalogue.capture_gate.lock().await = Some((captured.clone(), release.clone()));
    let pending_runtime = runtime.clone();
    let pending_chat = chat.clone();
    let pending = tokio::spawn(async move {
        pending_runtime
            .send_user_message(&pending_chat, "authored reply retained across withdrawal")
            .await
            .unwrap()
    });
    tokio::time::timeout(Duration::from_secs(60), captured.notified())
        .await
        .unwrap();
    let expected_catalogue_checksum = hex::encode(<sha2::Sha256 as sha2::Digest>::digest(
        selected.bytes.as_bytes(),
    ));
    let pending_run: Uuid = client
        .query_one(
            "SELECT run_id FROM brassclaw_monty_task_admissions
             WHERE phase='reserved' AND scope->>'thread_id'=$1",
            &[&chat.0.as_str()],
        )
        .await
        .unwrap()
        .get(0);
    let mut wrong_checksum = expected_catalogue_checksum.clone();
    wrong_checksum.replace_range(
        0..1,
        if expected_catalogue_checksum.starts_with('0') {
            "1"
        } else {
            "0"
        },
    );
    let invalid_pin = client
        .execute(
            "UPDATE brassclaw_monty_task_admissions
             SET phase='started',started_at=clock_timestamp(),catalogue_id=$2,catalogue_checksum=$3
             WHERE run_id=$1",
            &[&pending_run, &selected.generation, &wrong_checksum],
        )
        .await
        .unwrap_err();
    assert_eq!(
        invalid_pin.code(),
        Some(&tokio_postgres::error::SqlState::CHECK_VIOLATION)
    );
    let unchanged = client
        .query_one(
            "SELECT phase,catalogue_id,catalogue_checksum FROM brassclaw_monty_task_admissions WHERE run_id=$1",
            &[&pending_run],
        )
        .await
        .unwrap();
    assert_eq!(unchanged.get::<_, &str>(0), "reserved");
    assert_eq!(unchanged.get::<_, Option<Uuid>>(1), None);
    assert_eq!(unchanged.get::<_, Option<String>>(2), None);
    let withdrawn = json!({"activation_id":Uuid::new_v4(),"expected_generation":receipt["generation"],"recipes":[]});
    let withdrawal =
        publication_tests::reject_discovery_after_commit(&pool, &app, &withdrawn).await;
    assert!(catalogue.active.read().await.programs.is_empty());
    assert_eq!(
        selected.programs.len(),
        2,
        "replacement retains the original immutable graph"
    );
    // Retained integrity and eligibility for a fresh capture are different.
    // Verify the actual old graph/approvals in one real database snapshot while
    // the normal task is paused before constructing its task-local bindings.
    {
        let mut integrity_client = pool.get().await.unwrap();
        let tx = integrity_client
            .build_transaction()
            .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .unwrap();
        catalogue
            .verify_retained_selection(&tx, &selected)
            .await
            .unwrap();
        assert!(
            catalogue
                .verify_source_selection(&tx, &selected)
                .await
                .is_err()
        );
        tx.commit().await.unwrap();
    }
    release.notify_one();
    let retained_reply = pending.await.unwrap();
    assert_eq!(retained_reply.status, TurnStatus::Completed);
    assert_eq!(
        retained_reply.text.as_deref(),
        Some("retained across withdrawal")
    );
    let retained_admission = client.query_one("SELECT outcome,catalogue_id,catalogue_checksum FROM brassclaw_monty_task_admissions WHERE run_id=$1 AND phase='settled'", &[&retained_reply.run_id.as_uuid()]).await.unwrap();
    let retained_outcome: Value = retained_admission.get(0);
    assert_eq!(retained_reply.run_id.as_uuid(), pending_run);
    assert_eq!(
        retained_admission.get::<_, Option<Uuid>>(1),
        Some(selected.generation)
    );
    assert_eq!(
        retained_admission.get::<_, Option<String>>(2),
        Some(expected_catalogue_checksum)
    );
    let cleared = client
        .execute(
            "UPDATE brassclaw_monty_task_admissions SET catalogue_id=NULL,catalogue_checksum=NULL WHERE run_id=$1",
            &[&pending_run],
        )
        .await
        .unwrap_err();
    assert_eq!(
        cleared.code(),
        Some(&tokio_postgres::error::SqlState::CHECK_VIOLATION)
    );
    assert!(
        retained_outcome
            .to_string()
            .contains(&selected.generation.to_string()),
        "already captured task keeps its actual normal-match generation"
    );
    catalogue.restore_authored().await.unwrap();
    assert_eq!(
        client
            .query_one("SELECT count(*) FROM brassclaw_monty_tool_invocations", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        effects_before + 2,
        "failed activation and restore perform no Tool effects"
    );
    assert_eq!(
        call(&app, "POST", Some(&request), true).await.1["catalogue_activated"],
        false,
        "an old receipt must not republish a withdrawn generation"
    );
    let (status, reconciled) =
        publication_tests::reconcile(&app, request["activation_id"].as_str().unwrap(), true).await;
    assert_eq!(status, StatusCode::OK, "{reconciled}");
    assert_eq!(reconciled["catalogue_activated"], false);
    assert_eq!(
        json!(catalogue.active.read().await.generation),
        withdrawal["generation"]
    );
    drop(client);
    publication_tests::one_connection_reconciliation(
        &pool,
        &catalogue,
        &app,
        withdrawn["activation_id"].as_str().unwrap(),
    )
    .await;
    drop(app);
    drop(catalogue);
    shutdown_shared_runtime(runtime).await.unwrap();
    transport.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_catalogue_routing_choices_survive_restart_and_reactivation() {
    let rig = super::super::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    let root = tempfile::tempdir().unwrap();
    let input = RebornRuntimeInput::from_services(
        rig.build_input("routing-owner", root.path())
            .with_runtime_policy(local_dev_runtime_policy()),
    )
    .with_model_gateway_override(Arc::new(RecordingGateway {
        reply: "unmatched reply".into(),
        requests: Arc::new(StdMutex::new(Vec::new())),
    }))
    .with_poll_settings(PollSettings {
        interval: Duration::from_millis(10),
        max_total: RUNTIME_SEND_TIMEOUT,
    });
    let runtime = Arc::new(Box::pin(build_reborn_runtime(input)).await.unwrap());
    let catalogue = runtime.installed_catalogue.clone();
    let installed = catalogue.reply.program().inputs().instruction();
    assert!(
        !installed.association_approvals().is_empty(),
        "trusted usage must be qualified before this test"
    );
    let new_id = Uuid::new_v4();
    let original = &installed.snapshot().revisions()[&installed.recipe().uuid];
    let mut document = original.draft().document().clone();
    document["name"] = json!("authored-library-reply");
    document["mcp_call"]["name"] = json!("authored_reply");
    document["mcp_call"]["sentence"] = json!("authored reply %");
    for field in ["examples", "negative_examples"] {
        for example in document["mcp_call"][field].as_array_mut().unwrap() {
            *example = json!(
                example
                    .as_str()
                    .unwrap()
                    .replace("publish literal reply", "authored reply")
            );
        }
    }
    for field in ["success_examples", "failure_examples"] {
        for case in document["mcp_qualification"][field].as_array_mut().unwrap() {
            case["command"] = json!(
                case["command"]
                    .as_str()
                    .unwrap()
                    .replace("publish literal reply", "authored reply")
            );
        }
    }
    document["variants"][0]["intent_examples"] = json!(["authored reply %"]);
    let mut alternative = document["variants"][0].clone();
    alternative["variant_key"] = json!("alternative");
    alternative["intent_examples"] = json!(["alternative authored reply %"]);
    document["variants"]
        .as_array_mut()
        .unwrap()
        .push(alternative);
    document["input_layouts"]["alternative"] =
        document["input_layouts"][installed.variant().variant_key.as_str()].clone();
    let draft = ComponentRevisionDraft::from_json(&json!({"format":"component-revision/1","uuid":new_id,"class_code":21,"document":document,"dependencies":original.draft().dependencies(),"association":null}).to_string()).unwrap();
    let revised = PgComponentRevisionStore::new(rig.pool.clone())
        .stage(&draft, 0)
        .await
        .unwrap();
    let mut refs: Vec<_> = installed
        .snapshot()
        .revisions()
        .values()
        .filter(|r| r.reference().uuid != installed.recipe().uuid)
        .map(|r| reference(r.reference()))
        .collect();
    refs.push(reference(revised));
    let api = crate::build_webui_services(runtime.clone(), None)
        .await
        .unwrap();
    let app = crate::webui_v2_app(
        api,
        crate::WebuiServeConfig::new(
            TenantId::new(runtime.webui_tenant_id()).unwrap(),
            Arc::new(CatalogueOperator),
            Vec::new(),
        ),
    )
    .unwrap();
    let (status, initial) = call(&app, "GET", None, true).await;
    assert_eq!(status, StatusCode::OK);

    let request = json!({"activation_id":Uuid::new_v4(),"expected_generation":initial["generation"],
        "recipes":[{"recipe_id":new_id,"workflow_class":"deterministic","components":refs,"association_approvals":{}}]});
    let (status, activated) = call(&app, "POST", Some(&request), true).await;
    assert_eq!(status, StatusCode::OK, "{activated}");
    let retained = catalogue.active.read().await.clone();
    let vm = runtime.global_monty_owner.client().root_identity();
    let chat = runtime.new_conversation().await.unwrap();
    let captured = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    *catalogue.capture_gate.lock().await = Some((captured.clone(), release.clone()));
    let sending = runtime.clone();
    let conversation = chat.clone();
    let pending = tokio::spawn(async move {
        sending
            .send_user_message(&conversation, "authored reply pinned before disable")
            .await
            .unwrap()
    });
    tokio::time::timeout(Duration::from_secs(60), captured.notified())
        .await
        .unwrap();
    let reply_id = crate::installed_monty_catalogue::id("reply:recipe");
    let choices = json!([reply_id, new_id]);
    let disable = json!({"activation_id":Uuid::new_v4(),"expected_generation":activated["generation"],
        "recipes":request["recipes"],"disabled_recipe_ids":choices});
    let mut invalid = disable.clone();
    invalid["activation_id"] = json!(Uuid::new_v4());
    invalid["disabled_recipe_ids"] = json!([Uuid::new_v4()]);
    assert!(
        call(&app, "POST", Some(&invalid), true)
            .await
            .0
            .is_client_error()
    );
    invalid["disabled_recipe_ids"] = json!([reply_id, reply_id]);
    assert!(
        call(&app, "POST", Some(&invalid), true)
            .await
            .0
            .is_client_error()
    );
    let client = rig.pool.get().await.unwrap();
    client.batch_execute("CREATE FUNCTION reject_routing_publication() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'deliberate routing publication rejection'; END $$; CREATE TRIGGER reject_routing_publication BEFORE UPDATE ON brassclaw_monty_active_catalogue FOR EACH ROW EXECUTE FUNCTION reject_routing_publication();").await.unwrap();
    let rejected = call(&app, "POST", Some(&disable), true).await;
    client.batch_execute("DROP TRIGGER reject_routing_publication ON brassclaw_monty_active_catalogue; DROP FUNCTION reject_routing_publication();").await.unwrap();
    assert!(rejected.0.is_server_error(), "{rejected:?}");
    assert_eq!(
        catalogue.active.read().await.generation,
        retained.generation
    );
    assert_eq!(
        client
            .query_one(
                "SELECT catalogue_id FROM brassclaw_monty_active_catalogue WHERE singleton",
                &[]
            )
            .await
            .unwrap()
            .get::<_, Uuid>(0),
        retained.generation
    );
    assert!(!client.query_one("SELECT EXISTS(SELECT 1 FROM brassclaw_monty_catalogue_activations WHERE activation_id=$1)", &[&Uuid::parse_str(disable["activation_id"].as_str().unwrap()).unwrap()]).await.unwrap().get::<_, bool>(0));
    drop(client);
    let (status, disabled) = call(&app, "POST", Some(&disable), true).await;
    assert_eq!(status, StatusCode::OK, "{disabled}");
    verify_retained_recipe_details(
        &catalogue,
        &rig.pool,
        &app,
        runtime.webui_tenant_id(),
        new_id,
        false,
        true,
    )
    .await;
    release.notify_one();
    let old = pending.await.unwrap();
    assert_eq!(old.status, TurnStatus::Completed);
    assert_eq!(old.text.as_deref(), Some("pinned before disable"));
    assert!(retained.disabled_recipes.is_empty());
    assert_eq!(
        runtime
            .mcp_recipe_discovery()
            .snapshot()
            .unwrap()
            .tools_list(),
        json!({"tools":[]})
    );
    let mut stale = disable.clone();
    stale["activation_id"] = json!(Uuid::new_v4());
    assert_eq!(
        call(&app, "POST", Some(&stale), true).await.0,
        StatusCode::CONFLICT
    );
    assert_eq!(call(&app, "POST", Some(&disable), true).await.1, disabled);
    let projection = call(&app, "GET", None, true).await.1;
    assert_eq!(projection["selections"], request["recipes"]);
    assert_eq!(
        projection["disabled_recipe_ids"].as_array().unwrap().len(),
        2
    );
    assert_eq!(projection["packaged_recipe_ids"], json!([reply_id]));
    catalogue.restore_authored().await.unwrap();
    for command in [
        "authored reply disabled custom",
        "publish literal reply disabled builtin",
    ] {
        let result = runtime.send_user_message(&chat, command).await.unwrap();
        assert_eq!(result.status, TurnStatus::Completed);
        assert_eq!(
            result.text.as_deref(),
            Some("unmatched reply"),
            "disabled routing must not disable internal replies/history"
        );
    }
    assert_eq!(runtime.global_monty_owner.client().root_identity(), vm);
    // Withdrawal retains the stable rule. An ordinary catalogue successor that
    // omits routing choices cannot silently re-enable the returning Recipe.
    let withdraw = json!({"activation_id":Uuid::new_v4(),"expected_generation":disabled["generation"],"recipes":[]});
    let (status, withdrawn) = call(&app, "POST", Some(&withdraw), true).await;
    assert_eq!(status, StatusCode::OK, "{withdrawn}");
    assert_eq!(
        call(&app, "POST", Some(&disable), true).await.1["catalogue_activated"],
        false
    );
    let readd = json!({"activation_id":Uuid::new_v4(),"expected_generation":withdrawn["generation"],"recipes":request["recipes"]});
    let (status, readded) = call(&app, "POST", Some(&readd), true).await;
    assert_eq!(status, StatusCode::OK, "{readded}");
    assert_eq!(catalogue.active.read().await.disabled_recipes.len(), 2);
    drop(app);
    drop(catalogue);
    shutdown_shared_runtime(runtime).await.unwrap();
    // Full ordinary startup reseeds the packaged physical anchors. It must
    // reconstruct the persisted routing policy rather than re-enable them.
    let runtime = Arc::new(
        Box::pin(build_reborn_runtime(
            RebornRuntimeInput::from_services(
                rig.build_input("routing-owner", root.path())
                    .with_runtime_policy(local_dev_runtime_policy()),
            )
            .with_model_gateway_override(Arc::new(RecordingGateway {
                reply: "unmatched reply".into(),
                requests: Arc::new(StdMutex::new(Vec::new())),
            }))
            .with_poll_settings(PollSettings {
                interval: Duration::from_millis(10),
                max_total: RUNTIME_SEND_TIMEOUT,
            }),
        ))
        .await
        .unwrap(),
    );
    let owner = runtime.installed_catalogue.clone();
    assert_eq!(
        json!(owner.active.read().await.generation),
        readded["generation"]
    );
    assert_eq!(owner.active.read().await.disabled_recipes.len(), 2);
    let publication = owner.activation_status().await.unwrap().publication;
    assert_eq!(
        publication.desired_generation,
        readded["generation"].as_str().unwrap()
    );
    assert_eq!(
        publication.effective_generation,
        publication.desired_generation
    );
    assert_eq!(
        publication.discovery_effective_generation.as_deref(),
        Some(publication.desired_generation.as_str())
    );
    assert_eq!(
        publication.prefix_invalidation_id.as_deref(),
        readd["activation_id"].as_str()
    );
    assert!(!publication.pending);
    assert!(publication.prefix_rebuild_pending);
    assert_eq!(
        runtime
            .mcp_recipe_discovery()
            .snapshot()
            .unwrap()
            .tools_list(),
        json!({"tools":[]})
    );
    let chat = runtime.new_conversation().await.unwrap();
    let blocked = runtime
        .send_user_message(&chat, "authored reply after restart")
        .await
        .unwrap();
    assert_eq!(blocked.text.as_deref(), Some("unmatched reply"));
    let enable = serde_json::from_value(
        json!({"activation_id":Uuid::new_v4(),"expected_generation":readded["generation"],
        "recipes":request["recipes"],"disabled_recipe_ids":[]}),
    )
    .unwrap();
    owner
        .activate_authored("catalogue-operator", enable)
        .await
        .unwrap();
    assert!(owner.active.read().await.disabled_recipes.is_empty());
    let enabled = runtime
        .send_user_message(&chat, "authored reply explicitly enabled")
        .await
        .unwrap();
    assert_eq!(enabled.status, TurnStatus::Completed);
    assert_eq!(enabled.text.as_deref(), Some("explicitly enabled"));
    // Compatibility restoration must reproduce historical bytes, not upgrade
    // their identity by inserting the new empty routing field or current policy.
    let current = owner.active.read().await.clone();
    // Fresh tasks keep this exact old catalogue's graph semantics even when
    // today's acknowledged NEW graph admission count is smaller than it.
    let settings = runtime.webui_monty_settings_store();
    let before = settings.get("default", "default").await.unwrap();
    let mut smaller = before.execution_limits;
    smaller.max_catalogue_components_per_recipe = 1;
    let update = serde_json::from_value(
        json!({"expected_revision": before.revision, "execution_limits": smaller}),
    )
    .unwrap();
    let changed = settings
        .upsert("default", "default", &update)
        .await
        .unwrap();
    assert_eq!(
        owner.capture_task_preparation().await.unwrap().revision(),
        changed.revision
    );
    for (format, omit_later_settings) in [
        ("authored-monty-catalogue/3", true),
        ("authored-monty-catalogue/2", true),
        ("authored-monty-catalogue/2", false),
        ("authored-monty-catalogue/1", false),
    ] {
        let mut document: Value = serde_json::from_str(&current.bytes).unwrap();
        document["format"] = json!(format);
        document
            .as_object_mut()
            .unwrap()
            .remove("preparation_bytes");
        document
            .as_object_mut()
            .unwrap()
            .remove("preparation_checksum");
        if !format.ends_with("/3") {
            document
                .as_object_mut()
                .unwrap()
                .remove("disabled_recipe_ids");
        }
        if omit_later_settings {
            // These settings were added after retained preparation policies.
            // Their serde defaults must not insert new fields into old bytes.
            let policy = document["preparation_policy"].as_object_mut().unwrap();
            for key in [
                "default_memory_tree_depth",
                "max_memory_tree_depth",
                "max_coding_read_bytes",
                "max_coding_write_bytes",
                "max_coding_patch_bytes",
                "default_coding_read_lines",
                "max_coding_directory_entries",
                "default_coding_directory_depth",
                "default_coding_max_results",
                "max_coding_output_bytes",
                "default_coding_head_lines",
                "max_coding_scan_bytes",
                "max_coding_visited_entries",
                "max_coding_diff_input_bytes",
                "max_coding_diff_preview_bytes",
                "coding_diff_context_lines",
            ] {
                assert!(policy.remove(key).is_some());
            }
        }
        if format.ends_with("/1") {
            document
                .as_object_mut()
                .unwrap()
                .remove("preparation_policy");
        }
        let bytes = document.to_string();
        use sha2::{Digest, Sha256};
        let checksum = hex::encode(Sha256::digest(bytes.as_bytes()));
        let generation = crate::installed_monty_catalogue::id(&checksum);
        let mut client = rig.pool.get().await.unwrap();
        let tx = client.transaction().await.unwrap();
        tx.execute("INSERT INTO brassclaw_monty_boot_catalogues(catalogue_id,catalogue_bytes,checksum) VALUES($1,$2,$3)", &[&generation,&bytes,&checksum]).await.unwrap();
        tx.execute(
            "UPDATE brassclaw_monty_active_catalogue SET catalogue_id=$1,activation_id=NULL WHERE singleton",
            &[&generation],
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
        drop(client);
        owner.restore_authored().await.unwrap();
        let restored = owner.active.read().await.clone();
        assert_eq!(restored.generation, generation);
        assert_eq!(restored.bytes, bytes);
        assert!(
            owner
                .activation_status()
                .await
                .unwrap()
                .publication
                .prefix_invalidation_id
                .is_none(),
            "historical fixtures must not acquire fabricated invalidation provenance"
        );
        assert!(restored.disabled_recipes.is_empty());
        let reply = runtime
            .send_user_message(&chat, "authored reply from historical policy")
            .await
            .unwrap();
        assert_eq!(reply.status, TurnStatus::Completed);
        assert_eq!(reply.text.as_deref(), Some("from historical policy"));
        let retained = rig.pool.get().await.unwrap().query_one(
            "SELECT catalogue_id,catalogue_checksum FROM brassclaw_monty_task_admissions WHERE run_id=$1 AND phase='settled'",
            &[&reply.run_id.as_uuid()],
        ).await.unwrap();
        assert_eq!(retained.get::<_, Option<Uuid>>(0), Some(generation));
        assert_eq!(retained.get::<_, Option<String>>(1), Some(checksum));
    }
    let provider_tenant = runtime.webui_tenant_id().to_owned();
    drop(owner);
    shutdown_shared_runtime(runtime).await.unwrap();
    // Real production gateway on restart, with both optional role selections
    // invalid. Approved deterministic routing must remain available without a
    // mock model or a newly authored component; model-dependent work must fail.
    crate::db_config::save_config_changes(
        &rig.pool,
        &provider_tenant,
        &[
            ("llm.default.provider_id", Some("missing-startup-primary")),
            ("llm.sempai.provider_id", Some("missing-startup-sempai")),
        ],
        crate::db_config::ConfigWriteContext::Operator,
    )
    .await
    .unwrap();
    let input = RebornRuntimeInput::from_services(
        rig.build_input("routing-owner", root.path())
            .with_runtime_policy(local_dev_runtime_policy()),
    )
    .with_poll_settings(PollSettings {
        interval: Duration::from_millis(10),
        max_total: RUNTIME_SEND_TIMEOUT,
    });
    let runtime = build_reborn_runtime(input).await.unwrap();
    assert_eq!(runtime.webui_tenant_id(), provider_tenant);
    let chat = runtime.new_conversation().await.unwrap();
    let root_identity = runtime.global_monty_owner.client().root_identity();
    let reply = runtime
        .send_user_message(&chat, "authored reply provider-free after restart")
        .await
        .unwrap();
    assert_eq!(reply.status, TurnStatus::Completed);
    assert_eq!(reply.text.as_deref(), Some("provider-free after restart"));
    let outcome: Value = rig.pool.get().await.unwrap().query_one(
        "SELECT outcome FROM brassclaw_monty_task_admissions WHERE run_id=$1 AND phase='settled'",
        &[&reply.run_id.as_uuid()],
    ).await.unwrap().get(0);
    assert_eq!(outcome["execution"]["model_exchange_count"], 0);
    assert!(
        outcome["execution"]["all_selected_recipes_complete"]
            .as_bool()
            .unwrap()
    );
    let denied = runtime
        .send_user_message(&chat, "unmatched startup model request")
        .await
        .unwrap();
    assert_eq!(denied.status, TurnStatus::Failed);
    assert!(denied.text.is_none());
    let denied_outcome: Value = rig.pool.get().await.unwrap().query_one(
        "SELECT outcome FROM brassclaw_monty_task_admissions WHERE run_id=$1 AND phase='settled'",
        &[&denied.run_id.as_uuid()],
    ).await.unwrap().get(0);
    // This observation counts entering the host port, before preparation, not
    // HTTP submissions. Preserve the denied attempt instead of hiding it.
    assert_eq!(denied_outcome["execution"]["model_exchange_count"], 1);
    assert_eq!(denied_outcome["execution"]["capability_dispatch_count"], 0);
    let selected: Value = rig
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT task_model_selection FROM brassclaw_monty_task_admissions WHERE run_id=$1",
            &[&denied.run_id.as_uuid()],
        )
        .await
        .unwrap()
        .get(0);
    for role in ["kohai", "sempai"] {
        assert_eq!(selected["selection"]["roles"][role]["state"], "unavailable");
    }
    assert_eq!(
        runtime.global_monty_owner.client().root_identity(),
        root_identity
    );
    runtime.shutdown().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_catalogue_matching_retains_more_than_eight_thousand_templates() {
    let rig = super::super::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    let root = tempfile::tempdir().unwrap();
    let input = RebornRuntimeInput::from_services(
        rig.build_input("eligibility-capacity-owner", root.path())
            .with_runtime_policy(local_dev_runtime_policy()),
    )
    .with_model_gateway_override(Arc::new(RecordingGateway {
        reply: "unmatched reply".into(),
        requests: Arc::new(StdMutex::new(Vec::new())),
    }))
    .with_poll_settings(PollSettings {
        interval: Duration::from_millis(10),
        max_total: RUNTIME_SEND_TIMEOUT,
    });
    let runtime = Arc::new(Box::pin(build_reborn_runtime(input)).await.unwrap());
    let catalogue = runtime.installed_catalogue.clone();
    let installed = catalogue.reply.program().inputs().instruction();
    assert!(
        !installed.association_approvals().is_empty(),
        "trusted usage must be qualified before this test"
    );
    let new_id = Uuid::new_v4();
    let original = &installed.snapshot().revisions()[&installed.recipe().uuid];
    let mut document = original.draft().document().clone();
    document["name"] = json!("authored-library-reply");
    document["mcp_call"]["name"] = json!("authored_reply");
    document["mcp_call"]["sentence"] = json!("authored reply %");
    for field in ["examples", "negative_examples"] {
        for example in document["mcp_call"][field].as_array_mut().unwrap() {
            *example = json!(
                example
                    .as_str()
                    .unwrap()
                    .replace("publish literal reply", "authored reply")
            );
        }
    }
    for field in ["success_examples", "failure_examples"] {
        for case in document["mcp_qualification"][field].as_array_mut().unwrap() {
            case["command"] = json!(
                case["command"]
                    .as_str()
                    .unwrap()
                    .replace("publish literal reply", "authored reply")
            );
        }
    }
    document["variants"][0]["intent_examples"] = json!(["authored reply %", "authored reply %"]);
    let mut alternative = document["variants"][0].clone();
    alternative["variant_key"] = json!("alternative");
    alternative["intent_examples"] = json!(["alternative authored reply %"]);
    document["variants"]
        .as_array_mut()
        .unwrap()
        .push(alternative);
    document["input_layouts"]["alternative"] =
        document["input_layouts"][installed.variant().variant_key.as_str()].clone();
    let draft = ComponentRevisionDraft::from_json(&json!({"format":"component-revision/1","uuid":new_id,"class_code":21,"document":document,"dependencies":original.draft().dependencies(),"association":null}).to_string()).unwrap();
    let revised = PgComponentRevisionStore::new(rig.pool.clone())
        .stage(&draft, 0)
        .await
        .unwrap();
    let mut refs: Vec<_> = installed
        .snapshot()
        .revisions()
        .values()
        .filter(|r| r.reference().uuid != installed.recipe().uuid)
        .map(|r| reference(r.reference()))
        .collect();
    refs.push(reference(revised));
    let api = crate::build_webui_services(runtime.clone(), None)
        .await
        .unwrap();
    let app = crate::webui_v2_app(
        api,
        crate::WebuiServeConfig::new(
            TenantId::new(runtime.webui_tenant_id()).unwrap(),
            Arc::new(CatalogueOperator),
            Vec::new(),
        ),
    )
    .unwrap();
    let (status, initial) = call(&app, "GET", None, true).await;
    assert_eq!(status, StatusCode::OK);

    // Lock checksum compatibility with the previous reader, including every
    // input class and a corrupt nonpreferred row. No task/review verdict is made.
    let mut connection = rig.pool.get().await.unwrap();
    let tx = connection
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
        .start()
        .await
        .unwrap();
    let scope = &catalogue.qualification_scope;
    // A real retained instruction with duplicate aliases publishes one physical
    // row, and repeated installation publication preserves operator-owned data.
    // This fixture rolls back before the unchanged 9000-template activation.
    let mut selected_refs: Vec<_> = installed
        .snapshot()
        .revisions()
        .values()
        .filter(|revision| revision.reference().uuid != installed.recipe().uuid)
        .map(|revision| revision.reference())
        .collect();
    selected_refs.push(revised);
    let snapshot = PgComponentRevisionStore::read_exact_in_transaction(
        &tx,
        &[new_id],
        &selected_refs,
        brassclaw_skills::revision_store::SnapshotReadLimits::legacy_graph(),
    )
    .await
    .unwrap();
    let duplicate = brassclaw_engine::memory::retained_instruction::compile_retained_recipe(
        Arc::new(snapshot),
        new_id,
        &installed.variant().variant_key,
        brassclaw_engine::memory::retained_instruction::WorkflowClass::Deterministic,
    )
    .unwrap();
    use brassclaw_engine::memory::intent_system::seed_retained_recipe_intents_in_transaction;
    seed_retained_recipe_intents_in_transaction(&tx, scope, &duplicate)
        .await
        .unwrap();
    let seeded = tx
        .query(
            "SELECT id FROM reborn_intent_inputs WHERE component_id=$1",
            &[&new_id],
        )
        .await
        .unwrap();
    assert_eq!(seeded.len(), 1, "duplicate aliases share one conflict key");
    let seeded_id: Uuid = seeded[0].get(0);
    tx.execute("UPDATE reborn_intent_inputs SET source='learned_user',score=7,needs_review=true,step_link='operator-link',is_template=false,template_prefix=NULL,template_suffix=NULL WHERE id=$1", &[&seeded_id]).await.unwrap();
    seed_retained_recipe_intents_in_transaction(&tx, scope, &duplicate)
        .await
        .unwrap();
    let kept = tx.query_one("SELECT source,score,needs_review,step_link,is_template,template_prefix,template_suffix FROM reborn_intent_inputs WHERE id=$1", &[&seeded_id]).await.unwrap();
    assert_eq!(kept.get::<_, String>(0), "learned_user");
    assert_eq!(kept.get::<_, i32>(1), 7);
    assert!(kept.get::<_, bool>(2));
    assert_eq!(kept.get::<_, String>(3), "operator-link");
    assert!(!kept.get::<_, bool>(4));
    assert!(kept.get::<_, Option<String>>(5).is_none());
    assert!(kept.get::<_, Option<String>>(6).is_none());
    let route = &installed.variant().intent_examples[0];
    tx.execute("INSERT INTO reborn_intent_inputs(tenant_id,user_id,agent_id,project_id,input_text,input_class,component_id,component_class_code,source,needs_review,step_link,is_template,template_prefix,template_suffix) SELECT tenant_id,user_id,agent_id,project_id,input_text,1,component_id,component_class_code,source,needs_review,step_link,is_template,template_prefix,template_suffix FROM reborn_intent_inputs WHERE tenant_id=$1 AND user_id=$2 AND agent_id=$3 AND project_id=$4 AND component_id=$5 AND input_text=$6 AND input_class=2", &[&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id,&installed.recipe().uuid,&route]).await.unwrap();
    // The single physical read also sees unselected links/aliases. Their bad
    // anchors must not enter this selected variant's unchanged checksum proof.
    tx.execute("INSERT INTO reborn_intent_inputs(tenant_id,user_id,agent_id,project_id,input_text,input_class,component_id,component_class_code,source,needs_review,step_link,is_template,template_prefix,template_suffix) SELECT tenant_id,user_id,agent_id,project_id,input_text,v.class,component_id,component_class_code,source,needs_review,v.link,false,NULL,NULL FROM reborn_intent_inputs CROSS JOIN (VALUES(3::smallint,'unselected-link'::text),(4::smallint,NULL::text)) v(class,link) WHERE tenant_id=$1 AND user_id=$2 AND agent_id=$3 AND project_id=$4 AND component_id=$5 AND input_text=$6 AND input_class=2", &[&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id,&installed.recipe().uuid,&route]).await.unwrap();
    tx.execute("INSERT INTO reborn_intent_inputs(tenant_id,user_id,agent_id,project_id,input_text,input_class,component_id,component_class_code,source,needs_review,step_link,is_template,template_prefix,template_suffix) SELECT tenant_id,user_id,agent_id,project_id,input_text || ' unselected alias',input_class,component_id,component_class_code,source,needs_review,step_link,false,NULL,NULL FROM reborn_intent_inputs WHERE tenant_id=$1 AND user_id=$2 AND agent_id=$3 AND project_id=$4 AND component_id=$5 AND input_text=$6 AND input_class=2", &[&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id,&installed.recipe().uuid,&route]).await.unwrap();
    let mut expected = std::collections::BTreeMap::new();
    // The previous checksum document covered every alias, not only the primary
    // public command. Read its complete small packaged set in this same snapshot
    // as an independent compatibility reference for the new batched reader.
    for template in &installed.variant().intent_examples {
        let (prefix, suffix) =
            brassclaw_engine::memory::template_extractor::parse_template(template).unwrap();
        let rows = tx.query("SELECT input_class FROM reborn_intent_inputs WHERE tenant_id=$1 AND user_id=$2 AND agent_id=$3 AND project_id=$4 AND component_id=$5 AND component_class_code=21 AND step_link=$6 AND input_text=$7 AND needs_review=false ORDER BY input_class", &[&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id,&installed.recipe().uuid,&installed.variant().step_link,&template]).await.unwrap();
        assert!(!rows.is_empty());
        expected.insert(format!("{}:selected:{template}",installed.recipe().uuid),json!({"step_link":installed.variant().step_link,
            "is_template":true,"prefix":prefix,"suffix":suffix,"classes":rows.iter().map(|r|r.get::<_,i16>(0)).collect::<Vec<_>>()}));
    }
    use sha2::{Digest, Sha256};
    let checksum = hex::encode(Sha256::digest(serde_json::to_vec(&expected).unwrap()));
    assert_eq!(
        crate::mcp_command_qualification::verify_routing_metadata(&tx, scope, &[installed])
            .await
            .unwrap(),
        checksum
    );
    tx.execute("UPDATE reborn_intent_inputs SET template_prefix='corrupt' WHERE tenant_id=$1 AND user_id=$2 AND agent_id=$3 AND project_id=$4 AND component_id=$5 AND input_text=$6 AND input_class=1", &[&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id,&installed.recipe().uuid,&route]).await.unwrap();
    assert!(matches!(
        crate::mcp_command_qualification::verify_routing_metadata(&tx, scope, &[installed]).await,
        Err(crate::mcp_recipe_catalogue::McpDiscoveryError::Unqualified)
    ));
    tx.execute("DELETE FROM reborn_intent_inputs WHERE tenant_id=$1 AND user_id=$2 AND agent_id=$3 AND project_id=$4 AND component_id=$5", &[&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id,&installed.recipe().uuid]).await.unwrap();
    assert!(matches!(
        crate::mcp_command_qualification::verify_routing_metadata(&tx, scope, &[installed]).await,
        Err(crate::mcp_recipe_catalogue::McpDiscoveryError::Unqualified)
    ));
    tx.rollback().await.unwrap();
    drop(connection);
    let mut larger = original.draft().document().clone();
    larger["name"] = json!("large-matching-catalogue");
    larger.as_object_mut().unwrap().remove("mcp_call");
    larger.as_object_mut().unwrap().remove("mcp_qualification");
    larger["variants"][0]["intent_examples"] = json!(
        (0..9_000)
            .map(|i| format!("capacity fixture {i} %"))
            .collect::<Vec<_>>()
    );
    let draft = ComponentRevisionDraft::from_json(&json!({"format":"component-revision/1","uuid":new_id,
        "class_code":21,"document":larger,"dependencies":original.draft().dependencies(),"association":null}).to_string()).unwrap();
    let replacement = PgComponentRevisionStore::new(rig.pool.clone())
        .stage(&draft, 1)
        .await
        .unwrap();
    for selected in &mut refs {
        if selected["uuid"] == json!(new_id) {
            *selected = reference(replacement);
        }
    }
    let request = json!({"activation_id":Uuid::new_v4(),"expected_generation":initial["generation"],
        "recipes":[{"recipe_id":new_id,"workflow_class":"deterministic","components":refs,"association_approvals":{}}]});
    let (status, receipt) = call(&app, "POST", Some(&request), true).await;
    if status != StatusCode::OK {
        // Distinguish a rejected activation from postcommit discovery failure.
        // These are observations only; never retry publication or turn the
        // original HTTP failure into success while gathering its diagnostics.
        let activation = Uuid::parse_str(request["activation_id"].as_str().unwrap()).unwrap();
        let client = rig.pool.get().await.unwrap();
        let observed = client.query_one(
            "SELECT (SELECT count(*) FROM brassclaw_monty_catalogue_activations WHERE activation_id=$1),
             (SELECT count(*) FROM reborn_intent_inputs WHERE component_id=$2),
             (SELECT catalogue_id FROM brassclaw_monty_active_catalogue WHERE singleton)",
            &[&activation, &new_id],
        ).await;
        drop(client);
        let runtime_generation = catalogue.active.read().await.generation;
        match observed {
            Ok(row) => eprintln!(
                "large catalogue activation: committed_records={}, intent_rows={}, stored_generation={:?}, runtime_generation={}",
                row.get::<_, i64>(0),
                row.get::<_, i64>(1),
                row.get::<_, Option<Uuid>>(2),
                runtime_generation,
            ),
            Err(error) => eprintln!(
                "large catalogue failure-state read failed: {error}; sqlstate={:?}",
                error.code().map(|code| code.code()),
            ),
        }
    }
    assert_eq!(status, StatusCode::OK, "{receipt}");
    let client = rig.pool.get().await.unwrap();
    assert_eq!(
        client
            .query_one(
                "SELECT count(*) FROM reborn_intent_inputs WHERE component_id=$1",
                &[&new_id]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        9_000
    );
    let chat = runtime.new_conversation().await.unwrap();
    let vm = runtime.global_monty_owner.client().root_identity();
    for index in [0, 4_096, 8_192, 8_999] {
        let expected = format!("exact value {index} ü '{{literal}}'");
        let reply = runtime
            .send_user_message(&chat, &format!("capacity fixture {index} {expected}"))
            .await
            .unwrap();
        assert_eq!(reply.status, TurnStatus::Completed);
        assert_eq!(reply.text.as_deref(), Some(expected.as_str()));
        let outcome: Value = client.query_one("SELECT outcome FROM brassclaw_monty_task_admissions WHERE run_id=$1 AND phase='settled'", &[&reply.run_id.as_uuid()]).await.unwrap().get(0);
        assert!(outcome.to_string().contains(&new_id.to_string()));
    }
    assert_eq!(runtime.global_monty_owner.client().root_identity(), vm);
    drop(client);
    drop(app);
    drop(catalogue);
    shutdown_shared_runtime(runtime).await.unwrap();
}

#[path = "component_deployment_tests.rs"]
mod component_deployment_tests;

// Reuses actual already-published catalogue fixtures and their HTTP facade.
// A mutable legacy row and an allocated successor are NOT the active selection.
async fn verify_retained_recipe_details(
    catalogue: &Arc<crate::installed_monty_catalogue::InstalledMontyCatalogue>,
    pool: &Arc<brassclaw_pg::PgPool>,
    app: &axum::Router,
    tenant: &str,
    id: Uuid,
    allocate_successor: bool,
    disabled: bool,
) {
    let view = catalogue.active.read().await.clone();
    let programs: Vec<_> = view
        .programs
        .iter()
        .filter(|p| p.program().inputs().instruction().recipe().uuid == id)
        .collect();
    assert!(!programs.is_empty());
    let client = pool.get().await.unwrap();
    client.execute("INSERT INTO reborn_recipes(id,tenant_id,user_id,agent_id,project_id,name,description,steps,class_code,variants) VALUES($1,$2,'catalogue-operator','default','default',$3,'editable legacy row; not retained selection',$4,21,$5)", &[&id,&tenant,&format!("legacy-detail-{id}"),&json!({"llm_call_required":false}),&json!([{"variant_key":"legacy-only"}])]).await.unwrap();
    drop(client);
    let settings = format!("/api/settings/recipes/{id}");
    let recipe = format!("/api/webchat/v2/recipes/default/{id}");
    for path in [&settings, &recipe] {
        assert_eq!(
            component_deployment_tests::at(app, "GET", path, None, false)
                .await
                .0,
            StatusCode::UNAUTHORIZED
        );
    }
    let (status, settings_view) =
        component_deployment_tests::at(app, "GET", &settings, None, true).await;
    assert_eq!(status, StatusCode::OK, "{settings_view}");
    let (status, recipe_view) =
        component_deployment_tests::at(app, "GET", &recipe, None, true).await;
    assert_eq!(status, StatusCode::OK, "{recipe_view}");
    assert_eq!(
        settings_view["component"]["description"],
        "editable legacy row; not retained selection"
    );
    assert_eq!(
        recipe_view["recipe"]["description"],
        settings_view["component"]["description"]
    );
    let projected = &settings_view["component"]["retained_catalogue"];
    assert_eq!(
        *projected, recipe_view["recipe"]["retained_catalogue"],
        "both actual HTTP ports reuse the SAME native projector"
    );
    assert_eq!(projected["generation"], view.generation.to_string());
    let selections = projected["selections"].as_array().unwrap();
    let revisions: std::collections::BTreeSet<_> = programs
        .iter()
        .map(|program| {
            let r = program.program().inputs().instruction().recipe();
            (r.version, r.checksum)
        })
        .collect();
    assert_eq!(
        selections.len(),
        revisions.len(),
        "separate exact revisions, originals not duplicated per variant"
    );
    assert_eq!(
        selections
            .iter()
            .map(|entry| entry["variants"].as_array().unwrap().len())
            .sum::<usize>(),
        programs.len()
    );
    for program in &programs {
        let instruction = program.program().inputs().instruction();
        let reference = instruction.recipe();
        let original = &instruction.snapshot().revisions()[&id];
        let expected_version = reference.version.to_string();
        let actual = selections
            .iter()
            .find(|entry| {
                entry["reference"]["version"].as_str() == Some(expected_version.as_str())
                    && entry["reference"]["checksum"] == hex::encode(reference.checksum)
            })
            .unwrap();
        assert_eq!(actual["reference"]["uuid"], id.to_string());
        assert_eq!(actual["component_bytes"], original.draft().exact_bytes());
        assert_eq!(
            actual["declaration_present"],
            original
                .draft()
                .document()
                .get("model_input_bindings")
                .is_some()
        );
        let variant = actual["variants"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["variant_key"] == instruction.variant().variant_key)
            .unwrap();
        assert_eq!(variant["step_link"], json!(instruction.variant().step_link));
        assert_eq!(variant["routing_enabled"], !disabled);
        assert_eq!(
            variant["model_input"],
            serde_json::to_value(instruction.model_input()).unwrap()
        );
    }
    if allocate_successor {
        let instruction = programs[0].program().inputs().instruction();
        let original = &instruction.snapshot().revisions()[&id];
        let mut document = original.draft().document().clone();
        document["description"] = json!("allocated only; never activated");
        let draft=ComponentRevisionDraft::from_json(&json!({"format":"component-revision/1","uuid":id,"class_code":21,"document":document,"dependencies":original.draft().dependencies(),"association":null}).to_string()).unwrap();
        let next = PgComponentRevisionStore::new(pool.clone())
            .stage(&draft, original.reference().version)
            .await
            .unwrap();
        assert!(next.version > original.reference().version);
        for (path, field) in [(&settings, "component"), (&recipe, "recipe")] {
            let (status, after) =
                component_deployment_tests::at(app, "GET", path, None, true).await;
            assert_eq!(status, StatusCode::OK, "{after}");
            assert_eq!(
                after[field]["retained_catalogue"], *projected,
                "allocated successor cannot silently replace current exact pins"
            );
        }
    }
    let none = catalogue
        .retained_recipe_detail(Uuid::new_v4())
        .await
        .unwrap();
    assert_eq!(none["generation"], view.generation.to_string());
    assert!(
        none["selections"].as_array().unwrap().is_empty(),
        "unselected UUID has no synthetic Default"
    );
}
