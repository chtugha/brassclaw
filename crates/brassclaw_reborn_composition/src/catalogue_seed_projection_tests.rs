//! Real canonical legacy projection, not immutable approval or installed Q1.
use super::*;
use crate::{
    pg_extension_catalogue_store::PgExtensionCatalogueStoreError,
    pg_settings_listing::inner::{PgSettingsListingService, SPEC_EXTENSION_CATALOGUES},
};

#[tokio::test]
async fn canonical_catalogue_projection_keeps_metadata_scope_and_idempotent_children() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let tenant = format!("seed-catalogue-{}", Uuid::new_v4());
    // Actual private packaged constructor: no copied definition or visibility
    // extension. Its legacy projection is not immutable approval evidence.
    let definition = filesystem_primary_catalogue_row(&tenant);
    let expected = serde_json::to_value(&definition).unwrap();
    let scope = brassclaw_engine::memory::retrieval_source::ComponentScope {
        tenant_id: definition.tenant_id.clone(),
        user_id: definition.user_id.clone(),
        agent_id: definition.agent_id.clone(),
        project_id: definition.project_id.clone(),
    };
    let name = definition.name.clone();
    let mut children = definition.child_component_ids.clone();
    let store = PgExtensionCatalogueStore::new(rig.pool.clone());
    let id = store
        .insert_installation_projection(definition.clone())
        .await
        .unwrap();
    assert_eq!(
        store
            .find_id_by_name(
                &scope.tenant_id,
                &scope.user_id,
                &scope.agent_id,
                &scope.project_id,
                &name
            )
            .await
            .unwrap(),
        Some(id)
    );
    let extra = [Uuid::new_v4(), Uuid::new_v4()];
    children.extend(extra);
    children.sort();
    children.dedup();
    for add in [vec![extra[0], extra[1], extra[0]], vec![extra[1], extra[0]]] {
        store
            .append_child_component_ids(
                &scope.tenant_id,
                &scope.user_id,
                &scope.agent_id,
                &scope.project_id,
                id,
                &add,
            )
            .await
            .unwrap();
    }
    let service = PgSettingsListingService::new(rig.pool.clone(), scope.tenant_id.clone());
    let (class, actual) = service
        .get(SPEC_EXTENSION_CATALOGUES, &id.to_string())
        .await
        .unwrap();
    assert_eq!(class, 23);
    for (key, value) in expected.as_object().unwrap() {
        if key != "child_component_ids" {
            assert_eq!(&actual[key], value, "{key}");
        }
    }
    assert_eq!(
        actual["child_component_ids"],
        serde_json::to_value(&children).unwrap()
    );
    assert_eq!(actual["validation_status"], "validated");
    for dimension in ["tenant", "user", "agent", "project"] {
        let mut wrong = scope.clone();
        match dimension {
            "tenant" => wrong.tenant_id.push_str("-other"),
            "user" => wrong.user_id.push_str("-other"),
            "agent" => wrong.agent_id.push_str("-other"),
            "project" => wrong.project_id.push_str("-other"),
            _ => unreachable!(),
        }
        assert!(
            store
                .find_id_by_name(
                    &wrong.tenant_id,
                    &wrong.user_id,
                    &wrong.agent_id,
                    &wrong.project_id,
                    &name
                )
                .await
                .unwrap()
                .is_none()
        );
        assert!(matches!(
            store
                .append_child_component_ids(
                    &wrong.tenant_id,
                    &wrong.user_id,
                    &wrong.agent_id,
                    &wrong.project_id,
                    id,
                    &extra
                )
                .await,
            Err(PgExtensionCatalogueStoreError::NotFound { .. })
        ));
    }
    let missing = Uuid::new_v4();
    assert!(matches!(
        store
            .append_child_component_ids(
                &scope.tenant_id,
                &scope.user_id,
                &scope.agent_id,
                &scope.project_id,
                missing,
                &extra
            )
            .await,
        Err(PgExtensionCatalogueStoreError::NotFound { .. })
    ));
    store
        .append_child_component_ids(
            &scope.tenant_id,
            &scope.user_id,
            &scope.agent_id,
            &scope.project_id,
            missing,
            &[],
        )
        .await
        .unwrap();
    let mut wrong_source = definition;
    wrong_source.source = "authored".into();
    assert!(
        matches!(store.insert_installation_projection(wrong_source).await,Err(PgExtensionCatalogueStoreError::Db {reason}) if reason=="installation projection requires system metadata")
    );
    rig.pool.get().await.unwrap().execute("INSERT INTO reborn_extension_catalogues
        (id,tenant_id,user_id,agent_id,project_id,name,description,version,overview_doc,task_groups,child_component_ids,source)
        VALUES ($1,$2,$3,$4,$5,'corrupt-legacy-id','Unreviewed corrupt import','1.0','Inspection only','[]'::jsonb,'{}'::uuid[],'authored')",
        &[&Uuid::nil(),&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id]).await.unwrap();
    assert!(
        matches!(store.find_id_by_name(&scope.tenant_id,&scope.user_id,&scope.agent_id,&scope.project_id,"corrupt-legacy-id").await,Err(PgExtensionCatalogueStoreError::Db {reason}) if reason=="catalogue identity is invalid")
    );
    assert_eq!(
        service
            .get(SPEC_EXTENSION_CATALOGUES, &Uuid::nil().to_string())
            .await
            .unwrap()
            .1["id"],
        Uuid::nil().to_string()
    );
    let counts=rig.pool.get().await.unwrap().query_one("SELECT (SELECT count(*) FROM reborn_component_review_submissions),(SELECT count(*) FROM reborn_validation_queue),(SELECT count(*) FROM reborn_pure_component_approvals)",&[]).await.unwrap();
    assert_eq!(
        (
            counts.get::<_, i64>(0),
            counts.get::<_, i64>(1),
            counts.get::<_, i64>(2)
        ),
        (0, 0, 0)
    );
}
