//! Verified immutable extraction of the compile-time embedded native package.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use sha2::{Digest, Sha256};

use crate::checksums::{Checksums, PG_VERSION};
use crate::error::EmbeddedPostgresError;

mod package;

static EMBEDDED_PG_ARCHIVE: &[u8] = include_bytes!(env!("EMBEDDED_PG_ARCHIVE"));
static EMBEDDED_PGVECTOR_ARCHIVE: &[u8] = include_bytes!(env!("EMBEDDED_PGVECTOR_ARCHIVE"));

fn archive_hashes() -> &'static ([u8; 32], [u8; 32]) {
    static HASHES: OnceLock<([u8; 32], [u8; 32])> = OnceLock::new();
    HASHES.get_or_init(|| {
        (
            Sha256::digest(EMBEDDED_PG_ARCHIVE).into(),
            Sha256::digest(EMBEDDED_PGVECTOR_ARCHIVE).into(),
        )
    })
}

fn installation_identity() -> &'static str {
    static IDENTITY: OnceLock<String> = OnceLock::new();
    IDENTITY.get_or_init(|| {
        let (pg, vector) = archive_hashes();
        let mut hash = Sha256::new();
        hash.update(pg);
        hash.update(vector);
        format!(
            "{PG_VERSION}-{}-{}",
            ::target_triple::TARGET,
            hex::encode(hash.finalize())
        )
    })
}

/// The exact native installation below a chosen cache parent. Data directories
/// remain independent; old installed binaries are not overwritten or removed.
pub fn bundled_installation_dir(parent: &Path) -> PathBuf {
    parent.join(installation_identity())
}

fn embedded_package() -> Result<&'static package::Package, String> {
    static PACKAGE: OnceLock<Result<package::Package, String>> = OnceLock::new();
    PACKAGE
        .get_or_init(|| {
            let original = crate::archive_identity::for_target(::target_triple::TARGET)
                .ok_or_else(|| "No supported embedded archive identity".to_owned())?;
            if original.version != PG_VERSION {
                return Err("Build/runtime PostgreSQL release identity differs".to_owned());
            }
            let expected = Checksums::for_platform(::target_triple::TARGET)
                .ok_or_else(|| "No supported embedded archive".to_owned())?;
            let actual = hex::encode(archive_hashes().0);
            if actual != expected {
                return Err(format!(
                    "Embedded PostgreSQL checksum mismatch: expected {expected}, got {actual}"
                ));
            }
            let top = format!("postgresql-{PG_VERSION}-{}", ::target_triple::TARGET);
            package::Package::new(
                EMBEDDED_PG_ARCHIVE,
                EMBEDDED_PGVECTOR_ARCHIVE,
                Path::new(&top),
                format!(
                    "brassclaw-postgres-installation/1\n{}\n",
                    installation_identity()
                ),
            )
            .map_err(|error| error.to_string())
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// Install into the exact caller-selected root, or verify every existing file,
/// link and package marker. Stale, partial, corrupt and foreign roots fail
/// without overwriting them. A successful return never relies on initdb alone.
pub async fn ensure_pg_extracted(root: &Path) -> Result<(), EmbeddedPostgresError> {
    if EMBEDDED_PG_ARCHIVE.is_empty() || Checksums::for_platform(::target_triple::TARGET).is_none()
    {
        return Err(EmbeddedPostgresError::UnsupportedPlatform(
            ::target_triple::TARGET.to_owned(),
        ));
    }
    let destination = root.to_path_buf();
    let display = root.display().to_string();
    tokio::task::spawn_blocking(move || {
        let package = embedded_package().map_err(std::io::Error::other)?;
        package.install(&destination, EMBEDDED_PG_ARCHIVE, EMBEDDED_PGVECTOR_ARCHIVE)
    })
    .await
    .map_err(|error| EmbeddedPostgresError::Installation {
        path: display.clone(),
        reason: format!("Installation task failed: {error}"),
    })?
    .map_err(|error| EmbeddedPostgresError::Installation {
        path: display,
        reason: error.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn concurrent_callers_publish_one_complete_actual_package() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("installation");
        let mut tasks = Vec::new();
        for _ in 0..3 {
            let root = root.clone();
            tasks.push(tokio::spawn(
                async move { ensure_pg_extracted(&root).await },
            ));
        }
        for task in tasks {
            task.await.unwrap().unwrap();
        }
        assert!(
            root.join(format!("bin/initdb{}", std::env::consts::EXE_SUFFIX))
                .is_file()
        );
        ensure_pg_extracted(&root).await.unwrap();
        assert_eq!(
            std::fs::read_dir(directory.path()).unwrap().count(),
            2,
            "only the complete root and permanent installation lock remain"
        );
    }

    #[tokio::test]
    async fn corrupt_unmarked_and_foreign_roots_are_not_overwritten() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("installation");
        ensure_pg_extracted(&root).await.unwrap();
        let program = root.join(format!("bin/initdb{}", std::env::consts::EXE_SUFFIX));
        let original = std::fs::read(&program).unwrap();
        std::fs::write(&program, b"corrupt private cached copy").unwrap();
        assert!(ensure_pg_extracted(&root).await.is_err());
        assert_eq!(
            std::fs::read(&program).unwrap(),
            b"corrupt private cached copy"
        );
        std::fs::write(&program, original).unwrap();
        ensure_pg_extracted(&root).await.unwrap();
        let marker = root.join(".brassclaw-postgres-installation");
        std::fs::remove_file(&marker).unwrap();
        assert!(ensure_pg_extracted(&root).await.is_err());
        assert!(
            !marker.exists(),
            "unmarked caches cannot acquire invented provenance"
        );
        let foreign = directory.path().join("foreign");
        std::fs::create_dir(&foreign).unwrap();
        std::fs::write(foreign.join("operator-data"), b"preserve").unwrap();
        assert!(ensure_pg_extracted(&foreign).await.is_err());
        assert_eq!(
            std::fs::read(foreign.join("operator-data")).unwrap(),
            b"preserve"
        );
    }
}
