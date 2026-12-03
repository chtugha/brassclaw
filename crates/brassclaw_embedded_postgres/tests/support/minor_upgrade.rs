//! Real historical cluster -> current bundled minor, on the qualified GNU target.
use std::path::{Path, PathBuf};
use std::process::Command;

use brassclaw_embedded_postgres::{EmbeddedPostgresConfig, EmbeddedPostgresError, ManagedPostgres};
use sha2::{Digest, Sha256};

use super::postgres_directory::PostgresDirectory;

#[path = "upgrade_archive.rs"]
mod upgrade_archive;

/// Own only this test's known historical server; never signal a production
/// service or use a forced watchdog. The directory guard preserves failed data.
struct HistoricalServer {
    root: PathBuf,
    data: PathBuf,
    libraries: PathBuf,
    started: bool,
}

impl HistoricalServer {
    fn command(&self, name: &str, args: &[&std::ffi::OsStr]) -> std::process::Output {
        // The old package lacks libxml2.so.2. Borrow the verified successor's
        // actual ABI-2 library closure only for historical fixture subprocesses.
        // No renamed SONAME, global compatibility install or process-wide env.
        let output = Command::new(self.root.join("bin").join(name))
            .env("LD_LIBRARY_PATH", &self.libraries)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{name}: {}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        output
    }

    fn stop(&mut self) {
        if self.started {
            self.command(
                "pg_ctl",
                &[
                    "-D".as_ref(),
                    self.data.as_os_str(),
                    "-m".as_ref(),
                    "fast".as_ref(),
                    "-w".as_ref(),
                    "stop".as_ref(),
                ],
            );
            assert!(
                !self.data.join("postmaster.pid").exists(),
                "historical shutdown must be acknowledged"
            );
            self.started = false;
        }
    }
}

impl Drop for HistoricalServer {
    fn drop(&mut self) {
        if !self.started {
            return;
        }
        let result = Command::new(self.root.join("bin/pg_ctl"))
            .env("LD_LIBRARY_PATH", &self.libraries)
            .arg("-D")
            .arg(&self.data)
            .args(["-m", "fast", "-w", "stop"])
            .output();
        match result {
            Ok(output) if output.status.success() && !self.data.join("postmaster.pid").exists() => {
            }
            other => eprintln!(
                "Historical PostgreSQL orderly cleanup unconfirmed; preserve {}: {other:?}",
                self.data.display()
            ),
        }
    }
}

async fn connect(
    config: &EmbeddedPostgresConfig,
    database: &str,
) -> (
    tokio_postgres::Client,
    tokio::task::JoinHandle<Result<(), tokio_postgres::Error>>,
) {
    let mut connection = tokio_postgres::Config::new();
    connection
        .host("127.0.0.1")
        .port(config.port)
        .user(&config.superuser)
        .dbname(database);
    let (client, driver) = connection.connect(tokio_postgres::NoTls).await.unwrap();
    (client, tokio::spawn(driver))
}

fn digest(path: &Path) -> Vec<u8> {
    Sha256::digest(std::fs::read(path).unwrap()).to_vec()
}

#[tokio::test]
async fn genuine_old_cluster_keeps_rows_auth_configuration_and_extensions() {
    let directory = PostgresDirectory::new().unwrap();
    let root = directory.path();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let config = EmbeddedPostgresConfig {
        port,
        data_dir: root.join("data"),
        bin_cache_dir: root.join("current-installation"),
        database: "brassclaw".to_owned(),
        superuser: "brassclaw".to_owned(),
    };
    brassclaw_embedded_postgres::extract::ensure_pg_extracted(&config.bin_cache_dir)
        .await
        .unwrap();
    let bytes = include_bytes!(env!("BRASSCLAW_PG_UPGRADE_ARCHIVE"));
    assert_eq!(hex::encode(Sha256::digest(bytes)), upgrade_archive::SHA256);
    // Both consumers use the same historical version/target/digest owner.
    assert_eq!(upgrade_archive::TARGET, target_triple::TARGET);
    let old_name = format!(
        "postgresql-{}-{}",
        upgrade_archive::VERSION,
        upgrade_archive::TARGET
    );
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(bytes.as_slice()));
    archive.set_preserve_permissions(false);
    archive.unpack(root).unwrap();
    let mut old = HistoricalServer {
        root: root.join(old_name),
        data: config.data_dir.clone(),
        libraries: config.bin_cache_dir.join("lib"),
        started: false,
    };
    let output = old.command("postgres", &["--version".as_ref()]);
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "postgres (PostgreSQL) 16.4"
    );
    old.command(
        "initdb",
        &[
            "-D".as_ref(),
            config.data_dir.as_os_str(),
            "-U".as_ref(),
            "brassclaw".as_ref(),
            "--auth=trust".as_ref(),
            "--encoding=UTF8".as_ref(),
            "--no-locale".as_ref(),
        ],
    );

    // Use the real current pgvector major-16 extension, with its exact library,
    // control and SQL, on the actual 16.4 server before preserving its DB state.
    // This does not claim that the historical PG archive bundled this extension.
    for relative in [
        "lib/vector.so",
        "share/extension/vector.control",
        "share/extension/vector--0.8.0.sql",
    ] {
        std::fs::copy(config.bin_cache_dir.join(relative), old.root.join(relative)).unwrap();
    }
    let conf = config.data_dir.join("postgresql.conf");
    use std::io::Write;
    writeln!(std::fs::OpenOptions::new().append(true).open(&conf).unwrap(),
        "\n# operator-owned configuration retained across minor upgrade\nlisten_addresses = '127.0.0.1'\nport = {port}\nunix_socket_directories = ''\njit = off\nlog_min_duration_statement = 1731").unwrap();
    let hba = config.data_dir.join("pg_hba.conf");
    writeln!(
        std::fs::OpenOptions::new().append(true).open(&hba).unwrap(),
        "# operator-owned authentication rules"
    )
    .unwrap();
    let before_conf = digest(&conf);
    let before_hba = digest(&hba);
    old.command(
        "pg_ctl",
        &[
            "-D".as_ref(),
            config.data_dir.as_os_str(),
            "-l".as_ref(),
            root.join("historical.log").as_os_str(),
            "-w".as_ref(),
            "start".as_ref(),
        ],
    );
    old.started = true;
    let (client, driver) = connect(&config, "postgres").await;
    client
        .batch_execute("CREATE DATABASE brassclaw")
        .await
        .unwrap();
    drop(client);
    driver.await.unwrap().unwrap();
    let (client, driver) = connect(&config, "brassclaw").await;
    client.batch_execute("CREATE EXTENSION vector; CREATE EXTENSION pgcrypto; CREATE TABLE preserved_upgrade(id integer PRIMARY KEY, value text NOT NULL, embedding vector(3)); INSERT INTO preserved_upgrade VALUES(1, 'original', '[1,2,3]'); ALTER ROLE brassclaw PASSWORD 'private-upgrade-fixture';").await.unwrap();
    let version: i32 = client
        .query_one("SELECT current_setting('server_version_num')::int4", &[])
        .await
        .unwrap()
        .get(0);
    assert_eq!(
        version, 160004,
        "the data must genuinely be created by 16.4"
    );
    let password: String = client
        .query_one(
            "SELECT rolpassword FROM pg_authid WHERE rolname = current_user",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    let vector_version: String = client
        .query_one(
            "SELECT extversion FROM pg_extension WHERE extname='vector'",
            &[],
        )
        .await
        .unwrap()
        .get(0);
    drop(client);
    driver.await.unwrap().unwrap();

    let refused = ManagedPostgres::start(config.clone())
        .await
        .err()
        .expect("running original must be drained by its own owner");
    assert!(matches!(
        refused,
        EmbeddedPostgresError::ExistingServer { .. }
    ));
    assert!(config.data_dir.join("postmaster.pid").exists());
    old.stop();
    let upgraded = ManagedPostgres::start(config.clone()).await.unwrap();
    let (client, driver) = connect(&config, "brassclaw").await;
    let row = client.query_one("SELECT current_setting('server_version_num')::int4, value, embedding <-> '[1,2,3]'::vector FROM preserved_upgrade WHERE id=1", &[]).await.unwrap();
    assert_eq!(row.get::<_, i32>(0), 160016);
    assert_eq!(row.get::<_, String>(1), "original");
    assert_eq!(row.get::<_, f64>(2), 0.0);
    assert_eq!(
        client
            .query_one(
                "SELECT rolpassword FROM pg_authid WHERE rolname=current_user",
                &[]
            )
            .await
            .unwrap()
            .get::<_, String>(0),
        password
    );
    assert_eq!(
        client
            .query_one(
                "SELECT extversion FROM pg_extension WHERE extname='vector'",
                &[]
            )
            .await
            .unwrap()
            .get::<_, String>(0),
        vector_version
    );
    assert_eq!(
        client
            .query_one("SELECT encode(digest('retained', 'sha256'), 'hex')", &[])
            .await
            .unwrap()
            .get::<_, String>(0),
        hex::encode(Sha256::digest(b"retained"))
    );
    assert_eq!(digest(&conf), before_conf);
    assert_eq!(digest(&hba), before_hba);
    drop(client);
    driver.await.unwrap().unwrap();
    upgraded.shutdown().await.unwrap();
    let restarted = ManagedPostgres::start(config).await.unwrap();
    restarted.shutdown().await.unwrap();
    assert!(!old.data.join("postmaster.pid").exists());
}
