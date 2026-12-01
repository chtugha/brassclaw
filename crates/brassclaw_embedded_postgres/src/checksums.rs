//! SHA-256 checksums for the PostgreSQL 16 archives selected by build.rs.
//! These are compiled into the binary so an attacker
//! who can set env vars (e.g. `POSTGRESQL_VERSION`) cannot swap in a different
//! archive version.
//!
//! # Archive source
//!
//! Build-time bundling uses the **theseus-rs** GitHub releases:
//! `https://github.com/theseus-rs/postgresql-binaries/releases/download/{version}/postgresql-{version}-{target}.tar.gz`
//!
//! Platform keys are **Rust target triples** (`target_triple::TARGET`), matching
//! the filenames published by theseus-rs.
//!
//! # Updating checksums
//!
//! When the pinned PostgreSQL version changes:
//! 1. Download the `.sha256` sidecar for each target from the theseus-rs release:
//!    `curl -sL https://github.com/theseus-rs/postgresql-binaries/releases/download/{ver}/postgresql-{ver}-{target}.tar.gz.sha256`
//! 2. Update the version/digest pair in `archive_identity.rs` together, with
//!    applicable native loader, extension and existing-data upgrade acceptance.
//! 3. The PR description must include the download source URL and digest for each platform.

/// Pinned PostgreSQL release embedded for this compilation target. Build/runtime
/// use the same reviewed target/version/digest pair. This is not a runtime
/// environment override and does not imply other targets use this release.
pub const PG_VERSION: &str = env!("BRASSCLAW_EMBEDDED_PG_VERSION");

/// Compiled-in checksums keyed by **Rust target triple** string.
///
/// Supported targets:
/// - `x86_64-unknown-linux-gnu`  (Linux amd64, glibc)
/// - `x86_64-unknown-linux-musl` (Linux amd64, musl)
/// - `aarch64-unknown-linux-gnu` (Linux arm64, glibc)
/// - `aarch64-unknown-linux-musl`(Linux arm64, musl)
/// - `aarch64-apple-darwin`      (macOS Apple Silicon)
/// - `x86_64-apple-darwin`       (macOS Intel)
/// - `x86_64-pc-windows-msvc`    (Windows amd64)
///
/// Each digest belongs to that target's exact reviewed archive/version in
/// `archive_identity.rs`; different targets can retain different minor releases.
pub struct Checksums;

impl Checksums {
    /// Return the expected SHA-256 hex digest for the given Rust target triple.
    /// Returns `None` for unsupported targets, which causes `verify_archive` to
    /// return `UnsupportedPlatform` rather than silently skipping verification.
    pub fn for_platform(target: &str) -> Option<&'static str> {
        crate::archive_identity::expected_pg_sha256(target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every platform this codebase targets must have a compiled-in checksum so
    /// `verify_archive` never silently skips verification on a supported target.
    #[test]
    fn all_supported_targets_have_checksums() {
        let targets = [
            "x86_64-unknown-linux-gnu",
            "x86_64-unknown-linux-musl",
            "aarch64-unknown-linux-gnu",
            "aarch64-unknown-linux-musl",
            "aarch64-apple-darwin",
            "x86_64-apple-darwin",
            "x86_64-pc-windows-msvc",
        ];
        for target in targets {
            assert!(
                Checksums::for_platform(target).is_some(),
                "missing checksum for target: {target}"
            );
        }
    }

    /// The current compilation target must have a checksum entry so
    /// `verify_archive` works on every build target we ship.
    #[test]
    fn current_target_has_checksum() {
        let current = ::target_triple::TARGET;
        assert!(
            Checksums::for_platform(current).is_some(),
            "missing checksum for current build target: {current}"
        );
        assert_eq!(
            crate::archive_identity::for_target(current)
                .unwrap()
                .version,
            PG_VERSION
        );
    }

    /// Unknown targets must return None (not panic or return a wrong checksum).
    #[test]
    fn unknown_target_returns_none() {
        assert!(Checksums::for_platform("mips-unknown-linux-gnu").is_none());
        assert!(Checksums::for_platform("unknown").is_none());
        assert!(Checksums::for_platform("").is_none());
    }

    /// Checksums must be 64-character lowercase hex strings.
    #[test]
    fn all_checksums_are_valid_hex64() {
        let targets = [
            "x86_64-unknown-linux-gnu",
            "x86_64-unknown-linux-musl",
            "aarch64-unknown-linux-gnu",
            "aarch64-unknown-linux-musl",
            "aarch64-apple-darwin",
            "x86_64-apple-darwin",
            "x86_64-pc-windows-msvc",
        ];
        for target in targets {
            let digest = Checksums::for_platform(target).unwrap();
            assert_eq!(
                digest.len(),
                64,
                "checksum for {target} is not 64 chars: {digest}"
            );
            assert!(
                digest
                    .chars()
                    .all(|c| c.is_ascii_digit() || matches!(c, 'a'..='f')),
                "checksum for {target} contains non-lowercase-hex chars: {digest}"
            );
        }
    }
}
