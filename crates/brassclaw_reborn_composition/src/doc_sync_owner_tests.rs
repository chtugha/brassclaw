//! Actual dedicated listener, filesystem watcher and private PostgreSQL
//! lifecycle. No ambient DB, process-wide environment mutation or mock socket.
#![cfg(test)]

use super::*;
use brassclaw_host_api::{AgentId, ProjectId, TenantId, UserId};
use brassclaw_triggers::{PostgresTriggerRepository, TriggerRepository};
use std::time::Duration;

async fn listeners(pool: &PgPool) -> i64 {
    pool.get()
        .await
        .unwrap()
        .query_one(
            "SELECT count(*) FROM pg_stat_activity WHERE application_name='brassclaw-doc-sync' AND state='idle' AND datname=current_database()",
            &[],
        )
        .await
        .unwrap()
        .get(0)
}

async fn wait_for_listener_count(pool: &PgPool, expected: i64) {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if listeners(pool).await == expected {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("actual dedicated listener reaches expected state");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_doc_sync_reuses_configured_listener_and_drains_both_event_sources() {
    let rig = crate::runtime::test_pg::native_pg::NativePostgres::start().await;
    let docs = tempfile::tempdir().unwrap();
    let tenant = TenantId::new("owned-doc-sync-fixture").unwrap();
    let foreign = TenantId::new("foreign-doc-sync-fixture").unwrap();
    let scope = ThreadScope {
        tenant_id: tenant.clone(),
        owner_user_id: Some(UserId::new("actual-doc-sync-creator").unwrap()),
        agent_id: AgentId::new("actual-doc-sync-agent").unwrap(),
        project_id: Some(ProjectId::new("actual-doc-sync-project").unwrap()),
    };
    let mut foreign_scope = scope.clone();
    foreign_scope.tenant_id = foreign.clone();
    let owner = DocSyncOwner::configured(
        rig.url.clone(),
        rig.pool.clone(),
        Arc::new(crate::doc_sync_watcher::tests::CreatorPairing(
            Default::default(),
        )),
    );
    let repository = PostgresTriggerRepository::new((*rig.pool).clone());
    assert_eq!(listeners(&rig.pool).await, 0);
    let mut ownerless = scope.clone();
    ownerless.owner_user_id = None;
    assert!(
        owner
            .start(ownerless, docs.path().to_owned())
            .await
            .is_err()
    );
    assert_eq!(listeners(&rig.pool).await, 0);
    owner
        .start(scope.clone(), docs.path().to_owned())
        .await
        .unwrap();
    owner
        .start(scope.clone(), docs.path().to_owned())
        .await
        .unwrap();
    assert!(
        owner
            .start(foreign_scope, docs.path().to_owned())
            .await
            .is_err()
    );
    wait_for_listener_count(&rig.pool, 1).await;

    rig.pool
        .get()
        .await
        .unwrap()
        .batch_execute("NOTIFY reborn_docus_changed")
        .await
        .unwrap();
    std::fs::write(
        docs.path().join("controlled.md"),
        "controlled watcher event",
    )
    .unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let rows = repository.list_triggers(tenant.clone()).await.unwrap();
            if rows.len() == 2 {
                for row in &rows {
                    assert_eq!(row.creator_user_id, scope.owner_user_id.clone().unwrap());
                    assert_eq!(row.agent_id, Some(scope.agent_id.clone()));
                    assert_eq!(row.project_id, scope.project_id);
                }
                let mut names: Vec<_> = rows.iter().map(|row| row.name.as_str()).collect();
                names.sort_unstable();
                assert_eq!(names, ["doc-sync::docus-change", "doc-sync::file-change"]);
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("both actual event sources write only the selected tenant");
    assert!(repository.list_triggers(foreign).await.unwrap().is_empty());

    owner.shutdown().await.unwrap();
    owner.shutdown().await.unwrap();
    wait_for_listener_count(&rig.pool, 0).await;
    assert!(
        owner
            .start(scope.clone(), docs.path().to_owned())
            .await
            .is_err()
    );
    let originals =
        serde_json::to_value(repository.list_triggers(tenant.clone()).await.unwrap()).unwrap();
    std::fs::write(
        docs.path().join("after-close.md"),
        "no subscription remains",
    )
    .unwrap();
    rig.pool
        .get()
        .await
        .unwrap()
        .batch_execute("NOTIFY reborn_docus_changed")
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(repository.list_triggers(tenant).await.unwrap()).unwrap(),
        originals
    );
}
