//! Durable copies of exact packaged executables, owned by the existing image
//! primitive. The installation owner supplies a private host directory; neither
//! a model nor a catalogue pathname selects executable bytes through this API.
use super::{NativeImageError, PackagedExecutableImage, hash_file, stage_packaged};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Write},
    path::{Path, PathBuf},
};

impl PackagedExecutableImage {
    /// Retain these exact bytes before publishing definitions that name them.
    /// Existing content is verified, never replaced. Success confirms storage
    /// identity only; it grants no execution, approval or ABI compatibility.
    pub async fn retain_at(
        &self,
        directory: &Path,
        max_bytes: u64,
    ) -> Result<(), NativeImageError> {
        valid_capacity(max_bytes)?;
        if self
            .retention_directory
            .get()
            .is_some_and(|existing| existing != directory)
        {
            return Err(NativeImageError::Identity);
        }
        let directory = directory.to_owned();
        let source = self.path();
        let expected = self.checksum();
        let retained = directory.clone();
        tokio::task::spawn_blocking(move || {
            retain_packaged(&source, &retained, expected, max_bytes)
        })
        .await
        .map_err(|_| NativeImageError::Verification)??;
        if let Err(other) = self.retention_directory.set(directory)
            && self.retention_directory.get() != Some(&other)
        {
            return Err(NativeImageError::Identity);
        }
        Ok(())
    }

    /// Recreate a private executable copy for an exact retained checksum.
    /// Missing/corrupt originals fail; today's worker is never a substitute.
    /// The caller still verifies its retained definition and supported protocol
    /// and must not start a parallel global VM or replay an unresolved task.
    pub async fn restore_original(
        &self,
        expected: [u8; 32],
        max_bytes: u64,
    ) -> Result<Self, NativeImageError> {
        valid_capacity(max_bytes)?;
        let archive = self.retention_directory.get().cloned();
        let source = if expected == self.checksum() {
            self.path()
        } else {
            archive
                .as_ref()
                .ok_or(NativeImageError::Identity)?
                .join(hex::encode(expected))
        };
        let restored = tokio::task::spawn_blocking(move || {
            let image = stage_packaged(&source, max_bytes)?;
            if image.checksum() != expected {
                return Err(NativeImageError::Integrity);
            }
            Ok(image)
        })
        .await
        .map_err(|_| NativeImageError::Verification)??;
        if let Some(directory) = archive {
            restored
                .retention_directory
                .set(directory)
                .map_err(|_| NativeImageError::Identity)?;
        }
        Ok(restored)
    }
}

fn valid_capacity(max_bytes: u64) -> Result<(), NativeImageError> {
    if max_bytes == 0 || max_bytes == u64::MAX {
        return Err(NativeImageError::Capacity);
    }
    Ok(())
}

fn private_directory(directory: &Path) -> Result<(), NativeImageError> {
    if !directory.is_absolute() {
        return Err(NativeImageError::Identity);
    }
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    match builder.create(directory) {
        Ok(()) => sync_directory(directory.parent().ok_or(NativeImageError::Identity)?)?,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(_) => return Err(NativeImageError::Storage),
    }
    let metadata = std::fs::symlink_metadata(directory).map_err(|_| NativeImageError::Storage)?;
    if !metadata.is_dir() {
        return Err(NativeImageError::Identity);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(NativeImageError::Identity);
        }
    }
    Ok(())
}

fn verify_retained(
    path: &Path,
    expected: [u8; 32],
    max_bytes: u64,
) -> Result<(), NativeImageError> {
    let metadata = std::fs::symlink_metadata(path).map_err(|_| NativeImageError::Storage)?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > max_bytes {
        return Err(NativeImageError::Integrity);
    }
    let mut file = File::open(path).map_err(|_| NativeImageError::Storage)?;
    let (actual, size) = hash_file(&mut file, max_bytes)?;
    if actual != expected || size != metadata.len() {
        return Err(NativeImageError::Integrity);
    }
    Ok(())
}

fn retain_packaged(
    source: &Path,
    directory: &Path,
    expected: [u8; 32],
    max_bytes: u64,
) -> Result<(), NativeImageError> {
    private_directory(directory)?;
    let destination: PathBuf = directory.join(hex::encode(expected));
    match std::fs::symlink_metadata(&destination) {
        Ok(_) => {
            verify_retained(&destination, expected, max_bytes)?;
            return sync_directory(directory);
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(NativeImageError::Storage),
    }
    let mut input = File::open(source).map_err(|_| NativeImageError::Storage)?;
    let metadata = input.metadata().map_err(|_| NativeImageError::Storage)?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > max_bytes {
        return Err(NativeImageError::Capacity);
    }
    let mut staged =
        tempfile::NamedTempFile::new_in(directory).map_err(|_| NativeImageError::Storage)?;
    let mut buffer = [0u8; 65_536];
    let mut size = 0u64;
    let mut hash = Sha256::new();
    loop {
        let count = input
            .read(&mut buffer)
            .map_err(|_| NativeImageError::Storage)?;
        if count == 0 {
            break;
        }
        size = size
            .checked_add(count as u64)
            .filter(|size| *size <= max_bytes)
            .ok_or(NativeImageError::Capacity)?;
        staged
            .write_all(&buffer[..count])
            .map_err(|_| NativeImageError::Storage)?;
        hash.update(&buffer[..count]);
    }
    if size != metadata.len() || <[u8; 32]>::from(hash.finalize()) != expected {
        return Err(NativeImageError::Integrity);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        staged
            .as_file()
            .set_permissions(std::fs::Permissions::from_mode(0o500))
            .map_err(|_| NativeImageError::Storage)?;
    }
    staged
        .as_file()
        .sync_all()
        .map_err(|_| NativeImageError::Storage)?;
    match staged.persist_noclobber(&destination) {
        Ok(_) => {}
        Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => {
            verify_retained(&destination, expected, max_bytes)?;
        }
        Err(_) => return Err(NativeImageError::Storage),
    }
    sync_directory(directory)
}

fn sync_directory(_directory: &Path) -> Result<(), NativeImageError> {
    #[cfg(unix)]
    File::open(_directory)
        .and_then(|directory| directory.sync_all())
        .map_err(|_| NativeImageError::Storage)?;
    Ok(())
}

#[cfg(test)]
#[path = "native_image_retention_tests.rs"]
mod tests;
