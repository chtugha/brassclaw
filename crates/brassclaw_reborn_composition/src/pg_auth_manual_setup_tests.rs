//! Actual initial Auth metadata publication, interrupted at its COMMIT reply.
#![cfg(test)]

use super::*;
use brassclaw_auth::{AuthContinuationRef, AuthSurface};
use brassclaw_host_api::{InvocationId, ResourceScope, UserId};
use brassclaw_pg::test_support::{AckBoundary, AckCutRule, AckCutTransport, AckHoldEnd};
use secrecy::ExposeSecret;
use std::time::Duration;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_manual_setup_held_commit_retires_connection_and_retains_original_pair() {
    verify_held_commit(false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_manual_submit_held_commit_retires_connection_and_retains_publication() {
    verify_held_commit(true).await;
}

async fn verify_held_commit(raw_publication: bool) {
    let timeout = Duration::from_secs(30);
    let rig = crate::runtime::test_pg::native_pg::NativePostgres::start().await;
    run_auth_migrations(&rig.pool).await.unwrap();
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
    let native = Arc::new(PgAuthProductServices::new(
        transport.pool.clone(),
        Arc::new(
            PgSecretStore::new(
                transport.pool.as_ref().clone(),
                "manual-setup-commit-custody-test-key".into(),
                "manual-setup-commit-custody",
            )
            .unwrap(),
        ),
    ));
    let scope = AuthProductScope::new(
        ResourceScope::local_default(
            UserId::new("manual-setup-commit-owner").unwrap(),
            InvocationId::new(),
        )
        .unwrap(),
        AuthSurface::Web,
    );
    let identity = ManualTokenSetupIdentity::default();
    let request = ManualTokenSetupRequest {
        requirement_setup: None,
        scope: scope.clone(),
        provider: AuthProviderId::new("manual-provider").unwrap(),
        label: CredentialAccountLabel::new("first-setup-definition").unwrap(),
        continuation: AuthContinuationRef::SetupOnly,
        update_binding: None,
        expires_at: crate::clock::observe()
            .unwrap()
            .checked_add(time::SignedDuration::minutes(5))
            .unwrap(),
    };
    if raw_publication {
        native
            .request_original_manual_token_flow(identity, request.clone())
            .await
            .unwrap();
    }
    let mut ticket = transport.arm_hold(1, old_pid).unwrap();
    let writer = native.clone();
    let first_request = request.clone();
    let submitted_scope = scope.clone();
    let caller = tokio_util::task::AbortOnDropHandle::new(tokio::spawn(async move {
        if raw_publication {
            writer
                .submit_original_manual_token_flow(
                    &submitted_scope,
                    identity,
                    "held original manual publication".into(),
                )
                .await
                .map(|_| ())
        } else {
            writer
                .request_original_manual_token_flow(identity, first_request)
                .await
                .map(|_| ())
        }
    }));
    let held = tokio::time::timeout(timeout, ticket.wait_held())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(held.backend_pid, old_pid);
    assert_eq!(held.boundary, AckBoundary::Commit);
    let observer = rig.pool.get().await.unwrap();
    let row = observer
        .query_one(
            "SELECT
             (SELECT data FROM brassclaw_product_auth_flows WHERE tenant_id=$1 AND id=$2),
             (SELECT data FROM brassclaw_product_auth_interactions WHERE tenant_id=$1 AND id=$3),
             (SELECT count(*) FROM brassclaw_product_auth_accounts),
             EXISTS(SELECT 1 FROM pg_stat_activity WHERE pid=$4)",
            &[
                &scope.resource.tenant_id.as_str(),
                &identity.flow_id.to_string(),
                &identity.interaction_id.to_string(),
                &old_pid,
            ],
        )
        .await
        .unwrap();
    let first_flow: serde_json::Value = row.get(0);
    let first_interaction: serde_json::Value = row.get(1);
    assert_eq!(row.get::<_, i64>(2), i64::from(raw_publication));
    assert!(row.get::<_, bool>(3));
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
    assert!(ticket.release().await.is_err());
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
    .expect("abandoned setup must release the one-slot pool");
    assert_ne!(old_pid, new_pid);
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
    let mut retry = request.clone();
    retry.expires_at = retry
        .expires_at
        .checked_add(time::SignedDuration::hours(2))
        .unwrap();
    let original = tokio::time::timeout(
        timeout,
        native.request_original_manual_token_flow(identity, retry),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(original.id, identity.flow_id);
    assert_eq!(original.expires_at, request.expires_at);
    assert_eq!(
        original.status,
        if raw_publication {
            AuthFlowStatus::Completed
        } else {
            AuthFlowStatus::AwaitingUser
        }
    );
    if raw_publication {
        let (result, completed) = native
            .submit_original_manual_token_flow(
                &scope,
                identity,
                "held original manual publication".into(),
            )
            .await
            .unwrap();
        assert_eq!(completed, original);
        assert_eq!(Some(result.account_id), original.credential_account_id);
        let account = native
            .read_account(&scope, result.account_id)
            .await
            .unwrap()
            .unwrap()
            .0;
        assert!(
            native
                .secret_store
                .matches(
                    &scope.resource,
                    account.access_secret.as_ref().unwrap(),
                    &"held original manual publication".into()
                )
                .await
                .unwrap()
        );
    }
    let client = transport.pool.get().await.unwrap();
    let row = client
        .query_one(
            "SELECT
             (SELECT data FROM brassclaw_product_auth_flows WHERE tenant_id=$1 AND id=$2),
             (SELECT data FROM brassclaw_product_auth_interactions WHERE tenant_id=$1 AND id=$3),
             (SELECT count(*) FROM brassclaw_product_auth_flows),
             (SELECT count(*) FROM brassclaw_product_auth_interactions),
             (SELECT count(*) FROM brassclaw_product_auth_accounts)",
            &[
                &scope.resource.tenant_id.as_str(),
                &identity.flow_id.to_string(),
                &identity.interaction_id.to_string(),
            ],
        )
        .await
        .unwrap();
    assert_eq!(row.get::<_, serde_json::Value>(0), first_flow);
    assert_eq!(row.get::<_, serde_json::Value>(1), first_interaction);
    assert_eq!((row.get::<_, i64>(2), row.get::<_, i64>(3)), (1, 1));
    assert_eq!(row.get::<_, i64>(4), i64::from(raw_publication));
    drop(client);
    // A genuinely new, acknowledged setup reuses the replacement connection.
    native
        .request_original_manual_token_flow(ManualTokenSetupIdentity::default(), request)
        .await
        .unwrap();
    let client = transport.pool.get().await.unwrap();
    assert_eq!(
        client
            .query_one("SELECT pg_backend_pid()", &[])
            .await
            .unwrap()
            .get::<_, i32>(0),
        new_pid
    );
    drop(client);
    transport.shutdown().await.unwrap();
}
