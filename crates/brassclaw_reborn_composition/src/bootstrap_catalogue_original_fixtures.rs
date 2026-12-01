//! Closed native original-backed checking cases, never live candidates or Q1.
//! The production author transaction is acknowledged as rolled back before any
//! observation is retained or its subject reaches the contained Monty checker.
use super::*;
use crate::pg_extension_catalogue_store::{NewPgExtensionCatalogue, PgExtensionCatalogueStore};
use crate::validation_queue::ValidationQueueStore;
use brassclaw_engine::memory::retrieval_source::ComponentScope;
use brassclaw_skills::review_submission_store::{
    PgReviewSubmissionStore, PreparedReviewContext, ReviewSubmissionDraft, queue,
};

pub(super) const KEYS: [&str; 6] = [
    "empty",
    "rich",
    "legacy",
    "retained-recipe",
    "duplicate-groups",
    "missing-recipe",
];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Identity {
    format: String,
    case: String,
    worker_checksum: String,
    application_checksum: String,
    selected: Vec<ComponentRevisionRef>,
    support: BTreeMap<String, String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Observation {
    format: String,
    origin: String,
    identity: String,
    subject: Value,
    queue_id: Uuid,
    binding_checksum: String,
    component_bytes: String,
    queue_bytes: String,
    complete_row: Value,
    changed_row_is_current: bool,
    missing_queue_is_current: bool,
    rollback_counts: [i64; 7],
}
pub(in super::super) struct OriginalCase {
    pub(super) subject: Value,
    pub(super) expected: Vec<Value>,
    pub(super) native_input: (RecordRef, String),
    identity: Identity,
}

fn support() -> BTreeMap<String, String> {
    [
        (
            "fixture",
            include_str!("bootstrap_catalogue_original_fixtures.rs"),
        ),
        ("author", include_str!("pg_extension_catalogue_store.rs")),
        ("queue", include_str!("validation_review.rs")),
        (
            "subject",
            include_str!("../../brassclaw_skills/src/review_submission_store.rs"),
        ),
        (
            "binding",
            include_str!("../../brassclaw_skills/src/review_queue_binding.rs"),
        ),
        (
            "catalogue-schema",
            include_str!("../../brassclaw_pg/migrations/V053__reborn_extension_catalogues.sql"),
        ),
        (
            "original-schema",
            include_str!("../../brassclaw_pg/migrations/V206__original_review_queue_bindings.sql"),
        ),
        (
            "original-policy",
            include_str!("bootstrap_shipped_r1_policy.rs"),
        ),
    ]
    .into_iter()
    .map(|(name, source)| (name.into(), evidence::checksum(source)))
    .collect()
}
fn selected(program: &RetainedToolProgram) -> Vec<ComponentRevisionRef> {
    program
        .inputs()
        .instruction()
        .snapshot()
        .revisions()
        .values()
        .map(|revision| revision.reference())
        .collect()
}
fn expected(key: &str) -> Result<Vec<Value>, RebornBuildError> {
    if !KEYS.contains(&key) {
        return Err(invalid("unknown native Catalogue fixture"));
    }
    let structure = if key == "duplicate-groups" {
        vec!["catalogue.task_groups: duplicate group name"]
    } else {
        vec![]
    };
    let references = match key {
        "duplicate-groups" => {
            vec!["catalogue references: valid original catalogue structure required"]
        }
        "missing-recipe" => vec![
            "catalogue.task_groups: referenced Recipe name is missing from the original child inventory: absent original Recipe",
        ],
        _ => vec![],
    };
    Ok(vec![
        cases::rule(FIXTURE_RULES[0].0, &structure),
        cases::rule(FIXTURE_RULES[1].0, &references),
        cases::rule(FIXTURE_RULES[2].0, &[]),
    ])
}
fn row(
    scope: &ComponentScope,
    program: &RetainedToolProgram,
    key: &str,
) -> Result<NewPgExtensionCatalogue, RebornBuildError> {
    let recipe = program.inputs().instruction().recipe();
    let graph = program.inputs().instruction().snapshot().revisions();
    let recipe_name = graph[&recipe.uuid].draft().document()["name"]
        .as_str()
        .ok_or_else(|| invalid("actual retained Recipe name missing"))?;
    let (groups, children) = match key {
        "empty" => (json!([]), vec![]),
        "rich" => (
            json!([{"group_name":"Ü🙂","description":"Literal host.forbidden() prose"}]),
            vec![],
        ),
        "legacy" => (
            json!([{"group_name":"legacy","summary":"Original legacy description"}]),
            vec![],
        ),
        "retained-recipe" => (
            json!([{"group_name":"original","recipe_ids":[recipe_name]}]),
            vec![recipe.uuid],
        ),
        "duplicate-groups" => (
            json!([{"group_name":"duplicate"},{"group_name":"duplicate"}]),
            vec![],
        ),
        "missing-recipe" => (
            json!([{"group_name":"original","recipe_ids":["absent original Recipe"]}]),
            vec![],
        ),
        _ => return Err(invalid("unknown native Catalogue fixture")),
    };
    Ok(NewPgExtensionCatalogue {
        tenant_id: scope.tenant_id.clone(),
        user_id: scope.user_id.clone(),
        agent_id: scope.agent_id.clone(),
        project_id: scope.project_id.clone(),
        name: format!("Rollback-only Catalogue fixture {key}"),
        description: "Actual original metadata, not a component approval".into(),
        version: "1".into(),
        overview_doc: "Literal metadata; no candidate execution".into(),
        task_groups: groups,
        child_component_ids: children,
        intent_index: Some(json!({"opaque audit": ["{{vars.x}}", "Ü\n'", 7]})),
        prior_knowledge_content: Some("Exact original prior knowledge".into()),
        override_prompt_creation: true,
        consumer_tags: vec!["02:orchestrator".into(), "05:validator".into()],
        intent_examples: None,
        source: "authored".into(),
        dependency_registry: Some(json!({"opaque": [false, null]})),
    })
}
fn document(row: &NewPgExtensionCatalogue) -> Value {
    json!({"name":row.name,"description":row.description,"version":row.version,
        "overview_doc":row.overview_doc,"task_groups":row.task_groups,
        "child_component_ids":row.child_component_ids,"intent_index":row.intent_index,
        "prior_knowledge_content":row.prior_knowledge_content,
        "override_prompt_creation":row.override_prompt_creation,"consumer_tags":row.consumer_tags,
        "intent_examples":row.intent_examples,"source":row.source,
        "dependency_registry":row.dependency_registry,"similarity_parent_id":null,
        "replaces_id":null,"parent_version":null})
}

async fn observe(
    base: &SessionInput,
    program: &RetainedToolProgram,
    key: &str,
    id: Uuid,
    identity: &str,
) -> Result<Observation, RebornBuildError> {
    let component = Uuid::new_v5(&id, b"rollback-only component");
    let submission = Uuid::new_v5(&id, b"rollback-only submission");
    let scope = ComponentScope {
        tenant_id: crate::bootstrap_validation::NAMESPACE.into(),
        user_id: "qualification".into(),
        agent_id: "catalogue-checking".into(),
        project_id: id.to_string(),
    };
    let row = row(&scope, program, key)?;
    let direct = row.child_component_ids.clone();
    let dependencies = if direct.is_empty() {
        vec![]
    } else {
        program
            .inputs()
            .instruction()
            .snapshot()
            .select_roots(&direct)
            .map_err(invalid)?
            .revisions()
            .values()
            .map(|revision| revision.reference())
            .collect()
    };
    let candidate = ComponentRevisionDraft::from_json_with_preparation(
        &json!({"format":"component-revision/1","uuid":component,"class_code":23,
            "document":document(&row),"dependencies":direct,"association":null})
        .to_string(),
        Some(base.preparation.original()),
    )
    .map_err(invalid)?;
    let draft = ReviewSubmissionDraft::new_prepared(
        submission,
        "controlled native rollback-only fixture",
        candidate,
        None,
        dependencies,
        PreparedReviewContext {
            expected_previous_version: 0,
            partner: None,
            preparation: base.preparation.original().clone(),
        },
    )
    .map_err(invalid)?;
    let store = PgExtensionCatalogueStore::new(base.pool.clone());
    let queue_store = ValidationQueueStore::new(base.pool.clone());
    let limits = brassclaw_skills::review_submission_store::preparation_value_limits(
        base.preparation.original(),
    )
    .map_err(invalid)?;
    io::bounded_for(base.storage.as_ref(), "catalogue_fixture_original", id, async {
        let mut client = io::acquire(&base.pool).await?;
        let tx = client.build_transaction().isolation_level(IsolationLevel::RepeatableRead)
            .start().await.map_err(invalid)?;
        let (original, created) = store.create_and_submit_review_in_transaction(
            &tx, row, &draft, &queue_store).await.map_err(invalid)?;
        if !created { return Err(invalid("rollback-only fixture already has a live original")); }
        tx.batch_execute("SET CONSTRAINTS ALL IMMEDIATE").await.map_err(invalid)?;
        let subject = PgReviewSubmissionStore::read_validator_subject_in_transaction(
            &tx, submission, limits).await.map_err(invalid)?
            .ok_or_else(|| invalid("actual Catalogue fixture original missing"))?;
        if subject.subject_checksum() != original.checksum || subject.candidate() != original.candidate
            || subject.is_function_review() {
            return Err(invalid("Catalogue fixture original identity differs"));
        }
        let queue_id: Uuid = tx.query_one("SELECT id FROM reborn_validation_queue WHERE component_id=$1",
            &[&component]).await.map_err(invalid)?.get(0);
        let binding = queue::read_in_transaction(&tx, queue_id).await.map_err(invalid)?
            .ok_or_else(|| invalid("actual Catalogue fixture queue missing"))?;
        binding.require_subject(&subject).map_err(invalid)?;
        if binding.candidate().map_err(invalid)? != subject.candidate()
            || !ValidationQueueStore::original_queue_is_current(&tx, submission).await.map_err(invalid)? {
            return Err(invalid("actual Catalogue fixture current queue differs"));
        }
        let complete_row = tx.query_one("SELECT to_jsonb(c) FROM reborn_extension_catalogues c WHERE id=$1",
            &[&component]).await.map_err(invalid)?.get(0);
        tx.batch_execute("SAVEPOINT original_fixture_probe").await.map_err(invalid)?;
        tx.execute("UPDATE reborn_extension_catalogues SET overview_doc='changed after capture' WHERE id=$1",
            &[&component]).await.map_err(invalid)?;
        let changed_row_is_current = ValidationQueueStore::original_queue_is_current(&tx, submission)
            .await.map_err(invalid)?;
        tx.batch_execute("ROLLBACK TO SAVEPOINT original_fixture_probe").await.map_err(invalid)?;
        tx.execute("DELETE FROM reborn_validation_queue WHERE id=$1", &[&queue_id]).await.map_err(invalid)?;
        let missing_queue_is_current = ValidationQueueStore::original_queue_is_current(&tx, submission)
            .await.map_err(invalid)?;
        let unchanged = PgReviewSubmissionStore::read_validator_subject_in_transaction(
            &tx, submission, limits).await.map_err(invalid)?
            .ok_or_else(|| invalid("immutable fixture original disappeared"))?;
        if changed_row_is_current || missing_queue_is_current || unchanged.value() != subject.value() {
            return Err(invalid("actual Catalogue original guard probe failed"));
        }
        // No fixture escapes an unacknowledged rollback. An uncertain client
        // is detached by EvidenceClient; no observation is published from it.
        tx.rollback().await.map_err(invalid)?;
        let tx = client.build_transaction().isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true).start().await.map_err(invalid)?;
        let counts = tx.query_one("SELECT
            (SELECT count(*) FROM reborn_extension_catalogues WHERE id=$1),
            (SELECT count(*) FROM reborn_validation_queue WHERE component_id=$1),
            (SELECT count(*) FROM reborn_component_revisions WHERE component_id=$1),
            (SELECT count(*) FROM reborn_component_review_submissions WHERE submission_id=$2),
            (SELECT count(*) FROM reborn_component_review_requests WHERE submission_id=$2),
            (SELECT count(*) FROM reborn_component_review_queue_bindings WHERE submission_id=$2),
            (SELECT count(*) FROM brassclaw_turns WHERE validator_submission_id=$2)",
            &[&component, &submission]).await.map_err(invalid)?;
        let rollback_counts: [i64; 7] = std::array::from_fn(|index| counts.get(index));
        if rollback_counts != [0; 7] { return Err(invalid("Catalogue qualification left ordinary fixture resources")); }
        tx.commit().await.map_err(invalid)?;
        client.recycle_after_commit();
        Ok(Observation {
            format: "catalogue-rollback-original-observation/1".into(),
            origin: "acknowledged-rollback-only-fixture".into(), identity: identity.into(),
            subject: subject.value().clone(), queue_id, binding_checksum: binding.checksum().into(),
            component_bytes: binding.component_bytes().into(), queue_bytes: binding.queue_bytes().into(),
            complete_row, changed_row_is_current, missing_queue_is_current, rollback_counts,
        })
    }).await
}

/// Authenticate the small original policy before retrieving the full carrier.
/// The expected bytes are already closed-owner data in the selected Profile;
/// reading their envelope metadata does not fetch another unbounded DB value.
pub(in super::super) async fn verify_input(
    tx: &Transaction<'_>,
    reference: &RecordRef,
    expected_bytes: &str,
) -> Result<OriginalCase, RebornBuildError> {
    #[derive(Deserialize)]
    struct Locator<'a> {
        #[serde(borrow)]
        association_checksum: &'a str,
    }
    let locator: Locator<'_> = serde_json::from_str(expected_bytes).map_err(invalid)?;
    let (bytes, policy) =
        shipped_policy::bootstrap(tx, reference.id, locator.association_checksum, &[])
            .await?
            .ok_or_else(|| invalid("native Catalogue original observation missing"))?;
    if bytes != expected_bytes || super::reference(reference.id, &bytes) != *reference {
        return Err(invalid("native Catalogue original observation changed"));
    }
    decode(reference.id, &bytes, &policy)
}
fn decode(
    id: Uuid,
    bytes: &str,
    policy: &shipped_policy::OriginalPolicy,
) -> Result<OriginalCase, RebornBuildError> {
    let envelope: Envelope =
        serde_json::from_value(strict_json(bytes, policy.limits()).map_err(invalid)?)
            .map_err(invalid)?;
    let mut report = envelope.report;
    policy.remove_frame(&mut report)?;
    let observation: Observation = serde_json::from_value(report).map_err(invalid)?;
    let identity: Identity = serde_json::from_value(
        strict_json(&observation.identity, policy.limits()).map_err(invalid)?,
    )
    .map_err(invalid)?;
    let identity_checksum = evidence::checksum(&observation.identity);
    if observation.format != "catalogue-rollback-original-observation/1"
        || observation.origin != "acknowledged-rollback-only-fixture"
        || identity.format != "catalogue-rollback-original-identity/1"
        || Uuid::new_v5(&root_id(), observation.identity.as_bytes()) != id
        || serde_json::to_string(&identity).map_err(invalid)? != observation.identity
        || !KEYS.contains(&identity.case.as_str())
        || observation.changed_row_is_current
        || observation.missing_queue_is_current
        || observation.rollback_counts != [0; 7]
        || observation.queue_id.is_nil()
        || observation.binding_checksum.len() != 64
        || observation.subject["format"] != "component-validator-subject/1"
        || observation.subject["submission_id"]
            != json!(Uuid::new_v5(&id, b"rollback-only submission"))
        || observation.subject["candidate"]["reference"]["uuid"]
            != json!(Uuid::new_v5(&id, b"rollback-only component"))
        || observation.complete_row["id"] != observation.subject["candidate"]["reference"]["uuid"]
        || observation.complete_row["class_code"] != 23
        || policy.encode(
            id,
            "behavior",
            false,
            &identity_checksum,
            &[],
            serde_json::to_value(&observation).map_err(invalid)?,
        )? != bytes
    {
        return Err(invalid(
            "native Catalogue original observation contract differs",
        ));
    }
    Ok(OriginalCase {
        subject: observation.subject,
        expected: expected(&identity.case)?,
        native_input: (reference(id, bytes), bytes.into()),
        identity,
    })
}
pub(super) fn require_identity(
    original: &OriginalCase,
    key: &str,
    program: &RetainedToolProgram,
    worker: &str,
) -> Result<(), RebornBuildError> {
    if original.identity.case != key
        || original.identity.worker_checksum != worker
        || original.identity.selected != selected(program)
        || original.identity.support != support()
    {
        return Err(invalid(
            "native Catalogue original support/selection differs",
        ));
    }
    Ok(())
}
pub(super) async fn prepare(
    base: &SessionInput,
    program: &RetainedToolProgram,
) -> Result<Vec<OriginalCase>, RebornBuildError> {
    let mut cases = Vec::new();
    for key in KEYS {
        let identity = serde_json::to_string(&Identity {
            format: "catalogue-rollback-original-identity/1".into(),
            case: key.into(),
            worker_checksum: hex::encode(base.worker.checksum()),
            application_checksum: base.application_checksum.clone(),
            selected: selected(program),
            support: support(),
        })
        .map_err(invalid)?;
        let digest = evidence::checksum(&identity);
        let id = Uuid::new_v5(&root_id(), identity.as_bytes());
        let read = || {
            io::bounded_for(base.storage.as_ref(), "catalogue_fixture_read", id, async {
                let mut client = io::acquire(&base.pool).await?;
                let tx = client
                    .build_transaction()
                    .isolation_level(IsolationLevel::RepeatableRead)
                    .read_only(true)
                    .start()
                    .await
                    .map_err(invalid)?;
                let original = shipped_policy::bootstrap(&tx, id, &digest, &[]).await?;
                tx.commit().await.map_err(invalid)?;
                client.recycle_after_commit();
                Ok(original)
            })
        };
        let original = match read().await? {
            Some(original) => original,
            None => {
                let observation = observe(base, program, key, id, &identity).await?;
                let policy = shipped_policy::OriginalPolicy::new(base.preparation.original())?;
                let bytes = policy.encode(
                    id,
                    "behavior",
                    false,
                    &digest,
                    &[],
                    serde_json::to_value(observation).map_err(invalid)?,
                )?;
                let write = policy
                    .retain(&base.pool, base.storage.as_ref(), id, &bytes, false)
                    .await;
                match read().await? {
                    Some(original) => {
                        // Concurrent rollback-only probes may have different
                        // queue UUIDs/timestamps. Use the first retained full
                        // original, never overwrite it with this offer.
                        if let Err(error) = write {
                            tracing::debug!(%error, %id, "native Catalogue fixture write resolved through its original readback");
                        }
                        original
                    }
                    None => {
                        write?;
                        return Err(invalid("native Catalogue observation write unresolved"));
                    }
                }
            }
        };
        let case = decode(id, &original.0, &original.1)?;
        require_identity(&case, key, program, &hex::encode(base.worker.checksum()))?;
        cases.push(case);
    }
    Ok(cases)
}
