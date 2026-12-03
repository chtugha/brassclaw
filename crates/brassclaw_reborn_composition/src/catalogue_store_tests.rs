#![cfg(test)]

//! Real successor-owner tests. Raw listing fixtures confer no approval.
use super::*;
use crate::{
    pg_review_submission_io::SubmissionIo,
    pg_settings_listing::inner::{
        PgSettingsListingService, SPEC_EXTENSION_CATALOGUES, SettingsListingError,
    },
};
use brassclaw_engine::memory::retrieval_source::PostgresSource;
use brassclaw_skills::{
    component_revision::ComponentRevisionDraft,
    review_submission_store::{RetainedReviewSubmission, ReviewSubmissionDraft},
};
use serde_json::json;

fn scope() -> ComponentScope {
    ComponentScope {
        tenant_id: format!("catalogue-{}", Uuid::new_v4()),
        user_id: "author".into(),
        agent_id: "agent".into(),
        project_id: "project".into(),
    }
}

fn review_draft(name: &str, declared_source: &str) -> ReviewSubmissionDraft {
    let component = Uuid::new_v4();
    let document = json!({"name":name,"description":"Original catalogue metadata","version":"1.0",
        "overview_doc":"Übersicht; host.forbidden() remains literal prose",
        "task_groups":[{"group_name":"documented-usage","description":"Metadata only"}],
        "child_component_ids":[],"intent_index":{"audit":"original"},
        "prior_knowledge_content":"Original prior knowledge","override_prompt_creation":true,
        "consumer_tags":["02:orchestrator","05:validator"],"intent_examples":null,"dependency_registry":null,
        "similarity_parent_id":null,"replaces_id":null,"parent_version":null,
        "source":declared_source}); // A false host-provenance claim must be refused.
    let candidate = ComponentRevisionDraft::from_json(&json!({"format":"component-revision/1","uuid":component,"class_code":23,"document":document,"dependencies":[],"association":null}).to_string()).unwrap();
    ReviewSubmissionDraft::new(
        Uuid::new_v4(),
        "catalogue-store-author",
        candidate,
        None,
        vec![],
    )
    .unwrap()
}

async fn submit(
    pool: &Arc<PgPool>,
    scope: &ComponentScope,
    draft: &ReviewSubmissionDraft,
    io: &SubmissionIo,
) -> Result<RetainedReviewSubmission, brassclaw_product_workflow::RecipeStoreError> {
    crate::queued_review_submission::create(pool, scope.clone(), draft, io, None).await
}

#[tokio::test]
async fn catalogue_rollback_fixture_uses_real_original_guards_without_leaving_requests() {
    use brassclaw_skills::review_submission_store::{PgReviewSubmissionStore, queue};

    let rig = crate::runtime::test_pg::pg_rig().await;
    let _database = rig.lock_db().await;
    let scope = scope();
    let draft = review_draft("rollback-only-qualification-original", "authored");
    let candidate = draft.candidate().uuid;
    let submission = draft.submission_id();
    let row = || NewPgExtensionCatalogue {
        tenant_id: scope.tenant_id.clone(),
        user_id: scope.user_id.clone(),
        agent_id: scope.agent_id.clone(),
        project_id: scope.project_id.clone(),
        name: "rollback-only-qualification-original".into(),
        description: "Original catalogue metadata".into(),
        version: "1.0".into(),
        overview_doc: "Übersicht; host.forbidden() remains literal prose".into(),
        task_groups: json!([{"group_name":"documented-usage","description":"Metadata only"}]),
        child_component_ids: vec![],
        intent_index: Some(json!({"audit":"original"})),
        prior_knowledge_content: Some("Original prior knowledge".into()),
        override_prompt_creation: true,
        consumer_tags: vec!["02:orchestrator".into(), "05:validator".into()],
        intent_examples: None,
        source: "authored".into(),
        dependency_registry: None,
    };
    let store = PgExtensionCatalogueStore::new(rig.pool.clone());
    let queue_store = ValidationQueueStore::new(rig.pool.clone());
    let mut client = crate::bootstrap_evidence::io::acquire(&rig.pool)
        .await
        .unwrap();
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
        .start()
        .await
        .unwrap();
    let (original, created) = store
        .create_and_submit_review_in_transaction(&tx, row(), &draft, &queue_store)
        .await
        .unwrap();
    assert!(created);
    // Exercise the real deferred insert guards before retaining fixture facts.
    // This transaction will still be rolled back, never published or scheduled.
    tx.batch_execute("SET CONSTRAINTS ALL IMMEDIATE")
        .await
        .unwrap();
    let subject = PgReviewSubmissionStore::read_validator_subject_in_transaction(
        &tx,
        submission,
        brassclaw_skills::component_revision::REVISION_LIMITS,
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(subject.subject_checksum(), original.checksum);
    assert_eq!(subject.candidate(), original.candidate);
    let queue_id: Uuid = tx
        .query_one(
            "SELECT id FROM reborn_validation_queue WHERE component_id=$1",
            &[&candidate],
        )
        .await
        .unwrap()
        .get(0);
    let binding = queue::read_in_transaction(&tx, queue_id)
        .await
        .unwrap()
        .unwrap();
    binding.require_subject(&subject).unwrap();
    assert_eq!(binding.candidate().unwrap(), subject.candidate());
    assert!(
        ValidationQueueStore::original_queue_is_current(&tx, submission)
            .await
            .unwrap()
    );
    // Both ordinary Settings and qualification use these actual queries. The
    // uncommitted pending row is visible only in this owned snapshot; borrowing
    // another pool connection here would observe no row and prove nothing.
    let listing = PgSettingsListingService::new(rig.pool.clone(), scope.tenant_id.clone());
    let (class, detail) = listing
        .get_with_client(&*tx, SPEC_EXTENSION_CATALOGUES, candidate)
        .await
        .unwrap();
    assert_eq!(class, 23);
    assert_eq!(detail["validation_status"], "pending");
    for (field, value) in draft.candidate_document().as_object().unwrap() {
        assert_eq!(
            &detail[field], value,
            "original administrative field {field}"
        );
    }
    let list = listing
        .list_with_client(&*tx, SPEC_EXTENSION_CATALOGUES)
        .await
        .unwrap();
    assert_eq!(list.items.len(), 1);
    assert_eq!(list.items[0].id, candidate.to_string());
    assert_eq!(list.items[0].consumer_tags, row().consumer_tags);
    assert_eq!(list.items[0].validation_status, "pending");
    let foreign =
        PgSettingsListingService::new(rig.pool.clone(), format!("{}-foreign", scope.tenant_id));
    assert!(matches!(
        foreign
            .get_with_client(&*tx, SPEC_EXTENSION_CATALOGUES, candidate)
            .await,
        Err(SettingsListingError::NotFound(_))
    ));
    assert!(
        foreign
            .list_with_client(&*tx, SPEC_EXTENSION_CATALOGUES)
            .await
            .unwrap()
            .items
            .is_empty()
    );
    assert!(
        PostgresSource::fetch_for_consumer_with_client(&*tx, &scope, None, "02:orchestrator")
            .await
            .unwrap()
            .is_empty(),
        "administrative visibility must not publish the pending original"
    );
    let (same, created) = store
        .create_and_submit_review_in_transaction(&tx, row(), &draft, &queue_store)
        .await
        .unwrap();
    assert!(!created);
    assert_eq!(same.subject_bytes, original.subject_bytes);
    tx.execute(
        "UPDATE reborn_extension_catalogues SET overview_doc='changed after capture' WHERE id=$1",
        &[&candidate],
    )
    .await
    .unwrap();
    assert!(
        !ValidationQueueStore::original_queue_is_current(&tx, submission)
            .await
            .unwrap()
    );
    let retained = PgReviewSubmissionStore::read_validator_subject_in_transaction(
        &tx,
        submission,
        brassclaw_skills::component_revision::REVISION_LIMITS,
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(
        retained.value(),
        subject.value(),
        "mutable edits cannot rewrite an original"
    );
    tx.rollback().await.unwrap();
    // The acknowledged ROLLBACK has returned this session to an idle boundary.
    client.recycle_after_commit();
    drop(client);

    let counts = rig
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT (SELECT count(*) FROM reborn_extension_catalogues WHERE id=$1),
         (SELECT count(*) FROM reborn_validation_queue WHERE component_id=$1),
         (SELECT count(*) FROM reborn_component_revisions WHERE component_id=$1),
         (SELECT count(*) FROM reborn_component_review_submissions WHERE submission_id=$2),
         (SELECT count(*) FROM reborn_component_review_requests WHERE submission_id=$2),
         (SELECT count(*) FROM reborn_component_review_queue_bindings WHERE submission_id=$2),
         (SELECT count(*) FROM brassclaw_turns WHERE validator_submission_id=$2)",
            &[&candidate, &submission],
        )
        .await
        .unwrap();
    for column in 0..7 {
        assert_eq!(
            counts.get::<_, i64>(column),
            0,
            "rolled-back fixture column {column}"
        );
    }
}

#[tokio::test]
async fn catalogue_original_authoring_preserves_complete_admin_metadata_and_list() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let scope = scope();
    let draft = review_draft("original-private-catalogue", "authored");
    let io = SubmissionIo::compatibility().unwrap();
    let original = submit(&rig.pool, &scope, &draft, &io).await.unwrap();
    let component = draft.candidate().uuid;
    let service = PgSettingsListingService::new(rig.pool.clone(), scope.tenant_id.clone());
    let (class, detail) = service
        .get(SPEC_EXTENSION_CATALOGUES, &component.to_string())
        .await
        .unwrap();
    assert_eq!(class, 23);
    for (key, value) in draft.candidate_document().as_object().unwrap() {
        if key != "source" {
            assert_eq!(&detail[key], value, "{key}");
        }
    }
    assert_eq!(detail["source"], "authored");
    assert_eq!(detail["validation_status"], "pending");
    for key in [
        "content_hash",
        "last_audit_at",
        "created_at",
        "updated_at",
        "audit_failure_count",
    ] {
        assert!(
            detail.get(key).is_some(),
            "full administrative column {key}"
        );
    }
    let link = rig.pool.get().await.unwrap().query_one("SELECT b.submission_id,s.subject_bytes,q.state,q.component_class FROM reborn_component_review_queue_bindings b JOIN reborn_component_review_submissions s USING(submission_id) JOIN reborn_validation_queue q ON q.id=b.queue_id WHERE b.component_id=$1",&[&component]).await.unwrap();
    assert_eq!(link.get::<_, Uuid>(0), original.id);
    assert_eq!(link.get::<_, String>(1), original.subject_bytes);
    assert_eq!((link.get::<_, i16>(2), link.get::<_, i16>(3)), (1, 23));
    let forged = review_draft("forged-installation-catalogue", "system");
    assert!(submit(&rig.pool, &scope, &forged, &io).await.is_err());
    let forged_count: i64 = rig
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT count(*) FROM reborn_extension_catalogues WHERE id=$1",
            &[&forged.candidate().uuid],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        forged_count, 0,
        "a caller label cannot select the installation writer"
    );

    // The response has no pagination contract. Cross its former hidden 500-row
    // cutoff and force UUID ties; all deliberately unreviewed rows stay private.
    let mut ids: Vec<_> = (0..501).map(|_| Uuid::new_v4()).collect();
    let mut tenants = vec![scope.tenant_id.clone(); ids.len()];
    let mut users = vec![scope.user_id.clone(); ids.len()];
    let mut names: Vec<_> = ids
        .iter()
        .map(|id| format!("metadata-{}", id.simple()))
        .collect();
    let mut uids = vec![7i64; ids.len()];
    uids[0] = -1;
    uids[1] = 0;
    let mut statuses = vec!["pending".to_owned(); ids.len()];
    let mut expected: Vec<_> = ids
        .iter()
        .copied()
        .zip(uids.iter().copied())
        .map(|(id, uid)| (uid, id))
        .collect();
    expected.push((detail["prompt_uid"].as_i64().unwrap(), component));
    let same_tenant_other_user = Uuid::new_v4();
    ids.push(same_tenant_other_user);
    tenants.push(scope.tenant_id.clone());
    users.push("another-user".into());
    names.push("same-tenant-private".into());
    uids.push(7);
    statuses.push("pending".into());
    expected.push((7, same_tenant_other_user));
    let foreign = Uuid::new_v4();
    ids.push(foreign);
    tenants.push("other-tenant".into());
    users.push(scope.user_id.clone());
    names.push("foreign-private".into());
    uids.push(7);
    statuses.push("pending".into());
    let rejected = Uuid::new_v4();
    ids.push(rejected);
    tenants.push(scope.tenant_id.clone());
    users.push(scope.user_id.clone());
    names.push("rejected-private".into());
    uids.push(7);
    statuses.push("rejected".into());
    let inserted = rig.pool.get().await.unwrap().execute("INSERT INTO reborn_extension_catalogues
        (id,tenant_id,user_id,agent_id,project_id,name,description,version,overview_doc,task_groups,child_component_ids,consumer_tags,validation_status,source,prompt_uid)
        SELECT id,tenant,actor,$7,$8,name,'Unreviewed list fixture','1.0','Metadata only','[]'::jsonb,'{}'::uuid[],ARRAY['02:orchestrator','05:validator'],status,'authored',uid
        FROM unnest($1::uuid[],$2::text[],$3::text[],$4::text[],$5::bigint[],$6::text[]) AS original(id,tenant,actor,name,uid,status)",
        &[&ids,&tenants,&users,&names,&uids,&statuses,&scope.agent_id,&scope.project_id]).await.unwrap();
    assert_eq!(inserted, ids.len() as u64);
    expected.sort();
    let list = service.list(SPEC_EXTENSION_CATALOGUES).await.unwrap();
    assert_eq!(
        list.items
            .iter()
            .map(|item| (item.prompt_uid.unwrap(), item.id.parse::<Uuid>().unwrap()))
            .collect::<Vec<_>>(),
        expected
    );
    assert!(
        list.items.iter().all(|item| item.class_code == 23
            && item.consumer_tags.iter().any(|tag| tag == "05:validator"))
    );
    let wire = serde_json::to_value(&list).unwrap();
    assert_eq!(wire["items"][0]["prompt_uid"], json!(-1));
    assert!(matches!(
        service
            .get(SPEC_EXTENSION_CATALOGUES, &foreign.to_string())
            .await,
        Err(SettingsListingError::NotFound(_))
    ));
    assert_eq!(
        service
            .get(SPEC_EXTENSION_CATALOGUES, &rejected.to_string())
            .await
            .unwrap()
            .1["validation_status"],
        "rejected"
    );
    // A malformed typed array is an explicit backend error, never a skipped row
    // or fabricated empty consumer-tag list. Full detail stays inspectable.
    rig.pool.get().await.unwrap().execute("UPDATE reborn_extension_catalogues SET consumer_tags=ARRAY['05:validator',NULL] WHERE id=$1",&[&component]).await.unwrap();
    assert!(matches!(
        service.list(SPEC_EXTENSION_CATALOGUES).await,
        Err(SettingsListingError::Query(_))
    ));
    assert!(
        service
            .get(SPEC_EXTENSION_CATALOGUES, &component.to_string())
            .await
            .unwrap()
            .1["consumer_tags"][1]
            .is_null()
    );
    let no_grants: i64 = rig
        .pool
        .get()
        .await
        .unwrap()
        .query_one("SELECT count(*) FROM reborn_pure_component_approvals", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(no_grants, 0);
}

#[tokio::test]
async fn catalogue_original_queue_fault_rolls_back_then_retries_the_same_original_once() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let scope = scope();
    let draft = review_draft("queue-fault-original", "authored");
    let component = draft.candidate().uuid;
    let io = SubmissionIo::compatibility().unwrap();
    let client = rig.pool.get().await.unwrap();
    client.batch_execute("CREATE SEQUENCE catalogue_queue_fault_hits; CREATE FUNCTION reject_catalogue_queue_fixture() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.component_class=23 THEN PERFORM nextval('catalogue_queue_fault_hits'); RAISE EXCEPTION 'deliberate catalogue queue fault'; END IF; RETURN NEW; END $$; CREATE TRIGGER reject_catalogue_queue_fixture BEFORE INSERT ON reborn_validation_queue FOR EACH ROW EXECUTE FUNCTION reject_catalogue_queue_fixture();").await.unwrap();
    assert!(submit(&rig.pool, &scope, &draft, &io).await.is_err());
    let fault = client
        .query_one(
            "SELECT last_value,is_called FROM catalogue_queue_fault_hits",
            &[],
        )
        .await
        .unwrap();
    assert_eq!((fault.get::<_, i64>(0), fault.get::<_, bool>(1)), (1, true));
    let counts=client.query_one("SELECT (SELECT count(*) FROM reborn_extension_catalogues WHERE id=$1),(SELECT count(*) FROM reborn_component_review_submissions WHERE component_id=$1),(SELECT count(*) FROM reborn_validation_queue WHERE component_id=$1)",&[&component]).await.unwrap();
    assert_eq!(
        (
            counts.get::<_, i64>(0),
            counts.get::<_, i64>(1),
            counts.get::<_, i64>(2)
        ),
        (0, 0, 0)
    );
    client.batch_execute("DROP TRIGGER reject_catalogue_queue_fixture ON reborn_validation_queue; DROP FUNCTION reject_catalogue_queue_fixture(); DROP SEQUENCE catalogue_queue_fault_hits;").await.unwrap();
    let first = submit(&rig.pool, &scope, &draft, &io).await.unwrap();
    let repeated = submit(&rig.pool, &scope, &draft, &io).await.unwrap();
    assert_eq!(first.id, draft.submission_id());
    assert_eq!(first.candidate.version, 1);
    assert_eq!(
        (repeated.id, repeated.subject_bytes, repeated.checksum),
        (first.id, first.subject_bytes, first.checksum)
    );
    let counts=client.query_one("SELECT (SELECT count(*) FROM reborn_extension_catalogues WHERE id=$1),(SELECT count(*) FROM reborn_component_review_submissions WHERE component_id=$1),(SELECT count(*) FROM reborn_validation_queue WHERE component_id=$1),(SELECT count(*) FROM reborn_pure_component_approvals)",&[&component]).await.unwrap();
    assert_eq!(
        (
            counts.get::<_, i64>(0),
            counts.get::<_, i64>(1),
            counts.get::<_, i64>(2),
            counts.get::<_, i64>(3)
        ),
        (1, 1, 1, 0)
    );
}
