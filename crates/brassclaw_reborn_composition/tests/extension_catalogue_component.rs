//! Real native PostgreSQL acceptance for public retrieval/compatibility assembly.
//! The shared owned rig applies current migrations; initialization fails rather
//! than skipping when Docker is absent. Legacy fixture bodies/status labels are
//! data for these readers, not component approval, v3 activation or ordinary
//! global-Monty execution evidence.
//!
#![cfg(feature = "skills-db")]

use std::sync::Arc;

use brassclaw_engine::memory::retrieval_source::{
    ComponentScope, PostgresSource, RetrievalSource, fetch_component_by_id,
};

#[path = "common/retrieval_pg.rs"]
mod native_pg;
use native_pg::PgRig;

fn test_scope() -> ComponentScope {
    ComponentScope {
        tenant_id: "t".into(),
        user_id: "u".into(),
        agent_id: "a".into(),
        project_id: "p".into(),
    }
}

/// Insert a validated `reborn_extension_catalogues` row that is deliverable to
/// `02:orchestrator` — `validation_status = 'validated'` and the matching
/// consumer tag. The private validator tag is absent. UUID-derived names avoid the `UNIQUE(scope, name)`
/// constraint. Carries one task group + one child component id (the catalogue
/// shape, §0.2). Returns the assigned UUID.
async fn insert_validated_extension_catalogue(
    pool: &deadpool_postgres::Pool,
    scope: &ComponentScope,
) -> uuid::Uuid {
    let name = format!("cat-{}", uuid::Uuid::new_v4());
    let desc = "Catalogue covering local file management".to_string();
    let overview =
        "This catalogue covers local file management. Its Recipes handle these task groups..."
            .to_string();
    let task_groups = serde_json::json!([
        {
            "group_name": "file-management",
            "summary": "Local file management recipes",
            "recipe_ids": ["recipe-read-file", "recipe-write-file"]
        }
    ]);
    let child_ids = vec![uuid::Uuid::new_v4()];
    let tags = vec!["02:orchestrator".to_string()];
    let client = pool.get().await.expect("pool client");
    let row = client
        .query_one(
            "INSERT INTO reborn_extension_catalogues
                 (tenant_id, user_id, agent_id, project_id,
                  name, description, version, overview_doc,
                  task_groups, child_component_ids, consumer_tags, validation_status)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 'validated')
             RETURNING id",
            &[
                &scope.tenant_id,
                &scope.user_id,
                &scope.agent_id,
                &scope.project_id,
                &name,
                &desc,
                &"1.0",
                &overview,
                &task_groups,
                &child_ids,
                &tags,
            ],
        )
        .await
        .expect("insert validated extension_catalogue");
    row.get(0)
}

#[tokio::test]
async fn extension_catalogue_retrieved_via_fetch_for_consumer() {
    let rig = PgRig::start().await;
    let scope = test_scope();
    let id = insert_validated_extension_catalogue(&rig.pool, &scope).await;

    // The UNION ALL fallback projects every validated component table — the
    // class-23 arm must surface this row for the `02:orchestrator` consumer,
    // with `overview_doc` as `effective_content`.
    let source = PostgresSource::new(Arc::new(rig.pool.clone()));
    let items = source
        .fetch_for_consumer(&scope, "", Some(10_000), "02:orchestrator")
        .await
        .expect("fetch_for_consumer");

    let cat = items
        .iter()
        .find(|i| i.id == id)
        .expect("extension_catalogue row retrieved via the UNION ALL arm");
    assert_eq!(cat.class_code, 23);
    assert!(cat.name.starts_with("cat-"));
    assert!(
        cat.effective_content
            .contains("This catalogue covers local file management")
    );
}

#[tokio::test]
async fn extension_catalogue_retrieved_via_fetch_component_by_id() {
    let rig = PgRig::start().await;
    let scope = test_scope();
    let id = insert_validated_extension_catalogue(&rig.pool, &scope).await;

    // The direct UUID-lookup path must map class 23 →
    // `reborn_extension_catalogues` and return the row through the SEC-01 gate.
    let items = fetch_component_by_id(&rig.pool, &scope, id, 23)
        .await
        .expect("fetch_component_by_id");
    assert_eq!(items.len(), 1, "exactly one row for the UUID + class 23");
    let cat = &items[0];
    assert_eq!(cat.id, id);
    assert_eq!(cat.class_code, 23);
    assert!(cat.name.starts_with("cat-"));
    assert!(
        cat.effective_content
            .contains("This catalogue covers local file management")
    );
}

#[path = "cases/catalogue_delivery.rs"]
mod delivery;
