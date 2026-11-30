//! Real eligibility/completeness tests; row status fixtures grant no approval.
use super::*;
use brassclaw_engine::memory::retrieval_source::{
    fetch_component_by_name, fetch_components_by_ids,
};
use std::collections::BTreeSet;
use uuid::Uuid;

async fn extra(
    pool: &brassclaw_pg::PgPool,
    scope: &ComponentScope,
    name: &str,
    tags: &[&str],
    status: &str,
    source: &str,
) -> Uuid {
    let id = Uuid::new_v4();
    let tags: Vec<String> = tags.iter().map(|tag| (*tag).to_owned()).collect();
    pool.get().await.unwrap().execute("INSERT INTO reborn_extension_catalogues
        (id,tenant_id,user_id,agent_id,project_id,name,description,version,overview_doc,task_groups,child_component_ids,consumer_tags,validation_status,source,prompt_uid)
        VALUES ($1,$2,$3,$4,$5,$6,'Fixture','1.0',$6 || ': metadata','[]'::jsonb,'{}'::uuid[],$7,$8,$9,7)",
        &[&id,&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id,&name,&tags,&status,&source]).await.unwrap();
    id
}

#[tokio::test]
async fn catalogue_public_delivery_is_complete_private_safe_and_scope_exact() {
    let rig = PgRig::start().await;
    let scope = test_scope();
    // Cross the former fixed 1,000-row boundary; all prompt UIDs tie, so
    // deterministic ordering must use UUID rather than unspecified SQL order.
    let ids: Vec<_> = (0..1002).map(|_| Uuid::new_v4()).collect();
    let names: Vec<_> = ids
        .iter()
        .map(|id| format!("catalogue-{}", id.as_simple()))
        .collect();
    let written=rig.pool.get().await.unwrap().execute("INSERT INTO reborn_extension_catalogues
        (id,tenant_id,user_id,agent_id,project_id,name,description,version,overview_doc,task_groups,child_component_ids,consumer_tags,validation_status,source,prompt_uid)
        SELECT id,$2,$3,$4,$5,name,'Fixture','1.0',name || ': metadata','[]'::jsonb,'{}'::uuid[],ARRAY['02:orchestrator'],'validated','authored',7
        FROM unnest($1::uuid[],$6::text[]) AS original(id,name)",
        &[&ids,&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id,&names]).await.unwrap();
    assert_eq!(written, ids.len() as u64);
    let validation = extra(
        &rig.pool,
        &scope,
        "validation-marker",
        &["02:orchestrator", "05:validation"],
        "validated",
        "authored",
    )
    .await;
    let private = extra(
        &rig.pool,
        &scope,
        "private-marker",
        &["02:orchestrator", "05:validator"],
        "validated",
        "authored",
    )
    .await;
    let pending = extra(
        &rig.pool,
        &scope,
        "pending-marker",
        &["02:orchestrator"],
        "pending",
        "authored",
    )
    .await;
    let mut other = scope.clone();
    other.user_id = "other-user".into();
    other.agent_id = "other-agent".into();
    other.project_id = "other-project".into();
    let system = extra(
        &rig.pool,
        &other,
        "system-public",
        &["02:orchestrator"],
        "validated",
        "system",
    )
    .await;
    let system_private = extra(
        &rig.pool,
        &other,
        "system-private",
        &["02:orchestrator", "05:validator"],
        "validated",
        "system",
    )
    .await;
    let foreign_scope = extra(
        &rig.pool,
        &other,
        "foreign-scope",
        &["02:orchestrator"],
        "validated",
        "authored",
    )
    .await;
    let mut tenant = other.clone();
    tenant.tenant_id = "foreign-tenant".into();
    let foreign_tenant = extra(
        &rig.pool,
        &tenant,
        "foreign-tenant",
        &["02:orchestrator"],
        "validated",
        "system",
    )
    .await;
    let mut expected = ids.clone();
    expected.extend([validation, system]);
    expected.sort();
    let source = PostgresSource::new(Arc::new(rig.pool.clone()));
    let result = source
        .fetch_for_consumer(&scope, "", None, "02:orchestrator")
        .await
        .unwrap();
    assert_eq!(
        result.iter().map(|item| item.id).collect::<Vec<_>>(),
        expected
    );
    for item in &result {
        assert_eq!((item.class_code, item.prompt_uid), (23, 7));
        assert_eq!(item.effective_content, format!("{}: metadata", item.name));
    }
    for (id, name) in [
        (private, "private-marker"),
        (pending, "pending-marker"),
        (system_private, "system-private"),
        (foreign_scope, "foreign-scope"),
        (foreign_tenant, "foreign-tenant"),
    ] {
        assert!(
            fetch_component_by_id(&rig.pool, &scope, id, 23)
                .await
                .unwrap()
                .is_empty(),
            "{name}"
        );
        assert!(
            fetch_component_by_name(&rig.pool, &scope, name, 23)
                .await
                .unwrap()
                .is_empty(),
            "{name}"
        );
    }
    let mut requested: Vec<_> = ids.iter().map(|id| (*id, 23)).collect();
    requested.extend(
        [
            validation,
            system,
            private,
            pending,
            system_private,
            foreign_scope,
            foreign_tenant,
        ]
        .into_iter()
        .map(|id| (id, 23)),
    );
    let batch = fetch_components_by_ids(&rig.pool, &scope, &requested)
        .await
        .unwrap();
    assert_eq!(
        batch.iter().map(|item| item.id).collect::<Vec<_>>(),
        expected
    );
    let named = fetch_component_by_name(&rig.pool, &scope, "system-public", 23)
        .await
        .unwrap();
    assert_eq!(
        named.iter().map(|item| item.id).collect::<Vec<_>>(),
        vec![system]
    );
    let marked = source
        .fetch_for_consumer(&scope, "", None, "05:validation")
        .await
        .unwrap();
    assert_eq!(
        marked.iter().map(|item| item.id).collect::<Vec<_>>(),
        vec![validation]
    );
    assert!(
        source
            .fetch_for_consumer(&scope, "", None, "05:validator")
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        result
            .iter()
            .map(|item| item.id)
            .collect::<BTreeSet<_>>()
            .len(),
        expected.len()
    );
}
