//! Actual installation-store custody, not Auth cleanup or public uninstall acceptance.
#![cfg(test)]

use super::*;
use brassclaw_extensions::{
    ExtensionRemovalPhase, ExtensionRemovalProgress, ExtensionRemovalRequest,
    PgExtensionInstallationStore,
};
use brassclaw_host_api::{AgentId, InvocationId, ProjectId, TenantId, ThreadId, UserId};
use uuid::Uuid;

fn operator_scope(tenant: &str, user: &str) -> ResourceScope {
    ResourceScope {
        tenant_id: TenantId::new(tenant).unwrap(),
        user_id: UserId::new(user).unwrap(),
        agent_id: Some(AgentId::new("removal-agent").unwrap()),
        project_id: Some(ProjectId::new("removal-project").unwrap()),
        thread_id: Some(ThreadId::new("removal-thread").unwrap()),
        invocation_id: InvocationId::new(),
    }
}

#[tokio::test]
async fn native_extension_removal_retains_original_across_progress_retention_and_reinstall() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let catalog = AvailableExtensionCatalog::from_first_party_assets().unwrap();
    let package = catalog.search("").next().unwrap();
    let plan = prepare_install(package).unwrap();
    let id = plan.installation.installation_id().clone();
    let generation = plan.installation.generation().unwrap();
    let store = Arc::new(
        PgExtensionInstallationStore::new(rig.pool.clone(), "removal-owner")
            .with_canonical_manifests(vec![plan.manifest_record.clone()]),
    );
    store
        .upsert_manifest_and_installation(plan.manifest_record.clone(), plan.installation)
        .await
        .unwrap();
    store
        .set_activation_state(&id, ExtensionActivationState::Enabled)
        .await
        .unwrap();
    let enabled = store.get_installation(&id).await.unwrap().unwrap();
    let scope = operator_scope("removal-owner", "original-operator");
    let request = ExtensionRemovalRequest {
        scope: scope.clone(),
        installation_id: id.clone(),
        generation,
    };
    let original = store.claim_removal(request.clone()).await.unwrap();
    assert_eq!(original.revision(), 1);
    assert_eq!(original.phase(), ExtensionRemovalPhase::Removing);
    assert_eq!(original.initiated_by(), &scope);
    assert_eq!(original.installation(), &enabled);
    assert_eq!(
        store
            .get_installation(&id)
            .await
            .unwrap()
            .unwrap()
            .activation_state(),
        ExtensionActivationState::Disabled
    );
    let repeated = store
        .claim_removal(ExtensionRemovalRequest {
            scope: operator_scope("removal-owner", "another-operator"),
            ..request.clone()
        })
        .await
        .unwrap();
    assert_eq!(
        repeated, original,
        "a retry must preserve the actual original initiator and snapshot"
    );
    assert!(
        store
            .claim_removal(ExtensionRemovalRequest {
                scope: operator_scope("foreign-tenant", "original-operator"),
                ..request.clone()
            })
            .await
            .is_err()
    );
    let successor = prepare_install(package).unwrap();
    assert!(
        store
            .claim_removal(ExtensionRemovalRequest {
                generation: successor.installation.generation().unwrap(),
                ..request.clone()
            })
            .await
            .is_err()
    );
    assert!(
        store
            .set_activation_state(&id, ExtensionActivationState::Enabled)
            .await
            .is_err()
    );
    assert!(store.upsert_installation(enabled.clone()).await.is_err());
    assert!(
        store
            .upsert_manifest_and_installation(
                successor.manifest_record.clone(),
                successor.installation.clone()
            )
            .await
            .is_err()
    );
    assert!(
        store
            .advance_removal(
                scope.clone(),
                original.removal_id(),
                1,
                ExtensionRemovalProgress::Finish
            )
            .await
            .is_err()
    );
    assert_eq!(
        store.claim_removal(request.clone()).await.unwrap(),
        original
    );
    let client = rig.pool.get().await.unwrap();
    assert_eq!(
        client
            .query_one("SELECT count(*) FROM brassclaw_extension_removals", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
    assert_eq!(
        client
            .execute("TRUNCATE brassclaw_extensions", &[])
            .await
            .unwrap_err()
            .as_db_error()
            .unwrap()
            .code()
            .code(),
        "23514"
    );
    client
        .execute(
            "UPDATE brassclaw_extensions SET removed_at=now()-interval '91 days' WHERE id=$1",
            &[&id.as_str()],
        )
        .await
        .unwrap();
    drop(client);
    crate::retention_sweep::run_sweep(&rig.pool).await.unwrap();
    assert_eq!(
        rig.pool
            .get()
            .await
            .unwrap()
            .query_one(
                "SELECT count(*) FROM brassclaw_extensions WHERE id=$1",
                &[&id.as_str()]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        1,
        "actual retention must preserve an unfinished removal"
    );
    assert!(
        store
            .upsert_manifest_and_installation(
                successor.manifest_record.clone(),
                successor.installation.clone()
            )
            .await
            .is_err(),
        "a tombstone is not settled removal custody"
    );
    let cursor = Uuid::from_u128(20);
    let page = store
        .advance_removal(
            scope.clone(),
            original.removal_id(),
            1,
            ExtensionRemovalProgress::Accounts {
                next_account: Some(cursor),
            },
        )
        .await
        .unwrap();
    assert_eq!(page.account_cursor(), Some(cursor));
    assert!(!page.accounts_complete());
    assert!(
        store
            .advance_removal(
                scope.clone(),
                original.removal_id(),
                1,
                ExtensionRemovalProgress::Accounts {
                    next_account: Some(Uuid::from_u128(30))
                }
            )
            .await
            .is_err(),
        "a stale progress writer cannot replace a confirmed cursor"
    );
    assert!(
        store
            .advance_removal(
                scope.clone(),
                page.removal_id(),
                page.revision(),
                ExtensionRemovalProgress::Accounts {
                    next_account: Some(Uuid::from_u128(10))
                }
            )
            .await
            .is_err()
    );
    let page = store
        .advance_removal(
            scope.clone(),
            page.removal_id(),
            page.revision(),
            ExtensionRemovalProgress::Accounts { next_account: None },
        )
        .await
        .unwrap();
    assert!(page.accounts_complete());
    assert_eq!(page.account_cursor(), Some(cursor));
    // These are installation-store progress inputs only. No account revocation,
    // issuer deregistration or public removal is claimed from synthetic results.
    let page = store
        .advance_removal(
            scope.clone(),
            page.removal_id(),
            page.revision(),
            ExtensionRemovalProgress::AuthOriginalsSettled,
        )
        .await
        .unwrap();
    let page = store
        .advance_removal(
            scope.clone(),
            page.removal_id(),
            page.revision(),
            ExtensionRemovalProgress::FilesRemoved,
        )
        .await
        .unwrap();
    let removed = store
        .advance_removal(
            scope.clone(),
            page.removal_id(),
            page.revision(),
            ExtensionRemovalProgress::Finish,
        )
        .await
        .unwrap();
    assert_eq!(removed.phase(), ExtensionRemovalPhase::Removed);
    assert!(store.get_installation(&id).await.unwrap().is_none());
    crate::retention_sweep::run_sweep(&rig.pool).await.unwrap();
    assert_eq!(
        rig.pool
            .get()
            .await
            .unwrap()
            .query_one(
                "SELECT count(*) FROM brassclaw_extensions WHERE id=$1",
                &[&id.as_str()]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        0,
        "settled tombstones remain eligible for the existing retention sweep"
    );
    assert_eq!(store.claim_removal(request.clone()).await.unwrap(), removed);
    store
        .upsert_manifest_and_installation(
            successor.manifest_record.clone(),
            successor.installation.clone(),
        )
        .await
        .unwrap();
    assert_eq!(store.claim_removal(request).await.unwrap(), removed);
    assert_eq!(
        store
            .advance_removal(
                scope,
                removed.removal_id(),
                removed.revision(),
                ExtensionRemovalProgress::Finish
            )
            .await
            .unwrap(),
        removed
    );
    assert_eq!(
        store.get_installation(&id).await.unwrap(),
        Some(successor.installation)
    );
    let client = rig.pool.get().await.unwrap();
    assert_eq!(client.execute("UPDATE brassclaw_extension_removals SET initiated_by=jsonb_set(initiated_by,'{user_id}','\"changed\"'::jsonb),revision=revision+1",&[]).await.unwrap_err().as_db_error().unwrap().code().code(),"23514");
    assert_eq!(
        client
            .execute("DELETE FROM brassclaw_extension_removals", &[])
            .await
            .unwrap_err()
            .as_db_error()
            .unwrap()
            .code()
            .code(),
        "23514"
    );
}

#[tokio::test]
async fn native_extension_removal_concurrent_claims_share_one_disabled_original() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let catalog = AvailableExtensionCatalog::from_first_party_assets().unwrap();
    let plan = prepare_install(catalog.search("").next().unwrap()).unwrap();
    let id = plan.installation.installation_id().clone();
    let generation = plan.installation.generation().unwrap();
    let store = PgExtensionInstallationStore::new(rig.pool.clone(), "concurrent-removal");
    store
        .upsert_manifest_and_installation(plan.manifest_record, plan.installation)
        .await
        .unwrap();
    let a = ExtensionRemovalRequest {
        scope: operator_scope("concurrent-removal", "operator-a"),
        installation_id: id.clone(),
        generation,
    };
    let b = ExtensionRemovalRequest {
        scope: operator_scope("concurrent-removal", "operator-b"),
        ..a.clone()
    };
    let (a, b) = tokio::time::timeout(std::time::Duration::from_secs(30), async {
        tokio::join!(store.claim_removal(a), store.claim_removal(b))
    })
    .await
    .expect("concurrent original claims must settle without a lock cycle");
    let a = a.unwrap();
    let b = b.unwrap();
    assert_eq!(a, b);
    assert_eq!(a.revision(), 1);
    assert!(matches!(
        a.initiated_by().user_id.as_str(),
        "operator-a" | "operator-b"
    ));
    assert_eq!(
        rig.pool
            .get()
            .await
            .unwrap()
            .query_one("SELECT count(*) FROM brassclaw_extension_removals", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
    assert_eq!(
        store
            .get_installation(&id)
            .await
            .unwrap()
            .unwrap()
            .activation_state(),
        ExtensionActivationState::Disabled
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_extension_removal_held_commit_preserves_original_and_retires_connection() {
    use brassclaw_pg::test_support::{AckBoundary, AckCutRule, AckCutTransport, AckHoldEnd};
    use secrecy::ExposeSecret;
    use std::time::Duration;
    let timeout = Duration::from_secs(30);
    let rig = crate::runtime::test_pg::native_pg::NativePostgres::start().await;
    let catalog = AvailableExtensionCatalog::from_first_party_assets().unwrap();
    let plan = prepare_install(catalog.search("").next().unwrap()).unwrap();
    let id = plan.installation.installation_id().clone();
    let scope = operator_scope("removal-ack", "original-operator");
    let request = ExtensionRemovalRequest {
        scope: scope.clone(),
        installation_id: id.clone(),
        generation: plan.installation.generation().unwrap(),
    };
    PgExtensionInstallationStore::new(rig.pool.clone(), "removal-ack")
        .upsert_manifest_and_installation(plan.manifest_record, plan.installation)
        .await
        .unwrap();
    let transport = AckCutTransport::start(
        rig.url.expose_secret(),
        vec![AckCutRule::next_commit(1).hold()],
    )
    .await
    .unwrap();
    transport.pool.resize(1);
    let old_pid: i32 = transport
        .pool
        .get()
        .await
        .unwrap()
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    let mut ticket = transport.arm_hold(1, old_pid).unwrap();
    let writer = PgExtensionInstallationStore::new(transport.pool.clone(), "removal-ack");
    let first_request = request.clone();
    let caller = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        writer.claim_removal(first_request).await
    }));
    let held = tokio::time::timeout(timeout, ticket.wait_held())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(held.backend_pid, old_pid);
    assert_eq!(held.boundary, AckBoundary::Commit);
    let observer = rig.pool.get().await.unwrap();
    let row=observer.query_one("SELECT removal_id,initiated_by,revision FROM brassclaw_extension_removals WHERE tenant_id='removal-ack' AND installation_id=$1",&[&id.as_str()]).await.unwrap();
    let removal_id: Uuid = row.get(0);
    assert_eq!(
        row.get::<_, serde_json::Value>(1),
        serde_json::to_value(&scope).unwrap()
    );
    assert_eq!(row.get::<_, i64>(2), 1);
    assert!(
        observer
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE pid=$1)",
                &[&old_pid]
            )
            .await
            .unwrap()
            .get::<_, bool>(0)
    );
    assert_eq!(
        observer
            .query_one(
                "SELECT activation_state FROM brassclaw_extensions WHERE id=$1",
                &[&id.as_str()]
            )
            .await
            .unwrap()
            .get::<_, &str>(0),
        "disabled"
    );
    drop(observer);
    caller.abort();
    assert!(caller.await.unwrap_err().is_cancelled());
    assert_eq!(
        tokio::time::timeout(timeout, ticket.wait_closed())
            .await
            .unwrap()
            .unwrap(),
        AckHoldEnd::PeerClosed
    );
    assert!(
        ticket.release().await.is_err(),
        "transport release cannot substitute for physical connection retirement"
    );
    let new_pid: i32 = tokio::time::timeout(timeout, async {
        transport
            .pool
            .get()
            .await
            .unwrap()
            .query_one("SELECT pg_backend_pid()", &[])
            .await
            .unwrap()
            .get(0)
    })
    .await
    .expect("the abandoned caller must release the one-slot pool");
    assert_ne!(old_pid, new_pid);
    tokio::time::timeout(timeout, async {
        loop {
            let live = rig
                .pool
                .get()
                .await
                .unwrap()
                .query_one(
                    "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE pid=$1)",
                    &[&old_pid],
                )
                .await
                .unwrap()
                .get::<_, bool>(0);
            if !live {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the original physical PostgreSQL connection must end");
    let recovered = PgExtensionInstallationStore::new(transport.pool.clone(), "removal-ack");
    let original = tokio::time::timeout(
        timeout,
        recovered.claim_removal(ExtensionRemovalRequest {
            scope: operator_scope("removal-ack", "retry-operator"),
            ..request
        }),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(original.removal_id(), removal_id);
    assert_eq!(original.initiated_by(), &scope);
    assert_eq!(original.revision(), 1);
    let advanced = recovered
        .advance_removal(
            scope,
            removal_id,
            1,
            ExtensionRemovalProgress::Accounts { next_account: None },
        )
        .await
        .unwrap();
    assert!(advanced.accounts_complete());
    assert_eq!(advanced.revision(), 2);
    let client = transport.pool.get().await.unwrap();
    assert_eq!(
        client
            .query_one("SELECT pg_backend_pid()", &[])
            .await
            .unwrap()
            .get::<_, i32>(0),
        new_pid,
        "confirmed commits recycle their actual connection"
    );
    assert_eq!(
        client
            .query_one("SELECT count(*) FROM brassclaw_extension_removals", &[])
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
    drop(client);
    transport.shutdown().await.unwrap();
}
