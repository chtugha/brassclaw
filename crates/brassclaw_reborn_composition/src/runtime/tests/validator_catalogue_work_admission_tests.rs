//! Actual original authoring -> private Work -> global driver -> confirmation.
//! This exercises the controlled structural entrance, not full Q1/approval.
use crate::{
    RebornRuntime, RebornRuntimeInput, build_reborn_runtime,
    pg_extension_catalogue_store::{NewPgExtensionCatalogue, PgExtensionCatalogueStore},
    pg_review_submission_io::SubmissionIo,
    pg_settings_listing::inner::{PgSettingsListingService, SPEC_EXTENSION_CATALOGUES},
    q1_orchestrator::{Q1Outcome, run_q1_validation_retained},
    validation_queue::ValidationQueueStore,
};
use brassclaw_engine::{
    executor::{retained_recipe::RetainedProgram, retained_source::InspectedRetainedProgram},
    memory::{retained_validator::RetainedValidatorCoverage, retrieval_source::ComponentScope},
};
use brassclaw_skills::{
    component_revision::{ComponentRevisionDraft, REVISION_LIMITS},
    review_submission_store::{
        PgReviewSubmissionStore, ReviewSubmissionDraft,
        selection::{self, ReviewSelectionPhase},
    },
};
use serde_json::{Value, json};
use sha2::Digest;
use std::sync::Arc;
use uuid::Uuid;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn catalogue_original_work_reaches_global_driver_and_confirms_both_structural_outcomes() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    rig.configure_runtime_memory(brassclaw_product_workflow::MontyMemoryMode::Manual)
        .await;
    let directory = tempfile::tempdir().unwrap();
    let runtime = Box::pin(build_reborn_runtime(RebornRuntimeInput::from_services(
        rig.build_input("catalogue-retained-review", directory.path())
            .with_runtime_policy(crate::local_dev_runtime_policy().unwrap()),
    )))
    .await
    .unwrap();
    let bridge = runtime
        .installed_catalogue
        .validator_bridge_for_test(&runtime.monty_test_controls.0);
    let store = PgExtensionCatalogueStore::new(rig.pool.clone());
    let queue = ValidationQueueStore::new(rig.pool.clone());
    let io = SubmissionIo::compatibility().unwrap();
    let scope = ComponentScope {
        tenant_id: "catalogue-native-tenant".into(),
        user_id: "catalogue-native-user".into(),
        agent_id: "catalogue-native-agent".into(),
        project_id: "catalogue-native-project".into(),
    };
    let metadata = PgSettingsListingService::new(rig.pool.clone(), scope.tenant_id.clone());
    let counts = rig.pool.get().await.unwrap().query_one("SELECT (SELECT count(*) FROM brassclaw_session_threads), (SELECT count(*) FROM brassclaw_inbound_message_receipts)",&[]).await.unwrap();
    let before = (counts.get::<_, i64>(0), counts.get::<_, i64>(1));
    for valid in [true, false] {
        let component = Uuid::new_v4();
        let submission = Uuid::new_v4();
        let name = format!("catalogue-review-{}", component.as_simple());
        let groups = if valid {
            json!([{"group_name":"documented-domain","description":"Usage documentation"}])
        } else {
            json!([{"group_name":"duplicate"},{"group_name":"duplicate"}])
        };
        let document = json!({"name":name,"description":"Catalogue review original","version":"1.0",
            "overview_doc":"Unicode Übersicht and host.forbidden() remain prose", "task_groups":groups,
            "child_component_ids":[],"intent_index":null,"prior_knowledge_content":null,"override_prompt_creation":false,
            "consumer_tags":["02:orchestrator","05:validator"],"intent_examples":null,"dependency_registry":null,
            "similarity_parent_id":null,"replaces_id":null,"parent_version":null});
        let candidate = ComponentRevisionDraft::from_json(
            &json!({"format":"component-revision/1","uuid":component,"class_code":23,
            "document":document,"dependencies":[],"association":null})
            .to_string(),
        )
        .unwrap();
        let draft = ReviewSubmissionDraft::new(
            submission,
            "catalogue-native-author",
            candidate,
            None,
            vec![],
        )
        .unwrap();
        let row = NewPgExtensionCatalogue {
            tenant_id: scope.tenant_id.clone(),
            user_id: scope.user_id.clone(),
            agent_id: scope.agent_id.clone(),
            project_id: scope.project_id.clone(),
            name,
            description: "Catalogue review original".into(),
            version: "1.0".into(),
            overview_doc: "Unicode Übersicht and host.forbidden() remain prose".into(),
            task_groups: groups,
            child_component_ids: vec![],
            intent_index: None,
            prior_knowledge_content: None,
            override_prompt_creation: false,
            consumer_tags: vec!["02:orchestrator".into(), "05:validator".into()],
            intent_examples: None,
            source: "authored".into(),
            dependency_registry: None,
        };
        // The production atomic authoring transaction, including exact legacy
        // projection binding and original queue/submission linkage.
        let authored = store
            .create_and_submit_review(row, &draft, &queue, &io)
            .await
            .unwrap();
        assert_eq!(authored.id, submission);
        let preparation = runtime
            .installed_catalogue
            .capture_task_preparation()
            .await
            .unwrap();
        let outcome = run_q1_validation_retained(
            &rig.pool,
            &scope,
            component,
            23,
            &queue,
            brassclaw_monty_host::utility::UtilityLimits::from_execution(preparation.policy())
                .unwrap(),
            Some(&bridge),
        )
        .await
        .unwrap();
        if valid {
            assert_eq!(outcome, Q1Outcome::StructuralObserved);
        } else {
            let Q1Outcome::Failed { errors } = outcome else {
                panic!("negative metadata must complete negatively, got {outcome:?}")
            };
            assert!(
                errors
                    .iter()
                    .any(|message| message.contains("duplicate group name")),
                "{errors:?}"
            );
        }
        let client = rig.pool.get().await.unwrap();
        let evidence = client
            .query_one(
                "SELECT r.succeeded,e.evidence_bytes FROM reborn_validator_q1_runs r
            JOIN reborn_component_review_evidence e ON e.evidence_id=r.evidence_id
            WHERE r.submission_id=$1 AND r.candidate_class_code=23",
                &[&submission],
            )
            .await
            .unwrap();
        assert_eq!(evidence.get::<_, bool>(0), valid);
        let evidence: Value = serde_json::from_str(evidence.get::<_, &str>(1)).unwrap();
        assert_eq!(evidence["submission_id"], json!(submission));
        assert_eq!(
            evidence["report"]["executed_steps"],
            json!(["0:1", "0:2", "0:3", "0:4", "0:5", "0:6"])
        );
        assert_eq!(
            evidence["report"]["rules"][0]["rule_id"],
            "catalogue_structure"
        );
        assert_eq!(evidence["report"]["rules"][0]["ok"], valid);
        assert_eq!(
            evidence["report"]["rules"][1]["rule_id"],
            "catalogue_workflow_references"
        );
        assert_eq!(evidence["report"]["rules"][1]["ok"], valid);
        assert_eq!(
            evidence["report"]["rules"][2]["rule_id"],
            "structural_presence"
        );
        assert_eq!(evidence["report"]["rules"][2]["ok"], true);
        assert_eq!(evidence["report"]["q1_qualification"], false);
        let confirmation = client.query_one("SELECT confirmation_bytes,work_id FROM reborn_component_review_work_confirmations WHERE submission_id=$1",&[&submission]).await.unwrap();
        assert_eq!(confirmation.get::<_, Uuid>(1), submission);
        let confirmation: Value = serde_json::from_str(confirmation.get::<_, &str>(0)).unwrap();
        assert_eq!(confirmation["checks_succeeded"], valid);
        for key in ["q1_qualified", "human_q2", "activation"] {
            assert_eq!(confirmation[key], false, "{key}");
        }
        let custody = client
            .query_one(
                "SELECT w.record_kind,w.turn_id,
            (SELECT count(*) FROM brassclaw_monty_private_terminals WHERE work_id=w.work_id),
            (SELECT count(*) FROM brassclaw_monty_private_deliveries WHERE work_id=w.work_id),
            (SELECT count(*) FROM reborn_pure_component_approvals WHERE root_id=$2)
            FROM brassclaw_turns w WHERE work_id=$1",
                &[&submission, &component],
            )
            .await
            .unwrap();
        assert_eq!(custody.get::<_, &str>(0), "private_work");
        assert_eq!(custody.get::<_, Option<String>>(1), None);
        assert_eq!(
            (
                custody.get::<_, i64>(2),
                custody.get::<_, i64>(3),
                custody.get::<_, i64>(4)
            ),
            (1, 1, 0)
        );
        drop(client);
        let queues = queue.list(&scope, Some(1)).await.unwrap();
        assert!(
            queues
                .iter()
                .any(|row| row.component_id == component && row.state == 1)
        );
        assert_eq!(
            metadata
                .get(SPEC_EXTENSION_CATALOGUES, &component.to_string())
                .await
                .unwrap()
                .1["validation_status"],
            "pending"
        );
        assert_catalogue_checker_inspection(&runtime, submission).await;
    }
    let counts = rig.pool.get().await.unwrap().query_one("SELECT (SELECT count(*) FROM brassclaw_session_threads), (SELECT count(*) FROM brassclaw_inbound_message_receipts)",&[]).await.unwrap();
    assert_eq!(
        (counts.get::<_, i64>(0), counts.get::<_, i64>(1)),
        before,
        "no fabricated chats or inbound messages"
    );
    drop(bridge);
    runtime.shutdown().await.unwrap();
}

/// A real positive or negative candidate keeps its original outcome. The
/// checking workflow's transferred qualification is only inspected, never
/// treated as the candidate's complete Q1 or permission to schedule phase Work.
async fn assert_catalogue_checker_inspection(runtime: &RebornRuntime, id: Uuid) {
    let catalogue = &runtime.installed_catalogue;
    let captured = catalogue.capture_task_preparation().await.unwrap();
    let mut client = crate::pg_transaction_client::TransactionClient::from_client(
        catalogue.pool.get().await.unwrap(),
    );
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    let saved = selection::read_preparation_in_transaction(&tx, id, REVISION_LIMITS)
        .await
        .unwrap()
        .unwrap();
    let original_bytes = saved.bytes().to_owned();
    let subject =
        PgReviewSubmissionStore::read_validator_subject_in_transaction(&tx, id, REVISION_LIMITS)
            .await
            .unwrap()
            .unwrap();
    let before = tx
        .query_one(
            "SELECT
        (SELECT count(*) FROM brassclaw_turns WHERE record_kind='private_work'),
        (SELECT count(*) FROM brassclaw_monty_task_admissions),
        (SELECT count(*) FROM reborn_component_review_evidence)",
            &[],
        )
        .await
        .unwrap();
    let before = (
        before.get::<_, i64>(0),
        before.get::<_, i64>(1),
        before.get::<_, i64>(2),
    );
    tx.commit().await.unwrap();
    client.recycle_after_commit();
    drop(client);
    let inspected = InspectedRetainedProgram::inspect_with_limits(
        RetainedProgram::Tools(Arc::new(
            RetainedValidatorCoverage::restore_preparation(&saved).unwrap(),
        )),
        &catalogue.worker_image.path(),
        captured.limits(),
    )
    .await
    .unwrap();
    let phase_bytes = RetainedValidatorCoverage::phase_preparation_bytes(
        &subject,
        &inspected,
        captured.original(),
    )
    .unwrap();
    let mut client = crate::pg_transaction_client::TransactionClient::from_client(
        catalogue.pool.get().await.unwrap(),
    );
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
        .start()
        .await
        .unwrap();
    selection::retain_phase_in_transaction(
        &tx,
        ReviewSelectionPhase::Q1,
        &phase_bytes,
        captured.original(),
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    client.recycle_after_commit();
    drop(client);

    let view = crate::pg_review_submission::get_with_catalogue(
        &catalogue.pool,
        &id.to_string(),
        catalogue,
    )
    .await
    .unwrap();
    let work = view.work.unwrap();
    assert!(!work.q1_qualified);
    let phase = work.phase_preparation.unwrap();
    assert_eq!(phase.phase, "q1");
    assert_eq!(
        phase.selection_checksum,
        hex::encode(sha2::Sha256::digest(phase_bytes.as_bytes()))
    );
    assert_eq!(phase.preparation_checksum, captured.original().checksum());
    let prerequisite = phase.checker_prerequisite.unwrap();
    assert_eq!(prerequisite.scope, "catalogue-structural-checking-only");
    assert!(matches!(
        prerequisite.workflow_origin,
        brassclaw_product_workflow::ReviewQualificationOrigin::Provisioning
    ));
    assert_eq!(
        prerequisite.worker_checksum,
        hex::encode(catalogue.worker_image.checksum())
    );
    assert_eq!(
        prerequisite.validator_selection_checksum,
        hex::encode(sha2::Sha256::digest(saved.validator_bytes().as_bytes()))
    );
    assert!(!prerequisite.checking_functions.is_empty());
    assert_eq!(prerequisite.checking_workflows.len(), 1);
    // Unconnected readers show the preparation without inventing qualification.
    let view = crate::pg_review_submission::get(&catalogue.pool, &id.to_string())
        .await
        .unwrap();
    assert!(
        view.work
            .unwrap()
            .phase_preparation
            .unwrap()
            .checker_prerequisite
            .is_none()
    );
    let mut client = catalogue.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    assert_eq!(
        selection::read_preparation_in_transaction(&tx, id, REVISION_LIMITS)
            .await
            .unwrap()
            .unwrap()
            .bytes(),
        original_bytes
    );
    assert_eq!(
        selection::read_phase_in_transaction(&tx, id, ReviewSelectionPhase::Q1, REVISION_LIMITS,)
            .await
            .unwrap()
            .unwrap()
            .bytes(),
        phase_bytes
    );
    for proof in prerequisite
        .checking_functions
        .iter()
        .chain(&prerequisite.checking_workflows)
    {
        let evidence_id = Uuid::parse_str(&proof.id).unwrap();
        let row = tx
            .query_one(
                "SELECT checksum,
            encode(sha256(convert_to(evidence_bytes,'UTF8')),'hex')
            FROM reborn_component_review_evidence WHERE evidence_id=$1",
                &[&evidence_id],
            )
            .await
            .unwrap();
        assert_eq!(row.get::<_, String>(0), proof.checksum);
        assert_eq!(row.get::<_, String>(1), proof.checksum);
    }
    let after = tx
        .query_one(
            "SELECT
        (SELECT count(*) FROM brassclaw_turns WHERE record_kind='private_work'),
        (SELECT count(*) FROM brassclaw_monty_task_admissions),
        (SELECT count(*) FROM reborn_component_review_evidence)",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(
        (
            after.get::<_, i64>(0),
            after.get::<_, i64>(1),
            after.get::<_, i64>(2)
        ),
        before,
        "inspection creates neither phase Work, native execution nor evidence"
    );
    tx.commit().await.unwrap();
}
