//! Existing removal-store callers, not Auth effect or public uninstall acceptance.
#![cfg(test)]

use super::*;
use brassclaw_extensions::{
    ExtensionRemovalAuthCheckpoint as Checkpoint, ExtensionRemovalAuthProblem as Problem,
    ExtensionRemovalAuthQuarantine as Quarantine, ExtensionRemovalProgress as Progress,
};
use serde_json::{Value, json};

fn cursor() -> String {
    // Transport-only fixture; the actual Auth reader owns its real cursor shape.
    json!({"fixture_cursor":"opaque-position-1"}).to_string()
}

async fn accounts_complete(f: &Fixture) -> brassclaw_extensions::ExtensionRemoval {
    let original = f.store.claim_removal(f.removal()).await.unwrap();
    f.store
        .advance_removal(
            f.scope.clone(),
            original.removal_id(),
            original.revision(),
            Progress::Accounts { next_account: None },
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn native_auth_checkpoint_retains_progress_and_requires_separate_settlement() {
    let f = Fixture::new().await;
    let original = f.store.claim_removal(f.removal()).await.unwrap();
    let pending = Checkpoint::new(Some(cursor()), vec![]).unwrap();
    assert!(
        f.store
            .checkpoint_removal_auth(
                f.scope.clone(),
                original.removal_id(),
                original.revision(),
                pending.clone()
            )
            .await
            .is_err()
    );
    let original = accounts_complete(&f).await;
    // Exercise the existing Arc<dyn Store> forwarding as well as native storage.
    let wrapped: Arc<dyn ExtensionInstallationStore> = Arc::new(f.store.clone());
    let saved = wrapped
        .checkpoint_removal_auth(
            f.scope.clone(),
            original.removal_id(),
            original.revision(),
            pending.clone(),
        )
        .await
        .unwrap();
    assert_eq!(saved.auth_checkpoint(), Some(&pending));
    assert!(!saved.auth_originals_complete());
    let reopened =
        PgExtensionInstallationStore::new(f.native.pool.clone(), f.scope.tenant_id.as_str());
    assert_eq!(
        reopened
            .removal_for_installation(&f.installation)
            .await
            .unwrap(),
        Some(saved.clone())
    );
    assert!(
        f.store
            .advance_removal(
                f.scope.clone(),
                saved.removal_id(),
                saved.revision(),
                Progress::AuthOriginalsSettled
            )
            .await
            .is_err()
    );
    assert!(
        f.store
            .advance_removal(
                f.scope.clone(),
                saved.removal_id(),
                saved.revision(),
                Progress::Finish
            )
            .await
            .is_err()
    );
    let mut foreign = f.scope.clone();
    foreign.tenant_id = TenantId::new("foreign-checkpoint-tenant").unwrap();
    assert!(
        f.store
            .checkpoint_removal_auth(foreign, saved.removal_id(), saved.revision(), pending)
            .await
            .is_err()
    );
    let empty = Checkpoint::new(None, vec![]).unwrap();
    let cleared = f
        .store
        .checkpoint_removal_auth(
            f.scope.clone(),
            saved.removal_id(),
            saved.revision(),
            empty.clone(),
        )
        .await
        .unwrap();
    assert!(
        !cleared.auth_originals_complete(),
        "empty checkpoint grants no completion"
    );
    let settled = f
        .store
        .advance_removal(
            f.scope.clone(),
            cleared.removal_id(),
            cleared.revision(),
            Progress::AuthOriginalsSettled,
        )
        .await
        .unwrap();
    assert!(
        f.store
            .checkpoint_removal_auth(
                f.scope.clone(),
                settled.removal_id(),
                settled.revision(),
                empty.clone()
            )
            .await
            .is_err()
    );
    let files = f
        .store
        .advance_removal(
            f.scope.clone(),
            settled.removal_id(),
            settled.revision(),
            Progress::FilesRemoved,
        )
        .await
        .unwrap();
    let finished = f
        .store
        .advance_removal(
            f.scope.clone(),
            files.removal_id(),
            files.revision(),
            Progress::Finish,
        )
        .await
        .unwrap();
    assert_eq!(finished.phase(), ExtensionRemovalPhase::Removed);
    assert_eq!(finished.auth_checkpoint(), Some(&empty));
    assert!(
        f.store
            .checkpoint_removal_auth(
                f.scope.clone(),
                finished.removal_id(),
                finished.revision(),
                empty
            )
            .await
            .is_err()
    );
    assert_eq!(f.store.claim_removal(f.removal()).await.unwrap(), finished);
    let successor = ExtensionInstallation::new(
        f.installation.installation_id().clone(),
        f.installation.extension_id().clone(),
        ExtensionActivationState::Installed,
        f.installation.manifest_ref().clone(),
        vec![],
        brassclaw_host_api::checked_timestamp_from_system_time(std::time::SystemTime::now())
            .unwrap(),
    )
    .unwrap();
    f.store
        .upsert_manifest_and_installation(f.manifest.clone(), successor.clone())
        .await
        .unwrap();
    assert_ne!(successor.generation(), f.installation.generation());
    assert_eq!(
        reopened
            .removal_for_installation(&f.installation)
            .await
            .unwrap(),
        Some(finished)
    );
    assert!(
        reopened
            .removal_for_installation(&successor)
            .await
            .unwrap()
            .is_none()
    );
}

async fn reject_sql(
    f: &Fixture,
    statement: &str,
    values: &[&(dyn tokio_postgres::types::ToSql + Sync)],
) {
    let client = f.native.pool.get().await.unwrap();
    let error = client.execute(statement, values).await.unwrap_err();
    assert_eq!(error.as_db_error().unwrap().code().code(), "23514");
}

#[tokio::test]
async fn native_auth_quarantine_cannot_be_erased_or_combined_with_completion() {
    let f = Fixture::new().await;
    let original = accounts_complete(&f).await;
    let reference = "a".repeat(64);
    let checkpoint = Checkpoint::new(
        None,
        vec![Quarantine::new(reference.clone(), Problem::UnresolvedEffect).unwrap()],
    )
    .unwrap();
    assert!(!format!("{checkpoint:?}").contains(&reference));
    let saved = f
        .store
        .checkpoint_removal_auth(
            f.scope.clone(),
            original.removal_id(),
            original.revision(),
            checkpoint.clone(),
        )
        .await
        .unwrap();
    let id = saved.removal_id();
    reject_sql(&f, "UPDATE brassclaw_extension_removals SET auth_originals_complete=true,revision=revision+1 WHERE removal_id=$1", &[&id]).await;
    reject_sql(&f, "UPDATE brassclaw_extension_removals SET auth_checkpoint=NULL,revision=revision+1 WHERE removal_id=$1", &[&id]).await;
    let cleared = serde_json::to_value(Checkpoint::new(None, vec![]).unwrap()).unwrap();
    reject_sql(&f, "UPDATE brassclaw_extension_removals SET auth_checkpoint=$2,auth_originals_complete=true,revision=revision+1 WHERE removal_id=$1", &[&id,&cleared]).await;
    assert_eq!(f.store.claim_removal(f.removal()).await.unwrap(), saved);
    assert!(
        f.store
            .advance_removal(
                f.scope.clone(),
                id,
                saved.revision(),
                Progress::AuthOriginalsSettled
            )
            .await
            .is_err()
    );
    let resolved = f
        .store
        .checkpoint_removal_auth(
            f.scope.clone(),
            id,
            saved.revision(),
            Checkpoint::new(None, vec![]).unwrap(),
        )
        .await
        .unwrap();
    let settled = f
        .store
        .advance_removal(
            f.scope.clone(),
            id,
            resolved.revision(),
            Progress::AuthOriginalsSettled,
        )
        .await
        .unwrap();
    reject_sql(&f, "UPDATE brassclaw_extension_removals SET auth_checkpoint=$2,revision=revision+1 WHERE removal_id=$1", &[&id,&serde_json::to_value(&checkpoint).unwrap()]).await;
    assert_eq!(f.store.claim_removal(f.removal()).await.unwrap(), settled);
}

#[tokio::test]
async fn native_auth_checkpoint_rejects_malformed_bounded_and_stale_metadata() {
    let f = Fixture::new().await;
    let original = accounts_complete(&f).await;
    let id = original.removal_id();
    let valid = serde_json::to_value(Checkpoint::new(Some(cursor()), vec![]).unwrap()).unwrap();
    let mut malformed = vec![Value::Null, json!([]), json!({})];
    for (field, value) in [
        ("format", json!("other/1")),
        ("extra", json!(true)),
        ("cursor", json!("not JSON")),
        ("cursor", json!("[]")),
        ("cursor", json!("{}")),
        ("cursor", json!(" ".repeat(4097))),
        ("cursor", json!(false)),
        ("quarantine", json!(null)),
    ] {
        let mut candidate = valid.clone();
        candidate[field] = value;
        malformed.push(candidate);
    }
    for quarantine in [json!([{"opaque_reference":"not-opaque","problem":"unresolved_effect"}]),
        json!([{"opaque_reference":"a".repeat(64),"problem":"unknown"}]),
        json!([{"opaque_reference":"a".repeat(64),"problem":"unresolved_effect","extra":true}]),
        json!([{"opaque_reference":"a".repeat(64),"problem":"unresolved_effect"},
            {"opaque_reference":"a".repeat(64),"problem":"identity_conflict"}]),
        Value::Array((0..101).map(|i|json!({"opaque_reference":format!("{i:064x}"),"problem":"unresolved_effect"})).collect())] {
        let mut candidate=valid.clone();candidate["quarantine"]=quarantine;malformed.push(candidate);
    }
    for candidate in malformed {
        reject_sql(&f, "UPDATE brassclaw_extension_removals SET auth_checkpoint=$2,revision=revision+1 WHERE removal_id=$1", &[&id,&candidate]).await;
    }
    let mut bad = valid.clone();
    bad["format"] = json!("unrecognized/1");
    let bad: Checkpoint = serde_json::from_value(bad).unwrap();
    assert!(
        f.store
            .checkpoint_removal_auth(f.scope.clone(), id, original.revision(), bad)
            .await
            .is_err()
    );
    assert!(Checkpoint::new(Some("[]".into()), vec![]).is_err());
    assert!(
        Checkpoint::new(
            Some(format!(
                "{{\"deep\":{}{}}}",
                "[".repeat(200),
                "]".repeat(200)
            )),
            vec![]
        )
        .is_err()
    );
    let duplicate = Quarantine::new("b".repeat(64), Problem::IdentityConflict).unwrap();
    assert!(Checkpoint::new(None, vec![duplicate.clone(), duplicate]).is_err());
    assert_eq!(f.store.claim_removal(f.removal()).await.unwrap(), original);
    let pending = Checkpoint::new(Some(cursor()), vec![]).unwrap();
    assert!(!format!("{pending:?}").contains(&cursor()));
    let current = f
        .store
        .checkpoint_removal_auth(f.scope.clone(), id, original.revision(), pending)
        .await
        .unwrap();
    assert!(
        f.store
            .checkpoint_removal_auth(
                f.scope.clone(),
                id,
                original.revision(),
                Checkpoint::new(None, vec![]).unwrap()
            )
            .await
            .is_err()
    );
    assert_eq!(f.store.claim_removal(f.removal()).await.unwrap(), current);
}

#[tokio::test]
async fn native_auth_checkpoint_concurrent_owners_keep_one_revision_and_original() {
    let f = Fixture::new().await;
    let original = accounts_complete(&f).await;
    let other = Arc::new(PgExtensionInstallationStore::new(
        f.native.pool.clone(),
        f.scope.tenant_id.as_str(),
    ));
    let first = Checkpoint::new(Some(cursor()), vec![]).unwrap();
    let second = Checkpoint::new(
        Some(json!({"fixture_cursor":"opaque-position-2"}).to_string()),
        vec![],
    )
    .unwrap();
    let (a, b) = tokio::join!(
        f.store.checkpoint_removal_auth(
            f.scope.clone(),
            original.removal_id(),
            original.revision(),
            first
        ),
        other.checkpoint_removal_auth(
            f.scope.clone(),
            original.removal_id(),
            original.revision(),
            second
        )
    );
    assert_eq!(usize::from(a.is_ok()) + usize::from(b.is_ok()), 1);
    let winner = a.or(b).unwrap();
    assert_eq!(winner.revision(), original.revision() + 1);
    assert_eq!(winner.initiated_by(), original.initiated_by());
    assert_eq!(winner.installation(), original.installation());
    assert_eq!(f.store.claim_removal(f.removal()).await.unwrap(), winner);
}

#[tokio::test]
async fn native_auth_checkpoint_sql_failure_rolls_back_without_claiming_progress() {
    let f = Fixture::new().await;
    let original = accounts_complete(&f).await;
    f.native.pool.get().await.unwrap().batch_execute(
        "CREATE FUNCTION suppress_fixture_auth_checkpoint() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.auth_checkpoint IS NOT NULL THEN RETURN NULL; END IF; RETURN NEW; END $$;
         CREATE TRIGGER suppress_fixture_auth_checkpoint BEFORE UPDATE ON brassclaw_extension_removals FOR EACH ROW EXECUTE FUNCTION suppress_fixture_auth_checkpoint();").await.unwrap();
    let pending = Checkpoint::new(Some(cursor()), vec![]).unwrap();
    assert!(
        f.store
            .checkpoint_removal_auth(
                f.scope.clone(),
                original.removal_id(),
                original.revision(),
                pending.clone()
            )
            .await
            .is_err()
    );
    assert_eq!(f.store.claim_removal(f.removal()).await.unwrap(), original);
    f.native
        .pool
        .get()
        .await
        .unwrap()
        .batch_execute(
            "DROP TRIGGER suppress_fixture_auth_checkpoint ON brassclaw_extension_removals",
        )
        .await
        .unwrap();
    let saved = f
        .store
        .checkpoint_removal_auth(
            f.scope.clone(),
            original.removal_id(),
            original.revision(),
            pending.clone(),
        )
        .await
        .unwrap();
    assert_eq!(saved.auth_checkpoint(), Some(&pending));
}

#[tokio::test]
async fn native_auth_checkpoint_lost_commit_reply_reads_exact_original_without_completion() {
    use brassclaw_pg::test_support::{AckCutRule, AckCutTransport};
    use secrecy::ExposeSecret;
    let f = Fixture::new().await;
    let original = accounts_complete(&f).await;
    let transport = AckCutTransport::start(
        f.native.url.expose_secret(),
        vec![AckCutRule::next_commit(1)],
    )
    .await
    .unwrap();
    let through =
        PgExtensionInstallationStore::new(transport.pool.clone(), f.scope.tenant_id.as_str());
    let pending = Checkpoint::new(
        Some(cursor()),
        vec![Quarantine::new("d".repeat(64), Problem::UnresolvedEffect).unwrap()],
    )
    .unwrap();
    transport.arm(1).unwrap();
    assert!(
        through
            .checkpoint_removal_auth(
                f.scope.clone(),
                original.removal_id(),
                original.revision(),
                pending.clone()
            )
            .await
            .is_err()
    );
    assert_eq!(transport.cut_count(), 1);
    let actual = f.store.claim_removal(f.removal()).await.unwrap();
    assert_eq!(actual.revision(), original.revision() + 1);
    assert_eq!(actual.auth_checkpoint(), Some(&pending));
    assert!(!actual.auth_originals_complete());
    assert!(
        f.store
            .advance_removal(
                f.scope.clone(),
                actual.removal_id(),
                actual.revision(),
                Progress::AuthOriginalsSettled
            )
            .await
            .is_err()
    );
    transport.shutdown().await.unwrap();
}

/// Write the actual V238 storage shape under its real original/fence triggers.
/// The new reader deliberately cannot query a not-yet-migrated schema.
async fn historical_v238_claim(f: &Fixture, terminal: bool) {
    let mut client = f.native.pool.get().await.unwrap();
    let tx = client.transaction().await.unwrap();
    let removal = uuid::Uuid::new_v4();
    let scope = serde_json::to_value(&f.scope).unwrap();
    let id = f.installation.installation_id().as_str();
    tx.execute("INSERT INTO brassclaw_extension_removals (removal_id,tenant_id,installation_id,generation,extension_id,initiated_by,original_activation_state,original_config)
        SELECT $1,tenant_id,id,generation,name,$2,activation_state,config FROM brassclaw_extensions WHERE tenant_id=$3 AND id=$4 AND removed_at IS NULL",
        &[&removal,&scope,&f.scope.tenant_id.as_str(),&id]).await.unwrap();
    tx.execute(
        "UPDATE brassclaw_extensions SET activation_state='disabled' WHERE tenant_id=$1 AND id=$2",
        &[&f.scope.tenant_id.as_str(), &id],
    )
    .await
    .unwrap();
    if terminal {
        tx.execute("UPDATE brassclaw_extension_removals SET accounts_complete=true,auth_originals_complete=true,files_removed=true,revision=revision+1 WHERE removal_id=$1", &[&removal]).await.unwrap();
        tx.execute(
            "UPDATE brassclaw_extensions SET removed_at=now() WHERE tenant_id=$1 AND id=$2",
            &[&f.scope.tenant_id.as_str(), &id],
        )
        .await
        .unwrap();
        tx.execute("UPDATE brassclaw_extension_removals SET phase='removed',revision=revision+1 WHERE removal_id=$1", &[&removal]).await.unwrap();
    }
    tx.commit().await.unwrap();
}

#[tokio::test]
async fn native_auth_checkpoint_tracked_upgrade_preserves_old_originals_and_confirmations() {
    let mut f = Fixture::at_schema(Some(238)).await;
    let old = f.installation.clone();
    let old_request = f.removal();
    historical_v238_claim(&f, true).await;
    let successor = ExtensionInstallation::new(
        old.installation_id().clone(),
        old.extension_id().clone(),
        ExtensionActivationState::Installed,
        old.manifest_ref().clone(),
        vec![],
        brassclaw_host_api::checked_timestamp_from_system_time(std::time::SystemTime::now())
            .unwrap(),
    )
    .unwrap();
    f.store
        .upsert_manifest_and_installation(f.manifest.clone(), successor.clone())
        .await
        .unwrap();
    f.installation = successor;
    historical_v238_claim(&f, false).await;
    let client = f.native.pool.get().await.unwrap();
    let before: Value = client
        .query_one(
            "SELECT jsonb_agg(to_jsonb(r) ORDER BY generation) FROM brassclaw_extension_removals r",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    let history:Value=client.query_one("SELECT jsonb_agg(to_jsonb(h) ORDER BY version) FROM refinery_schema_history h WHERE version<=238",&[]).await.unwrap().get(0);
    drop(client);
    brassclaw_pg::migrations::run_migrations(&f.native.pool)
        .await
        .unwrap();
    brassclaw_pg::migrations::run_migrations(&f.native.pool)
        .await
        .unwrap();
    let client = f.native.pool.get().await.unwrap();
    let after:Value=client.query_one("SELECT jsonb_agg(to_jsonb(r)-'auth_checkpoint' ORDER BY generation) FROM brassclaw_extension_removals r",&[]).await.unwrap().get(0);
    let unchanged_history:Value=client.query_one("SELECT jsonb_agg(to_jsonb(h) ORDER BY version) FROM refinery_schema_history h WHERE version<=238",&[]).await.unwrap().get(0);
    assert_eq!(
        before, after,
        "upgrade must not reinterpret existing originals"
    );
    assert_eq!(
        history, unchanged_history,
        "tracked historical checksums remain immutable"
    );
    assert_eq!(
        client
            .query_one(
                "SELECT count(*) FROM refinery_schema_history WHERE version=239",
                &[]
            )
            .await
            .unwrap()
            .get::<_, i64>(0),
        1
    );
    drop(client);
    let terminal = f.store.claim_removal(old_request).await.unwrap();
    assert_eq!(terminal.phase(), ExtensionRemovalPhase::Removed);
    assert!(terminal.auth_originals_complete());
    assert!(terminal.auth_checkpoint().is_none());
    let pending = f.store.claim_removal(f.removal()).await.unwrap();
    assert_eq!(pending.phase(), ExtensionRemovalPhase::Removing);
    assert!(!pending.auth_originals_complete());
    assert!(pending.auth_checkpoint().is_none());
    let ready = accounts_complete(&f).await;
    let checkpoint = Checkpoint::new(Some(cursor()), vec![]).unwrap();
    let saved = f
        .store
        .checkpoint_removal_auth(
            f.scope.clone(),
            ready.removal_id(),
            ready.revision(),
            checkpoint.clone(),
        )
        .await
        .unwrap();
    assert_eq!(saved.auth_checkpoint(), Some(&checkpoint));
    assert_eq!(
        f.store.removal_for_installation(&old).await.unwrap(),
        Some(terminal)
    );
}
