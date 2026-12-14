//!
//! Phase C.2 integration test — the `builtin-host` component seed
//! ([`brassclaw_reborn_composition::seed_builtin_host::seed_builtin_host_components`]).
//!
//! Starts the bundled PostgreSQL with pgvector in a private directory, runs the full migration set,
//! calls the idempotent boot seed, and asserts the Step 27 component stacks
//! landed as `source = "system"` + `validation_status = "validated"` rows:
//! 8 `host.*` Tools, 8 `ts-host-*` ToolSkills, 12 PythonCodes (11 `pc-host-*`
//! plus `pc-memory-write`),
//! 8 `skill-host-*` leaf Skills, 6 `host-*` Recipes, and the class-23
//! `builtin-host` ExtensionCatalogue row whose `child_component_ids` resolve.
//! Re-runs the seed to prove idempotency (counts unchanged). Initialization
//! failures fail the test; no unavailable-container pass. Gated to `skills-db`
//! (which implies `postgres`) because the seed + stores are postgres-only.
//!
//! This checks the host seed's complete row set and idempotency independently
//! of runtime boot, including its shared memory-write component.

#![cfg(feature = "skills-db")]

use std::sync::Arc;

use brassclaw_host_api::SYSTEM_RESERVED_ID;
use brassclaw_pg::PgPool;
use brassclaw_reborn_composition::booted_db::BootedDb;
use brassclaw_reborn_composition::seed_builtin_host::seed_builtin_host_components;
use tokio_postgres::types::ToSql;
use uuid::Uuid;

#[path = "common/native_pg.rs"]
mod native_pg;

struct PgRig {
    pool: PgPool,
    booted_db: BootedDb,
    // Stop the owning server after both pool handles above are released.
    _server: Arc<native_pg::NativePostgres>,
}

async fn pg_rig() -> PgRig {
    let server = Arc::new(native_pg::NativePostgres::start().await);
    let booted_db = brassclaw_reborn_composition::booted_db::run_migrations_and_return_booted_db(
        server.pool.clone(),
    )
    .await
    .expect("migrations and their idempotent readback must succeed");
    PgRig {
        pool: (*server.pool).clone(),
        booted_db,
        _server: server,
    }
}

/// Count rows in `table` matching `name LIKE $prefix%` for the seed's marker
/// scope `(tenant, SYSTEM_RESERVED_ID, "default", "system")`, all
/// `source = 'system'` + `validation_status = 'validated'`.
async fn count_validated_system(pool: &PgPool, table: &str, tenant: &str, prefix: &str) -> i64 {
    let client = pool.get().await.expect("pool client");
    let user_id = SYSTEM_RESERVED_ID.to_string();
    let prefix_like = format!("{prefix}%");
    let sql = format!(
        "SELECT COUNT(*) FROM {table}
         WHERE tenant_id = $1
           AND user_id = $2
           AND agent_id = 'default'
           AND project_id = 'system'
           AND source = 'system'
           AND validation_status = 'validated'
           AND name LIKE $3"
    );
    let params: &[&(dyn ToSql + Sync)] = &[&tenant, &user_id, &prefix_like];
    let row = client.query_one(&sql, params).await.expect("count query");
    row.get(0)
}

async fn python_code_subjects(pool: &PgPool, tenant: &str) -> Vec<(Uuid, String)> {
    pool.get()
        .await
        .expect("seed PythonCode connection")
        .query(
            "SELECT id, name FROM reborn_python_code
             WHERE tenant_id = $1 AND user_id = $2
               AND agent_id = 'default' AND project_id = 'system'
               AND source = 'system' AND validation_status = 'validated'
               AND (name LIKE 'pc-host-%' OR name = 'pc-memory-write')
             ORDER BY name",
            &[&tenant, &SYSTEM_RESERVED_ID],
        )
        .await
        .expect("seed PythonCode subjects")
        .into_iter()
        .map(|row| (row.get(0), row.get(1)))
        .collect()
}

/// Fetch the `builtin-host` catalogue row's `child_component_ids`.
async fn catalogue_children(pool: &PgPool, tenant: &str) -> Vec<Uuid> {
    let client = pool.get().await.expect("pool client");
    let user_id = SYSTEM_RESERVED_ID.to_string();
    let params: &[&(dyn ToSql + Sync)] = &[&tenant, &user_id];
    let row = client
        .query_one(
            "SELECT child_component_ids, validation_status, source
             FROM reborn_extension_catalogues
             WHERE tenant_id = $1
               AND user_id = $2
               AND agent_id = 'default'
               AND project_id = 'system'
               AND name = 'builtin-host'",
            params,
        )
        .await
        .expect("builtin-host catalogue row must exist");
    assert_eq!(
        row.get::<_, String>(1),
        "validated",
        "builtin-host catalogue must be validated"
    );
    assert_eq!(
        row.get::<_, String>(2),
        "system",
        "builtin-host catalogue must be source=system"
    );
    row.get::<_, Vec<Uuid>>(0)
}

/// Assert every id in `child_ids` resolves to an existing component row.
async fn assert_children_resolve(pool: &PgPool, tenant: &str, child_ids: &[Uuid]) {
    let client = pool.get().await.expect("pool client");
    for id in child_ids {
        let exists: bool = client
            .query_one(
                // The prompt catalogue and its class registry deliberately
                // exclude class-0 Tools. Resolve those at their actual owner.
                "SELECT EXISTS (
                    SELECT 1 FROM reborn_component_catalog
                     WHERE id = $1 AND tenant_id = $2 AND user_id = $3
                       AND agent_id = 'default' AND project_id = 'system'
                       AND source = 'system' AND validation_status = 'validated'
                 ) OR EXISTS (
                    SELECT 1 FROM reborn_tools
                     WHERE id = $1 AND tenant_id = $2 AND user_id = $3
                       AND agent_id = 'default' AND project_id = 'system'
                       AND class_code = 0 AND source = 'system'
                       AND validation_status = 'validated'
                 )",
                &[id, &tenant, &SYSTEM_RESERVED_ID],
            )
            .await
            .expect("resolve child")
            .get(0);
        assert!(exists, "catalogue child {id} must resolve to a component");
    }
}

#[tokio::test]
async fn builtin_host_seed_lands_all_step27_components() {
    let rig = pg_rig().await;
    let tenant = format!("t-{}", Uuid::new_v4());

    // First seed.
    seed_builtin_host_components(&rig.booted_db, &tenant)
        .await
        .expect("seed must succeed");

    // 8 host.* Tools (class 0).
    assert_eq!(
        count_validated_system(&rig.pool, "reborn_tools", &tenant, "host.").await,
        8,
        "exactly 8 host.* tools"
    );
    // 8 ts-host-* ToolSkills (class 13).
    assert_eq!(
        count_validated_system(&rig.pool, "reborn_tool_skills", &tenant, "ts-host-").await,
        8,
        "exactly 8 ts-host-* tool skills"
    );
    // The existing history Recipe reuses pc-memory-write: twelve PythonCodes,
    // not twelve rows under the pc-host-* prefix. Check every exact name.
    let python_codes = python_code_subjects(&rig.pool, &tenant).await;
    assert_eq!(
        python_codes
            .iter()
            .map(|(_, name)| name.as_str())
            .collect::<Vec<_>>(),
        [
            "pc-host-assemble-non-match-prompt",
            "pc-host-check-signals",
            "pc-host-compose-orchestrator",
            "pc-host-fallback-prior-knowledge",
            "pc-host-fetch-component",
            "pc-host-history-format",
            "pc-host-kohai-complete",
            "pc-host-post-reply",
            "pc-host-resolve-component-by-name",
            "pc-host-resolve-intent",
            "pc-host-validate-component",
            "pc-memory-write",
        ]
    );
    // 8 skill-host-* leaf Skills (class 1).
    assert_eq!(
        count_validated_system(&rig.pool, "reborn_skills", &tenant, "skill-host-").await,
        8,
        "exactly 8 skill-host-* leaf skills"
    );
    // 6 host-* Recipes (class 21): resolve_intent / compose-and-run-orchestrator /
    // post-reply / save-history / assemble-prior-knowledge / non-match-llm-answer.
    assert_eq!(
        count_validated_system(&rig.pool, "reborn_recipes", &tenant, "host-").await,
        6,
        "exactly 6 host-* recipes"
    );

    // Catalogue row + its children resolve.
    let children = catalogue_children(&rig.pool, &tenant).await;
    assert!(
        !children.is_empty(),
        "builtin-host child_component_ids must be non-empty"
    );
    assert_children_resolve(&rig.pool, &tenant, &children).await;
    for (id, name) in &python_codes {
        assert!(children.contains(id), "catalogue must retain {name}");
    }

    seed_builtin_host_components(&rig.booted_db, &tenant)
        .await
        .expect("reseed must preserve checksummed validation policy");

    // Idempotency: a re-seed leaves every count unchanged.
    let before = (
        count_validated_system(&rig.pool, "reborn_tools", &tenant, "host.").await,
        count_validated_system(&rig.pool, "reborn_tool_skills", &tenant, "ts-host-").await,
        count_validated_system(&rig.pool, "reborn_python_code", &tenant, "pc-host-").await,
        count_validated_system(&rig.pool, "reborn_skills", &tenant, "skill-host-").await,
        count_validated_system(&rig.pool, "reborn_recipes", &tenant, "host-").await,
    );
    seed_builtin_host_components(&rig.booted_db, &tenant)
        .await
        .expect("re-seed must succeed");
    let after = (
        count_validated_system(&rig.pool, "reborn_tools", &tenant, "host.").await,
        count_validated_system(&rig.pool, "reborn_tool_skills", &tenant, "ts-host-").await,
        count_validated_system(&rig.pool, "reborn_python_code", &tenant, "pc-host-").await,
        count_validated_system(&rig.pool, "reborn_skills", &tenant, "skill-host-").await,
        count_validated_system(&rig.pool, "reborn_recipes", &tenant, "host-").await,
    );
    assert_eq!(before, after, "re-seed must be idempotent");
    assert_eq!(
        python_code_subjects(&rig.pool, &tenant).await,
        python_codes,
        "re-seed must retain the exact shared PythonCode identities"
    );
}
