//! Build-output custody for pgvector. Shared with the real filesystem tests.

use std::io::Read;
use std::path::Path;

use sha2::{Digest, Sha256};

/// Length framing keeps different command/environment inputs unambiguous.
pub(crate) fn fingerprint(parts: &[&[u8]]) -> String {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update((part.len() as u64).to_le_bytes());
        hash.update(part);
    }
    hex::encode(hash.finalize())
}

pub(crate) fn file_digest(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let length = file.read(&mut buffer)?;
        if length == 0 {
            break;
        }
        hash.update(&buffer[..length]);
    }
    Ok(hex::encode(hash.finalize()))
}

/// A nonempty archive alone cannot establish its input/ABI identity.
pub(crate) fn is_current(archive: &Path, record: &Path, input: &str) -> bool {
    let Ok(actual) = file_digest(archive) else {
        return false;
    };
    std::fs::read_to_string(record).is_ok_and(|value| value == format!("{input}\n{actual}\n"))
}

/// Publish the receipt only after the actual output has been finished.
pub(crate) fn record(archive: &Path, receipt: &Path, input: &str) -> std::io::Result<()> {
    let actual = file_digest(archive)?;
    let pending = receipt.with_extension("pending");
    std::fs::write(&pending, format!("{input}\n{actual}\n"))?;
    std::fs::rename(pending, receipt)
}
