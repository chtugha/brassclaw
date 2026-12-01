use std::path::Path;

use tokio::process::Command;
use tracing::debug;

use crate::error::EmbeddedPostgresError;

pub(crate) fn executable(directory: &Path, name: &str) -> std::path::PathBuf {
    directory.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
}

/// Wrapper around `pg_ctl` for starting, stopping, and querying a PostgreSQL
/// cluster managed by brassclaw.
pub struct PgCtl {
    pg_ctl_bin: std::path::PathBuf,
    data_dir: std::path::PathBuf,
    port: u16,
}

impl PgCtl {
    /// Create a `PgCtl` wrapper for the given data directory and binary.
    pub fn new(pg_bin_dir: &Path, data_dir: &Path, port: u16) -> Self {
        Self {
            pg_ctl_bin: executable(pg_bin_dir, "pg_ctl"),
            data_dir: data_dir.to_path_buf(),
            port,
        }
    }

    /// Start the Postgres server in background mode.
    pub async fn start(&self) -> Result<(), EmbeddedPostgresError> {
        let log_path = self.data_dir.join("log").join("postgres-start.log");
        if let Some(parent) = log_path.parent() {
            let _ = tokio::fs::create_dir_all(parent).await;
        }

        let output = Command::new(&self.pg_ctl_bin)
            .args([
                "start",
                "-D",
                &self.data_dir.display().to_string(),
                "-l",
                &log_path.display().to_string(),
                "-o",
                &format!("-p {}", self.port),
                "-w",
            ])
            .output()
            .await
            .map_err(|e| EmbeddedPostgresError::Spawn(e.to_string()))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(EmbeddedPostgresError::PgCtl(format!(
                "start failed: {stderr}"
            )));
        }
        debug!(port = self.port, "embedded Postgres started");
        Ok(())
    }

    /// Stop the Postgres server using `pg_ctl stop -m fast`.
    /// Fast mode aborts active transactions and waits for server processes to
    /// exit. Application work must be drained before calling this method.
    pub async fn stop(&self) -> Result<(), EmbeddedPostgresError> {
        let output = Command::new(&self.pg_ctl_bin)
            .args([
                "stop",
                "-D",
                &self.data_dir.display().to_string(),
                "-m",
                "fast",
                "-w",
            ])
            .output()
            .await
            .map_err(|e| EmbeddedPostgresError::Spawn(e.to_string()))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(EmbeddedPostgresError::PgCtl(format!(
                "stop failed: {stderr}"
            )));
        }
        debug!("embedded Postgres stopped");
        Ok(())
    }

    /// Synchronous orderly fallback for `Drop`, using the same fast shutdown
    /// mode as `stop`. PostgreSQL acknowledges process exit before success;
    /// failure stays visible and never escalates to immediate stop or a kill.
    pub fn stop_orderly_blocking(&self) {
        let result = std::process::Command::new(&self.pg_ctl_bin)
            .args([
                "stop",
                "-D",
                &self.data_dir.display().to_string(),
                "-m",
                "fast",
                "-w",
            ])
            .output();
        // This fallback can run while the CLI is unwinding a startup error.
        // PostgreSQL lifecycle diagnostics belong on stderr, never in the
        // CLI's reply-only stdout. Preserve both streams, including warnings.
        if let Ok(output) = &result {
            eprint!("{}", String::from_utf8_lossy(&output.stdout));
            eprint!("{}", String::from_utf8_lossy(&output.stderr));
        }
        match result {
            Ok(output) if output.status.success() => {
                debug!("embedded Postgres orderly fallback stop succeeded")
            }
            Ok(output) => eprintln!(
                "embedded Postgres orderly fallback stop exited with {}",
                output.status
            ),
            Err(e) => eprintln!("embedded Postgres orderly fallback stop failed: {e}"),
        }
    }
}
