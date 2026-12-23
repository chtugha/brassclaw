//! Actual persistence paths for temporal accounting and gate expiry.
#[path = "support/calendar_timezone_contract.rs"]
mod calendar_timezone;
#[path = "../../brassclaw_reborn/tests/common/native_pg.rs"]
mod native_pg;

use std::sync::Arc;

use brassclaw_filesystem::{PostgresRootFilesystem, ScopedFilesystem};
use brassclaw_host_api::{
    MountAlias, MountGrant, MountPermissions, MountView, ResourceScope, TenantId, Timestamp,
    UserId, VirtualPath,
};
use brassclaw_resources::*;

fn scope(tenant: &str) -> ResourceScope {
    ResourceScope {
        tenant_id: TenantId::new(tenant).unwrap(),
        user_id: UserId::new("temporal-budget-owner").unwrap(),
        ..ResourceScope::system()
    }
}

fn gate(owner: &ResourceScope, expires_at: Timestamp) -> BudgetApprovalGate {
    BudgetApprovalGate {
        id: BudgetGateId::new(),
        needed: ResourceApprovalNeeded {
            account: ResourceAccount::tenant(owner.tenant_id.clone()),
            dimension: ResourceDimension::OutputBytes,
            limit: ResourceValue::Integer(10),
            current_usage: ResourceValue::Integer(0),
            active_reserved: ResourceValue::Integer(0),
            requested: ResourceValue::Integer(9),
            utilization: 0.9,
            period_end: None,
        },
        opened_at: "1969-01-01T00:00:00Z".parse().unwrap(),
        expires_at,
        status: BudgetGateStatus::Pending,
    }
}

async fn filesystem(
    pg: &native_pg::NativePostgres,
) -> Arc<ScopedFilesystem<PostgresRootFilesystem>> {
    let root = Arc::new(PostgresRootFilesystem::new((*pg.pool).clone()));
    root.run_migrations().await.unwrap();
    Arc::new(ScopedFilesystem::with_fixed_view(
        root,
        MountView::new(vec![MountGrant::new(
            MountAlias::new("/resources").unwrap(),
            VirtualPath::new("/resources/temporal-budget-contract").unwrap(),
            MountPermissions::read_write_list_delete(),
        )])
        .unwrap(),
    ))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_calendar_and_unavailable_clock_preserve_spent_usage_and_holds() {
    let pg = native_pg::NativePostgres::start().await;
    for unavailable in [false, true] {
        let owner = scope(if unavailable {
            "unavailable-clock"
        } else {
            "calendar-range"
        });
        let clock = calendar_timezone::CalendarTestClock::new();
        let governor = PersistentResourceGovernor::with_clock(
            PgResourceGovernorStore::new(pg.pool.clone(), owner.tenant_id.as_str()),
            Arc::new(clock.clone()),
        );
        if unavailable {
            calendar_timezone::assert_clock_failure_preserves_ledger(&governor, &clock, owner);
        } else {
            calendar_timezone::assert_calendar_failure_preserves_ledger(&governor, &clock, owner);
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_gate_codec_preserves_exact_payload_deadline_and_refuses_bad_index() {
    let pg = native_pg::NativePostgres::start().await;
    let owner = scope("gate-clock");
    let store = PgBudgetGateStore::new(pg.pool.clone(), owner.tenant_id.as_str());
    for text in [
        "1969-12-31T23:59:59.999999999Z",
        "2000-01-01T00:00:00.000000999Z",
        "2016-12-31T23:59:60.000000001Z",
    ] {
        let original = gate(&owner, text.parse().unwrap());
        store.open(&owner, original.clone()).unwrap();
        assert_eq!(
            store.get(&owner, original.id).unwrap(),
            Some(original.clone())
        );
        let just_before = original.expires_at.checked_sub_nanos(1).unwrap();
        assert!(
            store
                .expire_pending_older_than(&owner, just_before)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            store.get(&owner, original.id).unwrap(),
            Some(original.clone())
        );

        let client = pg.pool.get().await.unwrap();
        client
            .execute(
                "UPDATE brassclaw_budget_gates SET expires_at='infinity'::timestamptz WHERE id=$1",
                &[&original.id.to_string()],
            )
            .await
            .unwrap();
        assert!(matches!(
            store.get(&owner, original.id),
            Err(BudgetGateError::Storage { .. })
        ));
        client
            .execute(
                "UPDATE brassclaw_budget_gates SET expires_at=$2 WHERE id=$1",
                &[
                    &original.id.to_string(),
                    &brassclaw_pg::timestamp::PgTimestamp(original.expires_at),
                ],
            )
            .await
            .unwrap();
        drop(client);

        let expired = store
            .expire_pending_older_than(&owner, original.expires_at)
            .unwrap();
        assert_eq!(expired.len(), 1);
        let mut expected = original;
        expected.status = BudgetGateStatus::Expired {
            at: expected.expires_at,
        };
        assert_eq!(expired, vec![expected.clone()]);
        assert_eq!(store.get(&owner, expected.id).unwrap(), Some(expected));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn postgres_filesystem_retention_overflow_keeps_exact_original_gate_snapshot() {
    let pg = native_pg::NativePostgres::start().await;
    let filesystem = filesystem(&pg).await;
    let current = FilesystemBudgetGateStore::new(filesystem.clone()).with_terminal_retention(None);
    let owner = scope("filesystem-gate-clock");
    let original = gate(&owner, "2050-01-01T00:00:00Z".parse().unwrap());
    current.open(&owner, original.clone()).unwrap();
    let client = pg.pool.get().await.unwrap();
    let row = client
        .query_one(
            "SELECT path,version,contents FROM root_filesystem_entries WHERE is_dir=FALSE",
            &[],
        )
        .await
        .unwrap();
    let before = (
        row.get::<_, String>(0),
        row.get::<_, i64>(1),
        row.get::<_, Vec<u8>>(2),
    );
    let unavailable = current.with_terminal_retention(Some(time::SignedDuration::MAX));
    assert!(matches!(
        unavailable.resolve(
            &owner,
            original.id,
            BudgetGateOutcome::Cancel {
                by: owner.user_id.clone()
            },
            original.opened_at
        ),
        Err(BudgetGateError::Storage { .. })
    ));
    let row = client
        .query_one(
            "SELECT path,version,contents FROM root_filesystem_entries WHERE is_dir=FALSE",
            &[],
        )
        .await
        .unwrap();
    assert_eq!(
        (
            row.get::<_, String>(0),
            row.get::<_, i64>(1),
            row.get::<_, Vec<u8>>(2)
        ),
        before
    );
    drop(client);
    let current = unavailable.with_terminal_retention(None);
    assert_eq!(current.get(&owner, original.id).unwrap(), Some(original));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn postgres_filesystem_independent_owners_keep_the_original_connection_driver_running() {
    let pg = native_pg::NativePostgres::start().await;
    let filesystem = filesystem(&pg).await;
    // Force the first storage owner to create the one actual pooled client.
    // The next owner must borrow it with its original driver still running.
    drop(pg.pool.retain(|_, _| false));
    pg.pool.resize(1);
    assert_eq!(pg.pool.status().size, 0);
    let first = FilesystemBudgetGateStore::new(filesystem.clone()).with_terminal_retention(None);
    let second = FilesystemBudgetGateStore::new(filesystem).with_terminal_retention(None);
    let owner = scope("independent-filesystem-owners");
    let original = gate(&owner, "2050-01-01T00:00:00Z".parse().unwrap());
    first.open(&owner, original.clone()).unwrap();
    assert_eq!(pg.pool.status().size, 1);
    assert_eq!(
        second.get(&owner, original.id).unwrap(),
        Some(original.clone())
    );
    let completed = first
        .resolve(
            &owner,
            original.id,
            BudgetGateOutcome::Cancel {
                by: owner.user_id.clone(),
            },
            original.opened_at,
        )
        .unwrap();
    assert_eq!(
        second.get(&owner, original.id).unwrap(),
        Some(completed.clone())
    );
    assert!(matches!(
        completed.status,
        BudgetGateStatus::Cancelled { .. }
    ));
    assert_eq!(pg.pool.status().size, 1);
    assert_eq!(pg.pool.status().max_size, 1);
}
