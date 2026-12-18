//! Actual independently admitted Case originals must fit the complete plan
//! projection together. Individual success never proves aggregate capacity.
use super::*;
use brassclaw_product_workflow::{PureBehaviorCase, SubmitPureBehaviorPlanRequest};
use std::collections::BTreeMap;

fn candidate(id: Uuid, strings: bool, escaped: bool) -> String {
    let content = if escaped {
        "def produce(inputs):\n    return '\"' * inputs['size']\n"
    } else if strings {
        "def produce(inputs):\n    return 'x' * inputs['size']\n"
    } else {
        "def produce(inputs):\n    return list(range(inputs['size']))\n"
    };
    let result = if strings {
        json!({"type":"string"})
    } else {
        json!({"type":"list","items":{"type":"integer"}})
    };
    json!({"format":"component-revision/1","uuid":id,"class_code":22,"dependencies":[],"association":null,
        "document":{"name":"Original aggregate capacity fixture","description":"Produce the declared amount of typed data",
        "content":content,"input_contract":{"size":{"type":"integer","required":true,"checks":[{"kind":"min","value":0}]}},
        "result_contract":result,"includes":[],"dependency_registry":null,
        "preload":{"format":"python-preload/2","exports":{"produce":{"symbol":"produce","parameters":["inputs"],"mapping":true}},
        "private_functions":{},"constants":[],"imports":[],"dependencies":[],"default_export":"produce"}}}).to_string()
}

pub(super) async fn set_limits(
    runtime: &RebornRuntime,
    limits: brassclaw_host_api::MontyExecutionLimits,
) {
    let store = runtime.webui_monty_settings_store();
    let before = store.get("default", "default").await.unwrap();
    let update = serde_json::from_value(json!({
        "expected_revision":before.revision,"execution_limits":limits
    }))
    .unwrap();
    store.upsert("default", "default", &update).await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_original_behavior_plan_bounds_complete_case_sets_before_copying() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    let home = tempfile::tempdir().unwrap();
    let runtime = start(&rig, home.path()).await;
    let api = product_api(&runtime);
    let baseline = runtime
        .webui_monty_settings_store()
        .get("default", "default")
        .await
        .unwrap();
    let mut original = baseline.execution_limits;
    // This case inspects many genuine originals in one coherent read. Its own
    // temporary fixture's explicit DB deadline is independent of data capacity.
    original.resource_store_timeout_millis = 10_000;
    set_limits(&runtime, original).await;
    for mode in 0..5 {
        eprintln!("Original aggregate capacity scenario {mode}");
        let strings = (1..=3).contains(&mode);
        let escaped = mode == 2;
        let component = Uuid::new_v4();
        let (submission, _) =
            original_source_bytes(&runtime, component, candidate(component, strings, escaped))
                .await;
        let source = api
            .prepare_pure_behavior_plan(caller(&runtime), &submission.to_string())
            .await
            .unwrap();
        let mut captured = original;
        if strings {
            captured.max_value_bytes = 2 * 1024 * 1024;
        } else {
            captured.max_value_nodes = 1024;
        }
        set_limits(&runtime, captured).await;
        let policy = runtime
            .installed_catalogue
            .capture_task_preparation()
            .await
            .unwrap();
        let limits = crate::pg_review_admission_source::validator_input_limits(&policy);
        let sizes = match mode {
            0 => vec![700, 701],
            1 => (100_000..100_024).collect::<Vec<_>>(),
            2 => (100_000..100_006).collect::<Vec<_>>(),
            3 => vec![2_100_000],
            _ => vec![490, 491],
        };
        let request = SubmitPureBehaviorPlanRequest {
            plan_id: Uuid::new_v4().to_string(), submission_id: submission.to_string(),
            source_view_checksum: source.source_view_checksum,
            exports: BTreeMap::from([("produce".into(), sizes.iter().map(|size| PureBehaviorCase {
                categories: vec!["valid".into()],
                explanation: "Observe the complete actual value; the deliberately different short expectation grants no approval".into(),
                inputs: json!({"size":size}),
                expected: json!({"kind":"return","value":if strings {json!("")}else{json!([])}}),
            }).collect())]),
        };
        let plan = api
            .submit_pure_behavior_plan(caller(&runtime), request, None)
            .await
            .unwrap();
        assert!(plan.comparison_inputs.is_none());
        // The independent public Case surface can capture today's wider
        // preparation after reservation. Do not borrow finished cases: every
        // original here is newly admitted after its immutable plan exists.
        set_limits(&runtime, original).await;
        let ids = plan
            .cases
            .iter()
            .map(|c| Uuid::parse_str(&c.case_id).unwrap())
            .collect::<Vec<_>>();
        let mut waiters = Vec::new();
        for (id, size) in ids.iter().zip(&sizes) {
            waiters.push(
                runtime
                    .monty_test_controls
                    .0
                    .private_completion_waiter(TurnRunId::from_uuid(*id))
                    .unwrap(),
            );
            submit_case(&runtime, *id, submission, "produce", &json!({"size":size}))
                .await
                .unwrap();
        }
        for waiter in waiters {
            let completed = tokio::time::timeout(WATCHDOG, waiter.wait()).await;
            if completed.is_err() {
                eprintln!("Original aggregate completion expired in scenario {mode}");
                crate::runtime::test_pg::describe_private_timeout(&rig.pool, &ids).await;
            }
            completed.unwrap().unwrap();
        }
        let mut projected = Vec::new();
        for (id, size) in ids.iter().zip(&sizes) {
            let view = tokio::time::timeout(WATCHDOG, async {
                loop {
                    let view = api
                        .get_original_pure_case(caller(&runtime), &id.to_string())
                        .await
                        .unwrap();
                    match &view.status {
                        OriginalPureCaseStatus::Settled => break view,
                        OriginalPureCaseStatus::TechnicalFailure
                        | OriginalPureCaseStatus::Cancelled
                        | OriginalPureCaseStatus::ReconciliationRequired => {
                            panic!("genuine case failed before aggregate observation")
                        }
                        _ => tokio::task::yield_now().await,
                    }
                }
            })
            .await
            .unwrap();
            let parsed = brassclaw_skills::value_contract::strict_json(
                view.observation_bytes.as_ref().unwrap(),
                limits,
            );
            if mode == 3 {
                assert!(
                    parsed.is_err(),
                    "wider admitted case exceeds the original plan record capacity"
                );
                continue;
            }
            let observation = parsed.unwrap();
            let value = &observation["outcome"]["value"];
            assert_eq!(
                if strings {
                    value.as_str().unwrap().len()
                } else {
                    value.as_array().unwrap().len()
                },
                *size
            );
            projected.push(json!({"case_id":id,"export":"produce","inputs":{"size":size},"outcome":observation["outcome"]}));
        }
        let aggregate = serde_json::to_string(&projected).unwrap();
        match mode {
            0 => {
                assert!(aggregate.len() < limits.max_bytes);
                assert!(brassclaw_skills::value_contract::strict_json(&aggregate, limits).is_err());
            }
            1 => assert!(aggregate.len() > limits.max_bytes),
            2 => {
                // The aggregate itself fits. Its actual string-valued consumer
                // envelope expands escaping and must be refused separately.
                assert!(brassclaw_skills::value_contract::strict_json(&aggregate, limits).is_ok());
                assert!(
                    serde_json::to_string(&json!({"observations_json":aggregate}))
                        .unwrap()
                        .len()
                        > limits.max_bytes
                );
            }
            4 => {
                assert!(brassclaw_skills::value_contract::strict_json(&aggregate, limits).is_ok());
                let source_view: Value = serde_json::from_str(&source.source_view_bytes).unwrap();
                let wire = json!({"format":"pure-behavior-observations/1",
                    "subject_checksum": source_view["subject"]["subject_checksum"],
                    "candidate": source_view["subject"]["candidate"]["reference"],
                    "cases": projected})
                .to_string();
                assert!(wire.len() < limits.max_bytes);
                assert!(
                    brassclaw_skills::value_contract::strict_json(&wire, limits).is_err(),
                    "the full inner envelope, including its keys, must exceed the node bound"
                );
            }
            _ => {}
        }
        let client = rig.pool.get().await.unwrap();
        let record_max: i64 = client.query_one("SELECT max(bytes) FROM (
            SELECT octet_length(case_bytes)::bigint AS bytes FROM reborn_original_pure_cases WHERE case_id=ANY($1)
            UNION ALL SELECT octet_length(execution_bytes)::bigint FROM reborn_original_pure_case_executions WHERE case_id=ANY($1)
            UNION ALL SELECT octet_length(observation_bytes)::bigint FROM reborn_original_pure_case_observations WHERE case_id=ANY($1)
            UNION ALL SELECT octet_length(native_receipts_bytes)::bigint FROM reborn_original_pure_case_observations WHERE case_id=ANY($1)
            UNION ALL SELECT sum(octet_length(receipt_bytes)) FROM reborn_original_pure_case_native_receipts WHERE case_id=ANY($1) GROUP BY case_id
        ) sizes", &[&ids]).await.unwrap().get(0);
        if mode == 3 {
            assert!(record_max as u64 > captured.max_value_bytes);
        } else {
            assert!(
                record_max as u64 <= captured.max_value_bytes,
                "every individual original must fit; this exercises aggregate/envelope refusal"
            );
        }
        drop(client);
        for _ in 0..2 {
            assert!(
                api.get_pure_behavior_plan(caller(&runtime), &plan.plan_id)
                    .await
                    .is_err()
            );
        }
        let client = rig.pool.get().await.unwrap();
        let counts = client
            .query_one(
                "SELECT
            (SELECT count(*) FROM reborn_original_pure_case_settlements WHERE case_id=ANY($1)),
            (SELECT count(*) FROM brassclaw_monty_tool_invocations WHERE run_id=ANY($1)),
            (SELECT count(*) FROM reborn_pure_component_approvals WHERE root_id=$2)",
                &[&ids, &component],
            )
            .await
            .unwrap();
        assert_eq!(counts.get::<_, i64>(0), ids.len() as i64);
        assert_eq!(
            counts.get::<_, i64>(1),
            ids.len() as i64,
            "metadata retries must not replay cases"
        );
        assert_eq!(counts.get::<_, i64>(2), 0);
        let bytes: String = client
            .query_one(
                "SELECT plan_bytes FROM reborn_pure_behavior_plans WHERE plan_id=$1",
                &[&Uuid::parse_str(&plan.plan_id).unwrap()],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(bytes, plan.plan_bytes);
        drop(client);
    }
    runtime.shutdown().await.unwrap();
}
