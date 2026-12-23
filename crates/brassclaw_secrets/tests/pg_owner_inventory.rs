//! Native PostgreSQL owner metadata, integrity, rollback and pagination.
#[path = "../../brassclaw_reborn/tests/common/native_pg.rs"]
mod native_pg;

use brassclaw_host_api::{
    AgentId, InvocationId, ProjectId, ResourceScope, SecretHandle, TenantId, UserId,
};
use brassclaw_secrets::pg_store::{SecretCandidate, SecretCandidateQuarantine};
use brassclaw_secrets::{
    PgSecretStore, SecretCustodyMetadata, SecretCustodySource, SecretCustodyState,
    SecretIdentityClosure, SecretLease, SecretStore, SecretStoreError,
};
use serde_json::json;
use std::sync::Arc;

#[path = "support/reference_contract.rs"]
mod reference_contract;

#[tokio::test]
async fn native_temporal_lease_contract_keeps_selected_generation_and_issuer_deadline() {
    let f = Fixture::new().await;
    reference_contract::verify_reference_contract(
        f.store.clone(),
        f.store.clone(),
        f.owner.clone(),
    )
    .await;
    reference_contract::verify_selected_lease_contract(
        f.store.clone(),
        f.store.clone(),
        f.owner.clone(),
    )
    .await;
}

#[tokio::test]
async fn postgres_filesystem_temporal_lease_contract_keeps_selected_generation_and_issuer_deadline()
{
    use brassclaw_filesystem::{PostgresRootFilesystem, ScopedFilesystem};
    use brassclaw_host_api::{MountAlias, MountGrant, MountPermissions, MountView, VirtualPath};
    use brassclaw_secrets::{FilesystemSecretStore, SecretsCrypto};
    let f = Fixture::new().await;
    let root = Arc::new(PostgresRootFilesystem::new((*f.pg.pool).clone()));
    root.run_migrations().await.unwrap();
    let filesystem = Arc::new(ScopedFilesystem::with_fixed_view(
        root,
        MountView::new(vec![MountGrant::new(
            MountAlias::new("/secrets").unwrap(),
            VirtualPath::new("/secrets/temporal-native-secret-store").unwrap(),
            MountPermissions::read_write_list_delete(),
        )])
        .unwrap(),
    ));
    let store = Arc::new(FilesystemSecretStore::new(
        filesystem,
        Arc::new(
            SecretsCrypto::new("controlled-temporal-filesystem-test-key-0123456789-ABCDEF".into())
                .unwrap(),
        ),
    ));
    reference_contract::verify_reference_contract(store.clone(), store.clone(), f.owner.clone())
        .await;
    reference_contract::verify_selected_lease_contract(
        store.clone(),
        store.clone(),
        f.owner.clone(),
    )
    .await;
}

struct Fixture {
    pg: native_pg::NativePostgres,
    store: Arc<PgSecretStore>,
    owner: ResourceScope,
}

#[tokio::test]
async fn native_inventory_byte_bound_refuses_large_valid_original_without_retiring_it() {
    let f = Fixture::new().await;
    let handle = SecretHandle::new("large-valid-original").unwrap();
    let original = f
        .store
        .put_original(
            f.owner.clone(),
            handle.clone(),
            "controlled-private-large-value".repeat(12_000).into(),
            json!({"format":"inventory-test/1","name":"large-valid-original"}),
        )
        .await
        .unwrap()
        .unwrap();
    let result = f
        .store
        .inventory_secret_candidates_for_host_setup(&f.owner.tenant_id, None)
        .await;
    assert!(matches!(
        result,
        Err(SecretStoreError::StoreUnavailable { .. })
    ));
    assert_eq!(
        f.store.custody(&f.owner, &handle).await.unwrap(),
        Some(original)
    );
    f.assert_no_leases().await;
}

#[tokio::test]
async fn native_inventory_byte_bound_refuses_oversized_index_without_changing_target() {
    let f = Fixture::new().await;
    let original = f.original("bounded-index-target").await;
    let sql = f.pg.pool.get().await.unwrap();
    let row = sql.query_one("SELECT scope,ciphertext FROM brassclaw_secrets WHERE scope LIKE 'secret-owner-index-v1:%'", &[]).await.unwrap();
    let key: String = row.get(0);
    let saved: String = row.get(1);
    let target: String = sql
        .query_one(
            "SELECT ciphertext FROM brassclaw_secrets WHERE name='bounded-index-target'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    sql.execute(
        "UPDATE brassclaw_secrets SET ciphertext=$2 WHERE scope=$1",
        &[&key, &"x".repeat(262_145)],
    )
    .await
    .unwrap();
    drop(sql);
    assert!(matches!(
        f.store
            .inventory_secret_candidates_for_host_setup(&f.owner.tenant_id, None)
            .await,
        Err(SecretStoreError::StoreUnavailable { .. })
    ));
    let sql = f.pg.pool.get().await.unwrap();
    let actual: String = sql
        .query_one(
            "SELECT ciphertext FROM brassclaw_secrets WHERE name='bounded-index-target'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(actual, target);
    sql.execute(
        "UPDATE brassclaw_secrets SET ciphertext=$2 WHERE scope=$1",
        &[&key, &saved],
    )
    .await
    .unwrap();
    drop(sql);
    assert!(
        matches!(&f.candidates().await[..], [SecretCandidate::Authenticated(m)] if m.as_ref()==&original)
    );
    f.assert_no_leases().await;
}

#[tokio::test]
async fn native_inventory_byte_bound_refuses_oversized_physical_keys_and_names() {
    for oversized_key in [true, false] {
        let f = Fixture::new().await;
        let original = f.original("bounded-identity-target").await;
        let key = if oversized_key {
            format!("secret-v2:zzzz-{}", "x".repeat(8_193))
        } else {
            "secret-v2:zzzz-oversized-name".to_owned()
        };
        let name = if oversized_key {
            "physical-orphan".to_owned()
        } else {
            "n".repeat(8_193)
        };
        let sql = f.pg.pool.get().await.unwrap();
        sql.execute("INSERT INTO brassclaw_secrets(tenant_id,scope,name,ciphertext,key_version) VALUES('physical-inventory-a',$1,$2,'controlled-unproven-ciphertext',1)", &[&key,&name]).await.unwrap();
        drop(sql);
        assert!(matches!(
            f.store
                .inventory_secret_candidates_for_host_setup(&f.owner.tenant_id, None)
                .await,
            Err(SecretStoreError::StoreUnavailable { .. })
        ));
        let sql = f.pg.pool.get().await.unwrap();
        assert_eq!(sql.execute("DELETE FROM brassclaw_secrets WHERE tenant_id='physical-inventory-a' AND scope=$1 AND name=$2", &[&key,&name]).await.unwrap(),1);
        drop(sql);
        assert!(
            matches!(&f.candidates().await[..], [SecretCandidate::Authenticated(m)] if m.as_ref()==&original)
        );
        f.assert_no_leases().await;
    }
}

#[tokio::test]
async fn native_inventory_byte_bound_never_advances_past_oversized_last_page_row() {
    let f = Fixture::new().await;
    for i in 0..99 {
        f.store
            .put(
                f.owner.clone(),
                SecretHandle::new(format!("bounded-page-{i:03}")).unwrap(),
                "controlled ordinary input".into(),
            )
            .await
            .unwrap();
    }
    let sql = f.pg.pool.get().await.unwrap();
    sql.execute("INSERT INTO brassclaw_secrets(tenant_id,scope,name,ciphertext,key_version) VALUES('physical-inventory-a','secret-v2:zzzz-oversized-last','oversized-last',$1,1)", &[&"x".repeat(262_145)]).await.unwrap();
    drop(sql);
    // The hundredth physical target cannot become a successful page boundary,
    // an unclassified partial success or an exhausted continuation.
    assert!(matches!(
        f.store
            .inventory_secret_candidates_for_host_setup(&f.owner.tenant_id, None)
            .await,
        Err(SecretStoreError::StoreUnavailable { .. })
    ));
    let sql = f.pg.pool.get().await.unwrap();
    assert_eq!(sql.execute("DELETE FROM brassclaw_secrets WHERE tenant_id='physical-inventory-a' AND scope='secret-v2:zzzz-oversized-last'", &[]).await.unwrap(),1);
    drop(sql);
    assert_eq!(f.candidates().await.len(), 99);
    f.assert_no_leases().await;
}
impl Fixture {
    async fn new() -> Self {
        let pg = native_pg::NativePostgres::start().await;
        let store = Arc::new(
            PgSecretStore::new(
                (*pg.pool).clone(),
                "controlled-inventory-test-master-key-0123456789-ABCDEF".into(),
                "physical-inventory-a",
            )
            .unwrap(),
        );
        let mut owner = ResourceScope::local_default(
            UserId::new("inventory-owner-a").unwrap(),
            InvocationId::new(),
        )
        .unwrap();
        owner.tenant_id = TenantId::new("logical-inventory-a").unwrap();
        Self { pg, store, owner }
    }
    async fn original(&self, name: &str) -> SecretCustodyMetadata {
        self.store
            .put_original(
                self.owner.clone(),
                SecretHandle::new(name).unwrap(),
                "controlled private input".into(),
                json!({"format":"inventory-test/1","name":name}),
            )
            .await
            .unwrap()
            .unwrap()
    }
    async fn candidates(&self) -> Vec<SecretCandidate> {
        let mut after = None;
        let mut result = Vec::new();
        for _ in 0..8 {
            let page = self
                .store
                .inventory_secret_candidates_for_host_setup(&self.owner.tenant_id, after)
                .await
                .unwrap();
            assert!(page.examined <= 100);
            result.extend(page.candidates);
            after = page.next;
            if after.is_none() {
                return result;
            }
        }
        panic!("bounded fixture inventory did not exhaust");
    }
    async fn assert_no_leases(&self) {
        let count:i64=self.pg.pool.get().await.unwrap().query_one("SELECT count(*) FROM brassclaw_secrets WHERE scope LIKE 'lease:%' OR scope LIKE 'lease-v2:%'",&[]).await.unwrap().get(0);
        assert_eq!(count, 0);
    }
}

#[tokio::test]
async fn native_inventory_is_metadata_only_and_preserves_logical_and_stable_owner_isolation() {
    let f = Fixture::new().await;
    let first = f.original("same-handle").await;
    let mut other = f.owner.clone();
    other.user_id = UserId::new("inventory-owner-b").unwrap();
    let second = f
        .store
        .put_original(
            other.clone(),
            first.handle.clone(),
            "controlled other input".into(),
            json!({"format":"inventory-test/1","owner":"b"}),
        )
        .await
        .unwrap()
        .unwrap();
    let mut project = f.owner.clone();
    project.agent_id = Some(AgentId::new("inventory-agent").unwrap());
    project.project_id = Some(ProjectId::new("inventory-project").unwrap());
    let third = f
        .store
        .put_original(
            project.clone(),
            first.handle.clone(),
            "controlled project input".into(),
            json!({"format":"inventory-test/1","owner":"project"}),
        )
        .await
        .unwrap()
        .unwrap();
    let mut foreign = f.owner.clone();
    foreign.tenant_id = TenantId::new("logical-inventory-b").unwrap();
    f.store
        .put_original(
            foreign,
            first.handle.clone(),
            "controlled foreign input".into(),
            json!({"format":"inventory-test/1","owner":"foreign"}),
        )
        .await
        .unwrap()
        .unwrap();
    let ordinary = SecretHandle::new("unknown-ordinary-domain").unwrap();
    f.store
        .put(
            f.owner.clone(),
            ordinary.clone(),
            "controlled opaque ordinary input".into(),
        )
        .await
        .unwrap();
    let mut originals = Vec::new();
    let mut ordinary_count = 0;
    for c in f.candidates().await {
        match c {
            SecretCandidate::Authenticated(m) => originals.push(*m),
            SecretCandidate::Ordinary {
                indexed_scope_hint,
                handle,
                encrypted_reference,
            } => {
                assert_eq!(indexed_scope_hint, f.owner);
                assert_eq!(handle, ordinary);
                assert_eq!(encrypted_reference.len(), 64);
                ordinary_count += 1;
            }
            SecretCandidate::Unclassified { .. } => {
                panic!("new authenticated records require an index")
            }
        }
    }
    assert_eq!(originals.len(), 3);
    assert!(
        originals.contains(&first) && originals.contains(&second) && originals.contains(&third)
    );
    assert_eq!(ordinary_count, 1);
    assert_eq!(
        f.store
            .custody(&f.owner, &first.handle)
            .await
            .unwrap()
            .unwrap(),
        first
    );
    assert!(
        f.store
            .metadata(&f.owner, &first.handle)
            .await
            .unwrap()
            .is_none()
    );
    f.assert_no_leases().await;
}

#[tokio::test]
async fn native_inventory_target_and_index_roll_back_together_on_private_and_closure_failures() {
    let f = Fixture::new().await;
    let original = f.original("rollback-existing").await;
    let sql = f.pg.pool.get().await.unwrap();
    sql.batch_execute("CREATE FUNCTION reject_owner_index() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.scope LIKE 'secret-owner-index-v1:%' THEN RAISE EXCEPTION 'controlled owner index failure'; END IF; RETURN NEW; END $$; CREATE TRIGGER reject_owner_index BEFORE INSERT OR UPDATE ON brassclaw_secrets FOR EACH ROW EXECUTE FUNCTION reject_owner_index();").await.unwrap();
    let absent = SecretHandle::new("rollback-fresh").unwrap();
    assert!(
        f.store
            .put_original(
                f.owner.clone(),
                absent.clone(),
                "controlled fresh input".into(),
                json!({"format":"inventory-test/1"})
            )
            .await
            .is_err()
    );
    assert!(f.store.custody(&f.owner, &absent).await.unwrap().is_none());
    assert!(
        f.store
            .put(
                f.owner.clone(),
                absent.clone(),
                "controlled ordinary input".into()
            )
            .await
            .is_err()
    );
    assert!(f.store.metadata(&f.owner, &absent).await.unwrap().is_none());
    let retained = SecretHandle::new("rollback-retained").unwrap();
    assert!(
        f.store
            .put_retained_from_original(
                f.owner.clone(),
                retained.clone(),
                brassclaw_secrets::SecretCustodySource {
                    scope: f.owner.clone(),
                    handle: original.handle.clone(),
                    reference: original.reference.clone()
                }
            )
            .await
            .is_err()
    );
    assert!(
        f.store
            .custody(&f.owner, &retained)
            .await
            .unwrap()
            .is_none()
    );
    let closure = SecretIdentityClosure::Original {
        reference: original.reference.clone(),
        context: json!({"format":"inventory-test/1","name":"rollback-existing"}),
    };
    assert!(
        f.store
            .close_identity(f.owner.clone(), original.handle.clone(), closure.clone())
            .await
            .is_err()
    );
    assert!(f.store.delete(&f.owner, &original.handle).await.is_err());
    assert_eq!(
        f.store
            .custody(&f.owner, &original.handle)
            .await
            .unwrap()
            .unwrap(),
        original
    );
    sql.batch_execute("DROP TRIGGER reject_owner_index ON brassclaw_secrets; DROP FUNCTION reject_owner_index(); CREATE FUNCTION suppress_target_closure() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF OLD.name='rollback-existing' AND OLD.scope LIKE 'secret-v2:%' THEN RETURN NULL; END IF; RETURN NEW; END $$; CREATE TRIGGER suppress_target_closure BEFORE UPDATE ON brassclaw_secrets FOR EACH ROW EXECUTE FUNCTION suppress_target_closure();").await.unwrap();
    assert!(
        f.store
            .close_identity(f.owner.clone(), original.handle.clone(), closure.clone())
            .await
            .is_err()
    );
    assert_eq!(
        f.store
            .custody(&f.owner, &original.handle)
            .await
            .unwrap()
            .unwrap(),
        original
    );
    sql.batch_execute("DROP TRIGGER suppress_target_closure ON brassclaw_secrets; DROP FUNCTION suppress_target_closure();").await.unwrap();
    drop(sql);
    let retired = f
        .store
        .close_identity(f.owner.clone(), original.handle.clone(), closure.clone())
        .await
        .unwrap()
        .unwrap();
    assert!(closure.accepts(&f.owner, &retired));
    assert!(
        f.candidates()
            .await
            .into_iter()
            .any(|c| matches!(c,SecretCandidate::Authenticated(m) if *m==retired))
    );
    f.assert_no_leases().await;
}

#[tokio::test]
async fn native_inventory_unindexed_and_stale_records_require_exact_authenticated_backfill() {
    let f = Fixture::new().await;
    let original = f.original("historical-without-index").await;
    let sql = f.pg.pool.get().await.unwrap();
    assert_eq!(sql.execute("DELETE FROM brassclaw_secrets WHERE tenant_id='physical-inventory-a' AND scope LIKE 'secret-owner-index-v1:%'",&[]).await.unwrap(),1);
    let candidates = f.candidates().await;
    assert!(matches!(
        candidates.as_slice(),
        [SecretCandidate::Unclassified {
            reason: SecretCandidateQuarantine::MissingOwnerIndex,
            ..
        }]
    ));
    let mut wrong = f.owner.clone();
    wrong.user_id = UserId::new("inventory-wrong-user").unwrap();
    assert!(
        !f.store
            .capture_secret_owner_index_for_host_setup(
                &wrong,
                &original.handle,
                &original.reference
            )
            .await
            .unwrap()
    );
    assert!(
        !f.store
            .capture_secret_owner_index_for_host_setup(&f.owner, &original.handle, &"0".repeat(64))
            .await
            .unwrap()
    );
    assert!(
        f.store
            .capture_secret_owner_index_for_host_setup(
                &f.owner,
                &original.handle,
                &original.reference
            )
            .await
            .unwrap()
    );
    assert_eq!(
        f.store
            .custody(&f.owner, &original.handle)
            .await
            .unwrap()
            .unwrap(),
        original
    );
    let ordinary = SecretHandle::new("mutable-reference").unwrap();
    f.store
        .put(
            f.owner.clone(),
            ordinary.clone(),
            "controlled first value".into(),
        )
        .await
        .unwrap();
    // Temporarily keep exactly the ordinary index by locating its one newly
    // created row against the existing original index, without decrypting it.
    let before=sql.query("SELECT scope,ciphertext FROM brassclaw_secrets WHERE tenant_id='physical-inventory-a' AND scope LIKE 'secret-owner-index-v1:%' ORDER BY scope",&[]).await.unwrap();
    let old_reference = f
        .store
        .record_reference(&f.owner, &ordinary)
        .await
        .unwrap()
        .unwrap();
    f.store
        .put(
            f.owner.clone(),
            ordinary.clone(),
            "controlled successor value".into(),
        )
        .await
        .unwrap();
    let new_reference = f
        .store
        .record_reference(&f.owner, &ordinary)
        .await
        .unwrap()
        .unwrap();
    assert_ne!(old_reference, new_reference);
    let after=sql.query("SELECT scope,ciphertext FROM brassclaw_secrets WHERE tenant_id='physical-inventory-a' AND scope LIKE 'secret-owner-index-v1:%' ORDER BY scope",&[]).await.unwrap();
    let changed: Vec<_> = before
        .iter()
        .zip(after.iter())
        .filter(|(a, b)| a.get::<_, String>(1) != b.get::<_, String>(1))
        .collect();
    assert_eq!(changed.len(), 1);
    let (a, b) = changed[0];
    assert_eq!(a.get::<_, String>(0), b.get::<_, String>(0));
    assert_eq!(sql.execute("UPDATE brassclaw_secrets SET ciphertext=$2 WHERE tenant_id='physical-inventory-a' AND scope=$1",&[&a.get::<_,String>(0),&a.get::<_,String>(1)]).await.unwrap(),1);
    assert!(
        f.candidates()
            .await
            .iter()
            .any(|c| matches!(c, SecretCandidate::Unclassified { .. }))
    );
    assert!(
        !f.store
            .capture_secret_owner_index_for_host_setup(&f.owner, &ordinary, &old_reference)
            .await
            .unwrap()
    );
    assert!(
        f.store
            .capture_secret_owner_index_for_host_setup(&f.owner, &ordinary, &new_reference)
            .await
            .unwrap()
    );
    assert_eq!(
        f.store
            .record_reference(&f.owner, &ordinary)
            .await
            .unwrap()
            .unwrap(),
        new_reference
    );
    assert!(
        f.candidates()
            .await
            .iter()
            .all(|c| !matches!(c, SecretCandidate::Unclassified { .. }))
    );
    f.assert_no_leases().await;
}

#[tokio::test]
async fn native_inventory_rejects_copied_index_and_cross_physical_store_envelopes() {
    let f = Fixture::new().await;
    let first = f.original("copy-first").await;
    let second = f.original("copy-second").await;
    let sql = f.pg.pool.get().await.unwrap();
    let indexes=sql.query("SELECT scope,ciphertext FROM brassclaw_secrets WHERE tenant_id='physical-inventory-a' AND scope LIKE 'secret-owner-index-v1:%' ORDER BY scope",&[]).await.unwrap();
    assert_eq!(indexes.len(), 2);
    assert_eq!(sql.execute("UPDATE brassclaw_secrets SET ciphertext=$2 WHERE tenant_id='physical-inventory-a' AND scope=$1",&[&indexes[1].get::<_,String>(0),&indexes[0].get::<_,String>(1)]).await.unwrap(),1);
    let candidates = f.candidates().await;
    assert_eq!(
        candidates
            .iter()
            .filter(|c| matches!(c, SecretCandidate::Authenticated(_)))
            .count(),
        1
    );
    assert_eq!(
        candidates
            .iter()
            .filter(|c| matches!(c, SecretCandidate::Unclassified { .. }))
            .count(),
        1
    );
    for m in [&first, &second] {
        assert!(
            f.store
                .capture_secret_owner_index_for_host_setup(&f.owner, &m.handle, &m.reference)
                .await
                .unwrap()
        );
    }
    let foreign = PgSecretStore::new(
        (*f.pg.pool).clone(),
        "controlled-inventory-test-master-key-0123456789-ABCDEF".into(),
        "physical-inventory-b",
    )
    .unwrap();
    assert_eq!(sql.execute("INSERT INTO brassclaw_secrets(tenant_id,scope,name,ciphertext,key_version) SELECT 'physical-inventory-b',scope,name,ciphertext,key_version FROM brassclaw_secrets WHERE tenant_id='physical-inventory-a'",&[]).await.unwrap(),4);
    let copied = foreign
        .inventory_secret_candidates_for_host_setup(&f.owner.tenant_id, None)
        .await
        .unwrap();
    assert_eq!(copied.examined, 2);
    assert_eq!(copied.candidates.len(), 2);
    assert!(
        copied
            .candidates
            .iter()
            .all(|c| matches!(c, SecretCandidate::Unclassified { .. }))
    );
    assert_eq!(
        f.candidates()
            .await
            .iter()
            .filter(|c| matches!(c, SecretCandidate::Authenticated(_)))
            .count(),
        2
    );
    f.assert_no_leases().await;
}

#[tokio::test]
async fn native_inventory_pages_actual_targets_and_keeps_malformed_orphans_visible() {
    let f = Fixture::new().await;
    for i in 0..101 {
        f.store
            .put(
                f.owner.clone(),
                SecretHandle::new(format!("inventory-page-{i:03}")).unwrap(),
                "controlled opaque ordinary input".into(),
            )
            .await
            .unwrap();
    }
    let sql = f.pg.pool.get().await.unwrap();
    sql.execute("INSERT INTO brassclaw_secrets(tenant_id,scope,name,ciphertext,key_version) VALUES('physical-inventory-a','secret-v2:zzzz-unknown','opaque-orphan','not-authenticated',1)",&[]).await.unwrap();
    drop(sql);
    let first = f
        .store
        .inventory_secret_candidates_for_host_setup(&f.owner.tenant_id, None)
        .await
        .unwrap();
    assert_eq!(first.examined, 100);
    assert_eq!(first.candidates.len(), 100);
    let next = first.next.unwrap();
    let second = f
        .store
        .inventory_secret_candidates_for_host_setup(&f.owner.tenant_id, Some(next))
        .await
        .unwrap();
    assert_eq!(second.examined, 2);
    assert!(second.next.is_none());
    assert_eq!(second.candidates.len(), 2);
    assert_eq!(
        first
            .candidates
            .iter()
            .chain(second.candidates.iter())
            .filter(|c| matches!(c, SecretCandidate::Ordinary { .. }))
            .count(),
        101
    );
    assert_eq!(
        second
            .candidates
            .iter()
            .filter(|c| matches!(c, SecretCandidate::Unclassified { .. }))
            .count(),
        1
    );
    let names: std::collections::BTreeSet<_> = first
        .candidates
        .iter()
        .chain(second.candidates.iter())
        .filter_map(|c| match c {
            SecretCandidate::Ordinary { handle, .. } => Some(handle.as_str().to_owned()),
            _ => None,
        })
        .collect();
    assert_eq!(
        names,
        (0..101).map(|i| format!("inventory-page-{i:03}")).collect()
    );
    f.assert_no_leases().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_inventory_independent_first_writers_keep_exact_original_reference_and_index() {
    let f = Fixture::new().await;
    let second = PgSecretStore::new(
        (*f.pg.pool).clone(),
        "controlled-inventory-test-master-key-0123456789-ABCDEF".into(),
        "physical-inventory-a",
    )
    .unwrap();
    let handle = SecretHandle::new("independent-first").unwrap();
    let context = json!({"format":"inventory-test/1","first":true});
    let (a, b) = tokio::join!(
        f.store.put_original(
            f.owner.clone(),
            handle.clone(),
            "controlled first input".into(),
            context.clone()
        ),
        second.put_original(
            f.owner.clone(),
            handle.clone(),
            "controlled first input".into(),
            context.clone()
        )
    );
    let a = a.unwrap().unwrap();
    assert_eq!(a, b.unwrap().unwrap());
    assert!(
        f.store
            .put_original(
                f.owner.clone(),
                handle.clone(),
                "controlled different input".into(),
                context
            )
            .await
            .unwrap()
            .is_none()
    );
    let candidates = f.candidates().await;
    assert!(matches!(candidates.as_slice(),[SecretCandidate::Authenticated(m)] if m.as_ref()==&a));
    assert!(matches!(a.state, SecretCustodyState::Original { .. }));
    f.assert_no_leases().await;
}

#[tokio::test]
async fn native_inventory_legacy_backfill_authenticates_without_migration_and_upgrade_is_atomic() {
    use base64::Engine as _;
    use brassclaw_secrets::{SecretsCrypto, filesystem_secret_aad};
    let mut f = Fixture::new().await;
    f.owner.agent_id = None;
    f.owner.project_id = None;
    let handle = SecretHandle::new("inventory-legacy").unwrap();
    let crypto =
        SecretsCrypto::new("controlled-inventory-test-master-key-0123456789-ABCDEF".into())
            .unwrap();
    let (ciphertext, salt) = crypto
        .encrypt(
            b"controlled legacy input",
            &filesystem_secret_aad(&f.owner, &handle),
        )
        .unwrap();
    let encoded = base64::engine::general_purpose::STANDARD
        .encode([salt.as_slice(), ciphertext.as_slice()].concat());
    let sql = f.pg.pool.get().await.unwrap();
    sql.execute("INSERT INTO brassclaw_secrets(tenant_id,scope,name,ciphertext,key_version) VALUES('physical-inventory-a','secret://inventory-legacy','inventory-legacy',$1,1)",&[&encoded]).await.unwrap();
    assert!(matches!(
        f.candidates().await.as_slice(),
        [SecretCandidate::Unclassified {
            reason: SecretCandidateQuarantine::MissingOwnerIndex,
            ..
        }]
    ));
    let reference = f
        .store
        .record_reference(&f.owner, &handle)
        .await
        .unwrap()
        .unwrap();
    assert!(
        f.store
            .capture_secret_owner_index_for_host_setup(&f.owner, &handle, &reference)
            .await
            .unwrap()
    );
    assert!(
        matches!(f.candidates().await.as_slice(),[SecretCandidate::Ordinary { encrypted_reference,.. }] if encrypted_reference==&reference)
    );
    assert_eq!(
        sql.query_one(
            "SELECT ciphertext FROM brassclaw_secrets WHERE scope='secret://inventory-legacy'",
            &[]
        )
        .await
        .unwrap()
        .get::<_, String>(0),
        encoded
    );
    // A NULL trigger is a successful SQL statement with zero affected rows:
    // the canonical target and index must not commit beside the old row.
    sql.batch_execute("CREATE FUNCTION suppress_legacy_delete() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NULL; END $$; CREATE TRIGGER suppress_legacy_delete BEFORE DELETE ON brassclaw_secrets FOR EACH ROW EXECUTE FUNCTION suppress_legacy_delete();").await.unwrap();
    assert!(f.store.lease_once(&f.owner, &handle).await.is_err());
    assert_eq!(
        sql.query_one(
            "SELECT count(*) FROM brassclaw_secrets WHERE name='inventory-legacy'",
            &[]
        )
        .await
        .unwrap()
        .get::<_, i64>(0),
        1
    );
    assert_eq!(
        f.store
            .record_reference(&f.owner, &handle)
            .await
            .unwrap()
            .unwrap(),
        reference
    );
    sql.batch_execute("DROP TRIGGER suppress_legacy_delete ON brassclaw_secrets; DROP FUNCTION suppress_legacy_delete();").await.unwrap();
    let lease = f.store.lease_once(&f.owner, &handle).await.unwrap();
    let canonical = f
        .store
        .record_reference(&f.owner, &handle)
        .await
        .unwrap()
        .unwrap();
    assert_ne!(canonical, reference);
    assert!(
        matches!(f.candidates().await.as_slice(),[SecretCandidate::Ordinary { encrypted_reference,.. }] if encrypted_reference==&canonical)
    );
    drop(f.store.consume(&f.owner, lease.id).await.unwrap());
    f.assert_no_leases().await;
}

#[tokio::test]
async fn native_bulk_generation_fence_reuses_retained_writer_order_and_reports_committed_generation()
 {
    let f = Fixture::new().await;
    let source = SecretHandle::new("bulk-original").unwrap();
    let target = SecretHandle::new("bulk-retained").unwrap();
    let mut first = f.pg.pool.get().await.unwrap();
    let tx = first.transaction().await.unwrap();
    let before = f
        .store
        .lock_record_references_in_transaction(
            &tx,
            &[
                (&f.owner, &target),
                (&f.owner, &source),
                (&f.owner, &target),
            ],
        )
        .await
        .unwrap();
    assert_eq!(before, vec![None, None, None]);
    let store = f.store.clone();
    let pool = f.pg.pool.clone();
    let owner = f.owner.clone();
    let s = source.clone();
    let t = target.clone();
    let waiter = tokio::spawn(async move {
        let mut connection = pool.get().await.unwrap();
        let tx = connection.transaction().await.unwrap();
        tx.batch_execute("SET LOCAL statement_timeout = '10s'")
            .await
            .unwrap();
        let actual = store
            .lock_record_references_in_transaction(&tx, &[(&owner, &s), (&owner, &t)])
            .await
            .unwrap();
        tx.commit().await.unwrap();
        actual
    });
    let observer = f.pg.pool.get().await.unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        loop {
            let waiting: bool = observer.query_one("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE wait_event_type='Lock' AND query LIKE '%pg_advisory_xact_lock%' AND pid <> pg_backend_pid())", &[]).await.unwrap().get(0);
            if waiting { break; }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }).await.unwrap();
    let original = f
        .store
        .put_original_in_transaction(
            &tx,
            f.owner.clone(),
            source.clone(),
            "bulk private original".into(),
            json!({"format":"bulk-test/1"}),
        )
        .await
        .unwrap()
        .unwrap();
    let retained = f
        .store
        .put_retained_from_original_in_transaction(
            &tx,
            f.owner.clone(),
            target.clone(),
            brassclaw_secrets::SecretCustodySource {
                scope: original.scope,
                handle: original.handle,
                reference: original.reference.clone(),
            },
        )
        .await
        .unwrap()
        .unwrap();
    tx.commit().await.unwrap();
    let actual = tokio::time::timeout(std::time::Duration::from_secs(10), waiter)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        actual,
        vec![Some(original.reference), Some(retained.reference)]
    );
    f.assert_no_leases().await;
}

#[tokio::test]
async fn native_inventory_unclassified_generation_hint_survives_backfill_and_matches_exact_retirement()
 {
    let f = Fixture::new().await;
    let name = "unclassified-generation-hint";
    let original = f.original(name).await;
    let deleted = f.pg.pool.get().await.unwrap().execute(
        "DELETE FROM brassclaw_secrets WHERE tenant_id='physical-inventory-a' AND scope LIKE 'secret-owner-index-v1:%'",
        &[],
    ).await.unwrap();
    assert_eq!(deleted, 1);
    let mut candidates = f.candidates().await;
    assert_eq!(candidates.len(), 1);
    let (opaque, hint) = match candidates.pop().unwrap() {
        SecretCandidate::Unclassified {
            opaque_reference,
            encrypted_reference_hint: Some(hint),
            reason,
        } => {
            assert!(matches!(
                reason,
                SecretCandidateQuarantine::MissingOwnerIndex
            ));
            (opaque_reference, hint)
        }
        _ => panic!("missing owner index must remain unclassified"),
    };
    assert_eq!(opaque.len(), 64);
    assert_eq!(hint, original.reference);
    // Knowing a generation does not authenticate a different owner or allow
    // backfill under that caller's scope.
    let mut wrong = f.owner.clone();
    wrong.user_id = UserId::new("unclassified-wrong-owner").unwrap();
    assert!(
        !f.store
            .capture_secret_owner_index_for_host_setup(&wrong, &original.handle, &hint,)
            .await
            .unwrap()
    );
    assert!(matches!(f.candidates().await.as_slice(),
        [SecretCandidate::Unclassified { opaque_reference, encrypted_reference_hint: Some(actual), .. }]
        if opaque_reference == &opaque && actual == &hint));
    assert!(
        f.store
            .capture_secret_owner_index_for_host_setup(&f.owner, &original.handle, &hint,)
            .await
            .unwrap()
    );
    assert!(matches!(f.candidates().await.as_slice(),
        [SecretCandidate::Authenticated(m)] if m.as_ref() == &original));
    let retired = f
        .store
        .close_identity(
            f.owner.clone(),
            original.handle.clone(),
            SecretIdentityClosure::Original {
                reference: hint.clone(),
                context: json!({"format":"inventory-test/1","name":name}),
            },
        )
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(&retired.state,
        SecretCustodyState::RetiredOriginal { original_reference, .. } if original_reference == &hint));
    assert_ne!(retired.reference, hint);
    assert!(matches!(f.candidates().await.as_slice(),
        [SecretCandidate::Authenticated(m)] if m.as_ref() == &retired));
    assert!(
        f.store
            .metadata(&f.owner, &original.handle)
            .await
            .unwrap()
            .is_none()
    );
    f.assert_no_leases().await;
}

#[tokio::test]
async fn native_inventory_unclassified_hints_do_not_authenticate_copied_rows_or_invalid_handles() {
    let f = Fixture::new().await;
    let original = f.original("unclassified-copied-generation").await;
    let foreign = PgSecretStore::new(
        (*f.pg.pool).clone(),
        "controlled-inventory-test-master-key-0123456789-ABCDEF".into(),
        "physical-inventory-b",
    )
    .unwrap();
    let copied = f.pg.pool.get().await.unwrap().execute(
        "INSERT INTO brassclaw_secrets(tenant_id,scope,name,ciphertext,key_version) SELECT 'physical-inventory-b',scope,name,ciphertext,key_version FROM brassclaw_secrets WHERE tenant_id='physical-inventory-a'",
        &[],
    ).await.unwrap();
    assert_eq!(copied, 2);
    let page = foreign
        .inventory_secret_candidates_for_host_setup(&f.owner.tenant_id, None)
        .await
        .unwrap();
    assert_eq!(page.examined, 1);
    assert!(matches!(page.candidates.as_slice(),
        [SecretCandidate::Unclassified { encrypted_reference_hint: Some(hint), reason: SecretCandidateQuarantine::UnauthenticatedOwnerOrGeneration, .. }]
        if hint.len() == 64 && hint != &original.reference));
    f.pg.pool.get().await.unwrap().execute(
        "INSERT INTO brassclaw_secrets(tenant_id,scope,name,ciphertext,key_version) VALUES('physical-inventory-a','secret-v2:zzzz-invalid-name','','controlled-invalid-ciphertext',1)",
        &[],
    ).await.unwrap();
    let candidates = f.candidates().await;
    assert_eq!(candidates.len(), 2);
    assert!(candidates.iter().any(|candidate| matches!(candidate,
        SecretCandidate::Unclassified { opaque_reference, encrypted_reference_hint: None, reason: SecretCandidateQuarantine::MissingOwnerIndex }
        if opaque_reference.len() == 64)));
    assert!(candidates.iter().any(|candidate| matches!(candidate,
        SecretCandidate::Authenticated(m) if m.as_ref() == &original)));
    assert_eq!(
        f.store
            .custody(&f.owner, &original.handle)
            .await
            .unwrap()
            .unwrap(),
        original
    );
    f.assert_no_leases().await;
}
