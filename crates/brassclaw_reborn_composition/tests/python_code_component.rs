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

/// Insert a validated `reborn_python_code` row that is deliverable to
/// `02:orchestrator` — `validation_status = 'validated'` and the matching
/// consumer tag. The validator tag is workflow metadata. UUID-derived name keeps parallel runs off the `UNIQUE(scope, name)`
/// constraint. Returns the assigned UUID.
async fn insert_validated_python_code(
    pool: &deadpool_postgres::Pool,
    scope: &ComponentScope,
) -> uuid::Uuid {
    let name = format!("py-leaf-{}", uuid::Uuid::new_v4());
    let desc = "Reads a file via the host read_file action".to_string();
    let body =
        "result = __execute_action__(\"read_file\", {\"path\": path})\nreturn result".to_string();
    let tags = vec!["02:orchestrator".to_string()];
    let client = pool.get().await.expect("pool client");
    let row = client
        .query_one(
            "INSERT INTO reborn_python_code
                 (tenant_id, user_id, agent_id, project_id,
                  name, description, content, consumer_tags, validation_status)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'validated')
             RETURNING id",
            &[
                &scope.tenant_id,
                &scope.user_id,
                &scope.agent_id,
                &scope.project_id,
                &name,
                &desc,
                &body,
                &tags,
            ],
        )
        .await
        .expect("insert validated python_code");
    row.get(0)
}

#[tokio::test]
async fn python_code_retrieved_via_fetch_for_consumer() {
    let rig = PgRig::start().await;
    let scope = test_scope();
    let id = insert_validated_python_code(&rig.pool, &scope).await;

    // The UNION ALL fallback projects every validated component table — the
    // class-22 arm must surface this row for the `02:orchestrator` consumer.
    let source = PostgresSource::new(Arc::new(rig.pool.clone()));
    let items = source
        .fetch_for_consumer(&scope, "", Some(10_000), "02:orchestrator")
        .await
        .expect("fetch_for_consumer");

    let py = items
        .iter()
        .find(|i| i.id == id)
        .expect("python_code row retrieved via the UNION ALL arm");
    assert_eq!(py.class_code, 22);
    assert!(py.name.starts_with("py-leaf-"));
    assert!(py.effective_content.contains("__execute_action__"));
}

#[tokio::test]
async fn python_code_retrieved_via_fetch_component_by_id() {
    let rig = PgRig::start().await;
    let scope = test_scope();
    let id = insert_validated_python_code(&rig.pool, &scope).await;

    // The direct UUID-lookup path must map class 22 → `reborn_python_code`
    // and return the row through the SEC-01 gate.
    let items = fetch_component_by_id(&rig.pool, &scope, id, 22)
        .await
        .expect("fetch_component_by_id");
    assert_eq!(items.len(), 1, "exactly one row for the UUID + class 22");
    let py = &items[0];
    assert_eq!(py.id, id);
    assert_eq!(py.class_code, 22);
    assert!(py.name.starts_with("py-leaf-"));
    assert!(py.effective_content.contains("__execute_action__"));
}
