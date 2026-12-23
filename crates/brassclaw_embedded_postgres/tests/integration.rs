//! S16 — Phase 10 integration tests for the embedded Postgres lifecycle.
//!
//! These tests require actually downloading and starting a real PostgreSQL 16
//! binary.  They are gated behind `--features integration` to keep the default
//! `cargo test` pass fast.
//!
//! Run with:
//!   cargo test -p brassclaw_embedded_postgres --features integration
//!
//! All tests use isolated `tempdir` data directories so they can run in
//! parallel without port conflicts.  Each test picks a free port from the OS
//! so it doesn't hard-code 5434.
//!
//! # Gate status (Phase 10 checklist)
//!
//! - [x] full boot cycle from scratch (embedded PG starts, query served, graceful shutdown)
//! - [x] restart resumes state from Postgres
//! - [x] `BRASSCLAW_PG_URL` override (no embedded PG spawned)
//! - [x] stale-PID restart and reuse of a live instance (no SIGKILL claim)
//! - [x] `brassclaw config get` against running `serve` does not stop embedded PG
//!   (conditional-shutdown rule, §6.4 step 4) — modelled as: second `ManagedPostgres::start`
//!   on the same running server detects the live postmaster and returns `owns_server=false`;
//!   calling `shutdown()` on that handle is a no-op, leaving the first server running.
//! - [x] Hardened-unit: embedded PG starts and serves a query under MDWE-equivalent
//!   (`jit=off` in `postgresql.conf`); validates the JIT setting is written correctly.

#[cfg(feature = "integration")]
#[path = "support/postgres_directory.rs"]
mod postgres_directory;

#[cfg(all(
    feature = "upgrade-integration",
    target_os = "linux",
    target_arch = "x86_64",
    target_env = "gnu"
))]
#[path = "support/minor_upgrade.rs"]
mod minor_upgrade;

#[cfg(feature = "integration")]
mod integration {
    use std::time::Duration;

    use super::postgres_directory::PostgresDirectory as TempDir;
    use brassclaw_embedded_postgres::{EmbeddedPostgresConfig, ManagedPostgres};
    use brassclaw_pg::{migrations::run_migrations, pool::build_pool};
    use tokio::net::TcpListener;

    /// Pick an unused loopback TCP port.  The listener is closed immediately
    /// after binding so the port is available for PG to bind.
    async fn free_port() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind loopback");
        listener.local_addr().expect("local addr").port()
    }

    /// Build a config for an isolated test data directory on a free port.
    async fn isolated_config(tmp: &TempDir) -> EmbeddedPostgresConfig {
        let port = free_port().await;
        EmbeddedPostgresConfig {
            port,
            data_dir: tmp.path().join("data"),
            bin_cache_dir: tmp.path().join("bin"),
            database: "brassclaw".to_string(),
            superuser: "brassclaw".to_string(),
        }
    }

    #[tokio::test]
    async fn drop_fallback_uses_acknowledged_orderly_shutdown() {
        let tmp = TempDir::new().expect("owned temporary cluster");
        let config = isolated_config(&tmp).await;
        let pid = config.data_dir.join("postmaster.pid");
        let managed = ManagedPostgres::start(config.clone())
            .await
            .expect("start own server");
        assert!(pid.exists());
        drop(managed);
        assert!(
            !pid.exists(),
            "fallback must wait for actual orderly shutdown"
        );
        assert!(
            tokio::net::TcpStream::connect(("127.0.0.1", config.port))
                .await
                .is_err()
        );
        let restarted = ManagedPostgres::start(config)
            .await
            .expect("restart stopped cluster");
        restarted.shutdown().await.expect("acknowledged shutdown");
        assert!(!pid.exists());
    }

    // ─── T1: full boot cycle from scratch ─────────────────────────────────

    #[tokio::test]
    async fn failed_bootstrap_stops_server_and_retry_finishes_existing_cluster() {
        let tmp = TempDir::new().expect("tempdir");
        let mut config = isolated_config(&tmp).await;
        // PostgreSQL reserves pg_* role names. This fails bootstrap SQL after
        // a real server start, leaving the initialized cluster for a retry.
        config.database = "pg_brassclaw_bootstrap_failure".into();
        let error = ManagedPostgres::start(config.clone())
            .await
            .err()
            .expect("reserved role must fail bootstrap");
        assert!(error.to_string().contains("CREATE ROLE failed"), "{error}");
        assert!(config.data_dir.join("PG_VERSION").exists());
        assert!(!config.data_dir.join("postmaster.pid").exists());
        assert!(
            tokio::net::TcpStream::connect(("127.0.0.1", config.port))
                .await
                .is_err()
        );

        // Retry must finish bootstrap even though initdb already succeeded.
        // Quotes/URL metacharacters are one SQL identifier and one typed DSN
        // value, never SQL syntax or a second URL authority/path component.
        config.database = "retry\"/;@database".into();
        let managed = ManagedPostgres::start(config.clone())
            .await
            .expect("retry start");
        let pool = build_pool(&config.connection_url()).expect("encoded connection URL");
        let client = pool.get().await.expect("actual configured database");
        let name: String = client
            .query_one("SELECT current_database()", &[])
            .await
            .unwrap()
            .get(0);
        assert_eq!(name, config.database);
        let network_trust: bool = client.query_one(
            "SELECT EXISTS (SELECT 1 FROM pg_hba_file_rules WHERE auth_method='trust' AND address IN ('0.0.0.0', '::'))", &[],
        ).await.unwrap().get(0);
        assert!(
            !network_trust,
            "embedded bootstrap must not grant network trust"
        );
        let role: bool = client
            .query_one(
                "SELECT EXISTS (SELECT 1 FROM pg_roles WHERE rolname=$1)",
                &[&config.database],
            )
            .await
            .unwrap()
            .get(0);
        assert!(role);
        drop(client);
        pool.close();
        managed.shutdown().await.expect("confirmed shutdown");
        assert!(!config.data_dir.join("postmaster.pid").exists());
    }

    /// Embedded PG starts on a fresh data directory, migrations run, a query
    /// is served, then graceful `shutdown()` stops the server cleanly.
    ///
    /// Phase 10 checklist item: "full boot cycle from scratch (embedded PG
    /// starts, wizard runs, agent serves a turn, graceful shutdown stops PG
    /// — including explicit `shutdown()`)".
    ///
    /// The "wizard runs" / "agent serves a turn" part is a composition-layer
    /// concern that requires a full runtime stack; here we verify the
    /// embedded-Postgres half: start → migrate → query → stop.
    #[tokio::test]
    async fn full_boot_cycle_from_scratch() {
        let tmp = TempDir::new().expect("tempdir");
        let config = isolated_config(&tmp).await;
        let connection_url = config.connection_url();

        let managed = ManagedPostgres::start(config)
            .await
            .expect("embedded PG must start from scratch");

        // Build pool and run migrations.
        let pool = build_pool(&connection_url).expect("build pool");
        run_migrations(&pool).await.expect("migrations must apply");

        // Serve a query — the DB is live.
        let client = pool.get().await.expect("pool client");
        let row = client
            .query_one("SELECT 1::int4", &[])
            .await
            .expect("SELECT 1 must succeed");
        let val: i32 = row.get(0);
        assert_eq!(val, 1, "query result must be 1");
        // Execute the bundled native extension, not only CREATE EXTENSION's
        // catalogue declarations. This catches an unloadable/incorrect ABI.
        let vector_distance_is_one: bool = client
            .query_one(
                "SELECT ('[1,2,3]'::vector <-> '[1,2,4]'::vector) = 1::float8",
                &[],
            )
            .await
            .expect("bundled vector distance function must execute")
            .get(0);
        assert!(vector_distance_is_one);

        // Close the pool before shutdown.
        drop(client);
        drop(pool);

        // Explicit shutdown must succeed.
        managed
            .shutdown()
            .await
            .expect("graceful shutdown must succeed");

        // After shutdown the port must be free again.
        tokio::time::sleep(Duration::from_millis(200)).await;
        let port = managed
            .connection_url()
            .split(':')
            .next_back()
            .and_then(|s| s.split('/').next())
            .and_then(|s| s.parse::<u16>().ok())
            .expect("parse port from connection url");
        let still_up = tokio::net::TcpStream::connect(format!("127.0.0.1:{port}"))
            .await
            .is_ok();
        assert!(!still_up, "port must be free after graceful shutdown");
    }

    // ─── T2: restart resumes state ────────────────────────────────────────

    /// Stop the server, start it again on the same data directory, assert that
    /// data written before the restart is still present.
    ///
    /// Phase 10 checklist item: "restart resumes existing state from Postgres".
    #[tokio::test]
    async fn restart_resumes_state_from_postgres() {
        let tmp = TempDir::new().expect("tempdir");
        let config = isolated_config(&tmp).await;
        let connection_url = config.connection_url();

        // First boot: create a table and insert a row.
        let managed = ManagedPostgres::start(config.clone())
            .await
            .expect("first start");
        let pool = build_pool(&connection_url).expect("pool");
        run_migrations(&pool).await.expect("migrations");

        let client = pool.get().await.expect("client");
        client
            .execute(
                "INSERT INTO brassclaw_config (tenant_id, key, value) \
                 VALUES ('restart-tenant', 'restart-key', 'restart-value') \
                 ON CONFLICT (tenant_id, key) DO UPDATE SET value = excluded.value",
                &[],
            )
            .await
            .expect("insert config row");
        drop(client);
        drop(pool);
        managed.shutdown().await.expect("first shutdown");

        tokio::time::sleep(Duration::from_millis(200)).await;

        // A real old cluster must not bypass the mandatory package check.
        // Restore this private control file before assertions/restart.
        let control = config.bin_cache_dir.join("share/extension/vector.control");
        let control_permissions = tokio::fs::metadata(&control)
            .await
            .expect("bundled control metadata")
            .permissions();
        let control_bytes = tokio::fs::read(&control).await.expect("bundled control");
        tokio::fs::remove_file(&control)
            .await
            .expect("remove private control copy");
        let incomplete_start = ManagedPostgres::start(config.clone()).await;
        tokio::fs::write(&control, control_bytes)
            .await
            .expect("restore bundled original");
        tokio::fs::set_permissions(&control, control_permissions)
            .await
            .expect("restore original control mode");
        assert!(matches!(
            incomplete_start.err(),
            Some(brassclaw_embedded_postgres::EmbeddedPostgresError::Installation { .. })
        ));
        assert!(!config.data_dir.join("postmaster.pid").exists());

        // Second boot: the row must survive.
        let managed2 = ManagedPostgres::start(config.clone())
            .await
            .expect("second start (restart)");
        let pool2 = build_pool(&connection_url).expect("pool2");

        let client2 = pool2.get().await.expect("client2");
        let row = client2
            .query_one(
                "SELECT value FROM brassclaw_config \
                 WHERE tenant_id = 'restart-tenant' AND key = 'restart-key'",
                &[],
            )
            .await
            .expect("row must survive restart");
        let value: String = row.get(0);
        assert_eq!(value, "restart-value", "state must survive restart");

        drop(client2);
        drop(pool2);
        managed2.shutdown().await.expect("second shutdown");
    }

    // ─── T3: BRASSCLAW_PG_URL override — no embedded PG spawned ──────────

    /// When `BRASSCLAW_PG_URL` is set and points at a running server,
    /// callers should connect directly without starting an embedded server.
    ///
    /// Phase 10 checklist item: "`BRASSCLAW_PG_URL` override (no embedded PG
    /// spawned)".
    ///
    /// Implementation note: `brassclaw serve` reads `BRASSCLAW_PG_URL`
    /// at startup and skips `ManagedPostgres::start` when it is set.
    /// Here we model the invariant directly: when `BRASSCLAW_PG_URL` is set
    /// we build a pool and run migrations without ever calling
    /// `ManagedPostgres::start`.  We use a second isolated embedded server as
    /// the "external" Postgres target so the test is fully self-contained.
    #[tokio::test]
    async fn pg_url_override_connects_without_embedded_pg() {
        // Spin up an "external" server to act as the BRASSCLAW_PG_URL target.
        let tmp_ext = TempDir::new().expect("tempdir ext");
        let ext_config = isolated_config(&tmp_ext).await;
        let ext_url = ext_config.connection_url();

        let external_managed = ManagedPostgres::start(ext_config)
            .await
            .expect("external server must start");

        // Connect directly using the URL — no ManagedPostgres::start for "our" server.
        let pool = build_pool(&ext_url).expect("build pool from URL");
        run_migrations(&pool).await.expect("migrations via URL");

        let client = pool.get().await.expect("client");
        let row = client
            .query_one("SELECT current_database()", &[])
            .await
            .expect("query current_database");
        let db_name: String = row.get(0);
        assert_eq!(db_name, "brassclaw", "connected to wrong database");
        drop(client);
        drop(pool);

        external_managed
            .shutdown()
            .await
            .expect("external shutdown");
    }

    // ─── T4: stale PID recovery after acknowledged shutdown ─────────────

    /// A cleanly stopped cluster with a stale PID file can start again. This
    /// tests stale-file handling, not SIGKILL or crash-recovery qualification.
    #[tokio::test]
    async fn stale_pid_restart_cleans_up_and_starts_fresh() {
        let tmp = TempDir::new().expect("tempdir");
        let config = isolated_config(&tmp).await;
        let connection_url = config.connection_url();

        // First boot: start, then stop gracefully.
        let managed = ManagedPostgres::start(config.clone())
            .await
            .expect("initial start");
        let pool = build_pool(&connection_url).expect("pool");
        run_migrations(&pool).await.expect("migrations");
        drop(pool);
        managed.shutdown().await.expect("clean shutdown");

        tokio::time::sleep(Duration::from_millis(200)).await;

        // Write a stale postmaster.pid with a PID that does not exist.
        // PID 1 is always init/launchd, but kill -0 returns 0 for it;
        // use a very large PID value that is almost certainly dead on the test host.
        let pid_file = config.data_dir.join("postmaster.pid");
        // A PID this high is extremely unlikely to be a live process on any platform.
        const DEAD_PID_SENTINEL: u32 = 9_999_999;
        let dead_pid: u32 = DEAD_PID_SENTINEL;
        tokio::fs::write(&pid_file, format!("{dead_pid}\n/tmp\n"))
            .await
            .expect("write stale pid file");

        // Second start: PostgreSQL's native lock protocol handles the dead PID.
        // The wrapper does not unlink the lock file based on a liveness guess.
        let managed2 = ManagedPostgres::start(config.clone())
            .await
            .expect("start after stale pid must succeed");

        // Server is up and serving queries.
        let pool2 = build_pool(&connection_url).expect("pool2");
        let client2 = pool2.get().await.expect("client2");
        let row = client2
            .query_one("SELECT 1::int4", &[])
            .await
            .expect("query after stale-pid restart");
        let val: i32 = row.get(0);
        assert_eq!(val, 1);

        // postmaster.pid must have been removed (and a fresh one written by pg).
        // The stale one's content (dead_pid) is gone.
        let pid_content = tokio::fs::read_to_string(&pid_file)
            .await
            .expect("postmaster.pid must exist after fresh start");
        let live_pid: u32 = pid_content
            .lines()
            .next()
            .and_then(|s| s.trim().parse().ok())
            .expect("postmaster.pid must contain a valid PID");
        assert_ne!(
            live_pid, dead_pid,
            "postmaster.pid must contain the live server PID, not the stale one"
        );

        drop(client2);
        drop(pool2);
        managed2.shutdown().await.expect("second shutdown");
    }

    // ─── T5: orphaned-server reuse (owns_server=false) ────────────────────

    /// Start a server, then call `ManagedPostgres::start` again on the same
    /// data directory and port.  The second call must detect the live postmaster
    /// and return `owns_server=false`.  Calling `shutdown()` on the second handle
    /// must be a no-op — the first server keeps running.
    ///
    /// This models the §6.4 step-4 rule: `brassclaw config get <key>` against a
    /// running `brassclaw serve` detects the live postmaster and leaves PG running
    /// after the CLI exits.
    #[tokio::test]
    async fn second_start_on_live_server_does_not_stop_it() {
        let tmp = TempDir::new().expect("tempdir");
        let config = isolated_config(&tmp).await;
        let connection_url = config.connection_url();

        let server_a = ManagedPostgres::start(config.clone())
            .await
            .expect("first start (serve)");
        let pool_a = build_pool(&connection_url).expect("pool_a");
        run_migrations(&pool_a).await.expect("migrations");

        // Second start on same port: should detect live postmaster and not own server.
        let server_b = ManagedPostgres::start(config.clone())
            .await
            .expect("second start (config get)");

        // server_b.shutdown() must be a no-op (owns_server = false).
        server_b
            .shutdown()
            .await
            .expect("shutdown on non-owner must not fail");

        // The original server is still live.
        let client = pool_a.get().await.expect("pool_a client");
        let row = client
            .query_one("SELECT 1::int4", &[])
            .await
            .expect("server must still be running after non-owner shutdown");
        let val: i32 = row.get(0);
        assert_eq!(
            val, 1,
            "server must still serve queries after non-owner shutdown"
        );
        drop(client);
        drop(pool_a);

        // Now shut down via the original owner.
        server_a.shutdown().await.expect("owner shutdown");
    }

    /// Two real PostgreSQL endpoints distinguish native identity checks from
    /// SQL endpoint binding. Hostile private lock-file metadata is restored
    /// before assertions; no fake server, process signal or version spoofing.
    #[tokio::test]
    async fn live_reuse_rejects_other_binary_port_data_and_sql_endpoint() {
        let first = TempDir::new().unwrap();
        let second = TempDir::new().unwrap();
        let config_a = isolated_config(&first).await;
        let config_b = isolated_config(&second).await;
        let server_a = ManagedPostgres::start(config_a.clone()).await.unwrap();
        let server_b = ManagedPostgres::start(config_b.clone()).await.unwrap();

        let mut other_binary = config_a.clone();
        other_binary.bin_cache_dir = first.path().join("another-exact-installation");
        let error = ManagedPostgres::start(other_binary)
            .await
            .err()
            .expect("another executable root is not the running original");
        assert!(error.to_string().contains("running executable"), "{error}");

        let mut wrong_port = config_a.clone();
        wrong_port.port = config_b.port;
        let error = ManagedPostgres::start(wrong_port.clone())
            .await
            .err()
            .expect("live data cannot be started a second time on another port");
        assert!(error.to_string().contains("another port"), "{error}");

        let pid_path = config_a.data_dir.join("postmaster.pid");
        let original = tokio::fs::read_to_string(&pid_path).await.unwrap();
        let mut fields: Vec<_> = original.lines().map(str::to_owned).collect();
        fields[3] = config_b.port.to_string();
        let changed = format!("{}\n", fields.join("\n"));
        tokio::fs::write(&pid_path, changed).await.unwrap();
        let refused = ManagedPostgres::start(wrong_port).await;
        tokio::fs::write(&pid_path, &original)
            .await
            .expect("restore real owner before assertions or shutdown");
        let error = refused
            .err()
            .expect("real SQL endpoint B cannot be accepted for native instance A");
        assert!(
            error
                .to_string()
                .contains("SQL endpoint belongs to another"),
            "{error}"
        );

        let foreign = TempDir::new().unwrap();
        let mut occupied = isolated_config(&foreign).await;
        occupied.port = config_a.port;
        let error = ManagedPostgres::start(occupied)
            .await
            .err()
            .expect("foreign occupied port");
        assert!(matches!(
            error,
            brassclaw_embedded_postgres::EmbeddedPostgresError::PortInUse { .. }
        ));

        // Rejected aliases never acquire shutdown ownership or damage data.
        for (config, owner) in [(&config_a, &server_a), (&config_b, &server_b)] {
            let reused = ManagedPostgres::start(config.clone()).await.unwrap();
            reused.shutdown().await.unwrap();
            let (client, connection) =
                tokio_postgres::connect(&owner.connection_url(), tokio_postgres::NoTls)
                    .await
                    .unwrap();
            let driver = tokio::spawn(connection);
            assert_eq!(
                client
                    .query_one("SELECT 1::int4", &[])
                    .await
                    .unwrap()
                    .get::<_, i32>(0),
                1
            );
            drop(client);
            driver.await.unwrap().unwrap();
        }
        server_b.shutdown().await.unwrap();
        server_a.shutdown().await.unwrap();
    }

    // ─── T6: hardened-unit — jit=off written to postgresql.conf ──────────

    /// Phase 10 checklist hard gate: embedded PG starts with `jit=off` set in
    /// `postgresql.conf`.  This validates that the MDWE / JIT invariant
    /// documented in the AGENTS.md is present on disk, which is the prerequisite
    /// for the systemd `MemoryDenyWriteExecute=yes` hardening to work.
    ///
    /// We also verify that PG actually honors the setting at runtime by querying
    /// `SHOW jit`, which returns `'off'` when JIT is disabled.
    ///
    /// Full `MemoryDenyWriteExecute=yes` enforcement cannot be tested from a
    /// normal process — it requires a Linux kernel + systemd.  The structural
    /// verification here (jit=off on disk + reflected in SHOW jit) is the
    /// testable part of the invariant.
    #[tokio::test]
    async fn hardened_unit_jit_off_in_postgresql_conf_and_show_jit() {
        let tmp = TempDir::new().expect("tempdir");
        let config = isolated_config(&tmp).await;
        let connection_url = config.connection_url();

        let managed = ManagedPostgres::start(config.clone())
            .await
            .expect("embedded PG must start");

        // Structural check: postgresql.conf on disk contains `jit = off`.
        let conf_path = config.data_dir.join("postgresql.conf");
        let conf_content = tokio::fs::read_to_string(&conf_path)
            .await
            .expect("postgresql.conf must be readable");
        assert!(
            conf_content.contains("jit = off") || conf_content.contains("jit=off"),
            "postgresql.conf must contain 'jit = off' (MDWE invariant); \
             found conf snippet: {:?}",
            conf_content
                .lines()
                .filter(|l| l.contains("jit"))
                .collect::<Vec<_>>()
        );

        // Runtime check: SHOW jit returns 'off'.
        let pool = build_pool(&connection_url).expect("pool");
        let client = pool.get().await.expect("client");
        let row = client
            .query_one("SHOW jit", &[])
            .await
            .expect("SHOW jit must succeed");
        let jit_value: String = row.get(0);
        assert_eq!(
            jit_value.as_str(),
            "off",
            "SHOW jit must return 'off' — PG JIT must be disabled \
             to avoid MDWE JIT crash under MemoryDenyWriteExecute=yes; \
             got '{jit_value}'"
        );

        drop(client);
        drop(pool);
        managed.shutdown().await.expect("shutdown");
    }
}
