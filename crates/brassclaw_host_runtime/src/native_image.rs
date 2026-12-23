//! Retain the executable actually running in this host, with OS identity checks.
//! This is an artifact primitive, not Tool registration, ABI/semantic approval,
//! catalogue activation or permission. It does not cover dynamically loaded code.
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    sync::{Arc, Mutex, OnceLock},
};

use sha2::{Digest, Sha256};

#[cfg(target_os = "windows")]
#[path = "native_image_windows.rs"]
mod windows;

#[path = "native_image_retention.rs"]
mod retention;

/// Bounds for the native identity verifier, separate from artifact file size.
/// The installation owner supplies its accepted preparation policy; these are
/// ceilings rather than reserved memory or a trust decision.
#[derive(Debug, Clone, Copy)]
pub struct NativeVerificationLimits {
    max_output_bytes: u64,
    timeout: std::time::Duration,
}
impl NativeVerificationLimits {
    pub fn new(
        max_output_bytes: usize,
        timeout: std::time::Duration,
    ) -> Result<Self, NativeImageError> {
        let max_output_bytes =
            u64::try_from(max_output_bytes).map_err(|_| NativeImageError::Capacity)?;
        Self {
            max_output_bytes,
            timeout,
        }
        .validate()
    }

    fn validate(self) -> Result<Self, NativeImageError> {
        if self.max_output_bytes == 0
            || self.max_output_bytes == u64::MAX
            || usize::try_from(self.max_output_bytes)
                .ok()
                .filter(|value| *value < usize::MAX)
                .is_none()
            || self.timeout.is_zero()
            || std::time::Instant::now()
                .checked_add(self.timeout)
                .is_none()
        {
            return Err(NativeImageError::Capacity);
        }
        Ok(self)
    }
}

/// Private copy of a packaged executable supplied by the installation owner.
/// This establishes byte identity only, not running-image identity, provenance,
/// approval or permission. The owner must inspect/qualify this exact copy.
pub struct PackagedExecutableImage {
    directory: tempfile::TempDir,
    checksum: [u8; 32],
    retention_directory: OnceLock<std::path::PathBuf>,
}
const PACKAGED_EXECUTABLE_NAME: &str = if cfg!(windows) {
    "executable.exe"
} else {
    "executable"
};
impl PackagedExecutableImage {
    pub async fn capture(path: &std::path::Path, max_bytes: u64) -> Result<Self, NativeImageError> {
        if max_bytes == 0 || max_bytes == u64::MAX {
            return Err(NativeImageError::Capacity);
        }
        let path = path.to_owned();
        tokio::task::spawn_blocking(move || stage_packaged(&path, max_bytes))
            .await
            .map_err(|_| NativeImageError::Verification)?
    }
    pub fn path(&self) -> std::path::PathBuf {
        self.directory.path().join(PACKAGED_EXECUTABLE_NAME)
    }
    pub fn checksum(&self) -> [u8; 32] {
        self.checksum
    }
}

fn stage_packaged(
    path: &std::path::Path,
    max_bytes: u64,
) -> Result<PackagedExecutableImage, NativeImageError> {
    let mut original = File::open(path).map_err(|_| NativeImageError::Storage)?;
    let metadata = original.metadata().map_err(|_| NativeImageError::Storage)?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > max_bytes {
        return Err(NativeImageError::Capacity);
    }
    let directory = tempfile::Builder::new()
        .prefix("brassclaw-packaged-")
        .tempdir()
        .map_err(|_| NativeImageError::Storage)?;
    let mut options = File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut copy = options
        .open(directory.path().join(PACKAGED_EXECUTABLE_NAME))
        .map_err(|_| NativeImageError::Storage)?;
    let mut hash = Sha256::new();
    let mut size = 0u64;
    let mut buffer = [0u8; 65_536];
    loop {
        let count = original
            .read(&mut buffer)
            .map_err(|_| NativeImageError::Storage)?;
        if count == 0 {
            break;
        }
        size = size
            .checked_add(count as u64)
            .filter(|size| *size <= max_bytes)
            .ok_or(NativeImageError::Capacity)?;
        copy.write_all(&buffer[..count])
            .map_err(|_| NativeImageError::Storage)?;
        hash.update(&buffer[..count]);
    }
    if size != metadata.len() {
        return Err(NativeImageError::Identity);
    }
    copy.sync_all().map_err(|_| NativeImageError::Storage)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        copy.set_permissions(std::fs::Permissions::from_mode(0o500))
            .map_err(|_| NativeImageError::Storage)?;
    }
    drop(copy);
    Ok(PackagedExecutableImage {
        directory,
        checksum: hash.finalize().into(),
        retention_directory: OnceLock::new(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NativeImageError {
    #[error("native executable identity is unsupported on this platform")]
    Unsupported,
    #[error("native executable exceeds artifact capacity")]
    Capacity,
    #[error("native executable retention failed")]
    Storage,
    #[error("native executable identity could not be verified")]
    Identity,
    #[error("native executable verification did not complete")]
    Verification,
    #[error("native executable verifier termination was not acknowledged")]
    Containment,
    #[error("retained native executable checksum changed")]
    Integrity,
}

/// Owns a private artifact copy and its verified content identity. No mutable
/// source path or caller-authored checksum can construct this value. Keeping it
/// alive retains the bytes, not a restart-compatible handler or approval record.
/// Registration must separately bind the actual handler and adapter/ABI to it;
/// incompatible host upgrades still require draining/reconciling open work.
pub struct NativeExecutableImage {
    artifact: Mutex<File>,
    checksum: [u8; 32],
    size: u64,
    // The private directory survives until every owning Arc is released.
    _directory: tempfile::TempDir,
}
impl NativeExecutableImage {
    /// Streaming copy bounds memory and artifact size. On Linux the source is
    /// /proc/self/exe, not a mutable path returned by current_exe. On macOS the
    /// retained signed copy must satisfy the running SecCode's exact cdhash.
    /// An ad-hoc signature establishes code identity, never trusted provenance.
    pub async fn capture(max_bytes: u64) -> Result<Arc<Self>, NativeImageError> {
        let defaults = brassclaw_host_api::MontyExecutionLimits::default();
        let verification = NativeVerificationLimits::new(
            usize::try_from(defaults.max_stdout_bytes).map_err(|_| NativeImageError::Capacity)?,
            std::time::Duration::from_millis(defaults.response_timeout_millis),
        )?;
        Self::capture_with_verification(max_bytes, verification).await
    }

    pub async fn capture_with_verification(
        max_bytes: u64,
        verification: NativeVerificationLimits,
    ) -> Result<Arc<Self>, NativeImageError> {
        verification.validate()?;
        if max_bytes == 0 || max_bytes == u64::MAX {
            return Err(NativeImageError::Capacity);
        }
        let staged = tokio::task::spawn_blocking(move || stage(max_bytes))
            .await
            .map_err(|_| NativeImageError::Verification)??;
        #[cfg(target_os = "macos")]
        {
            let hash = macos::directory_hash(&staged.path(), verification).await?;
            let path = staged.path();
            tokio::task::spawn_blocking(move || macos::verify_running(&path, &hash))
                .await
                .map_err(|_| NativeImageError::Verification)??;
        }
        let image = Arc::new(staged);
        image.verify().await?;
        Ok(image)
    }

    pub fn checksum(&self) -> [u8; 32] {
        self.checksum
    }
    pub fn size(&self) -> u64 {
        self.size
    }
    /// Check the retained file descriptor, not the original install pathname.
    /// This is not a substitute for checking selected Tool/ABI/approval records.
    pub async fn verify(self: &Arc<Self>) -> Result<(), NativeImageError> {
        let retained = self.clone();
        tokio::task::spawn_blocking(move || {
            let mut file = retained
                .artifact
                .lock()
                .map_err(|_| NativeImageError::Storage)?;
            file.seek(SeekFrom::Start(0))
                .map_err(|_| NativeImageError::Storage)?;
            let (checksum, size) = hash_file(&mut file, retained.size)?;
            if size != retained.size || checksum != retained.checksum {
                return Err(NativeImageError::Integrity);
            }
            Ok(())
        })
        .await
        .map_err(|_| NativeImageError::Verification)?
    }
    #[cfg(target_os = "macos")]
    fn path(&self) -> std::path::PathBuf {
        self._directory.path().join("executable")
    }
}

fn loaded_file() -> Result<File, NativeImageError> {
    #[cfg(target_os = "linux")]
    {
        File::open("/proc/self/exe").map_err(|_| NativeImageError::Identity)
    }
    #[cfg(target_os = "macos")]
    {
        use security_framework::os::macos::code_signing::{Flags, SecCode};
        let code = SecCode::for_self(Flags::NONE).map_err(|_| NativeImageError::Identity)?;
        let path = code
            .path(Flags::NONE)
            .map_err(|_| NativeImageError::Identity)?
            .to_path()
            .ok_or(NativeImageError::Identity)?;
        File::open(path).map_err(|_| NativeImageError::Identity)
    }
    #[cfg(target_os = "windows")]
    {
        windows::loaded_file()
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        Err(NativeImageError::Unsupported)
    }
}

fn stage(max_bytes: u64) -> Result<NativeExecutableImage, NativeImageError> {
    let mut original = loaded_file()?;
    let metadata = original.metadata().map_err(|_| NativeImageError::Storage)?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > max_bytes {
        return Err(NativeImageError::Capacity);
    }
    let directory = tempfile::Builder::new()
        .prefix("brassclaw-native-")
        .tempdir()
        .map_err(|_| NativeImageError::Storage)?;
    let path = directory.path().join("executable");
    let mut options = File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut copy = options.open(&path).map_err(|_| NativeImageError::Storage)?;
    let mut hash = Sha256::new();
    let mut size = 0u64;
    let mut buffer = [0u8; 65_536];
    loop {
        let count = original
            .read(&mut buffer)
            .map_err(|_| NativeImageError::Storage)?;
        if count == 0 {
            break;
        }
        size = size
            .checked_add(count as u64)
            .filter(|size| *size <= max_bytes)
            .ok_or(NativeImageError::Capacity)?;
        copy.write_all(&buffer[..count])
            .map_err(|_| NativeImageError::Storage)?;
        hash.update(&buffer[..count]);
    }
    if size != metadata.len() {
        return Err(NativeImageError::Identity);
    }
    copy.flush().map_err(|_| NativeImageError::Storage)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        copy.set_permissions(std::fs::Permissions::from_mode(0o400))
            .map_err(|_| NativeImageError::Storage)?;
    }
    drop(copy);
    let artifact = File::open(path).map_err(|_| NativeImageError::Storage)?;
    Ok(NativeExecutableImage {
        artifact: Mutex::new(artifact),
        checksum: hash.finalize().into(),
        size,
        _directory: directory,
    })
}

fn hash_file(file: &mut File, max_bytes: u64) -> Result<([u8; 32], u64), NativeImageError> {
    let mut hash = Sha256::new();
    let mut size = 0u64;
    let mut buffer = [0u8; 65_536];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|_| NativeImageError::Storage)?;
        if count == 0 {
            break;
        }
        size = size
            .checked_add(count as u64)
            .filter(|size| *size <= max_bytes)
            .ok_or(NativeImageError::Integrity)?;
        hash.update(&buffer[..count]);
    }
    Ok((hash.finalize().into(), size))
}

#[cfg(target_os = "macos")]
mod macos {
    use super::{NativeImageError, NativeVerificationLimits};
    use std::{path::Path, process::Stdio};
    use tokio::{io::AsyncReadExt, process::Command};
    pub(super) async fn directory_hash(
        path: &Path,
        limits: NativeVerificationLimits,
    ) -> Result<String, NativeImageError> {
        let arch = match std::env::consts::ARCH {
            "aarch64" => "arm64",
            "x86_64" => "x86_64",
            _ => return Err(NativeImageError::Unsupported),
        };
        let mut child = Command::new("/usr/bin/codesign")
            .args(["--display", "--verbose=4", "--arch", arch])
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|_| NativeImageError::Verification)?;
        let mut stdout = child
            .stdout
            .take()
            .ok_or(NativeImageError::Verification)?
            .take(limits.max_output_bytes + 1);
        let mut stderr = child
            .stderr
            .take()
            .ok_or(NativeImageError::Verification)?
            .take(limits.max_output_bytes + 1);
        let mut out = Vec::new();
        let mut err = Vec::new();
        let result = tokio::time::timeout(limits.timeout, async {
            tokio::try_join!(
                stdout.read_to_end(&mut out),
                stderr.read_to_end(&mut err),
                child.wait()
            )
        })
        .await;
        let Ok(Ok((_, _, status))) = result else {
            child
                .start_kill()
                .map_err(|_| NativeImageError::Containment)?;
            tokio::time::timeout(limits.timeout, child.wait())
                .await
                .map_err(|_| NativeImageError::Containment)?
                .map_err(|_| NativeImageError::Containment)?;
            return Err(NativeImageError::Verification);
        };
        if !status.success()
            || out.len() as u64 > limits.max_output_bytes
            || err.len() as u64 > limits.max_output_bytes
        {
            return Err(NativeImageError::Verification);
        }
        let text = std::str::from_utf8(&err).map_err(|_| NativeImageError::Identity)?;
        let hashes: Vec<_> = text
            .lines()
            .filter_map(|line| line.strip_prefix("CDHash="))
            .collect();
        if hashes.len() != 1
            || hashes[0].len() != 40
            || !hashes[0].bytes().all(|c| c.is_ascii_hexdigit())
        {
            return Err(NativeImageError::Identity);
        }
        Ok(hashes[0].to_ascii_lowercase())
    }
    pub(super) fn verify_running(path: &Path, hash: &str) -> Result<(), NativeImageError> {
        use core_foundation::url::CFURL;
        use security_framework::os::macos::code_signing::{Flags, SecRequirement, SecStaticCode};
        // Hash is parsed from bounded OS output; no requirement text supplied by
        // a Recipe, operator record or model is accepted by this interface.
        if hash.len() != 40 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(NativeImageError::Identity);
        }
        let requirement: SecRequirement = format!("cdhash H\"{hash}\"")
            .parse()
            .map_err(|_| NativeImageError::Identity)?;
        let url = CFURL::from_path(path, false).ok_or(NativeImageError::Identity)?;
        SecStaticCode::from_path(&url, Flags::NONE)
            .map_err(|_| NativeImageError::Identity)?
            .check_validity(
                Flags::STRICT_VALIDATE | Flags::NO_NETWORK_ACCESS | Flags::CHECK_ALL_ARCHITECTURES,
                &requirement,
            )
            .map_err(|_| NativeImageError::Identity)?;
        verify_running_code(hash)
    }
    pub(super) fn verify_running_code(hash: &str) -> Result<(), NativeImageError> {
        use security_framework::os::macos::code_signing::{Flags, SecCode, SecRequirement};
        if hash.len() != 40 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(NativeImageError::Identity);
        }
        let requirement: SecRequirement = format!("cdhash H\"{hash}\"")
            .parse()
            .map_err(|_| NativeImageError::Identity)?;
        SecCode::for_self(Flags::NONE)
            .map_err(|_| NativeImageError::Identity)?
            .check_validity(Flags::NONE, &requirement)
            .map_err(|_| NativeImageError::Identity)
    }
}

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn packaged_artifact_copy_is_bounded_and_does_not_alias_source() {
        let source = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(source.path(), b"original package bytes").unwrap();
        assert!(matches!(
            PackagedExecutableImage::capture(source.path(), 1).await,
            Err(NativeImageError::Capacity)
        ));
        let image = PackagedExecutableImage::capture(source.path(), 64)
            .await
            .unwrap();
        let larger_policy = PackagedExecutableImage::capture(source.path(), 1_073_741_825)
            .await
            .unwrap();
        assert_eq!(larger_policy.checksum(), image.checksum());

        std::fs::write(source.path(), b"changed").unwrap();
        assert_eq!(
            std::fs::read(image.path()).unwrap(),
            b"original package bytes"
        );
        assert_eq!(
            image.checksum(),
            <[u8; 32]>::from(Sha256::digest(b"original package bytes"))
        );
    }
    #[tokio::test]
    async fn actual_loaded_executable_is_retained_and_corruption_is_rejected() {
        let image = NativeExecutableImage::capture(
            brassclaw_host_api::MontyExecutionLimits::default().max_native_artifact_bytes,
        )
        .await
        .unwrap();
        assert!(image.size() > 0);
        assert_ne!(image.checksum(), [0; 32]);
        image.verify().await.unwrap();
        let root = tempfile::tempdir().unwrap();
        let originals = root.path().join("native-originals");
        let max_bytes =
            brassclaw_host_api::MontyExecutionLimits::default().max_native_artifact_bytes;
        for invalid in [0, u64::MAX] {
            assert_eq!(
                image.retain_at(&originals, invalid).await,
                Err(NativeImageError::Capacity)
            );
        }
        assert_eq!(
            image.retain_at(&originals, image.size() - 1).await,
            Err(NativeImageError::Capacity)
        );
        assert!(!originals.exists());
        let worker_source = root.path().join("worker-source");
        std::fs::write(&worker_source, b"nonexecuted package fixture").unwrap();
        let worker = PackagedExecutableImage::capture(&worker_source, 128)
            .await
            .unwrap();
        assert_eq!(
            worker.retain_native_companion(&image, max_bytes).await,
            Err(NativeImageError::Identity)
        );
        worker.retain_at(&originals, 128).await.unwrap();
        worker
            .retain_native_companion(&image, max_bytes)
            .await
            .unwrap();
        image.retain_at(&originals, max_bytes).await.unwrap();
        let archived = originals.join(hex::encode(image.checksum()));
        let mut original = File::open(&archived).unwrap();
        assert_eq!(
            hash_file(&mut original, max_bytes).unwrap(),
            (image.checksum(), image.size())
        );
        // Corrupt this private artifact only; the running executable is untouched.
        let path = image._directory.path().join("executable");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        let mut file = File::options().write(true).open(path).unwrap();
        file.write_all(b"BAD!").unwrap();
        file.flush().unwrap();
        assert_eq!(image.verify().await, Err(NativeImageError::Integrity));
        assert_eq!(
            image.retain_at(&originals, max_bytes).await,
            Err(NativeImageError::Integrity)
        );
        let expected = (image.checksum(), image.size());
        drop(file);
        drop(image);
        let mut original = File::open(&archived).unwrap();
        assert_eq!(hash_file(&mut original, max_bytes).unwrap(), expected);
    }
    #[tokio::test]
    async fn invalid_capacity_never_returns_a_native_identity() {
        assert!(matches!(
            NativeExecutableImage::capture(0).await,
            Err(NativeImageError::Capacity)
        ));
        assert!(matches!(
            NativeExecutableImage::capture(1).await,
            Err(NativeImageError::Capacity)
        ));
        assert!(matches!(
            NativeExecutableImage::capture(u64::MAX).await,
            Err(NativeImageError::Capacity)
        ));
    }
    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn actual_native_verifier_rejects_oversized_output_without_truncation() {
        let limits = NativeVerificationLimits::new(64, std::time::Duration::from_secs(30)).unwrap();
        let result = NativeExecutableImage::capture_with_verification(
            brassclaw_host_api::MontyExecutionLimits::default().max_native_artifact_bytes,
            limits,
        )
        .await;
        assert!(matches!(result, Err(NativeImageError::Verification)));
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn another_signed_executable_cannot_impersonate_this_process() {
        let path = std::path::Path::new("/usr/bin/true");
        let hash = macos::directory_hash(
            path,
            NativeVerificationLimits::new(1024 * 1024, std::time::Duration::from_secs(10)).unwrap(),
        )
        .await
        .unwrap();
        assert_eq!(
            macos::verify_running_code(&hash),
            Err(NativeImageError::Identity)
        );
    }
}
