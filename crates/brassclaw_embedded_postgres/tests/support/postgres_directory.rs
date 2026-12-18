//! Never delete a possibly live test cluster during unwinding or failed cleanup.

use std::path::Path;

pub(crate) struct PostgresDirectory(Option<tempfile::TempDir>);

impl PostgresDirectory {
    pub(crate) fn new() -> std::io::Result<Self> {
        tempfile::tempdir().map(|directory| Self(Some(directory)))
    }

    pub(crate) fn path(&self) -> &Path {
        self.0.as_ref().expect("owned test directory").path()
    }
}

impl Drop for PostgresDirectory {
    fn drop(&mut self) {
        if let Some(directory) = self.0.take()
            && (std::thread::panicking() || directory.path().join("data/postmaster.pid").exists())
        {
            let path = directory.keep();
            eprintln!(
                "PostgreSQL test resources preserved for inspection: {}",
                path.display()
            );
        }
    }
}
