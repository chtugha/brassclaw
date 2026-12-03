use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::debug;

#[path = "../archive_identity.rs"]
mod archive_identity;
pub mod checksums;
pub mod config;
pub mod download;
pub mod error;
pub mod extract;
pub mod health;
pub mod initdb;
pub mod pgctl;

#[cfg(all(test, feature = "integration"))]
#[path = "../tests/support/postgres_directory.rs"]
mod postgres_directory;

pub use config::{DEFAULT_EMBEDDED_PG_LISTEN_ADDRESSES, EmbeddedPostgresConfig};
pub use error::EmbeddedPostgresError;

/// A managed embedded PostgreSQL instance.
///
/// Lifecycle:
/// 1. Call `ManagedPostgres::start(config)` — this extracts the binary verified
///    and bundled at build time, runs `initdb` (if needed), detects orphaned
///    servers, and either reuses or starts the server.
/// 2. Use `connection_url()` to build a connection pool.
/// 3. Before process exit, call `shutdown().await` to stop the server cleanly
///    *after* closing the connection pool. `Drop` provides a best-effort
///    fallback only.
pub struct ManagedPostgres {
    config: EmbeddedPostgresConfig,
    pg_bin_dir: std::path::PathBuf,
    /// True if this instance owns the running server (started it).
    /// False if a pre-existing server was detected and reused.
    owns_server: bool,
    /// Exact native instance retained at admission, rechecked before stopping.
    instance: health::Postmaster,
    /// Held through initialization, including cancellation cleanup. Keeping it
    /// in this owner lets Drop reuse it rather than deadlocking on its own lock.
    startup_lock: Option<std::fs::File>,
    /// Mutex guarding the shutdown path so concurrent callers do not
    /// double-stop the server.
    shutdown_lock: Arc<Mutex<bool>>,
}

impl ManagedPostgres {
    /// Start (or reuse) the embedded PostgreSQL server.
    ///
    /// # Steps
    ///
    /// 1. Extract the verified, bundled PostgreSQL binary if not cached.
    /// 2. Serialize lifecycle changes for the selected data directory.
    /// 3. Authenticate a live native/SQL instance before reuse; refuse foreign
    ///    executables, data, ports and versions without signalling them.
    /// 4. Run `initdb` only for empty data, retaining compatible major-16 data.
    /// 5. Start the server and wait for it to accept connections.
    pub async fn start(config: EmbeddedPostgresConfig) -> Result<Self, EmbeddedPostgresError> {
        // Resolve the bundled installation. No runtime downloader is invoked,
        // so POSTGRESQL_VERSION/GITHUB_TOKEN cannot substitute its version.
        // Never mutate process-wide environment inside this async API.
        let pg_install_dir = resolve_pg_install_dir(&config).await?;
        let pg_bin_dir = pg_install_dir.join("bin");
        let lifecycle = acquire_lifecycle(&config.data_dir).await?;
        initdb::existing_cluster(&config).await?;
        if let Some(instance) = health::reusable(&config, &pg_bin_dir).await? {
            debug!(
                port = config.port,
                "verified existing embedded PostgreSQL instance; reusing without ownership"
            );
            return Ok(Self {
                config,
                pg_bin_dir,
                owns_server: false,
                instance,
                startup_lock: None,
                shutdown_lock: Arc::new(Mutex::new(false)),
            });
        }

        // Step 4: run initdb if needed.
        initdb::run_initdb(&config, &pg_bin_dir).await?;

        // Step 5: start the server.
        let ctl = pgctl::PgCtl::new(&pg_bin_dir, &config.data_dir, config.port);
        ctl.start().await?;
        let instance = health::retain_postmaster(&config, &pg_bin_dir).await?;
        // Retain the acknowledged native instance before bootstrap. If native
        // identity cannot be established, retain its files and report explicit
        // recovery rather than signalling an unknown process.
        let mut managed = Self {
            config,
            pg_bin_dir,
            owns_server: true,
            instance,
            startup_lock: Some(lifecycle),
            shutdown_lock: Arc::new(Mutex::new(false)),
        };
        let initialization = async {
            health::wait_for_ready(managed.config.port).await?;
            // A failed earlier bootstrap can leave a valid PG_VERSION without
            // an application database. Verify the idempotent bootstrap on
            // every owned start so that retry can finish that initialization.
            create_app_db(&managed.config).await?;
            health::verify_sql(&managed.config, &managed.pg_bin_dir, &managed.instance).await?;
            Ok::<_, EmbeddedPostgresError>(())
        }
        .await;
        if let Err(source) = initialization {
            let shutdown = managed.shutdown().await;
            drop(managed.startup_lock.take());
            return match shutdown {
                Ok(()) => Err(source),
                Err(shutdown) => {
                    // An unacknowledged cleanup is a recovery error, not
                    // permission for Drop to silently attempt another stop.
                    std::mem::forget(managed);
                    Err(EmbeddedPostgresError::StartupCleanup {
                        source: Box::new(source),
                        shutdown: Box::new(shutdown),
                    })
                }
            };
        }
        drop(managed.startup_lock.take());
        Ok(managed)
    }

    /// The connection URL for the embedded Postgres server.
    pub fn connection_url(&self) -> String {
        self.config.connection_url()
    }

    /// Gracefully shut down the embedded Postgres server.
    ///
    /// Call after draining runtime work and closing the connection pool. Fast
    /// shutdown aborts remaining transactions, then waits for server processes
    /// to exit; it does not drain application work for the caller.
    ///
    /// If this instance did not start the server (it was reused), this is a
    /// no-op.
    pub async fn shutdown(&self) -> Result<(), EmbeddedPostgresError> {
        if !self.owns_server {
            return Ok(());
        }

        let mut guard = self.shutdown_lock.lock().await;
        if *guard {
            // Already shut down.
            return Ok(());
        }
        let _lifecycle = if self.startup_lock.is_some() {
            None
        } else {
            Some(acquire_lifecycle(&self.config.data_dir).await?)
        };
        self.instance
            .verify_native(&self.config.data_dir, &self.pg_bin_dir)?;
        let ctl = pgctl::PgCtl::new(&self.pg_bin_dir, &self.config.data_dir, self.config.port);
        ctl.stop().await?;
        // Failed or cancelled shutdown must remain retryable and must retain
        // the Drop fallback. Only a confirmed stop retires this owner.
        *guard = true;
        Ok(())
    }
}

impl Drop for ManagedPostgres {
    fn drop(&mut self) {
        // Best-effort orderly fallback. The composition root must still drain
        // work, close the pool and call `shutdown()` explicitly. Never escalate
        // a missing shutdown acknowledgement to immediate stop or a kill.
        if !self.owns_server {
            return;
        }

        let already_shutdown = self.shutdown_lock.try_lock().map(|g| *g).unwrap_or(true); // If the lock is held, shutdown is in progress.

        if already_shutdown {
            return;
        }

        let lifecycle = if self.startup_lock.is_some() {
            Ok(None)
        } else {
            lifecycle_lock(&self.config.data_dir).map(Some)
        };
        let verified = lifecycle
            .as_ref()
            .map_err(|error| error.to_string())
            .and_then(|_| {
                self.instance
                    .verify_native(&self.config.data_dir, &self.pg_bin_dir)
                    .map_err(|error| error.to_string())
            });
        if let Err(error) = verified {
            eprintln!(
                "embedded PostgreSQL Drop refused unverified stop; resources preserved: {error}"
            );
            return;
        }

        // Use eprintln! — warn! in Drop can fire mid-operation and corrupts the
        // terminal UI (AGENTS.md §67).  eprintln! is always visible regardless of
        // the tracing subscriber state.
        eprintln!(
            "brassclaw-embedded-postgres: ManagedPostgres dropped without calling \
             shutdown() — attempting orderly fast stop"
        );
        let ctl = pgctl::PgCtl::new(&self.pg_bin_dir, &self.config.data_dir, self.config.port);
        ctl.stop_orderly_blocking();
    }
}

/// Resolve the PostgreSQL installation directory, extracting the compile-time
/// embedded archive if the binaries are not yet cached.
///
/// This replaces the old `postgresql_embedded::setup()` download path.
/// Postgres binaries are now baked into the binary at compile time via
/// `build.rs` + `include_bytes!`, so no outbound HTTP is required at runtime.
async fn resolve_pg_install_dir(
    config: &EmbeddedPostgresConfig,
) -> Result<std::path::PathBuf, EmbeddedPostgresError> {
    // Validate the complete immutable installation, not just initdb presence.
    extract::ensure_pg_extracted(&config.bin_cache_dir).await?;
    Ok(config.bin_cache_dir.clone())
}

fn lifecycle_lock(data: &std::path::Path) -> Result<std::fs::File, EmbeddedPostgresError> {
    let acquire = || -> std::io::Result<std::fs::File> {
        let absolute = match std::fs::canonicalize(data) {
            Ok(path) => path,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                std::path::absolute(data)?
            }
            Err(error) => return Err(error),
        };
        let parent = absolute
            .parent()
            .ok_or_else(|| std::io::Error::other("Data directory needs a parent"))?;
        let name = absolute
            .file_name()
            .ok_or_else(|| std::io::Error::other("Data directory needs a name"))?;
        std::fs::create_dir_all(parent)?;
        let mut lock_name = std::ffi::OsString::from(".");
        lock_name.push(name);
        lock_name.push(".lifecycle.lock");
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(parent.join(lock_name))?;
        file.lock()?; // Permanent inode, never unlink while another caller may wait.
        Ok(file)
    };
    acquire().map_err(|error| EmbeddedPostgresError::Io {
        path: data.display().to_string(),
        reason: error.to_string(),
    })
}

async fn acquire_lifecycle(data: &std::path::Path) -> Result<std::fs::File, EmbeddedPostgresError> {
    let data = data.to_path_buf();
    tokio::task::spawn_blocking(move || lifecycle_lock(&data))
        .await
        .map_err(|error| {
            EmbeddedPostgresError::Spawn(format!("PostgreSQL lifecycle lock task: {error}"))
        })?
}

/// Verify or finish application role/database initialization on an owned start.
///
/// `initdb` creates only the superuser (named after `config.superuser`).
/// The application database and its owner role are named `config.database`.
/// The connection URL authenticates as `config.superuser`.
async fn create_app_db(config: &EmbeddedPostgresConfig) -> Result<(), EmbeddedPostgresError> {
    use tokio_postgres::NoTls;

    // Connect as the superuser to the default "postgres" maintenance database
    // (created by initdb). We cannot connect to config.database yet because
    // that is the database we are about to create.
    let mut connection_config = tokio_postgres::Config::new();
    connection_config
        .host("127.0.0.1")
        .port(config.port)
        .user(&config.superuser)
        .dbname("postgres");
    let (client, connection) = connection_config.connect(NoTls).await.map_err(|e| {
        EmbeddedPostgresError::InitDb(format!("could not connect for init SQL: {e}"))
    })?;

    let driver = tokio::spawn(connection);
    let initialization = async {
        // CREATE ROLE … LOGIN is idempotent-guarded; skip if it already exists.
        let role_exists: bool = client
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM pg_roles WHERE rolname = $1)",
                &[&config.database],
            )
            .await
            .map(|row| row.get(0))
            .map_err(|e| EmbeddedPostgresError::InitDb(format!("role lookup failed: {e}")))?;

        // Identifiers cannot be query parameters. Quote the configured name as a
        // single identifier; it must never become SQL syntax.
        let identifier = format!("\"{}\"", config.database.replace('"', "\"\""));

        if !role_exists {
            client
                .execute(&format!("CREATE ROLE {identifier} LOGIN"), &[])
                .await
                .map_err(|e| EmbeddedPostgresError::InitDb(format!("CREATE ROLE failed: {e}")))?;
            debug!(role = config.database, "created application role");
        }

        // CREATE DATABASE … is idempotent-guarded; skip if it already exists.
        let db_exists: bool = client
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM pg_database WHERE datname = $1)",
                &[&config.database],
            )
            .await
            .map(|row| row.get(0))
            .map_err(|e| EmbeddedPostgresError::InitDb(format!("database lookup failed: {e}")))?;

        if !db_exists {
            // CREATE DATABASE cannot run inside a transaction block; use execute directly.
            client
                .execute(
                    &format!("CREATE DATABASE {identifier} OWNER {identifier}"),
                    &[],
                )
                .await
                .map_err(|e| {
                    EmbeddedPostgresError::InitDb(format!("CREATE DATABASE failed: {e}"))
                })?;
            debug!(database = config.database, "created application database");
        }

        Ok(())
    }
    .await;
    drop(client);
    let connection_result = match driver.await {
        Ok(result) => result.map_err(|e| {
            EmbeddedPostgresError::InitDb(format!("bootstrap connection failed: {e}"))
        }),
        Err(error) => Err(EmbeddedPostgresError::InitDb(format!(
            "bootstrap connection driver failed: {error}"
        ))),
    };
    match (initialization, connection_result) {
        (result, Ok(())) => result,
        (Ok(()), Err(error)) => Err(error),
        (Err(source), Err(error)) => Err(EmbeddedPostgresError::InitDb(format!(
            "{source}; connection cleanup also failed: {error}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    // Serialise all tests that mutate `BRASSCLAW_EMBEDDED_PG_PORT` so they
    // cannot race with each other when run with the default parallel harness.
    // SAFETY: this is the only lock guarding this env var in this test binary.
    static ENV_PORT_LOCK: Mutex<()> = Mutex::new(());

    #[cfg(feature = "integration")]
    #[tokio::test]
    async fn concurrent_initial_starts_publish_one_ready_owned_instance() {
        let directory = crate::postgres_directory::PostgresDirectory::new().unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let config = EmbeddedPostgresConfig {
            port,
            data_dir: directory.path().join("data"),
            bin_cache_dir: directory.path().join("bin"),
            database: "brassclaw".to_owned(),
            superuser: "brassclaw".to_owned(),
        };
        let (first, second) = tokio::join!(
            ManagedPostgres::start(config.clone()),
            ManagedPostgres::start(config.clone())
        );
        let first = first.unwrap();
        let second = second.unwrap();
        assert_ne!(
            first.owns_server, second.owns_server,
            "exactly one start owns the server"
        );
        let (owner, attached) = if first.owns_server {
            (&first, &second)
        } else {
            (&second, &first)
        };
        assert_eq!(owner.instance, attached.instance);
        assert!(owner.startup_lock.is_none());
        attached.shutdown().await.unwrap();
        health::verify_sql(&config, &owner.pg_bin_dir, &owner.instance)
            .await
            .unwrap();

        // A changed retained identity must never cause even the original
        // owner to stop an unknown/replacement process. Restore before assert.
        let pid = config.data_dir.join("postmaster.pid");
        let original = tokio::fs::read_to_string(&pid).await.unwrap();
        let mut fields: Vec<_> = original.lines().map(str::to_owned).collect();
        fields[2] = (fields[2].parse::<i64>().unwrap() + 1).to_string();
        tokio::fs::write(&pid, format!("{}\n", fields.join("\n")))
            .await
            .unwrap();
        let refused = owner.shutdown().await;
        tokio::fs::write(&pid, original)
            .await
            .expect("restore private original before assertions");
        assert!(matches!(
            refused,
            Err(EmbeddedPostgresError::ExistingServer { .. })
        ));
        assert!(!*owner.shutdown_lock.lock().await);
        health::verify_sql(&config, &owner.pg_bin_dir, &owner.instance)
            .await
            .unwrap();
        owner.shutdown().await.unwrap();
    }

    #[cfg(feature = "integration")]
    #[tokio::test]
    async fn failed_shutdown_retains_owner_and_can_be_retried() {
        let directory = crate::postgres_directory::PostgresDirectory::new()
            .expect("isolated PostgreSQL directory");
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("test listener");
        let port = listener.local_addr().expect("test port").port();
        drop(listener);
        let config = EmbeddedPostgresConfig {
            port,
            data_dir: directory.path().join("data"),
            bin_cache_dir: directory.path().join("bin"),
            database: "shutdown_retry".to_owned(),
            superuser: "brassclaw".to_owned(),
        };
        let pid_path = config.data_dir.join("postmaster.pid");
        let postgres = ManagedPostgres::start(config).await.expect("test server");
        let control = crate::pgctl::executable(&postgres.pg_bin_dir, "pg_ctl");
        let unavailable = control.with_extension("temporarily-unavailable");
        std::fs::rename(&control, &unavailable).expect("make test control binary unavailable");
        let failed = postgres.shutdown().await;
        // Restore the control binary before assertions so panic cleanup can
        // still stop the server. Only this test's private binary is changed.
        std::fs::rename(&unavailable, &control).expect("restore test control binary");
        assert!(failed.is_err());
        assert!(!*postgres.shutdown_lock.lock().await);
        assert!(pid_path.exists(), "failed stop must not imply server exit");
        postgres.shutdown().await.expect("retry shutdown");
        assert!(*postgres.shutdown_lock.lock().await);
        assert!(!pid_path.exists(), "retry must actually stop the server");
        postgres
            .shutdown()
            .await
            .expect("confirmed shutdown is idempotent");
    }

    #[test]
    fn config_from_reborn_home() {
        let _guard = ENV_PORT_LOCK.lock().expect("env lock poisoned");
        // SAFETY: under ENV_PORT_LOCK; no other thread touches this var.
        unsafe { std::env::remove_var("BRASSCLAW_EMBEDDED_PG_PORT") };
        let home = std::path::Path::new("/tmp/test-reborn-home");
        let config = EmbeddedPostgresConfig::from_reborn_home(home);
        assert_eq!(config.port, 5434);
        assert_eq!(config.data_dir, home.join("postgres/data"));
        assert_eq!(
            config.bin_cache_dir,
            crate::extract::bundled_installation_dir(&home.join("postgres/installations"))
        );
        assert_eq!(config.database, "brassclaw");
        assert_eq!(
            config.connection_url(),
            "postgresql://brassclaw@127.0.0.1:5434/brassclaw"
        );
    }

    #[test]
    fn config_port_from_env() {
        let _guard = ENV_PORT_LOCK.lock().expect("env lock poisoned");
        // SAFETY: under ENV_PORT_LOCK; no other thread touches this var.
        unsafe { std::env::set_var("BRASSCLAW_EMBEDDED_PG_PORT", "5999") };
        let home = std::path::Path::new("/tmp/test-reborn-home");
        let config = EmbeddedPostgresConfig::from_reborn_home(home);
        assert_eq!(config.port, 5999);
        unsafe { std::env::remove_var("BRASSCLAW_EMBEDDED_PG_PORT") };
    }
}
