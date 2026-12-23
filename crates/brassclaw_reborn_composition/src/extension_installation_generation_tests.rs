//! Actual legacy installation upgrade, retained incarnations and stale writers.
use super::*;
use brassclaw_extensions::PgExtensionInstallationStore;
use serde_json::{Value, json};
use uuid::Uuid;

#[tokio::test]
async fn filesystem_legacy_generation_is_persisted_before_selection_and_survives_reload() {
    use brassclaw_filesystem::LocalFilesystem;
    use brassclaw_host_api::HostPath;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(".installations");
    std::fs::create_dir(&path).unwrap();
    let catalog = AvailableExtensionCatalog::from_first_party_assets().unwrap();
    let plan = prepare_install(catalog.search("").next().unwrap()).unwrap();
    let mut legacy = serde_json::to_value(&plan.installation).unwrap();
    legacy.as_object_mut().unwrap().remove("generation");
    let state_path = path.join("state.json");
    std::fs::write(
        &state_path,
        serde_json::to_vec(&json!({"manifests":[{
        "raw_toml":plan.manifest_record.raw_toml(),"source":"host_bundled",
        "manifest_hash":plan.manifest_record.manifest_hash()
    }],"installations":[legacy]}))
        .unwrap(),
    )
    .unwrap();
    let mut filesystem = LocalFilesystem::new();
    filesystem
        .mount_local(
            VirtualPath::new("/system/extensions").unwrap(),
            HostPath::from_path_buf(dir.path().to_path_buf()),
        )
        .unwrap();
    let filesystem: Arc<dyn RootFilesystem> = Arc::new(filesystem);
    let store = crate::extension_installation_store::FilesystemExtensionInstallationStore::load(
        filesystem.clone(),
    )
    .await
    .unwrap();
    let bound = store
        .get_installation(plan.installation.installation_id())
        .await
        .unwrap()
        .unwrap();
    let saved: Value = serde_json::from_slice(&std::fs::read(&state_path).unwrap()).unwrap();
    assert_eq!(
        saved["installations"][0]["generation"],
        json!(bound.generation())
    );
    assert!(bound.generation().is_some());
    drop(store);
    let reopened =
        crate::extension_installation_store::FilesystemExtensionInstallationStore::load(filesystem)
            .await
            .unwrap();
    assert_eq!(
        reopened
            .get_installation(bound.installation_id())
            .await
            .unwrap(),
        Some(bound)
    );
}

#[tokio::test]
async fn native_installation_generation_upgrade_and_reinstall_fence() {
    let rig = crate::runtime::test_pg::pg_rig_at_version(236).await;
    let catalog = AvailableExtensionCatalog::from_first_party_assets().unwrap();
    let package = catalog.search("").next().unwrap();
    let original = prepare_install(package).unwrap();
    let id = original.installation.installation_id();
    let mut legacy = serde_json::to_value(&original.installation).unwrap();
    legacy.as_object_mut().unwrap().remove("generation");
    let mut client = rig.pool.get().await.unwrap();
    client.execute("INSERT INTO brassclaw_extensions(id,tenant_id,user_id,name,version,config) VALUES($1,'generation-owner','original-operator',$2,'legacy',$3)",
        &[&id.as_str(), &original.installation.extension_id().as_str(), &legacy]).await.unwrap();
    let history_sql = "SELECT jsonb_agg(to_jsonb(h) ORDER BY version) FROM refinery_schema_history h WHERE version<=236";
    let history: Value = client.query_one(history_sql, &[]).await.unwrap().get(0);
    let row_sql = "SELECT config,user_id,version,created_at FROM brassclaw_extensions WHERE id=$1";
    let before = client.query_one(row_sql, &[&id.as_str()]).await.unwrap();
    drop(client);
    brassclaw_pg::migrations::run_migrations(&rig.pool)
        .await
        .unwrap();
    brassclaw_pg::migrations::run_migrations(&rig.pool)
        .await
        .unwrap();
    let store = PgExtensionInstallationStore::new(rig.pool.clone(), "generation-owner")
        .with_canonical_manifests(vec![original.manifest_record.clone()]);
    let bound = store.get_installation(id).await.unwrap().unwrap();
    let generation = bound.generation().unwrap().as_uuid();
    assert!(!generation.is_nil());
    assert_eq!(
        store.get_installation(id).await.unwrap(),
        Some(bound.clone())
    );
    client = rig.pool.get().await.unwrap();
    assert_eq!(
        client
            .query_one(history_sql, &[])
            .await
            .unwrap()
            .get::<_, Value>(0),
        history
    );
    let after = client.query_one(row_sql, &[&id.as_str()]).await.unwrap();
    assert_eq!(before.get::<_, Value>(0), after.get::<_, Value>(0));
    assert_eq!(before.get::<_, String>(1), after.get::<_, String>(1));
    assert_eq!(before.get::<_, String>(2), after.get::<_, String>(2));
    assert_eq!(
        before
            .try_get::<_, brassclaw_pg::timestamp::PgTimestamp>(3)
            .unwrap()
            .0,
        after
            .try_get::<_, brassclaw_pg::timestamp::PgTimestamp>(3)
            .unwrap()
            .0
    );
    let retained = client.query_one("SELECT generation,origin FROM brassclaw_extension_installation_generations WHERE tenant_id='generation-owner' AND installation_id=$1", &[&id.as_str()]).await.unwrap();
    assert_eq!(retained.get::<_, Uuid>(0), generation);
    assert_eq!(retained.get::<_, &str>(1), "migration");
    // Both ordinary and explicit pair writers reject replacement of a live
    // generation; a failed EXCLUDED proposal must leave no historical nonce.
    drop(client);
    let fresh = prepare_install(package).unwrap();
    assert_ne!(fresh.installation.generation(), bound.generation());
    assert!(
        store
            .upsert_manifest_and_installation(
                fresh.manifest_record.clone(),
                fresh.installation.clone()
            )
            .await
            .is_err()
    );
    assert_eq!(
        store.get_installation(id).await.unwrap(),
        Some(bound.clone())
    );
    store.delete_installation(id).await.unwrap();
    store
        .upsert_manifest_and_installation(fresh.manifest_record.clone(), fresh.installation.clone())
        .await
        .unwrap();
    assert_eq!(
        store.get_installation(id).await.unwrap(),
        Some(fresh.installation.clone())
    );
    assert!(store.upsert_installation(bound.clone()).await.is_err());
    assert!(
        store
            .upsert_manifest_and_installation(original.manifest_record.clone(), bound)
            .await
            .is_err()
    );
    client = rig.pool.get().await.unwrap();
    let row = client.query_one("SELECT config,(SELECT count(*) FROM brassclaw_extension_installation_generations) FROM brassclaw_extensions WHERE id=$1", &[&id.as_str()]).await.unwrap();
    assert!(row.get::<_, Value>(0).get("generation").is_none());
    assert_eq!(row.get::<_, i64>(1), 2);
    for sql in [
        "UPDATE brassclaw_extension_installation_generations SET extension_id='changed'",
        "DELETE FROM brassclaw_extension_installation_generations",
        // Without CASCADE, PostgreSQL's foreign-key precheck refuses the
        // statement before our immutable-original trigger can be exercised.
        "TRUNCATE brassclaw_extension_installation_generations CASCADE",
        "UPDATE brassclaw_extensions SET generation='00000000-0000-0000-0000-000000000000'",
        "UPDATE brassclaw_extensions SET name='different'",
    ] {
        assert_eq!(
            client
                .execute(sql, &[])
                .await
                .unwrap_err()
                .as_db_error()
                .unwrap()
                .code()
                .code(),
            "23514",
            "{sql}"
        );
    }
    let remaining = client
        .query_one(
            "SELECT generation,removed_at IS NULL FROM brassclaw_extensions WHERE id=$1",
            &[&id.as_str()],
        )
        .await
        .unwrap();
    assert_eq!(
        remaining.get::<_, Uuid>(0),
        fresh.installation.generation().unwrap().as_uuid()
    );
    assert!(remaining.get::<_, bool>(1));
    // Explicit immediate constraints must also allow a valid first insert;
    // rollback removes both its current row and retained identity atomically.
    let tx = client.transaction().await.unwrap();
    tx.batch_execute("SET CONSTRAINTS ALL IMMEDIATE")
        .await
        .unwrap();
    let immediate_id = "immediate-generation-fixture";
    let immediate_generation = Uuid::new_v4();
    let mut immediate = legacy.clone();
    immediate["installation_id"] = json!(immediate_id);
    tx.execute("INSERT INTO brassclaw_extensions(id,tenant_id,user_id,name,version,config,generation) VALUES($1,'generation-owner','original-operator',$2,'legacy',$3,$4)",
        &[&immediate_id, &original.installation.extension_id().as_str(), &immediate, &immediate_generation]).await.unwrap();
    assert_eq!(
        tx.query_one(
            "SELECT count(*) FROM brassclaw_extension_installation_generations WHERE generation=$1",
            &[&immediate_generation]
        )
        .await
        .unwrap()
        .get::<_, i64>(0),
        1
    );
    tx.rollback().await.unwrap();
    assert_eq!(client.query_one("SELECT count(*) FROM brassclaw_extension_installation_generations WHERE generation=$1", &[&immediate_generation]).await.unwrap().get::<_, i64>(0), 0);
    // Config is not authority: mismatched payload selectors and identities
    // fail actual store reads even though physical incarnation remains intact.
    client.execute("UPDATE brassclaw_extensions SET config=jsonb_set(config,'{generation}',to_jsonb($2::text)) WHERE id=$1", &[&id.as_str(), &generation.to_string()]).await.unwrap();
    drop(client);
    assert!(store.get_installation(id).await.is_err());
    client = rig.pool.get().await.unwrap();
    client.execute("UPDATE brassclaw_extensions SET config=jsonb_set(config-'generation','{installation_id}','\"different\"'::jsonb) WHERE id=$1", &[&id.as_str()]).await.unwrap();
    drop(client);
    assert!(store.get_installation(id).await.is_err());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_installation_generation_abandoned_commit_retires_one_connection_pool() {
    use brassclaw_pg::test_support::{AckBoundary, AckCutRule, AckCutTransport, AckHoldEnd};
    use secrecy::ExposeSecret;
    use std::time::Duration;
    let timeout = Duration::from_secs(30);
    let rig = crate::runtime::test_pg::native_pg::NativePostgres::start().await;
    let catalog = AvailableExtensionCatalog::from_first_party_assets().unwrap();
    let plan = prepare_install(catalog.search("").next().unwrap()).unwrap();
    let expected = plan.installation.clone();
    let id = expected.installation_id().clone();
    let manifest = plan.manifest_record.clone();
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
    let writer = PgExtensionInstallationStore::new(transport.pool.clone(), "generation-ack")
        .with_canonical_manifests(vec![manifest.clone()]);
    let caller = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        writer
            .upsert_manifest_and_installation(plan.manifest_record, plan.installation)
            .await
    }));
    let held = tokio::time::timeout(timeout, ticket.wait_held())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(held.backend_pid, old_pid);
    assert_eq!(held.boundary, AckBoundary::Commit);
    let observer = rig.pool.get().await.unwrap();
    assert!(
        observer
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE pid=$1)",
                &[&old_pid]
            )
            .await
            .unwrap()
            .get::<_, bool>(0),
        "the actual ACK hold must leave the backend open until caller disposal"
    );
    let committed: Uuid = observer.query_one("SELECT generation FROM brassclaw_extensions WHERE id=$1 AND tenant_id='generation-ack'", &[&id.as_str()]).await.unwrap().get(0);
    assert_eq!(committed, expected.generation().unwrap().as_uuid());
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
        "no test-transport release may substitute for physical connection retirement"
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
    .expect("the one-connection pool must release the abandoned slot");
    assert_ne!(new_pid, old_pid);
    tokio::time::timeout(timeout, async {
        loop {
            let live: bool = rig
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
                .get(0);
            if !live {
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the original physical PostgreSQL connection must end");
    let recovered = PgExtensionInstallationStore::new(transport.pool.clone(), "generation-ack")
        .with_canonical_manifests(vec![manifest.clone()]);
    assert_eq!(
        tokio::time::timeout(timeout, recovered.get_installation(&id))
            .await
            .unwrap()
            .unwrap(),
        Some(expected.clone())
    );
    recovered
        .upsert_manifest_and_installation(manifest, expected)
        .await
        .unwrap();
    let client = transport.pool.get().await.unwrap();
    assert_eq!(
        client
            .query_one("SELECT pg_backend_pid()", &[])
            .await
            .unwrap()
            .get::<_, i32>(0),
        new_pid,
        "a confirmed subsequent commit must recycle its connection"
    );
    assert_eq!(client.query_one("SELECT count(*) FROM brassclaw_extension_installation_generations WHERE installation_id=$1 AND tenant_id='generation-ack'", &[&id.as_str()]).await.unwrap().get::<_, i64>(0), 1, "readback/retry must retain the original installation generation");
    drop(client);
    transport.shutdown().await.unwrap();
}
