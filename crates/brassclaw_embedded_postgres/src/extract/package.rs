//! Private filesystem publication for one exact embedded native installation.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};

const READY: &str = ".brassclaw-postgres-installation";

#[derive(Debug)]
enum Member {
    Directory,
    File {
        size: u64,
        digest: [u8; 32],
        executable: u32,
    },
    Symlink(PathBuf),
    Hardlink(PathBuf),
}

pub(super) struct Package {
    members: BTreeMap<PathBuf, Member>,
    top: PathBuf,
    identity: String,
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn relative(path: &Path, top: Option<&Path>) -> io::Result<PathBuf> {
    let mut parts = path.components();
    if let Some(top) = top
        && parts.next() != Some(Component::Normal(top.as_os_str()))
    {
        return Err(invalid(format!(
            "Unexpected archive root: {}",
            path.display()
        )));
    }
    let mut result = PathBuf::new();
    for part in parts {
        match part {
            Component::Normal(value) => result.push(value),
            _ => {
                return Err(invalid(format!(
                    "Unsafe archive member: {}",
                    path.display()
                )));
            }
        }
    }
    if result == Path::new(READY) {
        return Err(invalid("Archive conflicts with installation marker"));
    }
    Ok(result)
}

fn checked_link(parent: &Path, target: &Path) -> io::Result<PathBuf> {
    let mut result = parent.to_path_buf();
    for part in target.components() {
        match part {
            Component::Normal(value) => result.push(value),
            Component::CurDir => {}
            Component::ParentDir if result.pop() => {}
            _ => {
                return Err(invalid(format!(
                    "Escaping archive link: {}",
                    target.display()
                )));
            }
        }
    }
    Ok(result)
}

fn hash_reader(reader: &mut impl Read) -> io::Result<(u64, [u8; 32])> {
    let mut hash = Sha256::new();
    let mut size = 0u64;
    let mut buffer = [0; 65536];
    loop {
        let length = reader.read(&mut buffer)?;
        if length == 0 {
            break;
        }
        size = size
            .checked_add(length as u64)
            .ok_or_else(|| invalid("Archive length overflow"))?;
        hash.update(&buffer[..length]);
    }
    Ok((size, hash.finalize().into()))
}

impl Package {
    /// Stream trusted embedded originals once; retain only file metadata/hashes,
    /// not another uncompressed copy of the native installation in memory.
    pub(super) fn new(
        pg: &[u8],
        extension: &[u8],
        top: &Path,
        identity: String,
    ) -> io::Result<Self> {
        let mut package = Self {
            members: BTreeMap::new(),
            top: top.to_path_buf(),
            identity,
        };
        package.read_members(pg, Some(top))?;
        package.read_members(extension, None)?;
        let paths: Vec<_> = package.members.keys().cloned().collect();
        for path in paths {
            for parent in path
                .ancestors()
                .skip(1)
                .take_while(|path| !path.as_os_str().is_empty())
            {
                match package.members.entry(parent.to_path_buf()) {
                    std::collections::btree_map::Entry::Vacant(slot) => {
                        slot.insert(Member::Directory);
                    }
                    std::collections::btree_map::Entry::Occupied(slot)
                        if matches!(slot.get(), Member::Directory) => {}
                    _ => {
                        return Err(invalid(format!(
                            "Non-directory archive parent: {}",
                            parent.display()
                        )));
                    }
                }
            }
        }
        for (path, member) in &package.members {
            if matches!(member, Member::Hardlink(_)) {
                package.file_member(path, &mut BTreeSet::new())?;
            }
        }
        Ok(package)
    }

    fn read_members(&mut self, bytes: &[u8], top: Option<&Path>) -> io::Result<()> {
        let mut archive = tar::Archive::new(GzDecoder::new(bytes));
        for entry in archive.entries()? {
            let mut entry = entry?;
            let path = relative(&entry.path()?, top)?;
            let kind = entry.header().entry_type();
            if path.as_os_str().is_empty() {
                if kind.is_dir() {
                    continue;
                }
                return Err(invalid("Non-directory archive root"));
            }
            let member = if kind.is_dir() {
                Member::Directory
            } else if kind.is_file() {
                let expected_size = entry.size();
                let executable = entry.header().mode()? & 0o111;
                let (size, digest) = hash_reader(&mut entry)?;
                if size != expected_size {
                    return Err(invalid("Truncated archive file"));
                }
                Member::File {
                    size,
                    digest,
                    executable,
                }
            } else if kind.is_symlink() {
                let target = entry
                    .link_name()?
                    .ok_or_else(|| invalid("Missing symlink target"))?
                    .into_owned();
                checked_link(path.parent().unwrap_or(Path::new("")), &target)?;
                Member::Symlink(target)
            } else if kind.is_hard_link() {
                let target = entry
                    .link_name()?
                    .ok_or_else(|| invalid("Missing hardlink target"))?
                    .into_owned();
                Member::Hardlink(relative(&target, top)?)
            } else {
                return Err(invalid(format!(
                    "Unsupported archive member: {}",
                    path.display()
                )));
            };
            if let Some(previous) = self.members.insert(path.clone(), member)
                && !matches!(
                    (previous, self.members.get(&path)),
                    (Member::Directory, Some(Member::Directory))
                )
            {
                return Err(invalid(format!(
                    "Conflicting archive member: {}",
                    path.display()
                )));
            }
        }
        Ok(())
    }

    fn file_member<'a>(
        &'a self,
        path: &Path,
        seen: &mut BTreeSet<PathBuf>,
    ) -> io::Result<&'a Member> {
        if !seen.insert(path.to_path_buf()) {
            return Err(invalid("Cyclic archive hardlink"));
        }
        match self.members.get(path) {
            Some(member @ Member::File { .. }) => Ok(member),
            Some(Member::Hardlink(target)) => self.file_member(target, seen),
            _ => Err(invalid(format!(
                "Invalid archive hardlink target: {}",
                path.display()
            ))),
        }
    }

    fn verify(&self, root: &Path, ready: bool, synchronize: bool) -> io::Result<()> {
        if !fs::symlink_metadata(root)?.file_type().is_dir() {
            return Err(invalid("Installation root is not a real directory"));
        }
        let canonical = fs::canonicalize(root)?;
        for (relative, member) in &self.members {
            let path = root.join(relative);
            let metadata = fs::symlink_metadata(&path)?;
            match member {
                Member::Directory if metadata.file_type().is_dir() => {}
                Member::Symlink(target) if metadata.file_type().is_symlink() => {
                    if fs::read_link(&path)?.as_os_str() != target.as_os_str()
                        || !fs::canonicalize(&path)?.starts_with(&canonical)
                    {
                        return Err(invalid(format!(
                            "Changed/escaping installed link: {}",
                            relative.display()
                        )));
                    }
                }
                Member::File { .. } | Member::Hardlink(_) if metadata.file_type().is_file() => {
                    let Member::File {
                        size,
                        digest,
                        executable,
                    } = self.file_member(relative, &mut BTreeSet::new())?
                    else {
                        return Err(invalid("Hardlink did not resolve to a file"));
                    };
                    if metadata.len() != *size
                        || hash_reader(&mut File::open(&path)?)? != (*size, *digest)
                    {
                        return Err(invalid(format!(
                            "Changed installation bytes: {}",
                            relative.display()
                        )));
                    }
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        let mode = metadata.permissions().mode();
                        if mode & 0o111 != *executable || mode & 0o7000 != 0 {
                            return Err(invalid(format!(
                                "Changed installation mode: {}",
                                relative.display()
                            )));
                        }
                    }
                    #[cfg(not(unix))]
                    let _ = executable;
                    if synchronize {
                        OpenOptions::new().write(true).open(&path)?.sync_all()?;
                    }
                }
                _ => {
                    return Err(invalid(format!(
                        "Changed installation file type: {}",
                        relative.display()
                    )));
                }
            }
        }
        self.verify_no_extra(root, root, ready)?;
        if ready {
            let marker = root.join(READY);
            if !fs::symlink_metadata(&marker)?.file_type().is_file()
                || fs::read_to_string(marker)? != self.identity
            {
                return Err(invalid(
                    "Installation marker does not bind this exact package",
                ));
            }
        }
        Ok(())
    }

    fn verify_no_extra(&self, root: &Path, directory: &Path, ready: bool) -> io::Result<()> {
        for entry in fs::read_dir(directory)? {
            let entry = entry?;
            let path = entry.path();
            let relative = path
                .strip_prefix(root)
                .map_err(|error| invalid(error.to_string()))?;
            if ready && relative == Path::new(READY) {
                continue;
            }
            if !self.members.contains_key(relative) {
                return Err(invalid(format!(
                    "Unexpected installation member: {}",
                    relative.display()
                )));
            }
            if entry.file_type()?.is_dir() {
                self.verify_no_extra(root, &path, ready)?;
            }
        }
        Ok(())
    }

    pub(super) fn install(
        &self,
        destination: &Path,
        pg: &[u8],
        extension: &[u8],
    ) -> io::Result<()> {
        let absolute = std::path::absolute(destination)?;
        let parent = absolute
            .parent()
            .ok_or_else(|| invalid("Installation needs a parent directory"))?;
        let name = absolute
            .file_name()
            .ok_or_else(|| invalid("Installation needs a directory name"))?;
        fs::create_dir_all(parent)?;
        let parent = fs::canonicalize(parent)?;
        let destination = parent.join(name);
        let mut lock_name = std::ffi::OsString::from(".");
        lock_name.push(name);
        lock_name.push(".installation.lock");
        // Permanent inode: never unlink a lock that another installer may hold.
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(parent.join(lock_name))?;
        lock.lock()?;
        let exists = match fs::symlink_metadata(&destination) {
            Ok(metadata) if metadata.file_type().is_dir() => true,
            Ok(_) => return Err(invalid("Installation target is not a real directory")),
            Err(error) if error.kind() == io::ErrorKind::NotFound => false,
            Err(error) => return Err(error),
        };
        if exists && fs::read_dir(&destination)?.next().transpose()?.is_some() {
            return self.verify(&destination, true, false);
        }
        let staging = tempfile::Builder::new()
            .prefix(".postgresql-stage-")
            .tempdir_in(&parent)?;
        unpack(pg, staging.path())?;
        let payload = staging.path().join(&self.top);
        unpack(extension, &payload)?;
        self.verify(&payload, false, true)?;
        let mut marker = File::create_new(payload.join(READY))?;
        marker.write_all(self.identity.as_bytes())?;
        marker.sync_all()?;
        drop(marker);
        #[cfg(unix)]
        synchronize_directories(&payload)?;
        if exists {
            fs::remove_dir(&destination)?;
        } // Empty only; never remove data/files.
        rename_exclusive(&payload, &destination)?;
        #[cfg(unix)]
        File::open(&parent)?.sync_all()?;
        staging.close()?;
        Ok(())
    }
}

fn unpack(bytes: &[u8], destination: &Path) -> io::Result<()> {
    let mut archive = tar::Archive::new(GzDecoder::new(bytes));
    archive.set_preserve_permissions(false); // Do not install setuid/setgid bits.
    archive.set_unpack_xattrs(false);
    // The full index was checked first; tar's unpack_in containment checks
    // additionally protect writes and resolve actual tar hardlinks correctly.
    archive.unpack(destination)
}

#[cfg(unix)]
fn synchronize_directories(root: &Path) -> io::Result<()> {
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            synchronize_directories(&entry.path())?;
        }
    }
    File::open(root)?.sync_all()
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn rename_exclusive(source: &Path, destination: &Path) -> io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let source = std::ffi::CString::new(source.as_os_str().as_bytes())
        .map_err(|error| invalid(error.to_string()))?;
    let destination = std::ffi::CString::new(destination.as_os_str().as_bytes())
        .map_err(|error| invalid(error.to_string()))?;
    // SAFETY: both owned NUL-terminated paths live through the synchronous
    // call; the native no-replace flag prevents clobbering a competing root.
    #[cfg(target_os = "macos")]
    let result =
        unsafe { libc::renamex_np(source.as_ptr(), destination.as_ptr(), libc::RENAME_EXCL) };
    #[cfg(target_os = "linux")]
    let result = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            source.as_ptr(),
            libc::AT_FDCWD,
            destination.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(windows)]
fn rename_exclusive(source: &Path, destination: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW};
    let source: Vec<_> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let destination: Vec<_> = destination
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    if source[..source.len() - 1].contains(&0) || destination[..destination.len() - 1].contains(&0)
    {
        return Err(invalid("NUL in installation path"));
    }
    // SAFETY: owned terminated UTF-16 paths; same-volume stage; deliberately
    // omit REPLACE_EXISTING and COPY_ALLOWED. A competing destination fails.
    let result = unsafe {
        MoveFileExW(
            source.as_ptr(),
            destination.as_ptr(),
            MOVEFILE_WRITE_THROUGH,
        )
    };
    if result != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn rename_exclusive(_source: &Path, _destination: &Path) -> io::Result<()> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "No supported native installation publication for this target",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archive(entries: &[(&str, tar::EntryType, &str, &[u8])]) -> Vec<u8> {
        let output = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut builder = tar::Builder::new(output);
        for (name, kind, link, bytes) in entries {
            let mut header = tar::Header::new_gnu();
            // Deliberately encode hostile raw paths to test the real parser;
            // Header::set_path would reject them before the installation code.
            header.as_mut_bytes()[..name.len()].copy_from_slice(name.as_bytes());
            header.set_entry_type(*kind);
            header.set_size(bytes.len() as u64);
            header.set_mode(0o644);
            if !link.is_empty() {
                header.set_link_name_literal(link.as_bytes()).unwrap();
            }
            header.set_cksum();
            builder.append(&header, *bytes).unwrap();
        }
        builder.into_inner().unwrap().finish().unwrap()
    }

    #[test]
    fn rejects_escape_conflicts_and_unresolved_hardlinks_before_publication() {
        let empty = archive(&[]);
        let cases = [
            archive(&[("pg/../../escape", tar::EntryType::Regular, "", b"data")]),
            archive(&[("/pg/escape", tar::EntryType::Regular, "", b"data")]),
            archive(&[("pg/lib/link", tar::EntryType::Symlink, "../../escape", b"")]),
            archive(&[("pg/lib/link", tar::EntryType::Link, "pg/absent", b"")]),
            archive(&[
                ("pg/file", tar::EntryType::Regular, "", b"one"),
                ("pg/file", tar::EntryType::Regular, "", b"two"),
            ]),
            archive(&[
                ("pg/lib", tar::EntryType::Symlink, "elsewhere", b""),
                ("pg/lib/file", tar::EntryType::Regular, "", b"data"),
            ]),
        ];
        for bytes in cases {
            assert!(
                Package::new(
                    &bytes,
                    &empty,
                    Path::new("pg"),
                    "not-a-runtime-package".to_owned()
                )
                .is_err()
            );
        }
    }

    #[test]
    fn native_publication_never_replaces_a_competing_directory() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        let competing = root.path().join("competing");
        fs::create_dir(&source).unwrap();
        fs::create_dir(&competing).unwrap();
        fs::write(source.join("original"), b"new installation").unwrap();
        fs::write(competing.join("original"), b"existing installation").unwrap();
        assert!(rename_exclusive(&source, &competing).is_err());
        assert_eq!(
            fs::read(competing.join("original")).unwrap(),
            b"existing installation"
        );
        let destination = root.path().join("published");
        rename_exclusive(&source, &destination).unwrap();
        assert_eq!(
            fs::read(destination.join("original")).unwrap(),
            b"new installation"
        );
        assert!(!source.exists());
    }

    #[cfg(unix)]
    #[test]
    fn native_hardlinks_and_contained_symlinks_preserve_data() {
        use std::os::unix::fs::MetadataExt;
        let directory = tempfile::tempdir().unwrap();
        // Actual archive/filesystem operations with plain data, not a fake PG
        // process or evidence of native extension loading.
        let bytes = archive(&[
            (
                "pg/original",
                tar::EntryType::Regular,
                "",
                b"original bytes",
            ),
            ("pg/hard", tar::EntryType::Link, "pg/original", b""),
            ("pg/symbolic", tar::EntryType::Symlink, "original", b""),
        ]);
        let empty = archive(&[]);
        let package = Package::new(
            &bytes,
            &empty,
            Path::new("pg"),
            "filesystem-case".to_owned(),
        )
        .unwrap();
        let root = directory.path().join("installation");
        package.install(&root, &bytes, &empty).unwrap();
        assert_eq!(fs::read(root.join("symbolic")).unwrap(), b"original bytes");
        assert_eq!(
            fs::metadata(root.join("hard")).unwrap().ino(),
            fs::metadata(root.join("original")).unwrap().ino()
        );
        package.install(&root, &bytes, &empty).unwrap();
    }
}
