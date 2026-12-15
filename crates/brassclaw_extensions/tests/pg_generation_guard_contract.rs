//! Actual installation/removal callers and the existing verified PostgreSQL rig.
//! This qualifies the transaction fence, not connected Auth/uninstall workflows.
use std::{sync::Arc, time::Duration};

use brassclaw_extensions::{
    ExtensionActivationState, ExtensionInstallation, ExtensionInstallationGeneration,
    ExtensionInstallationId, ExtensionInstallationStore, ExtensionManifestRecord,
    ExtensionManifestRef, ExtensionRemovalPhase, ExtensionRemovalRequest, MANIFEST_SCHEMA_VERSION,
    ManifestHash, ManifestSource, PgExtensionInstallationStore,
};
use brassclaw_host_api::{
    ExtensionId, HostPortCatalog, InvocationId, ResourceScope, TenantId, UserId,
};
use brassclaw_pg::{PgPool, transaction_client::TransactionClient};

// Reuse the current cleanup-safe fixture. Its older Reborn counterpart does
// not retain unacknowledged starts; do not copy that older lifecycle here.
#[path = "../../brassclaw_reborn_composition/tests/common/native_pg.rs"]
mod native_pg;

struct Fixture {
    native: native_pg::NativePostgres,
    store: Arc<PgExtensionInstallationStore>,
    scope: ResourceScope,
    installation: ExtensionInstallation,
    manifest: ExtensionManifestRecord,
}
impl Fixture {
    async fn new() -> Self {
        let native = native_pg::NativePostgres::start().await;
        let scope = ResourceScope::local_default(
            UserId::new("generation-guard-user").unwrap(),
            InvocationId::new(),
        )
        .unwrap();
        let extension = ExtensionId::new("generation-guard").unwrap();
        let hash = ManifestHash::new(format!("sha256:{}", "a".repeat(64))).unwrap();
        // Controlled declarative fixture only; no runtime is started or granted.
        let manifest = ExtensionManifestRecord::from_toml(
            format!(
                r#"schema_version = "{MANIFEST_SCHEMA_VERSION}"
id = "generation-guard"
name = "Generation guard fixture"
version = "0.1.0"
description = "Native installation state only"
trust = "third_party"
[runtime]
kind = "mcp"
transport = "stdio"
command = "not-executed"
[[capabilities]]
id = "generation-guard.echo"
description = "Fixture metadata only"
default_permission = "allow"
visibility = "model"
input_schema_ref = "schemas/echo.input.json"
output_schema_ref = "schemas/echo.output.json"
prompt_doc_ref = "prompts/echo.md"
"#
            ),
            ManifestSource::HostBundled,
            &HostPortCatalog::empty(),
            Some(hash.clone()),
        )
        .unwrap();
        let installation = ExtensionInstallation::new(
            ExtensionInstallationId::new("generation-guard-installation").unwrap(),
            extension.clone(),
            ExtensionActivationState::Installed,
            ExtensionManifestRef::new(extension, Some(hash)),
            vec![],
            chrono::Utc::now(),
        )
        .unwrap();
        let store = Arc::new(
            PgExtensionInstallationStore::new(native.pool.clone(), scope.tenant_id.as_str())
                .with_canonical_manifests(vec![manifest.clone()]),
        );
        store
            .upsert_manifest_and_installation(manifest.clone(), installation.clone())
            .await
            .unwrap();
        Self {
            native,
            store,
            scope,
            installation,
            manifest,
        }
    }
    fn generation(&self) -> ExtensionInstallationGeneration {
        self.installation.generation().unwrap()
    }
    fn removal(&self) -> ExtensionRemovalRequest {
        ExtensionRemovalRequest {
            scope: self.scope.clone(),
            installation_id: self.installation.installation_id().clone(),
            generation: self.generation(),
        }
    }
    async fn client(&self) -> TransactionClient {
        TransactionClient::from_client(self.native.pool.get().await.unwrap())
    }
}

async fn actual_blocked_backend(pool: &PgPool, blocker: i32) -> i32 {
    tokio::time::timeout(Duration::from_secs(10), async {
        let client = pool.get().await.unwrap();
        loop {
            let rows = client
                .query(
                    "SELECT pid FROM pg_stat_activity WHERE datname=current_database()
                     AND pid<>pg_backend_pid() AND $1=ANY(pg_blocking_pids(pid))",
                    &[&blocker],
                )
                .await
                .unwrap();
            if let [row] = rows.as_slice() {
                return row.get(0);
            }
            assert!(
                rows.len() < 2,
                "private fixture has unexpected blocking owners"
            );
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("actual private PostgreSQL row/advisory wait")
}

#[tokio::test]
async fn selected_generation_lock_serializes_the_actual_removal_owner() {
    let f = Fixture::new().await;
    let mut client = f.client().await;
    let tx = client.transaction().await.unwrap();
    let publisher: i32 = tx
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    f.store
        .lock_selected_installation(
            &tx,
            &f.scope,
            f.installation.installation_id(),
            f.generation(),
            f.installation.extension_id(),
        )
        .await
        .unwrap();
    let store = f.store.clone();
    let request = f.removal();
    let removal = tokio::spawn(async move { store.claim_removal(request).await });
    actual_blocked_backend(&f.native.pool, publisher).await;
    tx.commit().await.unwrap();
    client.recycle_after_commit();
    let removed = tokio::time::timeout(Duration::from_secs(10), removal)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(removed.phase(), ExtensionRemovalPhase::Removing);
    let mut client = f.client().await;
    let tx = client.transaction().await.unwrap();
    assert!(
        f.store
            .lock_selected_installation(
                &tx,
                &f.scope,
                f.installation.installation_id(),
                f.generation(),
                f.installation.extension_id(),
            )
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
}

#[tokio::test]
async fn waiting_guard_observes_the_committed_removal_after_its_row_lock() {
    let f = Fixture::new().await;
    let holder = f.native.pool.get().await.unwrap();
    let holder_pid: i32 = holder
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    holder
        .batch_execute(
            "CREATE FUNCTION test_hold_removal_update() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN PERFORM pg_advisory_xact_lock(1263001); RETURN NEW; END $$;
         CREATE TRIGGER z_test_hold_removal BEFORE UPDATE ON brassclaw_extensions
         FOR EACH ROW EXECUTE FUNCTION test_hold_removal_update();
         SELECT pg_advisory_lock(1263001);",
        )
        .await
        .unwrap();
    let store = f.store.clone();
    let request = f.removal();
    let removal = tokio::spawn(async move { store.claim_removal(request).await });
    let removing_pid = actual_blocked_backend(&f.native.pool, holder_pid).await;
    let store = f.store.clone();
    let pool = f.native.pool.clone();
    let scope = f.scope.clone();
    let selected = f.installation.clone();
    let guard = tokio::spawn(async move {
        let mut client = TransactionClient::from_client(pool.get().await.unwrap());
        let tx = client.transaction().await.unwrap();
        let outcome = store
            .lock_selected_installation(
                &tx,
                &scope,
                selected.installation_id(),
                selected.generation().unwrap(),
                selected.extension_id(),
            )
            .await;
        tx.rollback().await.unwrap();
        outcome
    });
    actual_blocked_backend(&f.native.pool, removing_pid).await;
    assert!(
        holder
            .query_one("SELECT pg_advisory_unlock(1263001)", &[])
            .await
            .unwrap()
            .get::<_, bool>(0)
    );
    tokio::time::timeout(Duration::from_secs(10), removal)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(
        tokio::time::timeout(Duration::from_secs(10), guard)
            .await
            .unwrap()
            .unwrap()
            .is_err()
    );
}

#[tokio::test]
async fn guard_refuses_a_stale_repeatable_read_snapshot() {
    let f = Fixture::new().await;
    let mut client = f.client().await;
    let tx = client.transaction().await.unwrap();
    tx.batch_execute("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .await
        .unwrap();
    tx.query_one(
        "SELECT id FROM brassclaw_extensions WHERE id=$1",
        &[&f.installation.installation_id().as_str()],
    )
    .await
    .unwrap();
    f.store.claim_removal(f.removal()).await.unwrap();
    assert!(
        f.store
            .lock_selected_installation(
                &tx,
                &f.scope,
                f.installation.installation_id(),
                f.generation(),
                f.installation.extension_id(),
            )
            .await
            .is_err()
    );
    let aborted = tx.query_one("SELECT 1", &[]).await.unwrap_err();
    assert_eq!(
        aborted.code().map(tokio_postgres::error::SqlState::code),
        Some("25P02")
    );
    tx.rollback().await.unwrap();
}

#[tokio::test]
async fn guard_checks_tenant_exact_identity_and_retained_incarnation() {
    let f = Fixture::new().await;
    let mut other_scope = f.scope.clone();
    other_scope.tenant_id = TenantId::new("another-generation-guard-tenant").unwrap();
    let wrong_id = ExtensionInstallationId::new("not-this-installation").unwrap();
    let wrong_extension = ExtensionId::new("not-this-extension").unwrap();
    let wrong_generation =
        ExtensionInstallationGeneration::from_uuid(uuid::Uuid::new_v4()).unwrap();
    for (scope, id, generation, extension) in [
        (
            &other_scope,
            f.installation.installation_id(),
            f.generation(),
            f.installation.extension_id(),
        ),
        (
            &f.scope,
            &wrong_id,
            f.generation(),
            f.installation.extension_id(),
        ),
        (
            &f.scope,
            f.installation.installation_id(),
            wrong_generation,
            f.installation.extension_id(),
        ),
        (
            &f.scope,
            f.installation.installation_id(),
            f.generation(),
            &wrong_extension,
        ),
    ] {
        let mut client = f.client().await;
        let tx = client.transaction().await.unwrap();
        assert!(
            f.store
                .lock_selected_installation(&tx, scope, id, generation, extension)
                .await
                .is_err()
        );
        tx.rollback().await.unwrap();
    }
    // This fixture has no Auth originals/accounts. Exercise the existing native
    // soft-delete/reinstall owner without inventing credential-cleanup receipts.
    f.store
        .delete_installation(f.installation.installation_id())
        .await
        .unwrap();
    let successor = ExtensionInstallation::new(
        f.installation.installation_id().clone(),
        f.installation.extension_id().clone(),
        ExtensionActivationState::Installed,
        f.installation.manifest_ref().clone(),
        vec![],
        chrono::Utc::now(),
    )
    .unwrap();
    assert_ne!(successor.generation(), f.installation.generation());
    f.store
        .upsert_manifest_and_installation(f.manifest.clone(), successor.clone())
        .await
        .unwrap();
    let mut client = f.client().await;
    let tx = client.transaction().await.unwrap();
    assert!(
        f.store
            .lock_selected_installation(
                &tx,
                &f.scope,
                f.installation.installation_id(),
                f.generation(),
                f.installation.extension_id(),
            )
            .await
            .is_err()
    );
    f.store
        .lock_selected_installation(
            &tx,
            &f.scope,
            successor.installation_id(),
            successor.generation().unwrap(),
            successor.extension_id(),
        )
        .await
        .unwrap();
    tx.rollback().await.unwrap();
}

#[tokio::test]
async fn initial_manifest_guard_observes_actual_same_generation_migration_after_waiting() {
    let f = Fixture::new().await;
    let replacement_hash = ManifestHash::new(format!("sha256:{}", "b".repeat(64))).unwrap();
    let successor_manifest = ExtensionManifestRecord::from_toml(
        f.manifest.raw_toml(),
        ManifestSource::HostBundled,
        &HostPortCatalog::empty(),
        Some(replacement_hash.clone()),
    )
    .unwrap();
    let successor = f
        .installation
        .with_manifest_ref(
            ExtensionManifestRef::new(
                f.installation.extension_id().clone(),
                Some(replacement_hash),
            ),
            chrono::Utc::now(),
        )
        .unwrap();
    assert_eq!(successor.generation(), f.installation.generation());
    let holder = f.native.pool.get().await.unwrap();
    let holder_pid: i32 = holder
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    holder.batch_execute("CREATE FUNCTION test_hold_manifest_update() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(1279001); RETURN NEW; END $$; CREATE TRIGGER z_test_hold_manifest BEFORE UPDATE ON brassclaw_extensions FOR EACH ROW EXECUTE FUNCTION test_hold_manifest_update(); SELECT pg_advisory_lock(1279001);").await.unwrap();
    let store =
        PgExtensionInstallationStore::new(f.native.pool.clone(), f.scope.tenant_id.as_str())
            .with_canonical_manifests(vec![successor_manifest.clone()]);
    let expected_successor = successor.clone();
    let migration = tokio::spawn(async move {
        store
            .upsert_manifest_and_installation(successor_manifest, successor)
            .await
    });
    let migration_pid = actual_blocked_backend(&f.native.pool, holder_pid).await;
    let pool = f.native.pool.clone();
    let store = f.store.clone();
    let scope = f.scope.clone();
    let selected = f.installation.clone();
    let admission = tokio::spawn(async move {
        let mut client = TransactionClient::from_client(pool.get().await.unwrap());
        let tx = client.transaction().await.unwrap();
        let result = store
            .lock_selected_installation_manifest(&tx, &scope, &selected)
            .await;
        tx.rollback().await.unwrap();
        result
    });
    actual_blocked_backend(&f.native.pool, migration_pid).await;
    assert!(
        holder
            .query_one("SELECT pg_advisory_unlock(1279001)", &[])
            .await
            .unwrap()
            .get::<_, bool>(0)
    );
    tokio::time::timeout(Duration::from_secs(10), migration)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(
        tokio::time::timeout(Duration::from_secs(10), admission)
            .await
            .unwrap()
            .unwrap()
            .is_err()
    );
    let mut client = f.client().await;
    let tx = client.transaction().await.unwrap();
    // An accepted old original keeps its generation; a new initial admission
    // accepts the actual successor manifest instead of silently using the old.
    f.store
        .lock_selected_installation(
            &tx,
            &f.scope,
            f.installation.installation_id(),
            f.generation(),
            f.installation.extension_id(),
        )
        .await
        .unwrap();
    f.store
        .lock_selected_installation_manifest(&tx, &f.scope, &expected_successor)
        .await
        .unwrap();
    assert!(
        f.store
            .lock_selected_installation_manifest(&tx, &f.scope, &f.installation)
            .await
            .is_err()
    );
    tx.rollback().await.unwrap();
}
