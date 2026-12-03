use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};
use thiserror::Error;
use tracing::debug;

use crate::checksums::{Checksums, PG_VERSION};
use crate::error::EmbeddedPostgresError;

/// Error returned when checksum verification fails.
#[derive(Debug, Error)]
#[error("checksum mismatch for {path}: expected {expected}, got {actual}")]
pub struct ChecksumMismatch {
    pub path: String,
    pub expected: String,
    pub actual: String,
}

/// Return the Rust target triple for the current build target.
///
/// This matches the filename component used by theseus-rs:
/// `postgresql-{version}-{target}.tar.gz`
fn platform_key() -> &'static str {
    // Use the same TARGET as the build-time package selector, so this key
    // agrees with the reviewed archive/version pair.
    // E.g. "aarch64-apple-darwin", "x86_64-unknown-linux-gnu", etc.
    ::target_triple::TARGET
}

/// Verify the SHA-256 checksum of a downloaded archive against the compiled-in
/// expected value. Returns `Ok(())` if the digest matches, or an error
/// describing the mismatch. This operation never deletes or rewrites caller
/// files. The cache owner decides whether to quarantine/retire a failed input.
pub fn verify_archive(archive_path: &Path) -> Result<(), EmbeddedPostgresError> {
    let platform = platform_key();
    let expected = Checksums::for_platform(platform)
        .ok_or_else(|| EmbeddedPostgresError::UnsupportedPlatform(platform.to_string()))?;

    let io_error = |error: std::io::Error| EmbeddedPostgresError::Io {
        path: archive_path.display().to_string(),
        reason: error.to_string(),
    };
    // Reject non-file inputs before opening, including FIFOs/devices that could
    // otherwise block forever. Recheck the opened handle as well. Callers must
    // retain normal custody of their selected cache path during verification.
    if !std::fs::metadata(archive_path).map_err(io_error)?.is_file() {
        return Err(io_error(std::io::Error::other(
            "Archive input is not a regular file",
        )));
    }
    let mut file = std::fs::File::open(archive_path).map_err(io_error)?;
    if !file.metadata().map_err(io_error)?.is_file() {
        return Err(io_error(std::io::Error::other(
            "Opened archive input is not a regular file",
        )));
    }
    let mut hasher = Sha256::new();
    // Transfer chunk only, not a limit on archive size or a task memory budget.
    let mut buffer = [0; 65536];
    loop {
        let length = file.read(&mut buffer).map_err(io_error)?;
        if length == 0 {
            break;
        }
        hasher.update(&buffer[..length]);
    }
    let digest = hex::encode(hasher.finalize());

    if digest != expected {
        return Err(EmbeddedPostgresError::ChecksumMismatch {
            path: archive_path.display().to_string(),
            expected: expected.to_string(),
            actual: digest,
        });
    }

    debug!(
        pg_version = PG_VERSION,
        platform, digest, "archive checksum verified"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_bundled_archive_matches_this_targets_exact_pin() {
        verify_archive(Path::new(env!("EMBEDDED_PG_ARCHIVE"))).unwrap();
    }

    #[test]
    fn mismatched_caller_file_is_preserved_and_reported() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("operator-original.tar.gz");
        let original = b"operator-owned original bytes";
        std::fs::write(&file, original).unwrap();
        let error = verify_archive(&file).unwrap_err();
        assert!(matches!(
            error,
            EmbeddedPostgresError::ChecksumMismatch { .. }
        ));
        assert_eq!(std::fs::read(&file).unwrap(), original);
    }

    #[test]
    fn non_file_input_is_refused_without_mutation() {
        let directory = tempfile::tempdir().unwrap();
        let original = directory.path().join("operator-original");
        std::fs::write(&original, b"preserve").unwrap();
        let error = verify_archive(directory.path()).unwrap_err();
        assert!(matches!(error, EmbeddedPostgresError::Io { .. }));
        assert_eq!(std::fs::read(original).unwrap(), b"preserve");
    }
}
