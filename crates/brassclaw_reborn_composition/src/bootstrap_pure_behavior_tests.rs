#![cfg(test)]

//! Real own-checker and fixed literal workflow qualification. Supplied fixture
//! data authenticates no original candidate plan and grants no candidate Q1.
use super::*;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_pure_behavior_checkers_qualify_five_own_roots_without_reapproving_prerequisites() {
    use brassclaw_skills::validator_components as c;
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    rig.configure_runtime_memory(brassclaw_product_workflow::MontyMemoryMode::Manual)
        .await;
    let store = PgComponentRevisionStore::new(rig.pool.clone());
    let canonical = behavior_cases::drafts().unwrap();
    let workflow_id = c::pure_behavior_workflow_id();
    let old_aggregate = packaged_component_id("validator:pure-behavior-aggregate");
    let aggregate = c::aggregate_draft(old_aggregate).unwrap();
    let aggregate_pin = store.retain_packaged_draft(&aggregate).await.unwrap();
    let mut previous: Value = serde_json::from_str(canonical[&workflow_id].exact_bytes()).unwrap();
    previous["document"]["step_descriptions"][0]["steps"][3]["include"] = json!([old_aggregate]);
    for dependency in previous["dependencies"].as_array_mut().unwrap() {
        if *dependency == json!(c::python_pure_structure_aggregate_id()) {
            *dependency = json!(old_aggregate);
        }
    }
    let previous = ComponentRevisionDraft::from_json(&previous.to_string()).unwrap();
    let previous_pin = store.retain_packaged_draft(&previous).await.unwrap();
    assert_eq!(previous_pin.version, 1);
    let home = tempfile::tempdir().unwrap();
    let runtime = crate::build_reborn_runtime(crate::RebornRuntimeInput::from_services(
        rig.build_input("pure-behavior-own-checkers", home.path())
            .with_runtime_policy(crate::local_dev_runtime_policy().unwrap()),
    ))
    .await
    .unwrap();
    assert_eq!(
        counts(&rig.pool).await.0,
        0,
        "installation transfers validation without executing qualification fixtures"
    );
    assert_eq!(
        store
            .read_revision(workflow_id, 1)
            .await
            .unwrap()
            .draft()
            .exact_bytes(),
        previous.exact_bytes()
    );
    assert_eq!(
        store
            .read_revision(workflow_id, 2)
            .await
            .unwrap()
            .draft()
            .exact_bytes(),
        canonical[&workflow_id].exact_bytes()
    );
    assert_eq!(
        store
            .read_revision(old_aggregate, aggregate_pin.version)
            .await
            .unwrap()
            .reference(),
        aggregate_pin
    );
    assert_ne!(old_aggregate, c::python_pure_structure_aggregate_id());
    // The existing explicit development prerequisite workflow qualifies its own
    // fixture instrument once in this fresh private database. Those subjects
    // are not added to the new extension's five own review candidates.
    let pure = read_proof(&runtime, rig.pool.clone()).await;
    let catalogue = &runtime.installed_catalogue;
    let base = SessionInput {
        pool: rig.pool.clone(),
        worker: catalogue.worker_image.clone(),
        root: catalogue.root_definition.clone(),
        executor: catalogue.startup_executor.clone(),
        preparation: catalogue.capture_task_preparation().await.unwrap(),
        storage: catalogue.resource_store_settings.clone(),
        application_checksum: hex::encode(catalogue._image.checksum()),
    };
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    let inherited = pure.proof_references(&tx).await.unwrap();
    tx.commit().await.unwrap();
    drop(client);
    let before = counts(&rig.pool).await;
    let checked = qualify_pure_behavior(base.clone(), &pure).await.unwrap();
    let after = counts(&rig.pool).await;
    assert!(
        after.0 > before.0,
        "own checking-function cases actually execute"
    );
    assert_eq!(
        (after.2, after.3),
        (before.2, before.3),
        "literal fixture data creates no authored candidate review"
    );
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    let references = checked.checked.proof_references(&tx, &pure).await.unwrap();
    checked.verify_in_transaction(&tx, &pure).await.unwrap();
    assert_eq!(&references[..inherited.len()], inherited);
    assert_eq!(references.len(), inherited.len() + 5);
    assert_eq!(checked.workflow.contexts().len(), 8);
    for context in checked.workflow.contexts() {
        assert_eq!(context.claim.root.uuid, workflow_id);
        assert_eq!(context.claim.root.class_code, 21);
        assert_eq!(context.claim.recipe, context.claim.root);
        assert_eq!(context.claim.suites.len(), 1);
        let profile = context.profile.as_ref().unwrap();
        assert!(matches!(profile.scope, Scope::PureBehaviorWorkflow));
        assert!(!profile.approves_function());
        assert!(!profile.uses_original_policy());
        assert_eq!(profile.record_domain(), "pure-behavior-checking-workflow");
        assert_eq!(
            context.claim.format,
            "pure-behavior-checking-execution-context/1"
        );
        let suite = &context.claim.suites[0];
        assert_eq!(suite.steps.len(), 5);
        assert_eq!(suite.task_input().unwrap().as_object().unwrap().len(), 4);
        let (_, observed) = context
            .read::<Observed>(
                &tx,
                context.id(&format!("{}:observed", suite.variant)),
                "behavior",
                false,
            )
            .await
            .unwrap()
            .unwrap();
        context.verify_observed(suite, &observed).unwrap();
        for index in 0..5 {
            let mut changed = observed.clone();
            changed.steps[index].input_checksum = "00".repeat(32);
            assert!(context.verify_observed(suite, &changed).is_err());
        }
        let mut missing = observed.clone();
        missing.steps.remove(2);
        assert!(context.verify_observed(suite, &missing).is_err());
        let mut changed = observed.clone();
        let mut receipt: Value = serde_json::from_str(changed.receipt.as_ref().unwrap()).unwrap();
        receipt["results"].as_object_mut().unwrap().remove("0:1");
        changed.receipt = Some(receipt.to_string());
        assert!(context.verify_observed(suite, &changed).is_err());
        // A syntactically valid duplicate result must not be hidden by map parsing.
        let mut duplicate = observed.clone();
        duplicate.receipt = Some(observed.receipt.as_ref().unwrap().replacen(
            "\"results\": {",
            "\"results\": {\"0:1\": null,",
            1,
        ));
        assert_ne!(duplicate.receipt, observed.receipt);
        assert!(context.verify_observed(suite, &duplicate).is_err());
    }
    assert_eq!(
        pure.proof_references(&tx).await.unwrap(),
        inherited,
        "prerequisite originals remain unchanged"
    );
    let ids = pure_behavior_checker_ids();
    assert!(!ids.contains(&reader_id()));
    assert!(!ids.contains(&c::python_pure_structure_aggregate_id()));
    assert_eq!(checked.checked.contexts.len(), 5);
    for ((context, id), case_count) in checked
        .checked
        .contexts
        .iter()
        .zip(ids)
        .zip([15, 10, 5, 3, 2])
    {
        assert_eq!(context.claim.root.uuid, id);
        assert_eq!(context.claim.suites.len(), case_count);
        let profile = context.profile.as_ref().unwrap();
        assert!(matches!(profile.scope, Scope::Function));
        assert_eq!(profile.subject_id(), id);
        let expected_prerequisites = inherited.len() + usize::from(id == ids[1] || id == ids[2]);
        assert_eq!(
            profile.prerequisites.len(),
            expected_prerequisites,
            "plan and guard additionally require the independently qualified comparator"
        );
        let approval = tx
            .query_one(
                "SELECT root_id,q2_ref FROM reborn_pure_component_approvals WHERE approval_id=$1",
                &[&context.id("approval")],
            )
            .await
            .unwrap();
        assert_eq!(approval.get::<_, Uuid>(0), id);
        assert!(approval.get::<_, Option<Uuid>>(1).is_none());
        for suite in &context.claim.suites {
            let (_, mut observed) = context
                .read::<Observed>(
                    &tx,
                    context.id(&format!("{}:observed", suite.variant)),
                    "behavior",
                    false,
                )
                .await
                .unwrap()
                .unwrap();
            context.verify_observed(suite, &observed).unwrap();
            observed.steps[0].input_checksum = "00".repeat(32);
            assert!(context.verify_observed(suite, &observed).is_err());
        }
        let (bytes, source) = context
            .read::<SourceProof>(&tx, context.id("source"), "behavior", false)
            .await
            .unwrap()
            .unwrap();
        for contract in [false, true] {
            let mut changed = (**profile).clone();
            let mut revision: Value =
                serde_json::from_str(changed.drafts[&id].exact_bytes()).unwrap();
            if contract {
                let inputs = revision["document"]["input_contract"]
                    .as_object_mut()
                    .unwrap();
                let first = inputs.values_mut().next().unwrap();
                first["required"] = json!(false);
            } else {
                let mut code = revision["document"]["content"].as_str().unwrap().to_owned();
                code.push('\n');
                revision["document"]["content"] = json!(code);
            }
            changed.drafts.insert(
                id,
                ComponentRevisionDraft::from_json(&revision.to_string()).unwrap(),
            );
            assert!(
                changed.verify_source(context, &source, &bytes).is_err(),
                "changed code/contract cannot reuse an own-root qualification"
            );
        }
    }
    assert_eq!(
        tx.query_one(
            "SELECT count(*) FROM reborn_pure_component_approvals WHERE root_id=$1",
            &[&workflow_id]
        )
        .await
        .unwrap()
        .get::<_, i64>(0),
        0,
        "literal workflow checking does not create a Pure component approval"
    );
    tx.commit().await.unwrap();
    drop(client);
    let restored = qualify_pure_behavior(base, &pure).await.unwrap();
    for (old, new) in checked
        .workflow
        .contexts()
        .iter()
        .zip(restored.workflow.contexts())
    {
        assert!(old.op() == new.op());
        assert!(old.claim.components == new.claim.components);
    }
    assert_eq!(
        counts(&rig.pool).await,
        after,
        "restoring original qualification must not replay fixture execution"
    );
    for (old, new) in checked
        .checked
        .contexts
        .iter()
        .zip(restored.checked.contexts)
    {
        assert!(old.op() == new.op());
        assert!(old.claim.components == new.claim.components);
    }
    runtime.shutdown().await.unwrap();
}
