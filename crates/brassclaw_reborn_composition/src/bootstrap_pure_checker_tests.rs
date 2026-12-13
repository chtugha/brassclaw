#![cfg(test)]

//! Real PostgreSQL/worker acceptance, to be executed by the supervisor.
use super::*;
use secrecy::ExposeSecret;

#[path = "bootstrap_pure_behavior_tests.rs"]
mod behavior;

#[test]
fn pure_fixture_receipt_key_matches_variant_producer_and_manifest() {
    use super::super::fixtures::{FixtureStep, Suite, checker_suites, normalize_suite, recipe_at};
    use crate::pg_review_admission_source::{ValidatorReceiptProfile, recorded_receipt_results};
    let root = brassclaw_skills::validator_components::structural_validator_pc_id(22);
    // Reuse a real shipped positive producer fixture; only its transport is the
    // subject of this test. No fabricated native observation or approval exists.
    let producer = checker_suites(22, root)[0].steps[0].clone();
    let suite = |name: &str| Suite {
        runtime_input: None,
        variant: name.into(),
        steps: vec![
            producer.clone(),
            FixtureStep {
                id: "0:2".into(),
                component: encoder_id(),
                export: "encode_pure_fixture_result".into(),
                constants: json!({"kind":"rule","step_id":"0:1"}),
                results: BTreeMap::from([("rule".into(), "0:1".into())]),
            },
        ],
        expected_receipt: None,
        python_stop: false,
        expected_python_line: None,
    };
    let suites = [suite("first"), suite("second")];
    let recipe = recipe_at(
        packaged_component_id("validator:pure-qualification:test-step-identity"),
        root,
        &suites,
    )
    .unwrap();
    let document = recipe.document();
    assert_eq!(document["variants"][1]["step_link"], "1:1-1:E");
    let bindings = &document["input_layouts"]["second"]["steps"]["1:2"];
    let producer_id = bindings["rule"]["step_id"].as_str().unwrap();
    let receipt_key = bindings["step_id"]["value"].as_str().unwrap();
    assert_eq!(producer_id, "1:1");
    assert_eq!(
        receipt_key, producer_id,
        "actual encoder input must name its actual producer"
    );
    let manifest = normalize_suite(1, &suites[1]).unwrap();
    assert_eq!(manifest.steps[0].id, producer_id);
    assert_eq!(manifest.steps[1].results["rule"], producer_id);
    assert_eq!(manifest.steps[1].constants["step_id"], receipt_key);
    let rule = json!({"rule_id":"structural_presence","ok":true,"errors":[]});
    let receipt =
        json!({"format":"validator-step-results/1","results":{receipt_key:rule}}).to_string();
    let actual = recorded_receipt_results(
        ValidatorReceiptProfile::Inventory,
        &receipt,
        &[producer_id],
        &manifest.steps[1].id,
        REVISION_LIMITS,
    )
    .unwrap();
    assert_eq!(actual[producer_id], rule);
    let foreign = json!({"format":"validator-step-results/1","results":{"0:1":rule}}).to_string();
    assert_eq!(
        recorded_receipt_results(
            ValidatorReceiptProfile::Inventory,
            &foreign,
            &[producer_id],
            &manifest.steps[1].id,
            REVISION_LIMITS
        )
        .unwrap_err(),
        "validator_receipt_steps_invalid"
    );

    // A direct encoder test supplies a literal key rather than a result edge.
    // Namespace conversion must leave that actual typed input untouched.
    let direct = |name: &str| Suite {
        runtime_input: None,
        variant: name.into(),
        steps: vec![FixtureStep {
            id: "0:1".into(),
            component: encoder_id(),
            export: "encode_pure_fixture_result".into(),
            constants: json!({"kind":"text","step_id":"fixture:1","text":"data"}),
            results: BTreeMap::new(),
        }],
        expected_receipt: Some(
            json!({"format":"validator-step-results/1","results":{"fixture:1":"data"}}),
        ),
        python_stop: false,
        expected_python_line: None,
    };
    let direct = [direct("first"), direct("second")];
    let recipe = recipe_at(
        packaged_component_id("validator:pure-qualification:test-literal-key"),
        encoder_id(),
        &direct,
    )
    .unwrap();
    assert_eq!(
        recipe.document()["input_layouts"]["second"]["steps"]["1:1"]["step_id"]["value"],
        "fixture:1"
    );
    assert_eq!(
        normalize_suite(1, &direct[1]).unwrap().steps[0].constants["step_id"],
        "fixture:1"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_catalogue_based_original_reuses_transferred_checker_prerequisites() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    rig.configure_runtime_memory(brassclaw_product_workflow::MontyMemoryMode::Manual)
        .await;
    let home = tempfile::tempdir().unwrap();
    let runtime = crate::build_reborn_runtime(crate::RebornRuntimeInput::from_services(
        rig.build_input("catalogue-based-original-native", home.path())
            .with_runtime_policy(crate::local_dev_runtime_policy().unwrap()),
    ))
    .await
    .unwrap();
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
    let before = counts(&rig.pool).await;
    let approvals_before: i64 = rig
        .pool
        .get()
        .await
        .unwrap()
        .query_one("SELECT count(*) FROM reborn_pure_component_approvals", &[])
        .await
        .unwrap()
        .get(0);
    // Reuse actual canonical provisioning proofs. This batch tests changed
    // original/workflow support; it does not requalify unchanged pure functions.
    let pure = &catalogue.checker_prerequisites;
    let checked = &catalogue.catalogue_checkers.checked;
    let proof = catalogue_workflow::qualify(base.clone(), checked, pure)
        .await
        .unwrap();
    assert_eq!(proof.contexts.len(), 8);
    assert_eq!(proof.original_contexts.len(), 7);
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    let functions = checked.proof_references(&tx, pure).await.unwrap();
    proof.verify(&tx, pure, checked, &functions).await.unwrap();
    let context = proof.original_contexts.last().unwrap();
    let (reference, bytes) = &context.profile.as_ref().unwrap().native_inputs[0];
    catalogue_workflow::originals::verify_input(&tx, reference, bytes)
        .await
        .unwrap();
    let envelope: Value = serde_json::from_str(bytes).unwrap();
    let subject = &envelope["report"]["subject"];
    assert_eq!(subject["candidate"]["reference"]["version"], 2);
    assert_eq!(subject["base_comparison"]["reference"]["version"], 1);
    assert_ne!(
        subject["candidate"]["revision"]["document"]["overview_doc"],
        subject["base_comparison"]["revision"]["document"]["overview_doc"]
    );
    tx.commit().await.unwrap();
    drop(client);
    let after = counts(&rig.pool).await;
    assert_eq!(
        after.0 - before.0,
        15,
        "only the changed workflow case set executes"
    );
    assert_eq!((after.1, after.2, after.3), (before.1, before.2, before.3));
    let approvals_after: i64 = rig
        .pool
        .get()
        .await
        .unwrap()
        .query_one("SELECT count(*) FROM reborn_pure_component_approvals", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        approvals_after, approvals_before,
        "workflow observations grant no own approval"
    );
    let restored = catalogue_workflow::qualify(base, checked, pure)
        .await
        .unwrap();
    {
        let mut client = rig.pool.get().await.unwrap();
        let tx = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .unwrap();
        restored
            .verify(&tx, pure, checked, &functions)
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
    for (original, restored) in proof
        .contexts
        .iter()
        .chain(&proof.original_contexts)
        .zip(restored.contexts.iter().chain(&restored.original_contexts))
    {
        assert!(
            original.op() == restored.op(),
            "restore must reuse the exact original"
        );
        assert!(original.claim.components == restored.claim.components);
    }
    assert_eq!(
        counts(&rig.pool).await,
        after,
        "original restoration must not replay cases"
    );
    runtime.shutdown().await.unwrap();
}

async fn read_proof(
    runtime: &crate::RebornRuntime,
    pool: Arc<PgPool>,
) -> CheckedPureCheckerClosure {
    let c = &runtime.installed_catalogue;
    let preparation = c.capture_task_preparation().await.unwrap();
    let structural = crate::bootstrap_validator_approval::qualify(
        pool.clone(),
        c.worker_image.clone(),
        c.root_definition.clone(),
        c.startup_executor.clone(),
        preparation.clone(),
        c.resource_store_settings.clone(),
        hex::encode(c._image.checksum()),
    )
    .await
    .unwrap();
    qualify(
        SessionInput {
            pool,
            worker: c.worker_image.clone(),
            root: c.root_definition.clone(),
            executor: c.startup_executor.clone(),
            preparation,
            storage: c.resource_store_settings.clone(),
            application_checksum: hex::encode(c._image.checksum()),
        },
        &structural,
    )
    .await
    .unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_catalogue_checkers_bind_five_own_roots_and_original_inherited_proofs() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    rig.configure_runtime_memory(brassclaw_product_workflow::MontyMemoryMode::Manual)
        .await;
    let home = tempfile::tempdir().unwrap();
    // Ordinary construction transfers shipped validation. Invoke the native
    // checking-function qualification explicitly, outside installation scope.
    let runtime = crate::build_reborn_runtime(crate::RebornRuntimeInput::from_services(
        rig.build_input("catalogue-checkers-native", home.path())
            .with_runtime_policy(crate::local_dev_runtime_policy().unwrap()),
    ))
    .await
    .unwrap();
    let before = counts(&rig.pool).await;
    assert_eq!(
        before.0, 0,
        "ordinary installation must not run native qualification cases"
    );
    let public_threads_before: i64 = rig
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT count(*) FROM brassclaw_session_threads WHERE tenant_id<>$1",
            &[&crate::bootstrap_validation::NAMESPACE],
        )
        .await
        .unwrap()
        .get(0);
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
    // Deliberately corrupt a streamed copy of the actual worker. Retaining
    // these bytes establishes no executable qualification; the checked owner
    // must reject their different identity before any attempt to execute them.
    let altered_worker = {
        use std::io::{Read, Seek, Write};
        let mut copy = tempfile::NamedTempFile::new().unwrap();
        std::io::copy(
            &mut std::fs::File::open(catalogue.worker_image.path()).unwrap(),
            copy.as_file_mut(),
        )
        .unwrap();
        copy.rewind().unwrap();
        let mut byte = [0];
        copy.read_exact(&mut byte).unwrap();
        copy.rewind().unwrap();
        byte[0] ^= 1;
        copy.write_all(&byte).unwrap();
        copy.as_file().sync_all().unwrap();
        PackagedExecutableImage::capture(copy.path(), copy.as_file().metadata().unwrap().len())
            .await
            .unwrap()
    };
    assert_ne!(altered_worker.checksum(), catalogue.worker_image.checksum());
    let mut proof = qualify_catalogue(base.clone(), &pure).await.unwrap();
    // The extracted extension mechanism must still qualify the other actual
    // consumer's independent four checking roots, not just transferred labels.
    let function = qualify_function(base.clone(), &pure).await.unwrap();
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    let inherited = pure.proof_references(&tx).await.unwrap();
    let verified = proof.checked.proof_references(&tx, &pure).await.unwrap();
    assert_eq!(
        verified.len(),
        inherited.len() + catalogue_checker_ids().len()
    );
    assert_eq!(&verified[..inherited.len()], inherited);
    assert_eq!(
        function.proof_references(&tx, &pure).await.unwrap().len(),
        inherited.len() + function_checker_ids().len()
    );
    // The metadata checker adds empty/actual declarations for each of the
    // four stored/typed Recipe fields, plus the stored description contract.
    // Keep this expectation independent of the producer, including the exact
    // case identities below.
    let expected_cases = [25, 10, 3, 7, 2];
    for ((context, id), expected_cases) in proof
        .checked
        .contexts
        .iter()
        .zip(catalogue_checker_ids())
        .zip(expected_cases)
    {
        assert_eq!(context.claim.root.uuid, id);
        assert_eq!(context.claim.suites.len(), expected_cases);
        let profile = context.profile.as_ref().unwrap();
        assert!(matches!(profile.scope, Scope::Function));
        assert_eq!(profile.subject_id(), id);
        assert!(
            profile.prerequisites == proof.checked.inherited,
            "each own root must retain the exact inherited originals"
        );
        let row = tx
            .query_one(
                "SELECT root_id, q2_ref FROM reborn_pure_component_approvals WHERE approval_id=$1",
                &[&context.id("approval")],
            )
            .await
            .unwrap();
        assert_eq!(row.get::<_, Uuid>(0), id);
        assert!(row.get::<_, Option<Uuid>>(1).is_none());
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
            assert!(
                context.verify_observed(suite, &observed).is_err(),
                "a matching return cannot replace original typed inputs"
            );
        }
    }
    let structure_cases = proof.checked.contexts[0]
        .claim
        .suites
        .iter()
        .map(|suite| suite.variant.as_str())
        .collect::<BTreeSet<_>>();
    for required in [
        "stored_empty_description",
        "description_null",
        "description_boolean",
        "empty_recipe_steps",
        "actual_recipe_steps",
        "empty_recipe_input_layouts",
        "actual_recipe_input_layouts",
        "empty_recipe_validator_coverage",
        "actual_recipe_validator_coverage",
        "empty_recipe_validates_class_code",
        "actual_recipe_validates_class_code",
    ] {
        assert!(
            structure_cases.contains(required),
            "missing independent case {required}"
        );
    }
    drop(structure_cases);
    let last = proof.checked.contexts.pop().unwrap();
    assert!(
        proof.verify_in_transaction(&tx, &pure).await.is_err(),
        "a subset is not the complete qualified extension"
    );
    proof.checked.contexts.push(last);
    proof.checked.contexts.swap(0, 1);
    assert!(
        proof.verify_in_transaction(&tx, &pure).await.is_err(),
        "an approval of another root cannot qualify the expected root"
    );
    proof.checked.contexts.swap(0, 1);
    let original = proof.checked.inherited[0].clone();
    proof.checked.inherited[0].checksum = "00".repeat(32);
    assert!(
        proof.verify_in_transaction(&tx, &pure).await.is_err(),
        "inherited original proof bytes must agree"
    );
    proof.checked.inherited[0] = original;
    proof.verify_in_transaction(&tx, &pure).await.unwrap();
    let expected_passes = [true, true, false, false, false, false, false, false];
    assert_eq!(proof.workflow.contexts.len(), expected_passes.len());
    let original_passes = [true, true, true, true, false, false, true];
    assert_eq!(
        proof.workflow.original_contexts.len(),
        original_passes.len()
    );
    let original_keys = [
        "empty",
        "rich",
        "legacy",
        "retained-recipe",
        "duplicate-groups",
        "missing-recipe",
        "based-content-edit",
    ];
    for (context, expected_key) in proof.workflow.original_contexts.iter().zip(original_keys) {
        let inputs = &context.profile.as_ref().unwrap().native_inputs;
        assert_eq!(inputs.len(), 1);
        let envelope: Value = serde_json::from_str(&inputs[0].1).unwrap();
        let report = &envelope["report"];
        let identity: Value = serde_json::from_str(report["identity"].as_str().unwrap()).unwrap();
        assert_eq!(identity["case"], expected_key);
        assert_eq!(
            report["format"],
            "catalogue-rollback-original-observation/5"
        );
        assert_eq!(
            report["projection"]["format"],
            "catalogue-queue-projection/v206"
        );
        let candidate = report["subject"]["candidate"]["revision"]["document"]
            .as_object()
            .unwrap();
        for field in report["projection"]["fields"].as_array().unwrap() {
            let field = field.as_str().unwrap();
            assert_eq!(
                candidate[field], report["projection"]["reviewed"][field],
                "{expected_key}: {field}"
            );
        }
        assert_eq!(report["consumer"]["detail"], report["complete_row"]);
        assert_eq!(report["consumer"]["foreign_detail_missing"], true);
        assert_eq!(report["consumer"]["foreign_list_empty"], true);
        assert_eq!(report["delivery"]["consumer_tag"], "02:orchestrator");
        assert!(report["delivery"]["token_budget"].is_null());
        assert_eq!(report["delivery"]["items"], json!([]));
        if expected_key == "based-content-edit" {
            assert_eq!(report["subject"]["candidate"]["reference"]["version"], 2);
            assert_eq!(
                report["subject"]["base_comparison"]["reference"]["version"],
                1
            );
            assert_eq!(
                report["subject"]["base_comparison"],
                report["comparison"]["subject"]["candidate"]
            );
            assert_eq!(
                report["component_bytes"],
                report["comparison"]["component_bytes"]
            );
            assert_eq!(report["comparison"]["changed_proposal_is_current"], false);
        }
    }
    for (context, expected_pass) in proof
        .workflow
        .contexts
        .iter()
        .zip(expected_passes)
        .chain(proof.workflow.original_contexts.iter().zip(original_passes))
    {
        assert!(context.profile.as_ref().unwrap().is_workflow());
        assert_eq!(context.claim.root.class_code, 21);
        assert!(
            context.approval_bytes().is_err(),
            "checking Recipe qualification is not Pure approval"
        );
        assert!(
            !tx.query_one(
                "SELECT EXISTS(SELECT 1 FROM reborn_pure_component_approvals WHERE approval_id=$1)",
                &[&context.id("approval")]
            )
            .await
            .unwrap()
            .get::<_, bool>(0)
        );
        let suite = &context.claim.suites[0];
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
        let receipt: Value = serde_json::from_str(observed.receipt.as_ref().unwrap()).unwrap();
        let coverage =
            brassclaw_engine::memory::retained_validator::RetainedValidatorCoverage::from_inputs(
                context.program(&suite.variant).unwrap().inputs(),
            )
            .unwrap();
        assert_eq!(
            receipt["results"][coverage.aggregate_step()]["pass"],
            expected_pass
        );
        observed.steps[0].input_checksum = "00".repeat(32);
        assert!(
            context.verify_observed(suite, &observed).is_err(),
            "changed workflow input must fail"
        );
        let (_, mut altered) = context
            .read::<Observed>(
                &tx,
                context.id(&format!("{}:observed", suite.variant)),
                "behavior",
                false,
            )
            .await
            .unwrap()
            .unwrap();
        altered.steps.last_mut().unwrap().result_checksum = Some("00".repeat(32));
        assert!(
            context.verify_observed(suite, &altered).is_err(),
            "changed actual receipt must fail"
        );
    }
    let checking_bytes = {
        let context = &proof.workflow.contexts[0];
        context
            .program(&context.claim.suites[0].variant)
            .unwrap()
            .inputs()
            .instruction()
            .retained_selection()
            .unwrap()
            .exact_bytes()
            .to_owned()
    };
    let original_case = proof.workflow.original_contexts.pop().unwrap();
    assert!(
        proof.verify_in_transaction(&tx, &pure).await.is_err(),
        "literal checking alone cannot replace native original coverage"
    );
    proof.workflow.original_contexts.push(original_case);
    proof.workflow.original_contexts.swap(0, 1);
    assert!(
        proof.verify_in_transaction(&tx, &pure).await.is_err(),
        "another native original cannot replace the expected fixture"
    );
    proof.workflow.original_contexts.swap(0, 1);
    let checked = proof
        .qualified_check_set(&tx, &pure, &catalogue.worker_image, &checking_bytes)
        .await
        .unwrap()
        .unwrap();
    assert!(!checked.transferred_workflow());
    assert_eq!(checked.worker_checksum(), catalogue.worker_image.checksum());
    assert_eq!(checked.checker_proofs().len(), verified.len());
    assert_eq!(
        checked.workflow_proofs().len(),
        expected_passes.len() + original_passes.len()
    );
    assert_eq!(
        checked
            .program()
            .inputs()
            .instruction()
            .retained_selection()
            .unwrap()
            .exact_bytes(),
        checking_bytes
    );
    assert!(
        proof
            .qualified_check_set(&tx, &pure, &altered_worker, &checking_bytes)
            .await
            .is_err(),
        "changed executable bytes cannot replace the original worker"
    );
    let other_context = &pure.contexts[0];
    let other_bytes = other_context
        .program(&other_context.claim.suites[0].variant)
        .unwrap()
        .inputs()
        .instruction()
        .retained_selection()
        .unwrap();
    assert!(
        proof
            .qualified_check_set(
                &tx,
                &pure,
                &catalogue.worker_image,
                other_bytes.exact_bytes(),
            )
            .await
            .unwrap()
            .is_none(),
        "an unrelated retained graph gains no qualification"
    );
    let workflow = proof.workflow.contexts.pop().unwrap();
    assert!(
        proof.verify_in_transaction(&tx, &pure).await.is_err(),
        "all original workflow cases required"
    );
    assert!(
        proof
            .qualified_check_set(&tx, &pure, &catalogue.worker_image, &checking_bytes,)
            .await
            .is_err(),
        "a partial set cannot create the checked view"
    );
    proof.workflow.contexts.push(workflow);
    proof.workflow.contexts.swap(0, 1);
    assert!(
        proof.verify_in_transaction(&tx, &pure).await.is_err(),
        "a different positive original cannot fill this case"
    );
    proof.workflow.contexts.swap(0, 1);
    proof.verify_in_transaction(&tx, &pure).await.unwrap();
    // Contained qualification genuinely admits each native suite. Reconcile
    // every admission against its actual original instead of demanding zero
    // executions or accepting a matching total with unrelated run identities.
    let mut native_runs = BTreeSet::new();
    let mut native_cases = 0;
    for context in pure
        .structural
        .contexts
        .iter()
        .chain(&pure.contexts)
        .chain(&proof.checked.contexts)
        .chain(&proof.workflow.contexts)
        .chain(&proof.workflow.original_contexts)
        .chain(&function.checked.contexts)
    {
        for suite in &context.claim.suites {
            native_cases += 1;
            let (_, admission) = context
                .read::<Admission>(
                    &tx,
                    context.id(&format!("{}:admission", suite.variant)),
                    "behavior",
                    false,
                )
                .await
                .unwrap()
                .unwrap();
            assert_eq!(
                admission.scope.tenant_id.as_str(),
                crate::bootstrap_validation::NAMESPACE
            );
            assert!(
                native_runs.insert(admission.run_id),
                "distinct native cases need distinct admissions"
            );
        }
    }
    assert_eq!(native_runs.len(), native_cases);
    let actual_runs = tx
        .query("SELECT run_id FROM brassclaw_monty_task_admissions", &[])
        .await
        .unwrap()
        .into_iter()
        .map(|row| row.get::<_, Uuid>(0))
        .collect::<BTreeSet<_>>();
    assert_eq!(
        actual_runs, native_runs,
        "only the exact contained case originals may be admitted"
    );
    let public_threads_after: i64 = tx
        .query_one(
            "SELECT count(*) FROM brassclaw_session_threads WHERE tenant_id<>$1",
            &[&crate::bootstrap_validation::NAMESPACE],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(public_threads_after, public_threads_before);
    tx.commit().await.unwrap();
    drop(client);
    let after = counts(&rig.pool).await;
    assert_eq!(after.0, i64::try_from(native_cases).unwrap());
    assert_eq!(
        (after.1, after.2, after.3),
        (before.1, before.2, before.3),
        "pure checking-function qualification creates no Tool effect or authored submission"
    );
    let context = &proof.workflow.contexts[0];
    let program = context.program(&context.claim.suites[0].variant).unwrap();
    let graph = program.inputs().instruction().snapshot().revisions();
    let store = PgComponentRevisionStore::new(rig.pool.clone());
    let checker_id = catalogue_checker_ids()[0];
    let checker = &graph[&checker_id];
    let old_head = store
        .read_allocation_head(checker_id)
        .await
        .unwrap()
        .unwrap()
        .1;
    let replacement = store.stage(checker.draft(), old_head).await.unwrap();
    assert_eq!(replacement.checksum, checker.reference().checksum);
    assert_ne!(replacement.version, checker.reference().version);
    let changed = workflow_with_revision(&base, program, replacement).await;
    catalogue_workflow::require_program(&changed).unwrap();
    assert!(
        catalogue_workflow::require_checkers(&changed, &proof.checked, &pure).is_err(),
        "identical source under a new revision has no independent own proof"
    );

    let root = &graph[&program.inputs().instruction().recipe().uuid];
    let mut envelope: Value = serde_json::from_str(root.draft().exact_bytes()).unwrap();
    envelope["document"]["validator_coverage"]["rules"]
        .as_array_mut()
        .unwrap()
        .pop();
    let incomplete = ComponentRevisionDraft::from_json(&envelope.to_string()).unwrap();
    let root_head = store
        .read_allocation_head(root.reference().uuid)
        .await
        .unwrap()
        .unwrap()
        .1;
    let changed_root = store.stage(&incomplete, root_head).await.unwrap();
    let changed = workflow_with_revision(&base, program, changed_root).await;
    assert!(
        catalogue_workflow::require_program(&changed).is_err(),
        "omitting a required rule cannot qualify a changed checking workflow"
    );

    let replay = qualify_catalogue(base, &pure).await.unwrap();
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    replay.verify_in_transaction(&tx, &pure).await.unwrap();
    for (original, restored) in proof
        .checked
        .contexts
        .iter()
        .chain(&proof.workflow.contexts)
        .chain(&proof.workflow.original_contexts)
        .zip(
            replay
                .checked
                .contexts
                .iter()
                .chain(&replay.workflow.contexts)
                .chain(&replay.workflow.original_contexts),
        )
    {
        assert!(
            original.op() == restored.op(),
            "completed original must be reused"
        );
        assert!(
            original.claim.components == restored.claim.components,
            "restore must retain every exact original revision"
        );
    }
    tx.commit().await.unwrap();
    drop(client);
    assert_eq!(
        counts(&rig.pool).await,
        after,
        "restore must not execute cases again"
    );
    assert_eq!(
        store
            .read_allocation_head(checker_id)
            .await
            .unwrap()
            .unwrap()
            .1,
        replacement.version,
        "canonical restore must preserve a newer authored head"
    );
    assert_eq!(
        store
            .read_allocation_head(root.reference().uuid)
            .await
            .unwrap()
            .unwrap()
            .1,
        changed_root.version,
        "canonical restore must preserve an altered Recipe head"
    );
    crate::catalogue_review_preparation::tests::assert_native_rollback_binding(
        catalogue,
        &proof.profile,
    )
    .await;
    assert_eq!(
        counts(&rig.pool).await,
        after,
        "native binding fixture is rollback-only"
    );
    runtime.shutdown().await.unwrap();
}

/// Prepare an actual exact database selection with one staged replacement. No
/// reference is fabricated and no newer allocation head is selected implicitly.
async fn workflow_with_revision(
    base: &SessionInput,
    program: &RetainedToolProgram,
    replacement: ComponentRevisionRef,
) -> RetainedToolProgram {
    let instruction = program.inputs().instruction();
    let references = instruction
        .snapshot()
        .revisions()
        .values()
        .map(|revision| {
            if revision.reference().uuid == replacement.uuid {
                replacement
            } else {
                revision.reference()
            }
        })
        .collect::<Vec<_>>();
    let snapshot = PgComponentRevisionStore::new(base.pool.clone())
        .read_exact(
            &[instruction.recipe().uuid],
            &references,
            brassclaw_skills::revision_store::SnapshotReadLimits::captured(
                base.preparation.original(),
            )
            .unwrap(),
        )
        .await
        .unwrap();
    prepare_retained_tool_program(
        compile_retained_recipe(
            Arc::new(snapshot),
            instruction.recipe().uuid,
            &instruction.variant().variant_key,
            WorkflowClass::Deterministic,
        )
        .unwrap(),
    )
    .unwrap()
}
async fn counts(pool: &PgPool) -> (i64, i64, i64, i64) {
    let client = pool.get().await.unwrap();
    let row=client.query_one("SELECT (SELECT count(*) FROM brassclaw_monty_task_admissions),(SELECT count(*) FROM brassclaw_monty_tool_invocations),(SELECT count(*) FROM reborn_component_review_submissions),(SELECT count(*) FROM reborn_component_review_requests)",&[]).await.unwrap();
    (row.get(0), row.get(1), row.get(2), row.get(3))
}

// The historical codec is deliberately fixed here independently of the scoped
// builder. Struct order preserves its original outer bytes, not just JSON meaning.
#[derive(Serialize)]
struct OriginalStructuralSubject {
    format: &'static str,
    subject_id: Uuid,
    package_selector: &'static str,
    candidate: Value,
    dependencies: Value,
    base_comparison: Value,
    package_context: Value,
    q1_qualification: bool,
    semantic_approval: bool,
    catalogue_activation: bool,
}
#[derive(Serialize)]
struct OriginalStructuralEnvelope {
    format: &'static str,
    evidence_id: Uuid,
    kind: &'static str,
    validation_mode: &'static str,
    association_checksum: String,
    components: Vec<OriginalStructuralReference>,
    succeeded: bool,
    reviewed_evidence: Vec<Value>,
    report: Value,
}
#[derive(Serialize, Deserialize)]
struct OriginalStructuralReference {
    uuid: Uuid,
    class_code: i32,
    version: u64,
    checksum: String,
}

async fn assert_installation_subject_store_boundary(pool: &PgPool) {
    use brassclaw_skills::review_submission_store::installation as store;
    let mut client = pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .start()
        .await
        .unwrap();
    let mut originals = Vec::new();
    let mut negative_ids = Vec::new();
    for (format, selector) in [
        (
            "installation-validator-subject-record/1",
            "validator:structural-presence",
        ),
        (
            "installation-pure-fixture-subject/1",
            "validator:pure-qualification:workflow",
        ),
    ] {
        let row = tx
            .query_one(
                "SELECT evidence_id,evidence_bytes,checksum FROM reborn_component_review_evidence
             WHERE evidence_bytes::jsonb #>> '{report,format}'=$1
             AND evidence_bytes::jsonb #>> '{report,package_selector}'=$2
             ORDER BY evidence_id LIMIT 1",
                &[&format, &selector],
            )
            .await
            .unwrap();
        let id: Uuid = row.get(0);
        let bytes: String = row.get(1);
        let checksum: String = row.get(2);
        let original = strict_json(&bytes, REVISION_LIMITS).unwrap();
        let read = store::read_subject_in_transaction(&tx, id, REVISION_LIMITS)
            .await
            .unwrap()
            .expect("each actual allowed original pair must read back");
        assert_eq!(read.reference().id, id);
        assert_eq!(read.reference().checksum, checksum);
        assert_eq!(read.value()["subject_bytes"], bytes);
        assert_eq!(evidence::checksum(&bytes), checksum);
        if format == "installation-validator-subject-record/1" {
            let subject = &original["report"];
            let candidate_id =
                Uuid::parse_str(subject["candidate"]["reference"]["uuid"].as_str().unwrap())
                    .unwrap();
            let identity = json!({"format":"installation-validator-subject-identity/1",
                "candidate":subject["candidate"]["reference"],"components":original["components"],
                "package_context":subject["package_context"]})
            .to_string();
            let historical_id = Uuid::new_v5(&candidate_id, identity.as_bytes());
            assert_eq!(
                id, historical_id,
                "the old identity contains no fixture scope"
            );
            let report = OriginalStructuralSubject {
                format: "installation-validator-subject-record/1",
                subject_id: historical_id,
                package_selector: "validator:structural-presence",
                candidate: subject["candidate"].clone(),
                dependencies: subject["dependencies"].clone(),
                base_comparison: Value::Null,
                package_context: subject["package_context"].clone(),
                q1_qualification: false,
                semantic_approval: false,
                catalogue_activation: false,
            };
            let historical = OriginalStructuralEnvelope {
                format: "component-review-evidence/1",
                evidence_id: historical_id,
                kind: "behavior",
                validation_mode: "system_seed",
                association_checksum: subject["package_context"]["association_checksum"]
                    .as_str()
                    .unwrap()
                    .to_owned(),
                components: serde_json::from_value(original["components"].clone()).unwrap(),
                succeeded: false,
                reviewed_evidence: vec![],
                report: serde_json::to_value(report).unwrap(),
            };
            assert_eq!(
                serde_json::to_string(&historical).unwrap(),
                bytes,
                "the existing structural codec's full bytes remain unchanged"
            );
        }
        let other_format = if format == "installation-validator-subject-record/1" {
            "installation-pure-fixture-subject/1"
        } else {
            "installation-validator-subject-record/1"
        };
        let other_selector = if selector == "validator:structural-presence" {
            "validator:pure-qualification:workflow"
        } else {
            "validator:structural-presence"
        };
        for (case, field, value) in [
            ("crossed_format", "format", json!(other_format)),
            (
                "crossed_selector",
                "package_selector",
                json!(other_selector),
            ),
            ("positive_q1", "q1_qualification", json!(true)),
            ("positive_semantics", "semantic_approval", json!(true)),
            ("positive_activation", "catalogue_activation", json!(true)),
            ("positive_envelope", "succeeded", json!(true)),
        ] {
            let negative_id = Uuid::new_v5(&id, format!("f01-store-boundary:{case}").as_bytes());
            let mut negative = original.clone();
            negative["evidence_id"] = json!(negative_id);
            negative["report"]["subject_id"] = json!(negative_id);
            if field == "succeeded" {
                negative[field] = value;
            } else {
                negative["report"][field] = value;
            }
            let negative_bytes = negative.to_string();
            assert_eq!(tx.execute(
                "INSERT INTO reborn_component_review_evidence(evidence_id,evidence_bytes,checksum) VALUES($1,$2,$3)",
                &[&negative_id, &negative_bytes, &evidence::checksum(&negative_bytes)],
            ).await.unwrap(), 1);
            assert!(
                matches!(
                    store::read_subject_in_transaction(&tx, negative_id, REVISION_LIMITS).await,
                    Err(brassclaw_skills::review_submission_store::SubmissionStoreError::Invalid)
                ),
                "actual Store reader must reject {format}/{case} as invalid data"
            );
            negative_ids.push(negative_id);
        }
        originals.push((id, bytes, checksum));
    }
    assert_ne!(originals[0].0, originals[1].0);
    // Negative fixtures have new IDs and exist only inside this test transaction.
    // Never update, delete or commit a change to an immutable original.
    tx.rollback().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    for (id, bytes, checksum) in originals {
        let row = tx.query_one("SELECT evidence_bytes,checksum FROM reborn_component_review_evidence WHERE evidence_id=$1", &[&id]).await.unwrap();
        assert_eq!(row.get::<_, String>(0), bytes);
        assert_eq!(row.get::<_, String>(1), checksum);
        assert!(
            store::read_subject_in_transaction(&tx, id, REVISION_LIMITS)
                .await
                .unwrap()
                .is_some()
        );
    }
    assert_eq!(tx.query_one("SELECT count(*) FROM reborn_component_review_evidence WHERE evidence_id=ANY($1::uuid[])", &[&negative_ids]).await.unwrap().get::<_,i64>(0),0);
    tx.commit().await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_pure_checker_subjects_keep_private_tuple_returns_and_original_typed_fingerprints() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    rig.configure_runtime_memory(brassclaw_product_workflow::MontyMemoryMode::Manual)
        .await;
    let home = tempfile::tempdir().unwrap();
    // This development fixture inspects the actual qualification subjects.
    // Normal installation transfers shipped validation without creating them.
    let runtime = Box::pin(crate::shipped_validation::qualify_package(
        crate::build_reborn_runtime(crate::RebornRuntimeInput::from_services(
            rig.build_input("pure-checker-native", home.path())
                .with_runtime_policy(crate::local_dev_runtime_policy().unwrap()),
        )),
    ))
    .await
    .unwrap();
    let before = counts(&rig.pool).await;
    let proof = read_proof(&runtime, rig.pool.clone()).await;
    assert_installation_subject_store_boundary(&rig.pool).await;
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    let expected_walks = proof
        .structural
        .contexts
        .iter()
        .chain(&proof.contexts)
        .map(|context| (context.operation_id, 1))
        .collect::<BTreeMap<_, _>>();
    let (references, walks) =
        super::super::tests::audit_original_walks(proof.proof_references(&tx)).await;
    let references = references.unwrap();
    assert_eq!(
        walks, expected_walks,
        "each complete original is verified once in this invocation"
    );
    let (second, walks) =
        super::super::tests::audit_original_walks(proof.verify_in_transaction(&tx)).await;
    second.unwrap();
    assert_eq!(
        walks, expected_walks,
        "a separate invocation must perform every check again"
    );
    let mut expected_references = Vec::new();
    for context in &proof.contexts {
        let id = if context.profile.as_ref().unwrap().approves_function() {
            context.id("approval")
        } else {
            context.id("behavior")
        };
        let bytes = if context.profile.as_ref().unwrap().approves_function() {
            let row = tx.query_one("SELECT approval_bytes,checksum FROM reborn_pure_component_approvals WHERE approval_id=$1", &[&id]).await.unwrap();
            let bytes: String = row.get(0);
            assert_eq!(evidence::checksum(&bytes), row.get::<_, String>(1));
            bytes
        } else {
            evidence::read_evidence(&tx, id).await.unwrap().unwrap()
        };
        expected_references.push(json!(reference(id, &bytes)));
    }
    assert_eq!(references, expected_references);
    for context in proof.structural.contexts.iter().chain(&proof.contexts) {
        let fresh_claim = context.claim_bytes().unwrap();
        let checksum = evidence::checksum(&fresh_claim);
        let components = context.evidence_components().unwrap();
        assert_eq!(context.claim_checksum, checksum);
        assert!(context.envelope_components == components);
        let id = context.id("source");
        let (bytes, report) = context
            .read::<Value>(&tx, id, "behavior", false)
            .await
            .unwrap()
            .unwrap();
        // The former per-record algorithm is the wire-compatibility oracle.
        // Comparing actual stored originals avoids treating a cached digest as
        // proof of either record integrity or a successful native execution.
        let legacy = evidence::system_record(id, "behavior", false, &checksum, &components, report);
        assert!(
            bytes == legacy,
            "immutable envelope caching changed original canonical bytes"
        );
    }
    assert_eq!(proof.contexts.len(), 12);
    for context in &proof.contexts {
        let profile = context.profile.as_ref().unwrap();
        let is_function = matches!(profile.scope, Scope::Function);
        assert_eq!(
            tx.query_one(
                "SELECT EXISTS(SELECT 1 FROM reborn_pure_component_approvals WHERE approval_id=$1)",
                &[&context.id("approval")]
            )
            .await
            .unwrap()
            .get::<_, bool>(0),
            is_function
        );
        if !is_function {
            assert!(context.approval_bytes().is_err());
        }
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
            assert!(
                context.verify_observed(suite, &observed).is_err(),
                "foreign input with identical output must fail"
            );
            if !suite.python_stop {
                let (_, mut altered) = context
                    .read::<Observed>(
                        &tx,
                        context.id(&format!("{}:observed", suite.variant)),
                        "behavior",
                        false,
                    )
                    .await
                    .unwrap()
                    .unwrap();
                altered.steps[0].result_checksum = Some("00".repeat(32));
                assert!(
                    context.verify_observed(suite, &altered).is_err(),
                    "receipt cannot replace the accepted native value"
                );
            }
        }
    }
    let reader = &proof.contexts[1];
    let tuple = reader
        .claim
        .suites
        .iter()
        .find(|s| s.variant == "subject_tuple")
        .unwrap();
    let representation = &tuple.expected_receipt.as_ref().unwrap()["return"];
    assert_eq!(representation["native_kind"], "tuple2");
    assert_eq!(representation["first_kind"], "dict");
    assert_eq!(representation["second_kind"], "list");
    assert!(
        proof.contexts[3].claim.suites.len() > 140,
        "complete recursive boundary gallery is mandatory"
    );
    assert_eq!(tx.query_one("SELECT count(*) FROM reborn_component_review_evidence WHERE evidence_bytes::jsonb #>> '{report,format}'='pure-checker-workflow-report/1'",&[]).await.unwrap().get::<_,i64>(0),1);
    tx.commit().await.unwrap();
    drop(client);
    let foreign = crate::runtime::test_pg::pg_rig().await;
    let mut foreign_client = foreign.pool.get().await.unwrap();
    let foreign_tx = foreign_client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .unwrap();
    assert!(
        matches!(proof.proof_references(&foreign_tx).await,
        Err(RebornBuildError::InvalidConfig { reason }) if reason == "checker original reservation missing"),
        "a real opaque proof cannot supply success in another empty migrated database snapshot"
    );
    foreign_tx.commit().await.unwrap();
    drop(foreign_client);
    drop(foreign);
    assert_eq!(
        before,
        counts(&rig.pool).await,
        "reading completed qualification cannot create admissions or authored review work"
    );

    let settings = runtime.webui_monty_settings_store();
    let current = settings.get("default", "default").await.unwrap();
    let mut smaller = current.execution_limits;
    let original = u64::try_from(proof.contexts[3].claim_bytes().unwrap().len()).unwrap();
    smaller.max_value_bytes = smaller.max_value_bytes.min(original / 2);
    assert!(smaller.max_value_bytes < original);
    smaller.validate().unwrap();
    settings
        .upsert(
            "default",
            "default",
            &serde_json::from_value(
                json!({"expected_revision":current.revision,"execution_limits":smaller}),
            )
            .unwrap(),
        )
        .await
        .unwrap();
    let pool =
        Arc::new(brassclaw_pg::pool::build_pool_with_max_size(rig.url.expose_secret(), 1).unwrap());
    let reread = tokio::time::timeout(
        std::time::Duration::from_secs(60),
        read_proof(&runtime, pool.clone()),
    )
    .await
    .expect("original readback releases pool1 between evidence transactions");
    tokio::time::timeout(
        std::time::Duration::from_secs(60),
        crate::validator_inventory_review::assert_original_pure_workflow_readback(
            &runtime.installed_catalogue,
            pool.clone(),
            &reread,
        ),
    )
    .await
    .expect("whole W original readback uses pool1 without native replay");
    for (old, new) in proof.contexts.iter().zip(&reread.contexts) {
        assert_eq!(old.operation_bytes, new.operation_bytes);
        assert!(old.reservation == new.reservation);
    }
    assert_eq!(
        before,
        counts(&rig.pool).await,
        "smaller acknowledged limits do not change original fixtures or replay checkers"
    );
    pool.close();
    drop(pool);
    drop(reread);
    drop(proof);
    runtime.shutdown().await.unwrap();
}

#[tokio::test]
async fn native_pure_fixture_transport_rejects_non_json_returns_before_encoding() {
    use brassclaw_monty_host::{
        process::installed_worker,
        utility::{self, UtilityLimits, UtilityRequest},
    };
    use brassclaw_skills::value_contract::{InputContract, ValueContract};
    let worker = installed_worker().unwrap();
    let limits = UtilityLimits::from_execution(Default::default()).unwrap();
    for source in ["(1, 2)", "b'bytes'", "float('inf')"] {
        let error = utility::execute(
            &worker,
            UtilityRequest::Evaluate {
                source: source.into(),
                inputs: BTreeMap::new(),
                bounds: limits.bounds,
                max_compute_time: std::time::Duration::from_secs(10),
            },
            limits.process,
        )
        .await
        .expect_err("native non-JSON return must fail before an encoder can see it");
        assert_eq!(error.kind, ProcessFailure::Vm(VmFailure::InvalidResult));
        let UtilityRequest::Evaluate {
            source: original, ..
        } = *error.request
        else {
            panic!("original native request required")
        };
        assert_eq!(original, source);
        assert!(error.containment_error.is_none() && error.reap_error.is_none());
    }
    let integer =
        ValueContract::result_from_value(&json!({"type":"integer","checks":[]}), REVISION_LIMITS)
            .unwrap();
    assert!(integer.validate(&json!(true)).is_err());
    assert!(integer.validate(&json!(1)).is_ok());
    let inputs = InputContract::from_value(
        &json!({"value":{"type":"integer","required":false,"default":1,"checks":[]}}),
        REVISION_LIMITS,
    )
    .unwrap();
    assert_eq!(
        inputs.bind(&json!({})).unwrap().get("value"),
        Some(&json!(1))
    );
    assert!(inputs.bind(&json!({"value":null})).is_err());
    assert!(inputs.bind(&json!({"value":true})).is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_python_stop_after_control_yield_keeps_actual_start_origin() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    rig.configure_runtime_memory(brassclaw_product_workflow::MontyMemoryMode::Manual)
        .await;
    let home = tempfile::tempdir().unwrap();
    let runtime = crate::build_reborn_runtime(crate::RebornRuntimeInput::from_services(
        rig.build_input("yielded-python-stop-native", home.path())
            .with_runtime_policy(crate::local_dev_runtime_policy().unwrap()),
    ))
    .await
    .unwrap();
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
    // Use the real private fixture owner and native worker. Bounded pure work
    // must actually cross a scheduler yield before its exact expected exception.
    let id = Uuid::new_v4();
    let encoder = brassclaw_skills::pure_case_components::drafts()
        .unwrap()
        .into_iter()
        .find(|d| d.uuid() == brassclaw_skills::pure_case_components::encoder_id())
        .unwrap();
    let mut definition: Value = serde_json::from_str(encoder.exact_bytes()).unwrap();
    definition["uuid"] = json!(id);
    definition["document"]["content"] = json!(
        "def encode_original_pure_case_receipt(inputs):\n    import json\n    count = 0\n    for i in range(2000000):\n        count += 1\n    raise ValueError('expected native yielded stop')\n"
    );
    let draft = ComponentRevisionDraft::from_json(&definition.to_string()).unwrap();
    let suite = fixtures::Suite {
        runtime_input: None,
        variant: "yielded_stop".into(),
        steps: vec![fixtures::FixtureStep {
            id: "0:1".into(),
            component: id,
            export: "encode_original_pure_case_receipt".into(),
            constants: json!({"case_outcome_json":"original typed fixture input"}),
            results: BTreeMap::new(),
        }],
        expected_receipt: None,
        python_stop: true,
        expected_python_line: Some("ValueError: expected native yielded stop".into()),
    };
    let recipe = fixtures::recipe_at(Uuid::new_v4(), id, std::slice::from_ref(&suite)).unwrap();
    let contexts = qualify_specs(
        base,
        vec![Spec {
            candidate: draft.clone(),
            recipe,
            suites: vec![suite],
            dependencies: vec![],
            profile: Some(Arc::new(Profile {
                scope: Scope::Instrument,
                subject: id,
                drafts: BTreeMap::from([(id, draft)]),
                expected: BTreeMap::from([("yielded_stop".into(), BTreeMap::new())]),
                prerequisites: vec![],
                native_inputs: vec![],
                pure_original: None,
            })),
        }],
    )
    .await
    .unwrap();
    let context = &contexts[0];
    let suite = &context.claim.suites[0];
    let mut client = rig.pool.get().await.unwrap();
    let tx = client
        .build_transaction()
        .read_only(true)
        .start()
        .await
        .unwrap();
    let (_, original) = context
        .read::<Observed>(&tx, context.id("yielded_stop:observed"), "behavior", false)
        .await
        .unwrap()
        .unwrap();
    tx.commit().await.unwrap();
    drop(client);
    context.verify_observed(suite, &original).unwrap();
    assert!(
        matches!(
            serde_json::from_str::<WorkerCommand>(
                original.steps[0].python_failure_command.as_ref().unwrap()
            )
            .unwrap(),
            WorkerCommand::Recipe {
                command: RecipeCommand::ResumeControl { .. }
            }
        ),
        "this native regression must actually fail on a control resume"
    );
    assert!(original.steps[0].python_failure_start.is_some());
    for field in [
        "missing", "context", "source", "inputs", "aliases", "request",
    ] {
        let mut altered = original.clone();
        if field == "missing" {
            altered.steps[0].python_failure_start = None;
        } else {
            let start = altered.steps[0].python_failure_start.as_mut().unwrap();
            match field {
                "context" => start.context = serde_json::from_value(json!(Uuid::new_v4())).unwrap(),
                "source" => start.source_checksum = "00".repeat(32),
                "inputs" => start.input_checksum = "00".repeat(32),
                "aliases" => start.aliases_empty = false,
                "request" => start.request = Uuid::nil(),
                _ => unreachable!(),
            }
        }
        assert!(
            context.verify_observed(suite, &altered).is_err(),
            "foreign or absent original Start evidence must fail: {field}"
        );
    }
    // Matching forged observation fingerprints still cannot replace the
    // exact original typed fixture inputs checked by the workflow reader.
    let mut altered = original.clone();
    altered.steps[0].input_checksum = "00".repeat(32);
    altered.steps[0]
        .python_failure_start
        .as_mut()
        .unwrap()
        .input_checksum = "00".repeat(32);
    assert!(context.verify_observed(suite, &altered).is_err());
    let mut altered = original.clone();
    altered.steps[0].python_diagnostic = Some("NameError: unrelated failure".into());
    assert!(context.verify_observed(suite, &altered).is_err());
    let mut altered = original.clone();
    altered.steps[0].python_failure_command = Some(
        serde_json::to_string(&WorkerCommand::Recipe {
            command: RecipeCommand::Preload {
                context: original.steps[0]
                    .python_failure_start
                    .as_ref()
                    .unwrap()
                    .context,
                definitions: vec![],
            },
        })
        .unwrap(),
    );
    assert!(
        context.verify_observed(suite, &altered).is_err(),
        "preload is not invocation"
    );
    runtime.shutdown().await.unwrap();
}

#[test]
fn historical_immediate_python_stop_observation_keeps_its_shape() {
    // Serialization compatibility only; this does not fabricate native evidence.
    let original = json!({
        "id":"0:1", "input_checksum":"01".repeat(32), "result_checksum":null,
        "max_depth":10, "max_nodes":100, "max_bytes":1000,
        "python_failure_command":"original Start bytes", "python_diagnostic":"ValueError: original"
    });
    let fact: StepFact = serde_json::from_value(original.clone()).unwrap();
    assert!(fact.python_failure_start.is_none());
    assert_eq!(serde_json::to_value(fact).unwrap(), original);
}
