use std::path::Path;

use tokio::process::Command;
use tracing::debug;

use crate::config::{DEFAULT_EMBEDDED_PG_LISTEN_ADDRESSES, EmbeddedPostgresConfig};
use crate::error::EmbeddedPostgresError;

/// Log queries that take longer than this many milliseconds (1 second).
/// Matches the `log_min_duration_statement` value in the conf tuning template.
pub(crate) const LOG_MIN_DURATION_STATEMENT_MS: u32 = 1000;

/// The tuned `postgresql.conf` appended after `initdb` generates the default.
///
/// `jit = off` is required when `MemoryDenyWriteExecute=yes` is set in the
/// systemd unit. The two settings must be changed in tandem.
///
/// `log_min_duration_statement` is set to `LOG_MIN_DURATION_STATEMENT_MS` (1 s).
///
/// `{listen_addresses}` is substituted at runtime from
/// `BRASSCLAW_EMBEDDED_PG_LISTEN_ADDRESSES` (default `127.0.0.1`). Set to
/// `0.0.0.0` to allow network-wide connections (requires appropriate
/// `pg_hba.conf` rules and network firewall policy).
const POSTGRESQL_CONF_TUNING_TEMPLATE: &str = r#"# Force TCP listener on the correct port.
# 'localhost' resolves to a Unix socket on Linux; unavailable under PrivateTmp=true.
# Port must match BRASSCLAW_EMBEDDED_PG_PORT (default 5434).
# listen_addresses is controlled by BRASSCLAW_EMBEDDED_PG_LISTEN_ADDRESSES.
listen_addresses = '{listen_addresses}'
port = {port}
max_connections = 20
shared_buffers = 32MB
work_mem = 4MB
max_wal_size = 1GB
autovacuum = on
# JIT disabled: pays off for OLAP scans, not the small OLTP queries here.
# Also required for MemoryDenyWriteExecute=yes in the systemd unit — PG JIT
# compiles into executable memory at runtime, which MDWE forbids.
# Do not enable JIT without also removing MemoryDenyWriteExecute=yes.
jit = off
log_destination = 'stderr'
logging_collector = on
log_directory = 'log'
log_filename = 'postgresql-%Y-%m-%d.log'
log_rotation_age = 1d
log_rotation_size = 50MB
log_truncate_on_rotation = on
# LOG_MIN_DURATION_STATEMENT_MS: log queries taking longer than 1000 ms (1 second).
log_min_duration_statement = {log_min_duration_statement}
"#;

/// Render the `postgresql.conf` tuning block for the given port and
/// listen-addresses string.
fn postgresql_conf_tuning(port: u16, listen_addresses: &str) -> String {
    POSTGRESQL_CONF_TUNING_TEMPLATE
        .replace(
            "{listen_addresses}",
            &listen_addresses.replace('\\', "\\\\").replace('\'', "''"),
        )
        .replace(
            "{log_min_duration_statement}",
            &LOG_MIN_DURATION_STATEMENT_MS.to_string(),
        )
        .replace("{port}", &port.to_string())
}

/// Run `initdb` and set up `postgresql.conf` + `pg_hba.conf`.
/// Reuse existing data only after verifying its major-version marker. Unknown
/// or incomplete nonempty directories are preserved and refused.
pub async fn run_initdb(
    config: &EmbeddedPostgresConfig,
    pg_bin_dir: &Path,
) -> Result<(), EmbeddedPostgresError> {
    let data_dir = &config.data_dir;
    // A restart must not bypass the required native extension merely because
    // the cluster already exists. Verify before creating or modifying data.
    install_pgvector(config, pg_bin_dir).await?;

    if existing_cluster(config).await? {
        debug!(data_dir = %data_dir.display(), "initdb skipped: existing compatible major-version cluster");
        return Ok(());
    }

    tokio::fs::create_dir_all(data_dir)
        .await
        .map_err(|e| EmbeddedPostgresError::Io {
            path: data_dir.display().to_string(),
            reason: e.to_string(),
        })?;

    let initdb = crate::pgctl::executable(pg_bin_dir, "initdb");
    let output = Command::new(&initdb)
        .args([
            "-D",
            &data_dir.display().to_string(),
            "-U",
            &config.superuser,
            "--auth=trust",
            "--encoding=UTF8",
        ])
        .output()
        .await
        .map_err(|e| EmbeddedPostgresError::Spawn(e.to_string()))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(EmbeddedPostgresError::InitDb(stderr.into_owned()));
    }

    // Append tuning to postgresql.conf (the file was created by initdb above).
    let conf_path = data_dir.join("postgresql.conf");
    let existing_conf =
        tokio::fs::read_to_string(&conf_path)
            .await
            .map_err(|e| EmbeddedPostgresError::Io {
                path: conf_path.display().to_string(),
                reason: e.to_string(),
            })?;
    // Only append if the tuning block is not already present (idempotency guard).
    if !existing_conf.contains("brassclaw tuning") {
        let listen_addresses = std::env::var("BRASSCLAW_EMBEDDED_PG_LISTEN_ADDRESSES")
            .unwrap_or_else(|_| DEFAULT_EMBEDDED_PG_LISTEN_ADDRESSES.to_string());
        let tuning = postgresql_conf_tuning(config.port, &listen_addresses);
        let appended = format!(
            "{existing_conf}\n# brassclaw tuning — conservative settings for a single-user agent workload\n{tuning}"
        );
        tokio::fs::write(&conf_path, appended)
            .await
            .map_err(|e| EmbeddedPostgresError::Io {
                path: conf_path.display().to_string(),
                reason: e.to_string(),
            })?;
    }

    // Keep initdb's local/socket and loopback authentication rules. Listening
    // on another interface must not create a password-free network grant.
    // Operators needing remote database access configure authenticated rules
    // explicitly or select an external server through BRASSCLAW_PG_URL.

    debug!(
        data_dir = %data_dir.display(),
        "initdb completed"
    );
    Ok(())
}

/// Preserve foreign, incomplete and different-major data. A nonempty directory
/// is not by itself proof of a cluster, and a minor upgrade is never initdb.
pub(crate) async fn existing_cluster(
    config: &EmbeddedPostgresConfig,
) -> Result<bool, EmbeddedPostgresError> {
    let refuse = |reason: String| EmbeddedPostgresError::DataDirectory {
        path: config.data_dir.display().to_string(),
        reason,
    };
    let mut entries = match tokio::fs::read_dir(&config.data_dir).await {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(refuse(error.to_string())),
    };
    if entries
        .next_entry()
        .await
        .map_err(|error| refuse(error.to_string()))?
        .is_none()
    {
        return Ok(false);
    }
    let version = tokio::fs::read_to_string(config.data_dir.join("PG_VERSION"))
        .await
        .map_err(|error| refuse(format!("cannot read PG_VERSION: {error}")))?;
    let major = crate::checksums::PG_VERSION
        .split_once('.')
        .map(|(major, _)| major)
        .filter(|major| !major.is_empty() && major.bytes().all(|byte| byte.is_ascii_digit()))
        .ok_or_else(|| refuse("bundled PostgreSQL version has no valid major".to_owned()))?;
    if version.trim() != major {
        return Err(refuse(format!(
            "data major {:?} differs from bundled major {major}",
            version.trim()
        )));
    }
    Ok(true)
}

/// Verify the mandatory extension in the exact bundled installation. Runtime
/// startup does not fetch executable code or copy an unrelated system extension.
/// Actual extension loading is checked by the real PostgreSQL integration test.
pub async fn install_pgvector(
    _config: &EmbeddedPostgresConfig,
    pg_bin_dir: &Path,
) -> Result<(), EmbeddedPostgresError> {
    let root = pg_bin_dir.parent().unwrap_or(pg_bin_dir);
    let library = if cfg!(target_os = "windows") {
        "vector.dll"
    } else if cfg!(target_os = "macos") {
        "vector.dylib"
    } else {
        "vector.so"
    };
    for relative in [
        format!("lib/{library}"),
        "share/extension/vector.control".to_owned(),
        format!(
            "share/extension/vector--{}.sql",
            crate::archive_identity::PGVECTOR_VERSION
        ),
    ] {
        let path = root.join(relative);
        let metadata = tokio::fs::symlink_metadata(&path).await.map_err(|error| {
            EmbeddedPostgresError::PgvectorMissing {
                path: path.display().to_string(),
                reason: error.to_string(),
            }
        })?;
        if !metadata.file_type().is_file() || metadata.len() == 0 {
            return Err(EmbeddedPostgresError::PgvectorMissing {
                path: path.display().to_string(),
                reason: "required bundled file is not a nonempty regular file".to_owned(),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn foreign_incomplete_and_other_major_data_remain_unchanged() {
        let directory = tempfile::tempdir().unwrap();
        let config = EmbeddedPostgresConfig::from_reborn_home(directory.path());
        assert!(!existing_cluster(&config).await.unwrap());
        tokio::fs::create_dir_all(&config.data_dir).await.unwrap();
        assert!(!existing_cluster(&config).await.unwrap());
        let original = config.data_dir.join("operator-original");
        tokio::fs::write(&original, b"preserve").await.unwrap();
        assert!(existing_cluster(&config).await.is_err());
        let marker = config.data_dir.join("PG_VERSION");
        for value in ["15\n", "", "16.4\n", "invalid\n"] {
            tokio::fs::write(&marker, value).await.unwrap();
            assert!(existing_cluster(&config).await.is_err());
            assert_eq!(tokio::fs::read_to_string(&marker).await.unwrap(), value);
            assert_eq!(tokio::fs::read(&original).await.unwrap(), b"preserve");
        }
        tokio::fs::write(&marker, "16\n").await.unwrap();
        assert!(existing_cluster(&config).await.unwrap());
    }

    #[tokio::test]
    async fn missing_bundled_extension_is_rejected_without_runtime_substitution() {
        let directory = tempfile::tempdir().expect("private extraction directory");
        let root = directory.path().join("installation");
        crate::extract::ensure_pg_extracted(&root)
            .await
            .expect("actual pinned installation");
        let config = EmbeddedPostgresConfig::from_reborn_home(directory.path());
        let bin = root.join("bin");
        install_pgvector(&config, &bin)
            .await
            .expect("actual complete bundled extension");
        let control = root.join("share/extension/vector.control");
        let permissions = tokio::fs::metadata(&control)
            .await
            .expect("actual control metadata")
            .permissions();
        let original = tokio::fs::read(&control)
            .await
            .expect("actual bundled control bytes");
        tokio::fs::remove_file(&control)
            .await
            .expect("remove only this private copy");
        let missing = install_pgvector(&config, &bin)
            .await
            .expect_err("must not substitute executable code");
        assert!(matches!(
            missing,
            EmbeddedPostgresError::PgvectorMissing { .. }
        ));
        assert!(
            !control.exists(),
            "no fallback may manufacture a replacement"
        );
        tokio::fs::write(&control, [])
            .await
            .expect("empty private copy");
        assert!(install_pgvector(&config, &bin).await.is_err());
        tokio::fs::write(&control, original)
            .await
            .expect("restore original bundled bytes");
        tokio::fs::set_permissions(&control, permissions)
            .await
            .expect("restore original bundled mode");
        install_pgvector(&config, &bin)
            .await
            .expect("original file restored");
        crate::extract::ensure_pg_extracted(&root)
            .await
            .expect("complete original installation restored");
    }
}
