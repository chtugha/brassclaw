//! Actual immutable-draft -> contained inspection -> structural Q1 persistence.
//! Actual observed behavior and explicit human decisions are retained separately.
//! No catalogue activation or whole-workflow completion is invented.

use std::{collections::BTreeMap, sync::Arc};

use async_trait::async_trait;

use brassclaw_engine::executor::{
    retained_recipe::{
        RetainedProgram, RetainedRecipeExecution, RetainedStepFailure, RetainedToolInvocation,
        RetainedToolPort,
    },
    retained_source::{InspectedRetainedProgram, RetainedSourceError},
};
use brassclaw_host_api::{
    CapabilityId, CapabilitySet, ExecutionContext, ExtensionId, MountView, ResourceEstimate,
    RuntimeKind, TrustClass, UserId,
};
use brassclaw_host_runtime::{
    RetainedFirstPartyCapability, RuntimeCapabilityOutcome, RuntimeCapabilityRequest,
};
use brassclaw_monty_host::{
    process::{PortAnswer, ProcessBoundary, ProcessSnapshot, TaskHandle, WorkerCommand},
    transport_actor::{ActorLimits, TransportClient, TransportOwner},
};
use brassclaw_skills::{
    component_revision::ComponentRevisionDraft,
    revision_store::{PgComponentRevisionStore, SnapshotReadLimits},
};
use brassclaw_turns::{GetRunStateRequest, TurnStateStore};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::native_admission_fixture as admission;
#[path = "../../../../crates/brassclaw_reborn/tests/common/native_pg.rs"]
mod native_pg;
use crate::{pg_retained_q1, pg_workflow_review};
#[path = "retained_kernel.rs"]
pub(crate) mod retained_kernel;
#[path = "retained_program.rs"]
pub(crate) mod retained_program;
#[path = "retained_program_variants.rs"]
pub(crate) mod retained_program_variants;
use retained_program_variants::{program_with_preload_source, program_with_source};
#[path = "runtime.rs"]
pub(crate) mod support;

use pg_retained_q1::{
    BehavioralExpectation, BehavioralReviewSet, ExpectedStepResult, StructuralReviewFailure,
    StructuralReviewSet, persist_behavioral_reviews, persist_structural_reviews,
};

fn worker() -> &'static std::path::Path {
    support::worker()
}

/// These contained fixtures select their real bootstrap policy, rather than
/// claim a live WebUI acknowledgement. Runtime acceptance uses the live owner.
fn workflow_store_policy() -> crate::resource_store_settings::AcknowledgedResourceStoreSettings {
    let source = crate::resource_store_settings::AcknowledgedResourceStoreSettings::new();
    source
        .prepare_bootstrap(
            1,
            brassclaw_host_api::MontyExecutionLimits::default().resource_store_timeout_millis,
        )
        .unwrap();
    source
}

#[tokio::test]
async fn native_preload_checks_every_public_signature_before_effects() {
    let rig = native_pg::NativePostgres::start().await;
    let store = PgComponentRevisionStore::new(rig.pool.clone());
    let source = "def parse_usage(inputs):\n    return _parse_data(inputs)";
    let valid = program_with_preload_source(&store, source, None).await;
    let inspected = InspectedRetainedProgram::inspect(RetainedProgram::Tools(valid), worker())
        .await
        .unwrap();
    assert_eq!(inspected.preload_order().len(), 2);
    assert_eq!(
        inspected.invocation("0:2"),
        Some("result = parse_usage(inputs=inputs)")
    );
    // The source really declares unused_usage(inputs), so parser/signature
    // agreement and the one-Tool check both succeed. Its explicit keyword
    // contract is incompatible with this Skill's sole input, data. Checking
    // only the selected mapping export would incorrectly qualify the library.
    let incompatible = json!({
        "parse":{"symbol":"parse_usage","parameters":["inputs"],"mapping":true},
        "unused":{"symbol":"unused_usage","parameters":["inputs"],"mapping":false}
    });
    let invalid = program_with_preload_source(&store, source, Some(incompatible)).await;
    assert!(matches!(
        InspectedRetainedProgram::inspect(RetainedProgram::Tools(invalid), worker()).await,
        Err(RetainedSourceError::Invalid {
            reason: "export signature differs from input contract",
            ..
        })
    ));
    // Keep migration preflight exercised by the shared root caller too; a
    // legacy body must never disguise an unbound Tool as a qualified export.
    let legacy = program_with_source(
        &store,
        false,
        Some("result = host.unbound(data=inputs['data'])"),
    )
    .await;
    assert!(matches!(
        InspectedRetainedProgram::inspect(RetainedProgram::Tools(legacy), worker()).await,
        Err(RetainedSourceError::Invalid { .. })
    ));
    let client = rig.pool.get().await.unwrap();
    let count: i64 = client
        .query_one("SELECT count(*) FROM brassclaw_monty_tool_invocations", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 0, "inspection must not create an effect intent");
}

#[test]
fn observed_value_fingerprints_preserve_types_presence_and_answer_classification() {
    use brassclaw_engine::executor::retained_recipe::{port_answer_checksum, typed_value_checksum};
    assert_ne!(
        typed_value_checksum(&Value::Null).unwrap(),
        typed_value_checksum(&json!({})).unwrap()
    );
    assert_ne!(
        typed_value_checksum(&json!(1)).unwrap(),
        typed_value_checksum(&json!(1.0)).unwrap()
    );
    assert_ne!(
        typed_value_checksum(&json!("1")).unwrap(),
        typed_value_checksum(&json!(1)).unwrap()
    );
    let first: Value = serde_json::from_str("{\"a\":1,\"b\":null}").unwrap();
    let second: Value = serde_json::from_str("{\"b\":null,\"a\":1}").unwrap();
    assert_eq!(
        typed_value_checksum(&first).unwrap(),
        typed_value_checksum(&second).unwrap()
    );
    assert_ne!(
        typed_value_checksum(&first).unwrap(),
        typed_value_checksum(&json!({"a":1})).unwrap()
    );
    assert_ne!(
        port_answer_checksum(&PortAnswer::DomainError {
            reason_kind: "tool_policy_denied".into()
        })
        .unwrap(),
        port_answer_checksum(&PortAnswer::TerminalError {
            reason_kind: "tool_policy_denied".into()
        })
        .unwrap()
    );
    let mut deep = Value::Null;
    for _ in 0..66 {
        deep = json!([deep]);
    }
    assert!(
        typed_value_checksum(&deep).is_err(),
        "oversized depth fails before recursive fingerprinting"
    );
}

#[tokio::test]
async fn actual_structural_reviews_retain_exact_source_and_are_not_combination_approval() {
    let rig = native_pg::NativePostgres::start().await;
    let store = PgComponentRevisionStore::new(rig.pool.clone());
    let program = retained_program::program(&store, false).await;
    let binding = &program.bindings()["0:2"];
    let inspected = Arc::new(
        InspectedRetainedProgram::inspect(RetainedProgram::Tools(program.clone()), worker())
            .await
            .unwrap(),
    );
    let workflow =
        Arc::new(pg_workflow_review::WorkflowReview::structural(inspected.clone()).unwrap());
    let workflow_value: Value = serde_json::from_str(workflow.evidence()).unwrap();
    assert_eq!(workflow_value["kind"], "q1");
    assert_eq!(
        workflow_value["report"]["scope"],
        "selected-variant-structure"
    );
    assert_eq!(
        workflow_value["report"]["sources"]
            .as_object()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(workflow_value["report"]["semantic_approval"], false);
    assert_eq!(workflow_value["report"]["task_completion"], false);
    pg_workflow_review::persist_workflow_review(
        &rig.pool,
        workflow.clone(),
        &workflow_store_policy(),
    )
    .await
    .unwrap();
    pg_workflow_review::persist_workflow_review(
        &rig.pool,
        workflow.clone(),
        &workflow_store_policy(),
    )
    .await
    .unwrap();
    let reviews = Arc::new(StructuralReviewSet::prepare(inspected).unwrap());
    assert_eq!(reviews.references().len(), 1);
    let python_components: std::collections::BTreeSet<_> = binding
        .combination()
        .iter()
        .filter(|component| component.class_code == 22)
        .map(|component| component.uuid)
        .collect();
    assert_eq!(python_components.len(), 2);
    assert_eq!(
        reviews
            .inspected()
            .source_checks()
            .keys()
            .copied()
            .collect::<std::collections::BTreeSet<_>>(),
        python_components
    );
    let skill = binding.skill().uuid;
    let id = reviews.references()[&skill];
    let bytes = reviews.evidence(skill).unwrap();
    let evidence: Value = serde_json::from_str(bytes).unwrap();
    assert_eq!(evidence["kind"], "q1");
    assert_eq!(evidence["validation_mode"], "authored");
    assert_eq!(evidence["succeeded"], true);
    assert_eq!(evidence["report"]["scope"], "structural-only");
    assert_eq!(evidence["report"]["semantic_approval"], false);
    assert_eq!(
        evidence["association_checksum"],
        format!(
            "{:x}",
            Sha256::digest(binding.association().exact_bytes().as_bytes())
        )
    );
    assert_eq!(
        evidence["components"].as_array().unwrap().len(),
        binding.combination().len()
    );
    assert_eq!(evidence["reviewed_evidence"], json!([]));
    let reviewed_sources = evidence["report"]["sources"].as_object().unwrap();
    assert_eq!(
        reviewed_sources
            .keys()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>(),
        python_components.iter().map(ToString::to_string).collect()
    );
    for component in &python_components {
        assert_eq!(
            reviewed_sources[&component.to_string()]["source_checksum"],
            reviews.inspected().source_checks()[component]
                .observations()
                .source_checksum
        );
    }
    assert_eq!(
        evidence["report"]["observations"]["source_checksum"],
        reviews.inspected().source_checks()[&binding.python().uuid]
            .observations()
            .source_checksum
    );
    persist_structural_reviews(&rig.pool, reviews.clone())
        .await
        .unwrap();
    persist_structural_reviews(&rig.pool, reviews.clone())
        .await
        .unwrap();
    // A real replacement does not change the exact original review target.
    let selected = &program.inputs().instruction().snapshot().revisions()[&binding.python().uuid];
    let mut document = selected.draft().document().clone();
    document["content"] = json!(format!(
        "{}\n# replacement revision",
        document["content"].as_str().unwrap()
    ));
    let replacement = ComponentRevisionDraft::from_json(
        &json!({"format":"component-revision/1", "uuid":binding.python().uuid,
        "class_code":22, "document":document, "dependencies":selected.draft().dependencies(), "association":null})
        .to_string(),
    )
    .unwrap();
    let newer = store
        .stage(&replacement, binding.python().version)
        .await
        .unwrap();
    assert_ne!(newer, binding.python());
    persist_structural_reviews(&rig.pool, reviews.clone())
        .await
        .unwrap();
    let client = rig.pool.get().await.unwrap();
    let actual = client.query_one(
        "SELECT evidence_bytes,checksum FROM reborn_component_review_evidence WHERE evidence_id=$1",
        &[&id],
    ).await.unwrap();
    assert_eq!(actual.get::<_, String>(0), bytes);
    assert_eq!(
        actual.get::<_, String>(1),
        format!("{:x}", Sha256::digest(bytes.as_bytes()))
    );
    let counts = client
        .query_one(
            "SELECT (SELECT count(*) FROM reborn_component_review_evidence),
                (SELECT count(*) FROM reborn_skill_association_approvals),
                (SELECT count(*) FROM reborn_component_graduation_receipts)",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(counts.get::<_, i64>(0), 1);
    assert_eq!(counts.get::<_, i64>(1), 0);
    assert_eq!(counts.get::<_, i64>(2), 0);
    let selected = program.inputs().instruction().retained_selection().unwrap();
    let stored = client.query_one("SELECT selection_bytes,selection_checksum,evidence_bytes FROM reborn_workflow_review_evidence WHERE evidence_id=$1", &[&workflow.id()]).await.unwrap();
    assert_eq!(stored.get::<_, &str>(0), selected.exact_bytes());
    assert_eq!(
        stored.get::<_, String>(1),
        format!("{:x}", Sha256::digest(selected.exact_bytes().as_bytes()))
    );
    assert_eq!(stored.get::<_, &str>(2), workflow.evidence());
    for statement in [
        "UPDATE reborn_workflow_review_evidence SET evidence_kind='behavior'",
        "DELETE FROM reborn_workflow_review_evidence",
        "TRUNCATE reborn_workflow_review_evidence",
    ] {
        assert_eq!(
            client.batch_execute(statement).await.unwrap_err().code(),
            Some(&tokio_postgres::error::SqlState::CHECK_VIOLATION)
        );
    }

    let conflicting = Arc::new(
        StructuralReviewSet::prepare(Arc::new(
            InspectedRetainedProgram::inspect(RetainedProgram::Tools(program.clone()), worker())
                .await
                .unwrap(),
        ))
        .unwrap(),
    );
    let mut changed: Value = serde_json::from_str(conflicting.evidence(skill).unwrap()).unwrap();
    changed["succeeded"] = json!(false);
    let changed = changed.to_string();
    client.execute(
        "INSERT INTO reborn_component_review_evidence(evidence_id,evidence_bytes,checksum) VALUES ($1,$2,$3)",
        &[&conflicting.references()[&skill], &changed, &format!("{:x}", Sha256::digest(changed.as_bytes()))],
    ).await.unwrap();
    let error = persist_structural_reviews(&rig.pool, conflicting.clone())
        .await
        .unwrap_err();
    assert!(matches!(error.failure, StructuralReviewFailure::Integrity));
    assert!(Arc::ptr_eq(&error.retained, &conflicting));
}

#[tokio::test]
async fn actual_commit_failure_retains_the_original_review_for_idempotent_recovery() {
    let rig = native_pg::NativePostgres::start().await;
    let store = PgComponentRevisionStore::new(rig.pool.clone());
    let program = retained_program::program(&store, false).await;
    let skill = program.bindings()["0:2"].skill().uuid;
    let reviews = Arc::new(
        StructuralReviewSet::prepare(Arc::new(
            InspectedRetainedProgram::inspect(RetainedProgram::Tools(program), worker())
                .await
                .unwrap(),
        ))
        .unwrap(),
    );
    let id = reviews.references()[&skill];
    let client = rig.pool.get().await.unwrap();
    client.batch_execute(
        "CREATE FUNCTION fail_actual_review_commit() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN RAISE EXCEPTION 'actual validation persistence failure' USING ERRCODE='23514'; END; $$;
         CREATE CONSTRAINT TRIGGER actual_review_commit_fault AFTER INSERT
         ON reborn_component_review_evidence DEFERRABLE INITIALLY DEFERRED
         FOR EACH ROW EXECUTE FUNCTION fail_actual_review_commit()"
    ).await.unwrap();
    let error = persist_structural_reviews(&rig.pool, reviews.clone())
        .await
        .unwrap_err();
    let StructuralReviewFailure::Database(ref database) = error.failure else {
        panic!("actual PostgreSQL commit error required");
    };
    assert_eq!(
        database.code(),
        Some(&tokio_postgres::error::SqlState::CHECK_VIOLATION)
    );
    assert!(Arc::ptr_eq(&error.retained, &reviews));
    assert_eq!(error.retained.references()[&skill], id);
    assert!(!format!("{error:?}").contains("actual validation persistence failure"));
    let actual: i64 = client
        .query_one("SELECT count(*) FROM reborn_component_review_evidence", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        actual, 0,
        "actual failed commit must not publish partial evidence"
    );
    client
        .batch_execute(
            "DROP TRIGGER actual_review_commit_fault ON reborn_component_review_evidence",
        )
        .await
        .unwrap();
    persist_structural_reviews(&rig.pool, error.retained.clone())
        .await
        .unwrap();
    persist_structural_reviews(&rig.pool, error.retained.clone())
        .await
        .unwrap();
    let actual: String = client
        .query_one(
            "SELECT evidence_bytes FROM reborn_component_review_evidence WHERE evidence_id=$1",
            &[&id],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(actual, error.retained.evidence(skill).unwrap());
}

struct ObservedJsonPort {
    runtime: Arc<RetainedFirstPartyCapability>,
    prepared: Arc<brassclaw_engine::memory::retained_tools::RetainedToolProgram>,
    admitted: Arc<admission::Admitted>,
    task: TaskHandle,
}
#[async_trait]
impl RetainedToolPort for ObservedJsonPort {
    async fn dispatch(
        &self,
        invocation: RetainedToolInvocation<'_>,
        binding: &brassclaw_engine::memory::retained_tools::RetainedToolBinding,
        arguments: Value,
    ) -> PortAnswer {
        assert_eq!(invocation.task(), self.task);
        assert_eq!(
            self.prepared.bindings()[invocation.step_id()].tool(),
            binding.tool()
        );
        let context = ExecutionContext::local_default(
            UserId::new("draft-operator").unwrap(),
            ExtensionId::new("draft-caller").unwrap(),
            RuntimeKind::FirstParty,
            TrustClass::FirstParty,
            CapabilitySet::default(),
            MountView::default(),
        )
        .unwrap();
        let record = self
            .admitted
            .admission
            .begin_tool_invocation(
                context.invocation_id,
                &self.prepared,
                invocation.step_id(),
                &arguments,
                invocation.data_limits(),
            )
            .await
            .unwrap();
        let actual = self
            .runtime
            .invoke(RuntimeCapabilityRequest::new(
                context,
                CapabilityId::new(binding.capability_id()).unwrap(),
                ResourceEstimate::default(),
                arguments,
                retained_kernel::trust(),
            ))
            .await
            .unwrap();
        let RuntimeCapabilityOutcome::Completed(actual) = actual else {
            panic!("actual JSON kernel completion required");
        };
        let answer = PortAnswer::Return {
            value: actual.output.into(),
        };
        record.record_answer(&answer).await.unwrap();
        answer
    }
}
async fn exchange(transport: &TransportClient, command: WorkerCommand) -> ProcessSnapshot {
    transport
        .try_submit(command)
        .unwrap()
        .wait()
        .await
        .unwrap()
        .outcome
        .unwrap()
}
async fn progress(transport: &TransportClient, mut snapshot: ProcessSnapshot) -> ProcessSnapshot {
    while let Some(ProcessBoundary::ControlYield { key }) = snapshot.boundary {
        snapshot = exchange(transport, WorkerCommand::ResumeControl { key }).await;
    }
    snapshot
}

#[tokio::test]
async fn retained_workflow_review_uses_each_steps_accepted_limits_for_complete_handoff() {
    use brassclaw_engine::{
        executor::retained_recipe::RetainedTaskContext,
        memory::{
            retained_inputs::prepare_retained_unbound_program,
            retained_instruction::{WorkflowClass, compile_retained_recipe},
        },
    };
    use brassclaw_monty_host::{
        heap::HeapSettings,
        process::{RecipeCommand, TaskSettings},
    };
    use pg_workflow_review::{
        ExpectedWorkflowTermination, WorkflowReview, WorkflowStepExpectation,
        persist_workflow_review,
    };
    use std::time::Duration;
    use uuid::Uuid;

    let rig = native_pg::NativePostgres::start().await;
    let store = PgComponentRevisionStore::new(rig.pool.clone());
    let (recipe, first, second) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let result = json!({"type":"object","allow_extra_fields":false,"fields":{"values":{"type":"list","required":true,"items":{"type":"string"}}}});
    let mut refs = Vec::new();
    for (id, class, document, dependencies) in [
        (
            first,
            22,
            json!({"content":"def make_values(inputs):\n    return {'values': [inputs['text']] * 300000}",
            "includes":[],"dependency_registry":null,
            "preload":{"format":"python-preload/2","exports":{"make":{"symbol":"make_values","parameters":["inputs"],"mapping":true}},"private_functions":{},"constants":[],"imports":[],"dependencies":[],"default_export":"make"},
            "input_contract":{"text":{"type":"string","required":true,"checks":[]}},"result_contract":result}),
            Vec::new(),
        ),
        (
            second,
            22,
            json!({"content":"def count_values(inputs):\n    return {'count': len(inputs['previous'])}",
            "includes":[],"dependency_registry":null,
            "preload":{"format":"python-preload/2","exports":{"count":{"symbol":"count_values","parameters":["inputs"],"mapping":true}},"private_functions":{},"constants":[],"imports":[],"dependencies":[],"default_export":"count"},
            "input_contract":{"previous":{"type":"list","required":true,"checks":[],"items":{"type":"string"}}},
            "result_contract":{"type":"object","allow_extra_fields":false,"fields":{"count":{"type":"integer","required":true}}}}),
            Vec::new(),
        ),
        (
            recipe,
            21,
            json!({"variants":[{"variant_key":"selected","step_link":"0:1-0:E","intent_examples":[],"variable_patterns":[]}],
            "step_descriptions":[{"desc_idx":0,"label":"complete typed handoff","yaml_source":"","steps":[
                {"stepnumber":1,"knowledge":"orchestrator","goal":"Prepare complete list","content":"","type":"component","include":[first]},
                {"stepnumber":2,"knowledge":"orchestrator","goal":"Count complete list","content":"","type":"component","include":[second]}]}],
            "input_layouts":{"selected":{"format":"recipe-input-layout/1","task_inputs":{"value":{"type":"string","required":true,"checks":[]}},"steps":{
                "0:1":{"text":{"kind":"task_input","reference":"{{vars.value}}"}},
                "0:2":{"previous":{"kind":"result","step_id":"0:1","path":["values"]}}}}}}),
            vec![first, second],
        ),
    ] {
        let draft = ComponentRevisionDraft::from_json(
            &json!({"format":"component-revision/1","uuid":id,"class_code":class,
            "document":document,"dependencies":dependencies,"association":null})
            .to_string(),
        )
        .unwrap();
        refs.push(store.stage(&draft, 0).await.unwrap());
    }
    let selected = compile_retained_recipe(
        Arc::new(
            store
                .read_exact(&[recipe], &refs, SnapshotReadLimits::legacy_graph())
                .await
                .unwrap(),
        ),
        recipe,
        "selected",
        WorkflowClass::Deterministic,
    )
    .unwrap();
    let program = Arc::new(prepare_retained_unbound_program(selected).unwrap());
    let inspected = Arc::new(
        InspectedRetainedProgram::inspect(RetainedProgram::Unbound(program.clone()), worker())
            .await
            .unwrap(),
    );
    let definitions =
        include_str!("../../../../crates/brassclaw_engine/orchestrator/global_mode.py")
            .strip_suffix("asyncio.run(_global_main())\n")
            .unwrap();
    let source = format!(
        "{definitions}\nasync def validate_draft():\n    task = await host.await_next_task(0)\n    host.enter_task(task['task_token'])\n    value = await _execute_recipe(task['task_token'], 'retained-draft', '0:1-0:E', {{'user_input': task['user_input']}})\n    await host.validation_result(task['task_token'], value)\nasyncio.run(validate_draft())\n"
    );
    let mut boot = support::boot(&source);
    boot.bounds.workers = 1;
    boot.aliases.insert("validation_result".into());
    boot.heap_settings = Some(HeapSettings {
        revision: 1,
        max_vm_bytes: 512 * 1024 * 1024,
    });
    boot.bounds.values.max_value_nodes = 1_048_576;
    boot.bounds.values.max_value_bytes = 4 * 1024 * 1024;
    let first_bounds = boot.bounds.values;
    let mut limits = support::limits();
    limits.hard_memory_bytes = 1024 * 1024 * 1024;
    limits.max_frame_bytes = 8 * 1024 * 1024;
    // The larger actual list requires larger complete IPC frames, not truncation.
    // Keep one finite transport deadline independently from task compute time.
    limits.response_timeout = Duration::from_secs(30);
    let (mut owner, ready) = TransportOwner::start(
        worker(),
        boot,
        limits,
        ActorLimits {
            max_unclaimed: 8,
            max_reserved_frame_bytes: 64 * 1024 * 1024,
            max_control_unclaimed: 8,
            max_control_reserved_frame_bytes: 64 * 1024 * 1024,
        },
    )
    .await
    .unwrap();
    let admitted = admission::reserve(rig.pool.clone(), "actual complete handoff").await;
    let transport = owner.client();
    let snapshot = exchange(
        &transport,
        WorkerCommand::Admit {
            key: ready.work_waits[0].1,
            task: admitted.input.clone(),
        },
    )
    .await;
    let task = snapshot.admitted_task.unwrap();
    let root = progress(&transport, snapshot).await;
    let Some(ProcessBoundary::HostCall { name, key, .. }) = root.boundary else {
        panic!("actual compose boundary required");
    };
    assert_eq!(name, "compose_orchestrator");
    exchange(&transport, WorkerCommand::Defer { key }).await;
    let reference = Uuid::new_v4().to_string();
    let inputs = program
        .inputs()
        .bind_task_inputs(&json!({"value":"x"}))
        .unwrap();
    let snapshot = exchange(&transport, WorkerCommand::Resolve { key, answer: PortAnswer::Return { value: json!({
        "ok":true,"program_ref":reference,"inputs":inputs,"flow":program.inputs().monty_flow().unwrap(),
        "steps":program.program().steplist.iter().map(|step|json!({"step_id":step.step_id})).collect::<Vec<_>>()
    }).into() }}).await;
    let mut root = progress(&transport, snapshot).await;
    let mut parent = RetainedTaskContext::new(task);
    let context = parent.open(&transport).await.unwrap();
    let mut execution =
        RetainedRecipeExecution::new_child_for_behavioral_validation(task, context, inspected)
            .unwrap();
    let mut second_bounds = first_bounds;
    second_bounds.max_value_nodes = 600_000;
    second_bounds.max_value_bytes = 3 * 1024 * 1024;
    for step in ["0:1", "0:2"] {
        let Some(ProcessBoundary::HostCall {
            name,
            key,
            args,
            kwargs,
        }) = root.boundary.take()
        else {
            panic!("actual next-step boundary required");
        };
        assert_eq!(name, "run_program");
        assert_eq!(args[1], reference);
        assert_eq!(args[2], step);
        assert!(kwargs.is_empty());
        exchange(&transport, WorkerCommand::Defer { key }).await;
        if step == "0:2" {
            let update = exchange(
                &transport,
                WorkerCommand::Recipe {
                    command: RecipeCommand::UpdateRuntimeSettings {
                        max_pending_host_calls: None,
                        max_workers: None,
                        expected_revision: 1,
                        settings: TaskSettings {
                            revision: 2,
                            max_compute_time: Duration::from_secs(600),
                            token_budgets_enabled: false,
                        },
                        values: second_bounds,
                        max_recipe_contexts: None,
                        adapter_reserve_bytes: None,
                        heap_update: None,
                        frame_update: None,
                    },
                },
            )
            .await;
            assert_eq!(update.root, ready.root);
            assert_eq!(*transport.live_vm_bounds().borrow(), second_bounds);
            assert_eq!(
                args[3]["inputs"]["previous"].as_array().unwrap().len(),
                300_000
            );
        }
        let value = execution
            .run_step(&transport, step, &args[3]["inputs"], None)
            .await
            .unwrap();
        if step == "0:1" {
            assert_eq!(value["values"].as_array().unwrap().len(), 300_000);
        } else {
            assert_eq!(value, json!({"count":300000}));
        }
        let snapshot = exchange(
            &transport,
            WorkerCommand::Resolve {
                key,
                answer: PortAnswer::Return {
                    value: json!({"ok":true,"return_value":value}).into(),
                },
            },
        )
        .await;
        root = progress(&transport, snapshot).await;
    }
    let Some(ProcessBoundary::HostCall { name, args, .. }) = root.boundary else {
        panic!("actual result boundary required");
    };
    assert_eq!(name, "validation_result");
    assert_eq!(args[1], json!({"count":300000}));
    assert!(execution.is_complete());
    assert!(execution.host_answers().is_empty());
    assert_eq!(
        execution.observations()["0:1"].data_limits().max_nodes,
        first_bounds.max_value_nodes
    );
    assert_eq!(
        execution.observations()["0:2"].data_limits().max_nodes,
        second_bounds.max_value_nodes
    );
    let values = json!(vec!["x"; 300_000]);
    let mut expected = BTreeMap::from([
        (
            "0:1".into(),
            WorkflowStepExpectation {
                inputs: json!({"text":"x"}),
                tool: None,
                result: ExpectedStepResult::Return(json!({"values":values})),
            },
        ),
        (
            "0:2".into(),
            WorkflowStepExpectation {
                inputs: json!({"previous":values}),
                tool: None,
                result: ExpectedStepResult::Return(json!({"count":300000})),
            },
        ),
    ]);
    let review = Arc::new(
        WorkflowReview::behavior(
            &execution,
            &expected,
            ExpectedWorkflowTermination::CompletedSteps,
        )
        .unwrap(),
    );
    let evidence: Value = serde_json::from_str(review.evidence()).unwrap();
    assert_eq!(evidence["succeeded"], true);
    assert_eq!(evidence["report"]["semantic_approval"], false);
    assert_eq!(evidence["report"]["task_completion"], false);
    assert_eq!(
        evidence["report"]["observations"][0]["data_limits"]["max_nodes"],
        first_bounds.max_value_nodes
    );
    assert_eq!(
        evidence["report"]["observations"][1]["data_limits"]["max_nodes"],
        second_bounds.max_value_nodes
    );
    persist_workflow_review(&rig.pool, review.clone(), &workflow_store_policy())
        .await
        .unwrap();
    let client = rig.pool.get().await.unwrap();
    let stored: String = client
        .query_one(
            "SELECT evidence_bytes FROM reborn_workflow_review_evidence WHERE evidence_id=$1",
            &[&review.id()],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(stored, review.evidence());
    // The first step's retained larger bound applies even after a reduction.
    // A different expected value is a failed comparison, never approval.
    expected.get_mut("0:1").unwrap().result =
        ExpectedStepResult::Return(json!({"values":vec!["x";900_000]}));
    let incorrect = WorkflowReview::behavior(
        &execution,
        &expected,
        ExpectedWorkflowTermination::CompletedSteps,
    )
    .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(incorrect.evidence()).unwrap()["succeeded"],
        false
    );
    expected.get_mut("0:1").unwrap().result = ExpectedStepResult::Return(json!({"values":values}));
    expected.get_mut("0:2").unwrap().inputs = json!({"previous":vec!["x";700_000]});
    assert!(matches!(
        WorkflowReview::behavior(
            &execution,
            &expected,
            ExpectedWorkflowTermination::CompletedSteps
        ),
        Err(StructuralReviewFailure::Preparation(_))
    ));
    let counts = client.query_one("SELECT (SELECT count(*) FROM reborn_skill_association_approvals),(SELECT count(*) FROM reborn_component_graduation_receipts)", &[]).await.unwrap();
    assert_eq!(counts.get::<_, i64>(0), 0);
    assert_eq!(counts.get::<_, i64>(1), 0);
    // A successful draft observation never fabricates a completed product task.
    assert!(
        !admitted
            .state
            .get_run_state(GetRunStateRequest {
                scope: admitted.context.scope.clone(),
                run_id: admitted.context.run_id
            })
            .await
            .unwrap()
            .status
            .is_terminal()
    );
    owner.request_termination();
    let exit = owner.join().await.unwrap();
    assert!(exit.containment_error.is_none() && exit.reap_error.is_none());
    assert!(exit.exit_status.is_some());
}

#[tokio::test]
async fn pure_logic_workflow_evidence_observes_values_and_rejects_reordered_steps() {
    use brassclaw_engine::memory::{
        retained_inputs::prepare_retained_unbound_program,
        retained_instruction::{WorkflowClass, compile_retained_recipe},
    };
    use pg_workflow_review::{
        ExpectedWorkflowTermination, WorkflowReview, WorkflowStepExpectation,
        persist_workflow_review,
    };
    use uuid::Uuid;

    let rig = native_pg::NativePostgres::start().await;
    let store = PgComponentRevisionStore::new(rig.pool.clone());
    let (recipe, first, second) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    let result = json!({"type":"object","allow_extra_fields":false,"fields":{"text":{"type":"string","required":true}}});
    let document = json!({"variants":[{"variant_key":"selected","step_link":"0:1-0:E","intent_examples":["show %"],"variable_patterns":[{"name":"value","pattern":null,"description":null}]}],
        "step_descriptions":[{"desc_idx":0,"label":"pure logic handoff","yaml_source":"","steps":[
            {"stepnumber":1,"knowledge":"orchestrator","goal":"Prepare text","content":"","type":"component","include":[first]},
            {"stepnumber":2,"knowledge":"orchestrator","goal":"Consume prepared text","content":"","type":"component","include":[second]}]}],
        "input_layouts":{"selected":{"format":"recipe-input-layout/1","task_inputs":{"value":{"type":"string","required":true,"checks":[]}},
            "steps":{"0:1":{"text":{"kind":"task_input","reference":"{{vars.value}}"}},
                "0:2":{"previous":{"kind":"result","step_id":"0:1","path":["text"]}}}}}});
    let mut refs = Vec::new();
    for (id, class, document, dependencies) in [
        (
            first,
            22,
            json!({"content":"def prepare_text(inputs):\n    values = [(last := item) for item in [inputs['text']]]\n    return {'text': last}","includes":[],"dependency_registry":null,
            "preload":{"format":"python-preload/2","exports":{"prepare":{"symbol":"prepare_text","parameters":["inputs"],"mapping":true}},
                "private_functions":{},"constants":[],"imports":[],"dependencies":[],"default_export":"prepare"},
            "input_contract":{"text":{"type":"string","required":true,"checks":[]}},"result_contract":result}),
            Vec::new(),
        ),
        (
            second,
            22,
            json!({"content":"def consume_text(inputs):\n    return {'text': inputs['previous'] + '!'}","includes":[],"dependency_registry":null,
            "preload":{"format":"python-preload/2","exports":{"consume":{"symbol":"consume_text","parameters":["inputs"],"mapping":true}},
                "private_functions":{},"constants":[],"imports":[],"dependencies":[],"default_export":"consume"},
            "input_contract":{"previous":{"type":"string","required":true,"checks":[]}},"result_contract":result}),
            Vec::new(),
        ),
        (recipe, 21, document, vec![first, second]),
    ] {
        let draft = ComponentRevisionDraft::from_json(
            &json!({"format":"component-revision/1","uuid":id,"class_code":class,
            "document":document,"dependencies":dependencies,"association":null})
            .to_string(),
        )
        .unwrap();
        refs.push(store.stage(&draft, 0).await.unwrap());
    }
    let selected = compile_retained_recipe(
        Arc::new(
            store
                .read_exact(&[recipe], &refs, SnapshotReadLimits::legacy_graph())
                .await
                .unwrap(),
        ),
        recipe,
        "selected",
        WorkflowClass::Deterministic,
    )
    .unwrap();
    let inspected = Arc::new(
        InspectedRetainedProgram::inspect(
            RetainedProgram::Unbound(Arc::new(
                prepare_retained_unbound_program(selected).unwrap(),
            )),
            worker(),
        )
        .await
        .unwrap(),
    );
    let structural = Arc::new(WorkflowReview::structural(inspected.clone()).unwrap());
    persist_workflow_review(&rig.pool, structural, &workflow_store_policy())
        .await
        .unwrap();
    for order in [["0:1", "0:2"], ["0:2", "0:1"]] {
        // This neutral fixture keeps a real root/task waiting while probing child
        // execution. It is constrained draft validation, not application startup
        // or a claimed production Recipe completion.
        let source = "import asyncio\nasync def validate():\n    task = await host.await_next_task(0)\n    host.enter_task(task['task_token'])\n    await host.validation_hold(task['task_token'])\nasyncio.run(validate())\n";
        let mut boot = support::boot(source);
        boot.bounds.workers = 1;
        boot.aliases.insert("validation_hold".into());
        let (mut owner, ready) = TransportOwner::start(
            worker(),
            boot,
            support::limits(),
            ActorLimits {
                max_unclaimed: 8,
                max_reserved_frame_bytes: 4 * 1024 * 1024,
                max_control_unclaimed: 8,
                max_control_reserved_frame_bytes: 4 * 1024 * 1024,
            },
        )
        .await
        .unwrap();
        let admitted = admission::reserve(rig.pool.clone(), "actual pure logic validation").await;
        let transport = owner.client();
        let snapshot = exchange(
            &transport,
            WorkerCommand::Admit {
                key: ready.work_waits[0].1,
                task: admitted.input,
            },
        )
        .await;
        let task = snapshot.admitted_task.unwrap();
        let root = progress(&transport, snapshot).await;
        let Some(ProcessBoundary::HostCall { name, key, .. }) = root.boundary else {
            panic!("actual validation wait required");
        };
        assert_eq!(name, "validation_hold");
        exchange(&transport, WorkerCommand::Defer { key }).await;
        let text = "'quoted'\\value\nÜ {{vars.value}} host.forbidden()";
        let expected = BTreeMap::from([
            (
                "0:1".into(),
                WorkflowStepExpectation {
                    inputs: json!({"text":text}),
                    tool: None,
                    result: ExpectedStepResult::Return(json!({"text":text})),
                },
            ),
            (
                "0:2".into(),
                WorkflowStepExpectation {
                    inputs: json!({"previous":text}),
                    tool: None,
                    result: ExpectedStepResult::Return(json!({"text":format!("{text}!")})),
                },
            ),
        ]);
        let mut execution =
            RetainedRecipeExecution::new_for_behavioral_validation(task, inspected.clone())
                .unwrap();
        assert!(matches!(
            WorkflowReview::behavior(
                &execution,
                &expected,
                ExpectedWorkflowTermination::CompletedSteps
            ),
            Err(StructuralReviewFailure::Observation)
        ));
        if order == ["0:1", "0:2"] {
            for step in order {
                let value = execution
                    .run_step(&transport, step, &expected[step].inputs, None)
                    .await
                    .unwrap();
                let ExpectedStepResult::Return(wanted) = &expected[step].result else {
                    panic!("expected actual value");
                };
                assert_eq!(&value, wanted);
            }
            assert!(execution.is_complete());
            let review = Arc::new(
                WorkflowReview::behavior(
                    &execution,
                    &expected,
                    ExpectedWorkflowTermination::CompletedSteps,
                )
                .unwrap(),
            );
            let value: Value = serde_json::from_str(review.evidence()).unwrap();
            assert_eq!(value["succeeded"], true);
            assert_eq!(value["report"]["semantic_approval"], false);
            assert_eq!(value["report"]["task_completion"], false);
            assert!(!review.evidence().contains("host.forbidden"));
            persist_workflow_review(&rig.pool, review, &workflow_store_policy())
                .await
                .unwrap();
        } else {
            assert!(matches!(
                execution
                    .run_step(&transport, order[0], &expected[order[0]].inputs, None)
                    .await,
                Err(
                    brassclaw_engine::executor::retained_recipe::RetainedExecutionError::Invalid(
                        "step is not the next retained occurrence"
                    )
                )
            ));
            assert!(
                execution.latest_snapshot().is_none(),
                "no child allocation before retained-order verification"
            );
            assert!(execution.observations().is_empty());
            assert!(execution.completed_step_ids().next().is_none());
            assert!(!execution.is_complete());
            assert!(
                matches!(
                    WorkflowReview::behavior(
                        &execution,
                        &expected,
                        ExpectedWorkflowTermination::CompletedSteps
                    ),
                    Err(StructuralReviewFailure::Observation)
                ),
                "a rejected reordered request cannot supply passing workflow evidence"
            );
        }
        assert!(execution.host_answers().is_empty());
        owner.request_termination();
        let exit = owner.join().await.unwrap();
        assert!(exit.exit_status.is_some());
        assert!(exit.reap_error.is_none());
        assert!(exit.containment_error.is_none());
    }
}

#[tokio::test]
async fn behavioral_records_require_actual_execution_and_keep_failed_expectations_and_commit_evidence()
 {
    exercise_actual_behavior(None).await;
}

#[async_trait]
pub(crate) trait ReviewObserver: Send + Sync {
    async fn review(
        &self,
        pool: Arc<brassclaw_pg::PgPool>,
        skill: uuid::Uuid,
        q1: uuid::Uuid,
        behavior: uuid::Uuid,
        failed: bool,
    );
}

pub(crate) async fn exercise_actual_behavior(observer: Option<&dyn ReviewObserver>) {
    exercise_behavior_cases(observer, &[(false, false), (true, false)]).await;
}

#[tokio::test]
async fn retained_usage_review_accepts_large_actual_answers_and_exact_negative_expectations() {
    exercise_behavior_cases(None, &[(true, true)]).await;
}

async fn exercise_behavior_cases(observer: Option<&dyn ReviewObserver>, cases: &[(bool, bool)]) {
    let rig = native_pg::NativePostgres::start().await;
    let store = PgComponentRevisionStore::new(rig.pool.clone());
    for &(invalid_output, large) in cases {
        let before_approvals: i64 = rig
            .pool
            .get()
            .await
            .unwrap()
            .query_one(
                "SELECT count(*) FROM reborn_skill_association_approvals",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        let prepared = retained_program::program(&store, invalid_output).await;
        let skill = prepared.bindings()["0:2"].skill().uuid;
        // The large unapproved draft is a negative output case. Its real Tool
        // answer crosses the former node ceiling; no approval is manufactured.
        let data = if large {
            json!({"text":vec![0u8;300_000]})
        } else {
            json!({"text":"'quotes'\\slashes\n Ü {{vars.data}} host.forbidden()"})
        };
        let inputs = json!({"data":data.to_string()});
        let admitted =
            Arc::new(admission::reserve(rig.pool.clone(), inputs["data"].as_str().unwrap()).await);
        admitted.admission.check_and_start().await.unwrap();
        let definitions =
            include_str!("../../../../crates/brassclaw_engine/orchestrator/global_mode.py")
                .strip_suffix("asyncio.run(_global_main())\n")
                .unwrap();
        let source = format!(
            "{definitions}\nasync def validate_draft():\n    task = await host.await_next_task(0)\n    host.enter_task(task['task_token'])\n    value = await _execute_recipe(task['task_token'], 'retained-draft', '0:1-0:E', {{'user_input': task['user_input']}})\n    await host.validation_result(task['task_token'], value)\nasyncio.run(validate_draft())\n"
        );
        let mut boot = support::boot(&source);
        boot.bounds.workers = 1;
        boot.aliases.insert("validation_result".into());
        let mut process_limits = support::limits();
        let mut actor_limits = ActorLimits {
            max_unclaimed: 8,
            max_reserved_frame_bytes: 4 * 1024 * 1024,
            max_control_unclaimed: 8,
            max_control_reserved_frame_bytes: 4 * 1024 * 1024,
        };
        if large {
            boot.heap_settings = Some(brassclaw_monty_host::heap::HeapSettings {
                revision: 1,
                max_vm_bytes: 512 * 1024 * 1024,
            });
            boot.bounds.values.max_value_nodes = 1_048_576;
            boot.bounds.values.max_value_bytes = 4 * 1024 * 1024;
            process_limits.hard_memory_bytes = 1024 * 1024 * 1024;
            process_limits.max_frame_bytes = 8 * 1024 * 1024;
            process_limits.response_timeout = std::time::Duration::from_secs(30);
            actor_limits.max_reserved_frame_bytes = 64 * 1024 * 1024;
            actor_limits.max_control_reserved_frame_bytes = 64 * 1024 * 1024;
        }
        let bounds = boot.bounds.values;
        let (mut owner, ready) =
            TransportOwner::start(support::worker(), boot, process_limits, actor_limits)
                .await
                .unwrap();
        let transport = owner.client();
        let snapshot = exchange(
            &transport,
            WorkerCommand::Admit {
                key: ready.work_waits[0].1,
                task: admitted.input.clone(),
            },
        )
        .await;
        let task = snapshot.admitted_task.unwrap();
        let root = progress(&transport, snapshot).await;
        let Some(ProcessBoundary::HostCall {
            key,
            name,
            args,
            kwargs,
        }) = root.boundary
        else {
            panic!("actual composition request required");
        };
        assert_eq!(name, "compose_orchestrator");
        assert!(kwargs.is_empty());
        assert_eq!(args[1], "retained-draft");
        admitted
            .admission
            .retain_recipe_selection(prepared.inputs().instruction())
            .await
            .unwrap();
        exchange(&transport, WorkerCommand::Defer { key }).await;
        let reference = uuid::Uuid::new_v4().to_string();
        let snapshot = exchange(&transport, WorkerCommand::Resolve { key, answer:PortAnswer::Return { value:json!({
            "ok":true,"program_ref":reference,
            "steps":prepared.program().steplist.iter().map(|s| json!({"step_id":s.step_id})).collect::<Vec<_>>(),
            "inputs":inputs,"flow":prepared.inputs().monty_flow().unwrap(),
        }).into() } }).await;
        let mut root = progress(&transport, snapshot).await;
        let inspected = Arc::new(
            InspectedRetainedProgram::inspect(RetainedProgram::Tools(prepared.clone()), worker())
                .await
                .unwrap(),
        );
        let mut execution =
            RetainedRecipeExecution::new_for_behavioral_validation(task, inspected).unwrap();
        let (runtime, _) = retained_kernel::runtime(&prepared, "0:2").await;
        let port = ObservedJsonPort {
            runtime,
            prepared: prepared.clone(),
            admitted: admitted.clone(),
            task,
        };
        let mut expected = BTreeMap::from([(
            "0:2".into(),
            BehavioralExpectation {
                inputs: inputs.clone(),
                arguments: json!({"data":inputs["data"],"operation":"parse"}),
                answer: PortAnswer::Return {
                    value: data.clone().into(),
                },
                result: ExpectedStepResult::Return(data.clone()),
            },
        )]);
        assert!(
            matches!(
                BehavioralReviewSet::prepare(&execution, &expected),
                Err(StructuralReviewFailure::Observation)
            ),
            "no actual step, no behavior evidence"
        );
        for step in &prepared.program().steplist {
            let Some(ProcessBoundary::HostCall {
                key,
                name,
                args,
                kwargs,
            }) = root.boundary.take()
            else {
                panic!("actual Monty step request required");
            };
            assert_eq!(name, "run_program");
            assert_eq!(args[2], step.step_id);
            assert!(kwargs.is_empty());
            exchange(&transport, WorkerCommand::Defer { key }).await;
            let result = execution
                .run_step(&transport, &step.step_id, &args[3]["inputs"], Some(&port))
                .await;
            if invalid_output {
                assert!(result.is_err());
                assert!(
                    execution.observations()[&step.step_id].failure()
                        == Some(RetainedStepFailure::ResultContract)
                );
                break;
            }
            let value = result.unwrap();
            assert_eq!(value, data);
            let snapshot = exchange(
                &transport,
                WorkerCommand::Resolve {
                    key,
                    answer: PortAnswer::Return {
                        value: json!({"ok":true,"return_value":value}).into(),
                    },
                },
            )
            .await;
            root = progress(&transport, snapshot).await;
        }
        if !invalid_output {
            let Some(ProcessBoundary::HostCall { name, args, .. }) = root.boundary else {
                panic!("actual validation result required");
            };
            assert_eq!(name, "validation_result");
            assert_eq!(args[1], data);
            expected.insert(
                "0:4".into(),
                BehavioralExpectation {
                    inputs: inputs.clone(),
                    arguments: json!({"data":inputs["data"],"operation":"parse"}),
                    answer: PortAnswer::Return {
                        value: data.clone().into(),
                    },
                    result: ExpectedStepResult::Return(data.clone()),
                },
            );
        }
        let workflow_expectations = expected
            .iter()
            .map(|(step, wanted)| {
                (
                    step.clone(),
                    pg_workflow_review::WorkflowStepExpectation {
                        inputs: wanted.inputs.clone(),
                        tool: Some((
                            wanted.arguments.clone(),
                            match &wanted.answer {
                                PortAnswer::Return { value } => PortAnswer::Return {
                                    value: value.clone(),
                                },
                                PortAnswer::DomainError { reason_kind } => {
                                    PortAnswer::DomainError {
                                        reason_kind: reason_kind.clone(),
                                    }
                                }
                                PortAnswer::TerminalError { reason_kind } => {
                                    PortAnswer::TerminalError {
                                        reason_kind: reason_kind.clone(),
                                    }
                                }
                            },
                        )),
                        result: ExpectedStepResult::Return(data.clone()),
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        let termination = if invalid_output {
            pg_workflow_review::ExpectedWorkflowTermination::FailedStep {
                step: "0:2".into(),
                failure: RetainedStepFailure::ResultContract,
            }
        } else {
            pg_workflow_review::ExpectedWorkflowTermination::CompletedSteps
        };
        if invalid_output {
            assert!(
                matches!(
                    pg_workflow_review::WorkflowReview::behavior(
                        &execution,
                        &workflow_expectations,
                        pg_workflow_review::ExpectedWorkflowTermination::CompletedSteps
                    ),
                    Err(StructuralReviewFailure::Observation)
                ),
                "a failed prefix cannot become complete-workflow evidence"
            );
        }
        let workflow = Arc::new(
            pg_workflow_review::WorkflowReview::behavior(
                &execution,
                &workflow_expectations,
                termination,
            )
            .unwrap(),
        );
        let evidence: Value = serde_json::from_str(workflow.evidence()).unwrap();
        assert_eq!(evidence["succeeded"], !invalid_output);
        assert_eq!(evidence["report"]["task_completion"], false);
        assert_eq!(
            evidence["report"]["execution_order"],
            if invalid_output {
                json!(["0:2"])
            } else {
                json!(["0:2", "0:4"])
            }
        );
        assert!(!workflow.evidence().contains("host.forbidden"));
        let client = rig.pool.get().await.unwrap();
        client.batch_execute("CREATE FUNCTION fail_workflow_commit() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'actual workflow commit failure' USING ERRCODE='23514'; END; $$; CREATE CONSTRAINT TRIGGER workflow_commit_fault AFTER INSERT ON reborn_workflow_review_evidence DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION fail_workflow_commit()").await.unwrap();
        let error = pg_workflow_review::persist_workflow_review(
            &rig.pool,
            workflow.clone(),
            &workflow_store_policy(),
        )
        .await
        .unwrap_err();
        assert!(matches!(
            error.failure,
            StructuralReviewFailure::Database(_)
        ));
        assert!(Arc::ptr_eq(&error.retained, &workflow));
        assert!(!format!("{error:?}").contains("actual workflow commit failure"));
        assert!(!client.query_one("SELECT EXISTS(SELECT 1 FROM reborn_workflow_review_evidence WHERE evidence_id=$1)", &[&workflow.id()]).await.unwrap().get::<_, bool>(0));
        client.batch_execute("DROP TRIGGER workflow_commit_fault ON reborn_workflow_review_evidence; DROP FUNCTION fail_workflow_commit()").await.unwrap();
        pg_workflow_review::persist_workflow_review(
            &rig.pool,
            error.retained.clone(),
            &workflow_store_policy(),
        )
        .await
        .unwrap();
        pg_workflow_review::persist_workflow_review(
            &rig.pool,
            error.retained,
            &workflow_store_policy(),
        )
        .await
        .unwrap();
        let stored = client.query_one("SELECT selection_bytes,evidence_bytes FROM reborn_workflow_review_evidence WHERE evidence_id=$1", &[&workflow.id()]).await.unwrap();
        let journal: String = client.query_one("SELECT selection_bytes FROM brassclaw_monty_recipe_selections WHERE run_id=$1 AND recipe_id=$2", &[&admitted.context.run_id.as_uuid(), &prepared.inputs().instruction().recipe().uuid]).await.unwrap().get(0);
        assert_eq!(stored.get::<_, &str>(0), journal);
        assert_eq!(stored.get::<_, &str>(1), workflow.evidence());
        if invalid_output {
            let mut negative = workflow_expectations;
            negative.get_mut("0:2").unwrap().result =
                ExpectedStepResult::Failure(RetainedStepFailure::ResultContract);
            let reviewed = Arc::new(
                pg_workflow_review::WorkflowReview::behavior(
                    &execution,
                    &negative,
                    pg_workflow_review::ExpectedWorkflowTermination::FailedStep {
                        step: "0:2".into(),
                        failure: RetainedStepFailure::ResultContract,
                    },
                )
                .unwrap(),
            );
            assert_eq!(
                serde_json::from_str::<Value>(reviewed.evidence()).unwrap()["succeeded"],
                true
            );
            pg_workflow_review::persist_workflow_review(
                &rig.pool,
                reviewed,
                &workflow_store_policy(),
            )
            .await
            .unwrap();
        }
        drop(client);
        let reviews = Arc::new(BehavioralReviewSet::prepare(&execution, &expected).unwrap());
        assert_eq!(reviews.references().len(), 1);
        let actual: Value = serde_json::from_str(reviews.evidence(skill).unwrap()).unwrap();
        assert_eq!(actual["kind"], "behavior");
        assert_eq!(actual["succeeded"], !invalid_output);
        assert_eq!(actual["report"]["semantic_approval"], false);
        assert_eq!(
            actual["report"]["observations"][0]["data_limits"]["max_nodes"],
            bounds.max_value_nodes
        );
        if large {
            let answer = &execution.host_answers()[0].1;
            let PortAnswer::Return { value } = answer else {
                panic!("actual completed JSON result required");
            };
            assert_eq!(value["text"].as_array().unwrap().len(), 300_000);
            assert_eq!(
                execution.observations()["0:2"].data_limits().max_nodes,
                bounds.max_value_nodes
            );
        }

        assert_eq!(actual["report"]["workflow_completion"], false);
        assert_eq!(
            actual["report"]["observations"].as_array().unwrap().len(),
            if invalid_output { 1 } else { 2 }
        );
        assert!(!reviews.evidence(skill).unwrap().contains("host.forbidden"));
        if invalid_output {
            expected.get_mut("0:2").unwrap().result =
                ExpectedStepResult::Failure(RetainedStepFailure::ResultContract);
            let failure_case =
                Arc::new(BehavioralReviewSet::prepare(&execution, &expected).unwrap());
            let observed: Value =
                serde_json::from_str(failure_case.evidence(skill).unwrap()).unwrap();
            assert_eq!(
                observed["succeeded"], true,
                "actual classified failure matches the explicit failure-case expectation"
            );
            persist_behavioral_reviews(&rig.pool, failure_case)
                .await
                .unwrap();
        }
        let client = rig.pool.get().await.unwrap();
        client.batch_execute("CREATE FUNCTION fail_behavior_commit() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'actual behavior commit failure' USING ERRCODE='23514'; END; $$; CREATE CONSTRAINT TRIGGER behavior_commit_fault AFTER INSERT ON reborn_component_review_evidence DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION fail_behavior_commit()").await.unwrap();
        let error = persist_behavioral_reviews(&rig.pool, reviews.clone())
            .await
            .unwrap_err();
        assert!(matches!(
            error.failure,
            StructuralReviewFailure::Database(_)
        ));
        assert!(Arc::ptr_eq(&error.retained, &reviews));
        let id = reviews.references()[&skill];
        let absent:bool = client.query_one("SELECT NOT EXISTS(SELECT 1 FROM reborn_component_review_evidence WHERE evidence_id=$1)", &[&id]).await.unwrap().get(0);
        assert!(absent);
        client.batch_execute("DROP TRIGGER behavior_commit_fault ON reborn_component_review_evidence; DROP FUNCTION fail_behavior_commit()").await.unwrap();
        persist_behavioral_reviews(&rig.pool, error.retained.clone())
            .await
            .unwrap();
        persist_behavioral_reviews(&rig.pool, error.retained)
            .await
            .unwrap();
        let actual: String = client
            .query_one(
                "SELECT evidence_bytes FROM reborn_component_review_evidence WHERE evidence_id=$1",
                &[&id],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(actual, reviews.evidence(skill).unwrap());
        let approvals: i64 = client
            .query_one(
                "SELECT count(*) FROM reborn_skill_association_approvals",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(approvals, before_approvals);
        let q1 = Arc::new(StructuralReviewSet::prepare(execution.inspected_program()).unwrap());
        persist_structural_reviews(&rig.pool, q1.clone())
            .await
            .unwrap();
        if let Some(observer) = observer {
            observer
                .review(
                    rig.pool.clone(),
                    skill,
                    q1.references()[&skill],
                    id,
                    invalid_output,
                )
                .await;
        }
        human_review_regression(
            &rig.pool,
            skill,
            q1.references()[&skill],
            id,
            invalid_output,
        )
        .await;
        let state = admitted
            .state
            .get_run_state(GetRunStateRequest {
                scope: admitted.context.scope.clone(),
                run_id: admitted.context.run_id,
            })
            .await
            .unwrap();
        assert!(
            !state.status.is_terminal(),
            "validation evidence does not manufacture product completion"
        );
        owner.request_termination();
        let exit = owner.join().await.unwrap();
        assert!(exit.exit_status.is_some());
        assert!(exit.reap_error.is_none());
        assert!(exit.containment_error.is_none());
        admitted
            .admission
            .settle(json!({"status":"failed","reason_kind":"recipe_execution_failed"}))
            .await
            .unwrap();
    }
}

async fn human_review_regression(
    pool: &brassclaw_pg::PgPool,
    skill: uuid::Uuid,
    q1: uuid::Uuid,
    behavior: uuid::Uuid,
    failed: bool,
) {
    use brassclaw_skills::association_review_store::{
        AssociationReviewStoreError, HumanAssociationDecision, prepare_human_association_review,
        record_human_association_approval,
    };
    use tokio_postgres::IsolationLevel;
    let mut client = pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .start()
        .await
        .unwrap();
    let result = prepare_human_association_review(&tx, skill, q1, &[behavior]).await;
    if failed {
        assert!(matches!(result, Err(AssociationReviewStoreError::Evidence)));
        tx.rollback().await.unwrap();
        return;
    }
    let review = result.unwrap();
    let checksum = review.checksum().to_owned();
    assert_eq!(review.view()["scope"], "one-tool-usage");
    assert_eq!(review.view()["activates_catalogue"], false);
    let components = review.view()["components"].as_array().unwrap();
    assert_eq!(components.len(), 5);
    let mut classes: Vec<_> = components
        .iter()
        .map(|component| component["class_code"].as_i64().unwrap())
        .collect();
    classes.sort_unstable();
    assert_eq!(classes, [0, 1, 13, 22, 22]);
    assert_eq!(review.view()["evidence"].as_array().unwrap().len(), 2);
    let selected_skill = review.view()["components"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["uuid"] == skill.to_string())
        .unwrap();
    let mut changed: Value =
        serde_json::from_str(selected_skill["revision_bytes"].as_str().unwrap()).unwrap();
    changed["document"]["review_note"] =
        json!("new unapproved draft must not alter the displayed combination");
    let draft = ComponentRevisionDraft::from_json(&changed.to_string()).unwrap();
    PgComponentRevisionStore::stage_in_transaction(
        &tx,
        &draft,
        selected_skill["version"].as_u64().unwrap(),
    )
    .await
    .unwrap();
    let approval = uuid::Uuid::new_v4();
    let q2 = uuid::Uuid::new_v4();
    let note = "Reviewed prose, exact executable JSON binding, typed input/result contracts and actual success cases.";
    let wrong = record_human_association_approval(
        &tx,
        &review,
        HumanAssociationDecision {
            approval_id: approval,
            q2_id: q2,
            actor: "authenticated-test-operator",
            semantic_review: note,
            reviewed_checksum: "changed-view",
        },
    )
    .await;
    assert!(matches!(wrong, Err(AssociationReviewStoreError::Evidence)));
    record_human_association_approval(
        &tx,
        &review,
        HumanAssociationDecision {
            approval_id: approval,
            q2_id: q2,
            actor: "authenticated-test-operator",
            semantic_review: note,
            reviewed_checksum: &checksum,
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    // Exact recovery retains both identities/bytes. Newer draft heads never
    // substitute revisions after the human viewed this retained combination.
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .start()
        .await
        .unwrap();
    let again = prepare_human_association_review(&tx, skill, q1, &[behavior])
        .await
        .unwrap();
    assert_eq!(again.checksum(), checksum);
    record_human_association_approval(
        &tx,
        &again,
        HumanAssociationDecision {
            approval_id: approval,
            q2_id: q2,
            actor: "authenticated-test-operator",
            semantic_review: note,
            reviewed_checksum: &checksum,
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    let counts = client
        .query_one(
            "SELECT
        (SELECT count(*) FROM reborn_skill_association_approvals WHERE approval_id=$1),
        (SELECT count(*) FROM reborn_component_review_evidence WHERE evidence_id=$2)",
            &[&approval, &q2],
        )
        .await
        .unwrap();
    assert_eq!(counts.get::<_, i64>(0), 1);
    assert_eq!(counts.get::<_, i64>(1), 1);
    let actual: String = client
        .query_one(
            "SELECT evidence_bytes FROM reborn_component_review_evidence WHERE evidence_id=$1",
            &[&q2],
        )
        .await
        .unwrap()
        .get(0);
    let actual: Value = serde_json::from_str(&actual).unwrap();
    assert_eq!(actual["report"]["actor"], "authenticated-test-operator");
    assert_eq!(actual["report"]["review_checksum"], checksum);
    assert_eq!(actual["report"]["semantic_review"], note);
    // A conflicting retry cannot overwrite an approved decision.
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .start()
        .await
        .unwrap();
    let review = prepare_human_association_review(&tx, skill, q1, &[behavior])
        .await
        .unwrap();
    let result = record_human_association_approval(
        &tx,
        &review,
        HumanAssociationDecision {
            approval_id: approval,
            q2_id: q2,
            actor: "another-operator",
            semantic_review: note,
            reviewed_checksum: &checksum,
        },
    )
    .await;
    assert!(matches!(
        result,
        Err(AssociationReviewStoreError::Integrity)
    ));
    tx.rollback().await.unwrap();
    // Real deferred commit failure leaves neither half of a decision published.
    client.batch_execute("CREATE FUNCTION fail_q2_commit() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'actual Q2 commit failure' USING ERRCODE='23514'; END; $$; CREATE CONSTRAINT TRIGGER q2_commit_fault AFTER INSERT ON reborn_skill_association_approvals DEFERRABLE INITIALLY DEFERRED FOR EACH ROW EXECUTE FUNCTION fail_q2_commit()").await.unwrap();
    let recovery_approval = uuid::Uuid::new_v4();
    let recovery_q2 = uuid::Uuid::new_v4();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .start()
        .await
        .unwrap();
    let review = prepare_human_association_review(&tx, skill, q1, &[behavior])
        .await
        .unwrap();
    record_human_association_approval(
        &tx,
        &review,
        HumanAssociationDecision {
            approval_id: recovery_approval,
            q2_id: recovery_q2,
            actor: "authenticated-test-operator",
            semantic_review: note,
            reviewed_checksum: &checksum,
        },
    )
    .await
    .unwrap();
    assert!(tx.commit().await.is_err());
    let row = client
        .query_one(
            "SELECT
        NOT EXISTS(SELECT 1 FROM reborn_skill_association_approvals WHERE approval_id=$1),
        NOT EXISTS(SELECT 1 FROM reborn_component_review_evidence WHERE evidence_id=$2)",
            &[&recovery_approval, &recovery_q2],
        )
        .await
        .unwrap();
    assert!(row.get::<_, bool>(0) && row.get::<_, bool>(1));
    client.batch_execute("DROP TRIGGER q2_commit_fault ON reborn_skill_association_approvals; DROP FUNCTION fail_q2_commit()").await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .start()
        .await
        .unwrap();
    let review = prepare_human_association_review(&tx, skill, q1, &[behavior])
        .await
        .unwrap();
    record_human_association_approval(
        &tx,
        &review,
        HumanAssociationDecision {
            approval_id: recovery_approval,
            q2_id: recovery_q2,
            actor: "authenticated-test-operator",
            semantic_review: note,
            reviewed_checksum: &checksum,
        },
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
}
