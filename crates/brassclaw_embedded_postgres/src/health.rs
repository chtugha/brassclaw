use std::path::{Path, PathBuf};

use tokio::net::TcpStream;
use tokio::time::{Duration, sleep};
use tracing::debug;

use crate::error::EmbeddedPostgresError;

mod process;

/// Maximum number of TCP connection attempts before giving up.
const MAX_ATTEMPTS: u32 = 60;
/// Delay between connection attempts.
const RETRY_DELAY: Duration = Duration::from_millis(500);

/// Attempt to establish a TCP connection to the Postgres port, retrying until
/// the server accepts connections or the attempt limit is reached.
pub async fn wait_for_ready(port: u16) -> Result<(), EmbeddedPostgresError> {
    let addr = format!("127.0.0.1:{port}");
    for attempt in 1..=MAX_ATTEMPTS {
        match TcpStream::connect(&addr).await {
            Ok(_) => {
                debug!(port, attempt, "embedded Postgres is ready");
                return Ok(());
            }
            Err(_) => {
                debug!(port, attempt, "waiting for embedded Postgres to start…");
                sleep(RETRY_DELAY).await;
            }
        }
    }
    Err(EmbeddedPostgresError::HealthCheckTimeout {
        port,
        attempts: MAX_ATTEMPTS,
    })
}

/// Check whether the given TCP port is already in use (server already listening).
/// Used to detect a running server before starting a new one.
pub async fn is_port_in_use(port: u16) -> bool {
    let addr = format!("127.0.0.1:{port}");
    TcpStream::connect(&addr).await.is_ok()
}

/// Inspect PID liveness only; this compatibility API never proves server
/// identity. Unknown native probe results conservatively retain the PID.
/// Startup uses the checked native/SQL identity path below instead.
pub async fn check_postmaster_pid(data_dir: &Path) -> Option<u32> {
    let pid_file = data_dir.join("postmaster.pid");
    let contents = tokio::fs::read_to_string(&pid_file).await.ok()?;
    let pid: u32 = contents.lines().next()?.trim().parse().ok()?;

    if pid == 0 {
        return None;
    }
    if process::alive(pid).unwrap_or(true) {
        Some(pid)
    } else {
        None
    }
}

/// PostgreSQL writes the first four identity fields at lock-file creation;
/// later status/socket fields may change while this same instance starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Postmaster {
    pid: u32,
    data: PathBuf,
    started: i64,
    port: u16,
}

impl Postmaster {
    fn parse(contents: &str) -> Result<Self, String> {
        let mut lines = contents.lines();
        let pid = lines
            .next()
            .ok_or("Missing PID")?
            .parse::<u32>()
            .map_err(|error| error.to_string())?;
        // PostgreSQL native PID fields are signed, including on Windows.
        if pid == 0 || pid > i32::MAX as u32 {
            return Err("Invalid native PID".to_owned());
        }
        let data = PathBuf::from(lines.next().ok_or("Missing data directory")?);
        let started = lines
            .next()
            .ok_or("Missing start identity")?
            .parse::<i64>()
            .map_err(|error| error.to_string())?;
        let port = lines
            .next()
            .ok_or("Missing port")?
            .parse::<u16>()
            .map_err(|error| error.to_string())?;
        if !data.is_absolute() || started <= 0 || port == 0 {
            return Err("Invalid data/start/port identity".to_owned());
        }
        Ok(Self {
            pid,
            data,
            started,
            port,
        })
    }

    /// Recheck the retained native identity before an owner sends any stop.
    /// This does not claim protection against an adversary mutating arbitrary
    /// files/processes as the same OS user; PostgreSQL retains its PID locking.
    pub(crate) fn verify_native(
        &self,
        data_dir: &Path,
        bin: &Path,
    ) -> Result<(), EmbeddedPostgresError> {
        let refuse = |reason: String| existing_error(data_dir, reason);
        let current = std::fs::read_to_string(data_dir.join("postmaster.pid"))
            .map_err(|error| refuse(error.to_string()))?;
        if Self::parse(&current).map_err(refuse)? != *self {
            return Err(refuse("Retained postmaster identity changed".to_owned()));
        }
        let actual_data =
            std::fs::canonicalize(data_dir).map_err(|error| refuse(error.to_string()))?;
        if std::fs::canonicalize(&self.data).map_err(|error| refuse(error.to_string()))?
            != actual_data
        {
            return Err(refuse("PID file names another data directory".to_owned()));
        }
        if !process::alive(self.pid).map_err(|error| refuse(error.to_string()))? {
            return Err(refuse("Recorded postmaster is no longer alive".to_owned()));
        }
        let actual = process::executable(self.pid)
            .and_then(std::fs::canonicalize)
            .map_err(|error| refuse(format!("cannot identify native postmaster: {error}")))?;
        let expected = std::fs::canonicalize(crate::pgctl::executable(bin, "postgres"))
            .map_err(|error| refuse(error.to_string()))?;
        if actual != expected {
            return Err(refuse(format!(
                "running executable {} differs from selected immutable executable {}",
                actual.display(),
                expected.display()
            )));
        }
        Ok(())
    }
}

fn existing_error(data: &Path, reason: impl Into<String>) -> EmbeddedPostgresError {
    EmbeddedPostgresError::ExistingServer {
        path: data.display().to_string(),
        reason: reason.into(),
    }
}

pub(crate) async fn retain_postmaster(
    config: &crate::EmbeddedPostgresConfig,
    bin: &Path,
) -> Result<Postmaster, EmbeddedPostgresError> {
    let raw = tokio::fs::read_to_string(config.data_dir.join("postmaster.pid"))
        .await
        .map_err(|error| existing_error(&config.data_dir, error.to_string()))?;
    let instance =
        Postmaster::parse(&raw).map_err(|error| existing_error(&config.data_dir, error))?;
    if instance.port != config.port {
        return Err(existing_error(
            &config.data_dir,
            "Existing data directory is served on another port",
        ));
    }
    instance.verify_native(&config.data_dir, bin)?;
    Ok(instance)
}

fn expected_server_version() -> Result<i32, EmbeddedPostgresError> {
    let mut parts = crate::checksums::PG_VERSION.split('.');
    let mut number = || {
        parts
            .next()
            .and_then(|part| part.parse::<i32>().ok())
            .ok_or_else(|| {
                EmbeddedPostgresError::UnsupportedPlatform("Invalid compiled PG version".to_owned())
            })
    };
    let major = number()?;
    let minor = number()?;
    major
        .checked_mul(10_000)
        .and_then(|major| major.checked_add(minor))
        .ok_or_else(|| {
            EmbeddedPostgresError::UnsupportedPlatform("Compiled PG version overflow".to_owned())
        })
}

/// Authenticate the SQL endpoint to the same data/lock-file/native executable.
/// Do not equate pg_postmaster_start_time with postmaster.pid's MyStartTime:
/// PostgreSQL sets these at different phases of startup. Reading the actual
/// server-side lock file binds its exact start identity without a time tolerance.
pub(crate) async fn verify_sql(
    config: &crate::EmbeddedPostgresConfig,
    bin: &Path,
    instance: &Postmaster,
) -> Result<(), EmbeddedPostgresError> {
    let refuse = |reason: String| existing_error(&config.data_dir, reason);
    let operation = async {
        let mut connection_config = tokio_postgres::Config::new();
        connection_config
            .host("127.0.0.1")
            .port(config.port)
            .user(&config.superuser)
            .dbname(&config.database);
        let (client, connection) = connection_config
            .connect(tokio_postgres::NoTls)
            .await
            .map_err(|error| refuse(format!("SQL identity connection failed: {error}")))?;
        // Drive only this connection inline. Cancellation drops both halves;
        // no detached driver or background retry survives the identity check.
        tokio::pin!(connection);
        let row = tokio::select! {
            result = client.query_one("SELECT current_setting('data_directory'), current_setting('server_version_num')::int4, pg_read_file('postmaster.pid')", &[]) => result.map_err(|error| refuse(format!("SQL identity query failed: {error}")))?,
            result = &mut connection => return Err(refuse(format!("SQL identity connection ended before verification: {result:?}"))),
        };
        let data: String = row.try_get(0).map_err(|error| refuse(error.to_string()))?;
        let version: i32 = row.try_get(1).map_err(|error| refuse(error.to_string()))?;
        let pid: String = row.try_get(2).map_err(|error| refuse(error.to_string()))?;
        let actual_data = tokio::fs::canonicalize(data)
            .await
            .map_err(|error| refuse(error.to_string()))?;
        let expected_data = tokio::fs::canonicalize(&config.data_dir)
            .await
            .map_err(|error| refuse(error.to_string()))?;
        if actual_data != expected_data || Postmaster::parse(&pid).map_err(refuse)? != *instance {
            return Err(refuse(
                "SQL endpoint belongs to another data/instance identity".to_owned(),
            ));
        }
        let expected = expected_server_version()?;
        if version != expected {
            return Err(refuse(format!(
                "running server version {version} differs from bundled {expected}"
            )));
        }
        instance.verify_native(&config.data_dir, bin)
    };
    // Reuse the existing health window, rather than inventing a build timer or
    // an unbounded connect/query against a non-PostgreSQL port occupant.
    tokio::time::timeout(RETRY_DELAY * MAX_ATTEMPTS, operation)
        .await
        .map_err(|_| {
            refuse("SQL identity verification exceeded the startup health window".to_owned())
        })?
}

/// If a PID still exists, neither a free requested port nor a different package
/// permits a second start against that data. PostgreSQL itself handles dead PID
/// files using its native lock rules; this wrapper never unlinks them on a guess.
pub(crate) async fn reusable(
    config: &crate::EmbeddedPostgresConfig,
    bin: &Path,
) -> Result<Option<Postmaster>, EmbeddedPostgresError> {
    let refuse = |reason: String| existing_error(&config.data_dir, reason);
    let raw = match tokio::fs::read_to_string(config.data_dir.join("postmaster.pid")).await {
        Ok(raw) => Some(raw),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(refuse(error.to_string())),
    };
    if let Some(raw) = raw {
        let pid = raw
            .lines()
            .next()
            .and_then(|line| line.parse::<u32>().ok())
            .filter(|pid| *pid > 0 && *pid <= i32::MAX as u32)
            .ok_or_else(|| {
                refuse("Invalid native PID; no stale-file deletion authorized".to_owned())
            })?;
        if process::alive(pid).map_err(|error| refuse(error.to_string()))? {
            let instance = retain_postmaster(config, bin).await?;
            verify_sql(config, bin, &instance).await?;
            return Ok(Some(instance));
        }
    }
    let occupied = tokio::time::timeout(
        RETRY_DELAY * MAX_ATTEMPTS,
        TcpStream::connect(("127.0.0.1", config.port)),
    )
    .await
    .map_err(|_| {
        refuse(
            "Port occupancy could not be established within the startup health window".to_owned(),
        )
    })?
    .is_ok();
    if occupied {
        return Err(EmbeddedPostgresError::PortInUse { port: config.port });
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_postmaster_identity_without_probing_native_pid() {
        for raw in [
            "0\n/tmp\n1\n5432\n",
            "4294967295\n/tmp\n1\n5432\n",
            "-1\n/tmp\n1\n5432\n",
            "1\nrelative\n1\n5432\n",
            "1\n/tmp\n0\n5432\n",
            "1\n/tmp\n1\n0\n",
        ] {
            assert!(Postmaster::parse(raw).is_err(), "{raw:?}");
        }
    }
}
