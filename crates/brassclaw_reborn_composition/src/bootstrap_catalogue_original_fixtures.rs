//! Closed native original-backed checking cases, never live candidates or Q1.
//! The production author transaction is acknowledged as rolled back before any
//! observation is retained or its subject reaches the contained Monty checker.
use super::*;
use crate::pg_extension_catalogue_store::{NewPgExtensionCatalogue, PgExtensionCatalogueStore};
use crate::pg_settings_listing::inner::{
    PgSettingsListingService, SPEC_EXTENSION_CATALOGUES, SettingsListingError,
};
use crate::validation_queue::ValidationQueueStore;
use brassclaw_engine::memory::retrieval_source::{ComponentItem, ComponentScope, PostgresSource};
use brassclaw_skills::review_submission_store::{
    PgReviewSubmissionStore, PreparedReviewContext, ReviewSubmissionDraft, queue,
};

pub(super) const KEYS: [&str; 7] = [
    "empty",
    "rich",
    "legacy",
    "retained-recipe",
    "duplicate-groups",
    "missing-recipe",
    "based-content-edit",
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
    // Historical /1 carriers remain byte-reconstructible and retain their
    // smaller scope. /2 adds administration; /3 additionally observes public
    // delivery through the actual ordinary query inside the same transaction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    consumer: Option<ConsumerObservation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    delivery: Option<DeliveryObservation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    comparison: Option<BaseObservation>,
    // /5 records the real fixed V206 projection and its complete proposed row.
    // Older carriers retain their original scope and never acquire this proof
    // merely because their stored format or current support source changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    projection: Option<ProjectionObservation>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectionObservation {
    format: String,
    fields: Vec<String>,
    reviewed: Value,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BaseObservation {
    submission_id: Uuid,
    subject: Value,
    binding_checksum: String,
    component_bytes: String,
    queue_bytes: String,
    changed_proposal_is_current: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConsumerObservation {
    detail: Value,
    list: Value,
    foreign_detail_missing: bool,
    foreign_list_empty: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeliveryObservation {
    consumer_tag: String,
    token_budget: Option<usize>,
    items: Vec<ComponentItem>,
}
#[derive(Debug, PartialEq, Eq)]
enum ConsumerScope {
    Legacy,
    Administration,
    PublicExclusion,
    PublicExclusionWithBase,
    CompleteProjection,
}
pub(in super::super) struct OriginalCase {
    pub(super) subject: Value,
    pub(super) expected: Vec<Value>,
    pub(super) native_input: (RecordRef, String),
    identity: Identity,
    consumer_scope: ConsumerScope,
}

pub(super) fn support() -> BTreeMap<String, String> {
    [
        (
            "fixture",
            include_str!("bootstrap_catalogue_original_fixtures.rs"),
        ),
        ("author", include_str!("pg_extension_catalogue_store.rs")),
        (
            "administrative-consumer",
            include_str!("pg_settings_listing.rs"),
        ),
        (
            "public-consumer",
            include_str!("../../brassclaw_engine/src/memory/retrieval_source.rs"),
        ),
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
            "catalogue-formatted-projection-schema",
            include_str!("../../brassclaw_pg/migrations/V055__reborn_dependency_registry.sql"),
        ),
        (
            "catalogue-lineage-schema",
            include_str!("../../brassclaw_pg/migrations/V064__drop_parent_mission_id.sql"),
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
        "based-content-edit" => (json!([]), vec![]),
        _ => return Err(invalid("unknown native Catalogue fixture")),
    };
    Ok(NewPgExtensionCatalogue {
        tenant_id: scope.tenant_id.clone(),
        user_id: scope.user_id.clone(),
        agent_id: scope.agent_id.clone(),
        project_id: scope.project_id.clone(),
        name: format!("Rollback-only Catalogue fixture {key}"),
        description: if key == "empty" {
            String::new()
        } else {
            "Actual original metadata, not a component approval".into()
        },
        version: "1".into(),
        overview_doc: "Literal metadata; no candidate execution".into(),
        task_groups: groups,
        child_component_ids: children,
        intent_index: (key != "empty").then(|| json!({"opaque audit": ["{{vars.x}}", "Ü\n'", 7]})),
        prior_knowledge_content: (key != "empty").then(|| "Exact original prior knowledge".into()),
        override_prompt_creation: key != "empty",
        consumer_tags: match key {
            "empty" => vec![],
            // This pending row has a public consumer tag without a private
            // marker, so the real status filter must independently exclude it.
            "legacy" => vec!["02:orchestrator".into()],
            _ => vec!["02:orchestrator".into(), "05:validator".into()],
        },
        intent_examples: None,
        source: "authored".into(),
        dependency_registry: (key != "empty").then(|| json!({"opaque": [false, null]})),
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

fn fixture_draft(
    base: &SessionInput,
    program: &RetainedToolProgram,
    component: Uuid,
    submission: Uuid,
    row: &NewPgExtensionCatalogue,
    comparison: Option<ComponentRevisionRef>,
) -> Result<ReviewSubmissionDraft, RebornBuildError> {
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
            "document":document(row),"dependencies":direct,"association":null})
        .to_string(),
        Some(base.preparation.original()),
    )
    .map_err(invalid)?;
    ReviewSubmissionDraft::new_prepared(
        submission,
        "controlled native rollback-only fixture",
        candidate,
        comparison,
        dependencies,
        PreparedReviewContext {
            expected_previous_version: comparison.map_or(0, |reference| reference.version),
            partner: None,
            preparation: base.preparation.original().clone(),
        },
    )
    .map_err(invalid)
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
        tenant_id: format!(
            "{}:catalogue-fixture:{id}",
            crate::bootstrap_validation::NAMESPACE
        ),
        user_id: "qualification".into(),
        agent_id: "catalogue-checking".into(),
        project_id: id.to_string(),
    };
    let initial = if key == "based-content-edit" {
        let row = row(&scope, program, key)?;
        let draft = fixture_draft(
            base,
            program,
            component,
            Uuid::new_v5(&id, b"rollback-only base submission"),
            &row,
            None,
        )?;
        Some((row, draft))
    } else {
        None
    };
    let mut row = row(&scope, program, key)?;
    if initial.is_some() {
        row.overview_doc = "Edited candidate; the original comparison row stays unchanged".into();
    }
    let draft = fixture_draft(
        base,
        program,
        component,
        submission,
        &row,
        initial.as_ref().map(|(_, draft)| draft.candidate()),
    )?;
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
        let (original, created, mut comparison) = if let Some((initial_row, initial_draft)) = initial {
            let (original, created) = store.create_and_submit_review_in_transaction(
                &tx, initial_row, &initial_draft, &queue_store).await.map_err(invalid)?;
            if !created || original.candidate != initial_draft.candidate() {
                return Err(invalid("rollback-only comparison original differs"));
            }
            let initial_subject = PgReviewSubmissionStore::read_validator_subject_in_transaction(
                &tx, original.id, limits).await.map_err(invalid)?
                .ok_or_else(|| invalid("rollback-only comparison subject missing"))?;
            let initial_queue: Uuid = tx.query_one(
                "SELECT id FROM reborn_validation_queue WHERE component_id=$1", &[&component])
                .await.map_err(invalid)?.get(0);
            let initial_binding = queue::read_in_transaction(&tx, initial_queue).await.map_err(invalid)?
                .ok_or_else(|| invalid("rollback-only comparison binding missing"))?;
            initial_binding.require_subject(&initial_subject).map_err(invalid)?;
            let comparison = BaseObservation { submission_id: original.id,
                subject: initial_subject.value().clone(), binding_checksum: initial_binding.checksum().into(),
                component_bytes: initial_binding.component_bytes().into(),
                queue_bytes: initial_binding.queue_bytes().into(), changed_proposal_is_current: false };
            if tx.execute("DELETE FROM reborn_validation_queue WHERE id=$1", &[&initial_queue])
                .await.map_err(invalid)? != 1 {
                return Err(invalid("rollback-only comparison queue changed"));
            }
            queue_store.submit_in_transaction(&tx, &scope, component, 23,
                Some(json!({"content":row.overview_doc}))).await.map_err(invalid)?;
            let queue_id: Uuid = tx.query_one(
                "SELECT id FROM reborn_validation_queue WHERE component_id=$1", &[&component])
                .await.map_err(invalid)?.get(0);
            let original = ValidationQueueStore::submit_original_in_transaction(
                &tx, &draft, &[(scope.clone(), component, queue_id)], &[queue_id], "existing_queue")
                .await.map_err(invalid)?;
            (original, true, Some(comparison))
        } else {
            let (original, created) = store.create_and_submit_review_in_transaction(
                &tx, row, &draft, &queue_store).await.map_err(invalid)?;
            (original, created, None)
        };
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
        // Observe the actual fixed projection owner after deferred guards have
        // run. The independent reader below compares every stored semantic
        // field, all overlapping host fields and the actual proposed edit.
        let projected = tx.query_one("SELECT review_queue_fields(23::smallint),
            review_queue_proposed(23::smallint,$1::jsonb,q.proposed_payload)
            FROM reborn_validation_queue q WHERE q.id=$2",
            &[&serde_json::from_str::<Value>(binding.component_bytes()).map_err(invalid)?, &queue_id])
            .await.map_err(invalid)?;
        let projection = ProjectionObservation {
            format: "catalogue-queue-projection/v206".into(),
            fields: projected.get(0), reviewed: projected.get(1),
        };
        let listing = PgSettingsListingService::new(base.pool.clone(), scope.tenant_id.clone());
        let (class, detail) = listing.get_with_client(&*tx, SPEC_EXTENSION_CATALOGUES, component)
            .await.map_err(invalid)?;
        let list = listing.list_with_client(&*tx, SPEC_EXTENSION_CATALOGUES).await.map_err(invalid)?;
        let foreign = PgSettingsListingService::new(base.pool.clone(), format!("{}-foreign", scope.tenant_id));
        let foreign_detail_missing = match foreign.get_with_client(&*tx, SPEC_EXTENSION_CATALOGUES, component).await {
            Err(SettingsListingError::NotFound(_)) => true,
            Err(error) => return Err(invalid(error)),
            Ok(_) => false,
        };
        let foreign_list_empty = foreign.list_with_client(&*tx, SPEC_EXTENSION_CATALOGUES)
            .await.map_err(invalid)?.items.is_empty();
        let consumer = ConsumerObservation { detail, list: serde_json::to_value(list).map_err(invalid)?,
            foreign_detail_missing, foreign_list_empty };
        if class != 23 { return Err(invalid("Catalogue administrative consumer class differs")); }
        require_consumer(&consumer, &complete_row)?;
        let delivery = DeliveryObservation {
            consumer_tag: "02:orchestrator".into(),
            token_budget: None,
            items: PostgresSource::fetch_for_consumer_with_client(
                &*tx, &scope, None, "02:orchestrator").await.map_err(invalid)?,
        };
        require_delivery(&delivery)?;
        tx.batch_execute("SAVEPOINT original_fixture_probe").await.map_err(invalid)?;
        tx.execute("UPDATE reborn_extension_catalogues SET overview_doc='changed after capture' WHERE id=$1",
            &[&component]).await.map_err(invalid)?;
        let changed_row_is_current = ValidationQueueStore::original_queue_is_current(&tx, submission)
            .await.map_err(invalid)?;
        tx.batch_execute("ROLLBACK TO SAVEPOINT original_fixture_probe").await.map_err(invalid)?;
        if let Some(comparison) = &mut comparison {
            tx.execute("UPDATE reborn_validation_queue SET proposed_payload=$2 WHERE id=$1",
                &[&queue_id, &json!({"content":"changed after original capture"})])
                .await.map_err(invalid)?;
            comparison.changed_proposal_is_current = ValidationQueueStore::original_queue_is_current(
                &tx, submission).await.map_err(invalid)?;
            if comparison.changed_proposal_is_current {
                return Err(invalid("changed Catalogue proposal kept its original binding"));
            }
            tx.batch_execute("ROLLBACK TO SAVEPOINT original_fixture_probe").await.map_err(invalid)?;
        }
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
        let submissions = comparison.as_ref().map_or_else(|| vec![submission],
            |original| vec![submission, original.submission_id]);
        let counts = tx.query_one("SELECT
            (SELECT count(*) FROM reborn_extension_catalogues WHERE id=$1),
            (SELECT count(*) FROM reborn_validation_queue WHERE component_id=$1),
            (SELECT count(*) FROM reborn_component_revisions WHERE component_id=$1),
            (SELECT count(*) FROM reborn_component_review_submissions WHERE submission_id=ANY($2)),
            (SELECT count(*) FROM reborn_component_review_requests WHERE submission_id=ANY($2)),
            (SELECT count(*) FROM reborn_component_review_queue_bindings WHERE submission_id=ANY($2)),
            (SELECT count(*) FROM brassclaw_turns WHERE validator_submission_id=ANY($2))",
            &[&component, &submissions]).await.map_err(invalid)?;
        let rollback_counts: [i64; 7] = std::array::from_fn(|index| counts.get(index));
        if rollback_counts != [0; 7] { return Err(invalid("Catalogue qualification left ordinary fixture resources")); }
        tx.commit().await.map_err(invalid)?;
        client.recycle_after_commit();
        let observation = Observation {
            format: "catalogue-rollback-original-observation/5".into(),
            origin: "acknowledged-rollback-only-fixture".into(), identity: identity.into(),
            subject: subject.value().clone(), queue_id, binding_checksum: binding.checksum().into(),
            component_bytes: binding.component_bytes().into(), queue_bytes: binding.queue_bytes().into(),
            complete_row, changed_row_is_current, missing_queue_is_current, rollback_counts,
            consumer: Some(consumer),
            delivery: Some(delivery),
            comparison,
            projection: Some(projection),
        };
        require_observation_scope(&observation)?;
        require_projection(&observation, limits)?;
        Ok(observation)
    }).await
}

fn require_consumer(consumer: &ConsumerObservation, row: &Value) -> Result<(), RebornBuildError> {
    // Independent exact projection expectations, derived from the authenticated
    // original row rather than from the consumer under qualification.
    let description = row["description"]
        .as_str()
        .ok_or_else(|| invalid("Catalogue original description must be text"))?;
    let expected_list = json!({"items":[{"id":row["id"],"name":row["name"],
        "class_code":23,"prompt_uid":row["prompt_uid"],"validation_status":"pending",
        "tier":null,"consumer_tags":row["consumer_tags"],"description":(!description.is_empty()).then_some(description),
        "version":row["version"]}]});
    if consumer.detail != *row
        || row["validation_status"] != "pending"
        || consumer.list != expected_list
        || !consumer.foreign_detail_missing
        || !consumer.foreign_list_empty
    {
        return Err(invalid(
            "Catalogue original administrative consumer observation differs",
        ));
    }
    Ok(())
}

fn require_delivery(delivery: &DeliveryObservation) -> Result<(), RebornBuildError> {
    if delivery.consumer_tag != "02:orchestrator" || delivery.token_budget.is_some() {
        return Err(invalid(
            "Catalogue original public consumer/budget scope differs",
        ));
    }
    if !delivery.items.is_empty() {
        return Err(invalid("pending Catalogue reached public prompt delivery"));
    }
    Ok(())
}

fn require_comparison(
    observation: &Observation,
    comparison: &BaseObservation,
) -> Result<(), RebornBuildError> {
    let original = &comparison.subject["candidate"];
    let candidate = &observation.subject["candidate"];
    let id = Uuid::new_v5(&root_id(), observation.identity.as_bytes());
    let original_version = original["reference"]["version"].as_u64();
    if comparison.submission_id != Uuid::new_v5(&id, b"rollback-only base submission")
        || comparison.subject["format"] != "component-validator-subject/1"
        || comparison.subject["submission_id"] != json!(comparison.submission_id)
        || comparison.subject.get("base_comparison") != Some(&Value::Null)
        || original_version != Some(1)
        || original_version.and_then(|version| version.checked_add(1))
            != candidate["reference"]["version"].as_u64()
        || original["reference"]["uuid"] != candidate["reference"]["uuid"]
        || original["reference"]["class_code"] != 23
        || candidate["reference"]["class_code"] != 23
        || observation.subject["base_comparison"] != *original
        || observation.component_bytes != comparison.component_bytes
        || original["revision"]["document"]["overview_doc"]
            .as_str()
            .is_none()
        || candidate["revision"]["document"]["overview_doc"]
            .as_str()
            .is_none()
        || observation.complete_row["overview_doc"]
            != original["revision"]["document"]["overview_doc"]
        || candidate["revision"]["document"]["overview_doc"]
            == original["revision"]["document"]["overview_doc"]
        || comparison.binding_checksum.len() != 64
        || hex::decode(&comparison.binding_checksum).is_err()
        || comparison.queue_bytes.is_empty()
        || comparison.changed_proposal_is_current
    {
        return Err(invalid("Catalogue original comparison observation differs"));
    }
    Ok(())
}

// V206 is deliberately a fixed semantic projection. Its SQL column list is
// observed independently; a later SQL/schema change cannot silently enlarge
// this qualification contract. Audit JSON remains opaque data throughout.
const CATALOGUE_PROJECTION_FIELDS: [&str; 15] = [
    "name",
    "description",
    "consumer_tags",
    "dependency_registry",
    "prior_knowledge_content",
    "override_prompt_creation",
    "similarity_parent_id",
    "replaces_id",
    "parent_version",
    "intent_examples",
    "version",
    "overview_doc",
    "task_groups",
    "child_component_ids",
    "intent_index",
];
const CATALOGUE_HOST_FIELDS: [&str; 10] = [
    "id",
    "tenant_id",
    "user_id",
    "agent_id",
    "project_id",
    "class_code",
    "prompt_uid",
    "source",
    "content_hash",
    "formatted_content",
];
const CATALOGUE_LIFECYCLE_FIELDS: [&str; 5] = [
    "created_at",
    "updated_at",
    "last_audit_at",
    "audit_failure_count",
    "validation_status",
];

fn require_projection(
    observation: &Observation,
    limits: brassclaw_skills::value_contract::ContractLimits,
) -> Result<(), RebornBuildError> {
    let projection = observation
        .projection
        .as_ref()
        .ok_or_else(|| invalid("Catalogue complete projection original missing"))?;
    let component = strict_json(&observation.component_bytes, limits).map_err(invalid)?;
    let queue = strict_json(&observation.queue_bytes, limits).map_err(invalid)?;
    let mut expected = observation
        .complete_row
        .as_object()
        .cloned()
        .ok_or_else(|| invalid("Catalogue complete row must be an object"))?;
    if expected.len()
        != CATALOGUE_PROJECTION_FIELDS.len()
            + CATALOGUE_HOST_FIELDS.len()
            + CATALOGUE_LIFECYCLE_FIELDS.len()
        || CATALOGUE_PROJECTION_FIELDS
            .iter()
            .chain(&CATALOGUE_HOST_FIELDS)
            .chain(&CATALOGUE_LIFECYCLE_FIELDS)
            .any(|field| !expected.contains_key(*field))
    {
        return Err(invalid(
            "Catalogue original contains missing or unclassified stored fields",
        ));
    }
    // Exactly the lifecycle fields present in V053 and excluded by V206's
    // review_component_bytes. No arbitrary semantic field is dropped here.
    for field in CATALOGUE_LIFECYCLE_FIELDS {
        if expected.remove(field).is_none() {
            return Err(invalid("Catalogue complete lifecycle field missing"));
        }
    }
    if component != Value::Object(expected.clone())
        || projection.format != "catalogue-queue-projection/v206"
        || projection
            .fields
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            != CATALOGUE_PROJECTION_FIELDS
        || queue["id"] != json!(observation.queue_id)
        || queue["component_id"] != observation.complete_row["id"]
        || queue["component_class"] != 23
        || component["class_code"] != 23
        || queue["original_binding_required"] != true
        || observation.subject["actor"] != "controlled native rollback-only fixture"
        || observation.subject.get("function_partner").is_some()
    {
        return Err(invalid("Catalogue complete original projection differs"));
    }
    for field in ["tenant_id", "user_id", "agent_id", "project_id"] {
        if component
            .get(field)
            .and_then(Value::as_str)
            .is_none_or(str::is_empty)
            || queue.get(field) != component.get(field)
        {
            return Err(invalid("Catalogue complete original scope differs"));
        }
    }
    let proposal = queue
        .get("proposed_payload")
        .ok_or_else(|| invalid("Catalogue original proposal must be explicit"))?;
    if !proposal.is_null() {
        let fields = proposal
            .as_object()
            .filter(|fields| !fields.is_empty())
            .ok_or_else(|| invalid("Catalogue original proposal must be an object"))?;
        for (field, value) in fields {
            let target = match field.as_str() {
                "name" => "name",
                "description" => "description",
                "content" => "overview_doc",
                _ => return Err(invalid("Catalogue original proposal field unsupported")),
            };
            if !value.is_string() {
                return Err(invalid("Catalogue original proposal value must be text"));
            }
            expected.insert(target.into(), value.clone());
        }
    }
    let document = observation.subject["candidate"]["revision"]["document"]
        .as_object()
        .ok_or_else(|| invalid("Catalogue original document missing"))?;
    if projection.reviewed != Value::Object(expected)
        || CATALOGUE_PROJECTION_FIELDS.iter().any(|field| {
            !document.contains_key(*field)
                || document.get(*field) != projection.reviewed.get(*field)
        })
        || document.iter().any(|(field, value)| {
            projection
                .reviewed
                .get(field)
                .is_some_and(|actual| actual != value)
        })
    {
        return Err(invalid(
            "Catalogue original candidate differs from proposed projection",
        ));
    }
    Ok(())
}

fn require_observation_scope(observation: &Observation) -> Result<ConsumerScope, RebornBuildError> {
    if observation.format == "catalogue-rollback-original-observation/5" {
        let consumer = observation
            .consumer
            .as_ref()
            .ok_or_else(|| invalid("Catalogue complete projection needs administration"))?;
        let delivery = observation
            .delivery
            .as_ref()
            .ok_or_else(|| invalid("Catalogue complete projection needs public exclusion"))?;
        if observation.projection.is_none() {
            return Err(invalid("Catalogue complete projection original missing"));
        }
        require_consumer(consumer, &observation.complete_row)?;
        require_delivery(delivery)?;
        if let Some(comparison) = &observation.comparison {
            require_comparison(observation, comparison)?;
        }
        return Ok(ConsumerScope::CompleteProjection);
    }
    if observation.projection.is_some() {
        return Err(invalid(
            "historical Catalogue scope cannot acquire a projection",
        ));
    }
    match (
        observation.format.as_str(),
        &observation.consumer,
        &observation.delivery,
        &observation.comparison,
    ) {
        ("catalogue-rollback-original-observation/1", None, None, None) => {
            Ok(ConsumerScope::Legacy)
        }
        ("catalogue-rollback-original-observation/2", Some(consumer), None, None) => {
            require_consumer(consumer, &observation.complete_row)?;
            Ok(ConsumerScope::Administration)
        }
        ("catalogue-rollback-original-observation/3", Some(consumer), Some(delivery), None) => {
            require_consumer(consumer, &observation.complete_row)?;
            require_delivery(delivery)?;
            Ok(ConsumerScope::PublicExclusion)
        }
        (
            "catalogue-rollback-original-observation/4",
            Some(consumer),
            Some(delivery),
            Some(comparison),
        ) => {
            require_consumer(consumer, &observation.complete_row)?;
            require_delivery(delivery)?;
            require_comparison(observation, comparison)?;
            Ok(ConsumerScope::PublicExclusionWithBase)
        }
        _ => Err(invalid(
            "Catalogue original observation version/consumer differs",
        )),
    }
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
    let consumer_scope = require_observation_scope(&observation)?;
    if consumer_scope == ConsumerScope::CompleteProjection {
        require_projection(&observation, policy.limits())?;
        if observation.comparison.is_some() != (identity.case == "based-content-edit") {
            return Err(invalid("Catalogue projection comparison scope differs"));
        }
    }
    if observation.origin != "acknowledged-rollback-only-fixture"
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
        consumer_scope,
    })
}

pub(super) fn require_identity(
    original: &OriginalCase,
    key: &str,
    program: &RetainedToolProgram,
    worker: &str,
) -> Result<(), RebornBuildError> {
    if original.consumer_scope != ConsumerScope::CompleteProjection
        || original.identity.case != key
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

#[cfg(test)]
mod tests {
    use super::*;

    fn codec_observation() -> Value {
        // Codec data only, not a purported native observation or qualification.
        json!({"format":"catalogue-rollback-original-observation/1",
            "origin":"acknowledged-rollback-only-fixture","identity":"original identity",
            "subject":{},"queue_id":Uuid::from_u128(1),"binding_checksum":"original checksum",
            "component_bytes":"original component","queue_bytes":"original queue",
            "complete_row":{},"changed_row_is_current":false,"missing_queue_is_current":false,
            "rollback_counts":[0,0,0,0,0,0,0]})
    }

    #[test]
    fn historical_observation_keeps_its_bytes_and_smaller_scope() {
        let legacy = codec_observation();
        let original: Observation = serde_json::from_value(legacy.clone()).unwrap();
        assert_eq!(
            require_observation_scope(&original).unwrap(),
            ConsumerScope::Legacy
        );
        assert_eq!(
            serde_json::to_value(original).unwrap().to_string(),
            legacy.to_string()
        );

        let mut missing = legacy.clone();
        missing["format"] = json!("catalogue-rollback-original-observation/2");
        let missing: Observation = serde_json::from_value(missing).unwrap();
        assert!(
            require_observation_scope(&missing).is_err(),
            "a version tag cannot invent consumer proof"
        );
        let mut forged = legacy;
        forged["consumer"] =
            json!({"detail":{},"list":{},"foreign_detail_missing":true,"foreign_list_empty":true});
        let forged: Observation = serde_json::from_value(forged).unwrap();
        assert!(
            require_observation_scope(&forged).is_err(),
            "old scope cannot carry a broader assertion"
        );
    }

    fn codec_administration_observation() -> Value {
        let mut admin = codec_observation();
        admin["format"] = json!("catalogue-rollback-original-observation/2");
        let row = json!({"id":"codec-component","name":"codec data","description":"",
            "prompt_uid":7,"consumer_tags":[],"version":"1","validation_status":"pending"});
        admin["complete_row"] = row.clone();
        admin["consumer"] = json!({"detail":row,"foreign_detail_missing":true,"foreign_list_empty":true,
            "list":{"items":[{"id":"codec-component","name":"codec data","class_code":23,
            "prompt_uid":7,"validation_status":"pending","tier":null,"consumer_tags":[],
            "description":null,"version":"1"}]}});
        admin
    }

    #[test]
    fn complete_projection_preserves_opaque_data_and_refuses_partial_or_changed_originals() {
        // Codec refusal coverage only. The real producer/SQL projection and
        // seven native retained executions are tested by the existing workflow.
        let limits = brassclaw_skills::component_revision::REVISION_LIMITS;
        let mut current = codec_administration_observation();
        let mut row = current["complete_row"].as_object().unwrap().clone();
        for field in CATALOGUE_PROJECTION_FIELDS
            .iter()
            .chain(&CATALOGUE_HOST_FIELDS)
        {
            row.entry(*field).or_insert(Value::Null);
        }
        row.insert("class_code".into(), json!(23));
        row.insert(
            "intent_index".into(),
            json!({"opaque": [7, "host.forbidden()", null]}),
        );
        row.insert(
            "dependency_registry".into(),
            json!([false, {"literal": "{{vars.x}}"}]),
        );
        for field in ["tenant_id", "user_id", "agent_id", "project_id"] {
            row.insert(field.into(), json!(format!("codec-{field}")));
        }
        row.remove("validation_status");
        let component = Value::Object(row.clone());
        let document = CATALOGUE_PROJECTION_FIELDS
            .into_iter()
            .map(|field| (field.to_owned(), component[field].clone()))
            .collect::<serde_json::Map<String, Value>>();
        for field in [
            "created_at",
            "updated_at",
            "last_audit_at",
            "audit_failure_count",
        ] {
            row.insert(field.into(), Value::Null);
        }
        row.insert("validation_status".into(), json!("pending"));
        let queue_id = current["queue_id"].clone();
        let mut queue = json!({"id":queue_id,"component_id":row["id"],"component_class":23,
            "original_binding_required":true,"proposed_payload":null});
        for field in ["tenant_id", "user_id", "agent_id", "project_id"] {
            queue[field] = row[field].clone();
        }
        current["format"] = json!("catalogue-rollback-original-observation/5");
        current["complete_row"] = Value::Object(row.clone());
        current["consumer"]["detail"] = Value::Object(row);
        current["subject"] = json!({"actor":"controlled native rollback-only fixture",
            "candidate":{"revision":{"document":document}}});
        current["component_bytes"] = json!(component.to_string());
        current["queue_bytes"] = json!(queue.to_string());
        current["delivery"] =
            json!({"consumer_tag":"02:orchestrator","token_budget":null,"items":[]});
        current["projection"] = json!({"format":"catalogue-queue-projection/v206",
            "fields":CATALOGUE_PROJECTION_FIELDS,"reviewed":component});
        let original: Observation = serde_json::from_value(current.clone()).unwrap();
        assert_eq!(
            require_observation_scope(&original).unwrap(),
            ConsumerScope::CompleteProjection
        );
        require_projection(&original, limits).unwrap();
        for field in CATALOGUE_PROJECTION_FIELDS {
            let mut changed = current.clone();
            changed["projection"]["reviewed"][field] = json!({"swapped":field});
            assert!(
                require_projection(&serde_json::from_value(changed).unwrap(), limits).is_err(),
                "{field}"
            );
            let mut missing = current.clone();
            missing["projection"]["reviewed"]
                .as_object_mut()
                .unwrap()
                .remove(field);
            assert!(
                require_projection(&serde_json::from_value(missing).unwrap(), limits).is_err(),
                "missing {field}"
            );
        }
        for field in [
            "tenant_id",
            "user_id",
            "agent_id",
            "project_id",
            "component_id",
        ] {
            let mut changed = current.clone();
            let mut changed_queue = queue.clone();
            changed_queue[field] = json!("other");
            changed["queue_bytes"] = json!(changed_queue.to_string());
            assert!(
                require_projection(&serde_json::from_value(changed).unwrap(), limits).is_err(),
                "queue {field}"
            );
        }
        let mut duplicate = current.clone();
        duplicate["component_bytes"] = json!(format!(
            "{{\"name\":\"duplicate\",{}",
            &component.to_string()[1..]
        ));
        assert!(require_projection(&serde_json::from_value(duplicate).unwrap(), limits).is_err());
        let mut historical = current.clone();
        historical["format"] = json!("catalogue-rollback-original-observation/3");
        assert!(require_observation_scope(&serde_json::from_value(historical).unwrap()).is_err());
        let mut missing = current.clone();
        missing.as_object_mut().unwrap().remove("projection");
        assert!(require_observation_scope(&serde_json::from_value(missing).unwrap()).is_err());
        let mut future = current.clone();
        future["complete_row"]["unmapped_semantic_column"] = json!("future data");
        future["consumer"]["detail"]["unmapped_semantic_column"] = json!("future data");
        let mut expanded = component.clone();
        expanded["unmapped_semantic_column"] = json!("future data");
        future["component_bytes"] = json!(expanded.to_string());
        future["projection"]["reviewed"] = expanded;
        assert!(
            require_projection(&serde_json::from_value(future).unwrap(), limits).is_err(),
            "a mutually consistent future row cannot silently extend the fixed contract"
        );
        // The supported content proposal changes the reviewed candidate while
        // preserving the exact original row. A proposal cannot silently alter
        // another field or leave the candidate at its old content.
        queue["proposed_payload"] = json!({"content":"edited metadata"});
        current["queue_bytes"] = json!(queue.to_string());
        assert!(
            require_projection(&serde_json::from_value(current.clone()).unwrap(), limits).is_err()
        );
        current["projection"]["reviewed"]["overview_doc"] = json!("edited metadata");
        current["subject"]["candidate"]["revision"]["document"]["overview_doc"] =
            json!("edited metadata");
        require_projection(&serde_json::from_value(current.clone()).unwrap(), limits).unwrap();
        queue["proposed_payload"]["consumer_tags"] = json!([]);
        current["queue_bytes"] = json!(queue.to_string());
        assert!(require_projection(&serde_json::from_value(current).unwrap(), limits).is_err());
    }

    #[test]
    fn administration_scope_is_preserved_and_public_exclusion_needs_its_own_original() {
        let admin = codec_administration_observation();
        let original: Observation = serde_json::from_value(admin.clone()).unwrap();
        assert_eq!(
            require_observation_scope(&original).unwrap(),
            ConsumerScope::Administration
        );
        assert_eq!(serde_json::to_value(original).unwrap(), admin);

        let delivery = json!({"consumer_tag":"02:orchestrator","token_budget":null,"items":[]});
        let mut mixed = admin.clone();
        mixed["delivery"] = delivery.clone();
        assert!(require_observation_scope(&serde_json::from_value(mixed).unwrap()).is_err());
        let mut current = admin;
        current["format"] = json!("catalogue-rollback-original-observation/3");
        assert!(
            require_observation_scope(&serde_json::from_value(current.clone()).unwrap()).is_err()
        );
        current["delivery"] = delivery;
        let original: Observation = serde_json::from_value(current.clone()).unwrap();
        assert_eq!(
            require_observation_scope(&original).unwrap(),
            ConsumerScope::PublicExclusion
        );

        for (field, value) in [
            ("token_budget", json!(0)),
            ("consumer_tag", json!("05:validator")),
            (
                "items",
                json!([{"id":Uuid::from_u128(1),"class_code":23,"prompt_uid":7,
                "name":"unreviewed data","description":"","effective_content":"data",
                "override_prompt_creation":false}]),
            ),
        ] {
            let mut changed = current.clone();
            changed["delivery"][field] = value;
            assert!(
                require_observation_scope(&serde_json::from_value(changed).unwrap()).is_err(),
                "{field}"
            );
        }
    }

    #[test]
    fn based_scope_requires_both_exact_originals_and_preserves_narrower_carriers() {
        // Codec data only. It cannot issue a native record or qualification.
        let mut current = codec_administration_observation();
        current["format"] = json!("catalogue-rollback-original-observation/3");
        current["delivery"] =
            json!({"consumer_tag":"02:orchestrator","token_budget":null,"items":[]});
        let old: Observation = serde_json::from_value(current.clone()).unwrap();
        assert_eq!(
            require_observation_scope(&old).unwrap(),
            ConsumerScope::PublicExclusion
        );
        assert_eq!(serde_json::to_value(old).unwrap(), current);

        let identity = Uuid::new_v5(&root_id(), current["identity"].as_str().unwrap().as_bytes());
        let base_id = Uuid::new_v5(&identity, b"rollback-only base submission");
        let original = json!({"reference":{"uuid":"codec-component","class_code":23,"version":1},
            "revision":{"document":{"overview_doc":"original overview"}}});
        let mut candidate = original.clone();
        candidate["reference"]["version"] = json!(2);
        candidate["revision"]["document"]["overview_doc"] = json!("edited overview");
        current["format"] = json!("catalogue-rollback-original-observation/4");
        current["subject"] = json!({"candidate":candidate,"base_comparison":original});
        current["complete_row"]["overview_doc"] = json!("original overview");
        current["consumer"]["detail"]["overview_doc"] = json!("original overview");
        current["comparison"] = json!({"submission_id":base_id,
            "subject":{"format":"component-validator-subject/1","submission_id":base_id,
                "candidate":original,"base_comparison":null},
            "binding_checksum":"ab".repeat(32),"component_bytes":current["component_bytes"],
            "queue_bytes":"original queue","changed_proposal_is_current":false});
        let parsed: Observation = serde_json::from_value(current.clone()).unwrap();
        assert_eq!(
            require_observation_scope(&parsed).unwrap(),
            ConsumerScope::PublicExclusionWithBase
        );
        for pointer in [
            "/comparison/subject/candidate/reference/version",
            "/subject/base_comparison/revision/document/overview_doc",
            "/subject/candidate/reference/uuid",
            "/comparison/component_bytes",
            "/comparison/binding_checksum",
        ] {
            let mut changed = current.clone();
            *changed.pointer_mut(pointer).unwrap() = json!("changed");
            assert!(
                require_observation_scope(&serde_json::from_value(changed).unwrap()).is_err(),
                "{pointer}"
            );
        }
        let mut unchanged = current.clone();
        unchanged["subject"]["candidate"]["revision"]["document"]["overview_doc"] =
            json!("original overview");
        assert!(require_observation_scope(&serde_json::from_value(unchanged).unwrap()).is_err());
        let mut missing = current.clone();
        missing["comparison"]["subject"]
            .as_object_mut()
            .unwrap()
            .remove("base_comparison");
        assert!(
            require_observation_scope(&serde_json::from_value(missing).unwrap()).is_err(),
            "missing is not an explicit null comparison"
        );
        let mut null_content = current.clone();
        null_content["subject"]["candidate"]["revision"]["document"]["overview_doc"] = Value::Null;
        assert!(require_observation_scope(&serde_json::from_value(null_content).unwrap()).is_err());
        let mut wrong_base = current.clone();
        wrong_base["comparison"]["submission_id"] = json!(Uuid::nil());
        assert!(require_observation_scope(&serde_json::from_value(wrong_base).unwrap()).is_err());
        let mut changed = current.clone();
        changed["comparison"]["changed_proposal_is_current"] = json!(true);
        assert!(require_observation_scope(&serde_json::from_value(changed).unwrap()).is_err());
        let mut mixed = current.clone();
        mixed["format"] = json!("catalogue-rollback-original-observation/3");
        assert!(require_observation_scope(&serde_json::from_value(mixed).unwrap()).is_err());
        current.as_object_mut().unwrap().remove("comparison");
        assert!(require_observation_scope(&serde_json::from_value(current).unwrap()).is_err());
    }
}
