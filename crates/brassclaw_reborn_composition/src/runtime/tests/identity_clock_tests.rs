use brassclaw_host_api::TenantId;
use brassclaw_reborn_identity::{
    ExternalIdentityKey, ExternalSubjectId, PgRebornIdentityStore, ProviderInstanceId,
    ProviderKind, RebornIdentityResolver, ResolveExternalIdentity, SurfaceKind,
};

fn oauth(tenant: &TenantId, provider: &str, subject: &str, email: &str) -> ResolveExternalIdentity {
    ResolveExternalIdentity {
        tenant_id: tenant.clone(),
        surface_kind: SurfaceKind::Oauth,
        provider_kind: ProviderKind::new(provider).unwrap(),
        provider_instance_id: None,
        external_subject_id: ExternalSubjectId::new(subject).unwrap(),
        email: Some(email.into()),
        email_verified: true,
        display_name: Some("Clock fixture".into()),
    }
}

fn channel_key(tenant: &TenantId) -> ExternalIdentityKey {
    ExternalIdentityKey {
        tenant_id: tenant.clone(),
        surface_kind: SurfaceKind::ChannelActor,
        provider_kind: ProviderKind::new("telegram").unwrap(),
        provider_instance_id: Some(ProviderInstanceId::new("clock-instance").unwrap()),
        external_subject_id: ExternalSubjectId::new("clock-channel-subject").unwrap(),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_identity_clock_keeps_pg_wire_and_historical_records() {
    let rig = crate::runtime::test_pg::pg_rig().await;
    let _db = rig.lock_db().await;
    // This is the same PostgreSQL identity store selected by the runtime's
    // open_reborn_identity_resolver owner, with only fixture-owned identities.
    let store = PgRebornIdentityStore::new(rig.pool.as_ref().clone());
    let tenant = TenantId::new("identity-clock-wire").unwrap();
    let foreign = TenantId::new("identity-clock-other-tenant").unwrap();
    let before = crate::clock::observe()
        .unwrap()
        .as_utc()
        .replace_nanosecond(0)
        .unwrap()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    let user = store
        .resolve_or_create(oauth(
            &tenant,
            "google",
            "clock-subject",
            "clock@example.test",
        ))
        .await
        .unwrap();
    assert_eq!(
        store
            .resolve_or_create(oauth(
                &tenant,
                "google",
                "clock-subject",
                "clock@example.test"
            ))
            .await
            .unwrap(),
        user
    );
    store.bind(channel_key(&tenant), &user).await.unwrap();
    assert_eq!(
        store.lookup(channel_key(&tenant)).await.unwrap(),
        Some(user.clone())
    );
    assert!(store.lookup(channel_key(&foreign)).await.unwrap().is_none());
    store
        .adopt_migrated_identity(
            oauth(&tenant, "github", "clock-migrated", "legacy@example.test"),
            &user,
        )
        .await
        .unwrap();
    assert_eq!(
        store
            .resolve_or_create(oauth(
                &tenant,
                "oidc",
                "clock-linked",
                "legacy@example.test"
            ))
            .await
            .unwrap(),
        user
    );
    let other = store
        .resolve_or_create(oauth(
            &foreign,
            "google",
            "clock-subject",
            "clock@example.test",
        ))
        .await
        .unwrap();
    assert_ne!(other, user);
    let after = crate::clock::observe()
        .unwrap()
        .as_utc()
        .replace_nanosecond(0)
        .unwrap()
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    let client = rig.pool.get().await.unwrap();
    let rows = client
        .query(
            "WITH stamps AS (SELECT created_at FROM brassclaw_identities WHERE tenant_id=$1 OR tenant_id=$2 \
             UNION ALL SELECT created_at FROM brassclaw_identity_email_index WHERE tenant_id=$1 OR tenant_id=$2 \
             UNION ALL SELECT created_at FROM brassclaw_identity_users WHERE user_id=$3 OR user_id=$4) \
             SELECT to_char(created_at AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"'), \
                    created_at=date_trunc('second',created_at),pg_typeof(created_at)::text FROM stamps",
            &[&tenant.as_str(), &foreign.as_str(), &user.as_str(), &other.as_str()],
        )
        .await
        .unwrap();
    assert_eq!(
        rows.len(),
        10,
        "five identities, three email links and two users"
    );
    for row in rows {
        assert!(
            row.get::<_, bool>(1),
            "the stored instant has whole seconds"
        );
        assert_eq!(row.get::<_, String>(2), "timestamp with time zone");
        let value: String = row.get(0);
        assert_eq!(value.len(), 20);
        assert!(value.ends_with('Z') && !value.contains('.'));
        assert!(
            before <= value && value <= after,
            "{before} <= {value} <= {after}"
        );
    }

    let historical = "2001-02-03T04:05:06Z";
    assert_eq!(
        client
            .execute(
                "UPDATE brassclaw_identity_users SET created_at=$1::text::timestamptz WHERE user_id=$2",
                &[&historical, &user.as_str()],
            )
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        store
            .resolve_or_create(oauth(
                &tenant,
                "google",
                "clock-subject",
                "clock@example.test"
            ))
            .await
            .unwrap(),
        user
    );
    let retained: bool = client
        .query_one(
            "SELECT created_at=$2::text::timestamptz FROM brassclaw_identity_users WHERE user_id=$1",
            &[&user.as_str(), &historical],
        )
        .await
        .unwrap()
        .get(0);
    assert!(
        retained,
        "returning identities must not change the historical stored instant"
    );
}
