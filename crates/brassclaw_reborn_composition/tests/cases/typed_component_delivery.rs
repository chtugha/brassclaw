//! Typed identity is independent of legacy row labels, which grant no approval.
use super::*;
use brassclaw_engine::memory::retrieval_source::fetch_components_by_ids;

async fn skill(
    pool: &brassclaw_pg::PgPool,
    scope: &ComponentScope,
    id: Uuid,
    class: i16,
    name: &str,
    tags: &[&str],
) {
    let tags: Vec<String> = tags.iter().map(|tag| (*tag).to_owned()).collect();
    pool.get().await.unwrap().execute("INSERT INTO reborn_skills
        (id,tenant_id,user_id,agent_id,project_id,name,description,body,class_code,consumer_tags,validation_status,prompt_uid)
        VALUES ($1,$2,$3,$4,$5,$6,'Legacy metadata fixture','Usage documentation, not approval',$7,$8,'validated',7)",
        &[&id,&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id,&name,&class,&tags]).await.unwrap();
}

#[tokio::test]
async fn shared_table_delivery_preserves_exact_uuid_class_pairs_and_rejects_invalid_identity() {
    let rig = PgRig::start().await;
    let scope = unique_scope();
    let first = Uuid::new_v4();
    let second = Uuid::new_v4();
    let private = Uuid::new_v4();
    skill(
        &rig.pool,
        &scope,
        first,
        1,
        "first-usage",
        &["02:orchestrator"],
    )
    .await;
    skill(
        &rig.pool,
        &scope,
        second,
        2,
        "second-usage",
        &["02:orchestrator"],
    )
    .await;
    skill(
        &rig.pool,
        &scope,
        private,
        2,
        "private-usage",
        &["02:orchestrator", "05:validator"],
    )
    .await;
    assert!(
        fetch_component_by_id(&rig.pool, &scope, first, 2)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        fetch_component_by_name(&rig.pool, &scope, "first-usage", 2)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        fetch_components_by_ids(&rig.pool, &scope, &[(first, 2), (second, 1)])
            .await
            .unwrap()
            .is_empty(),
        "independent ANY arrays would admit crossed pairs"
    );
    let items = fetch_components_by_ids(
        &rig.pool,
        &scope,
        &[
            (second, 2),
            (first, 2),
            (first, 1),
            (second, 2),
            (private, 2),
        ],
    )
    .await
    .unwrap();
    assert_eq!(
        items
            .iter()
            .map(|item| (item.id, item.class_code))
            .collect::<Vec<_>>(),
        vec![(first, 1), (second, 2)]
    );
    assert!(
        fetch_component_by_id(&rig.pool, &scope, private, 2)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        fetch_component_by_name(&rig.pool, &scope, "private-usage", 2)
            .await
            .unwrap()
            .is_empty()
    );
    let consumer = source(&rig)
        .fetch_for_consumer(&scope, "", None, SENDER)
        .await
        .unwrap();
    assert_eq!(
        consumer.iter().map(|item| item.id).collect::<Vec<_>>(),
        vec![first, second]
    );
    // SQL UUID text cannot be malformed, but legacy tables can contain nil.
    // Delivery must reject that corrupt identity rather than inventing nil on
    // a parse failure or returning it as an ordinary component reference.
    skill(
        &rig.pool,
        &scope,
        Uuid::nil(),
        2,
        "invalid-identity",
        &["02:orchestrator"],
    )
    .await;
    assert!(
        matches!(fetch_component_by_id(&rig.pool,&scope,Uuid::nil(),2).await,Err(brassclaw_engine::memory::retrieval_source::RetrievalSourceError::Engine(message)) if message=="retrieved component identity is invalid")
    );
}
