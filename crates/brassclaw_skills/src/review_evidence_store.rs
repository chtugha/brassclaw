//! Bounded reads of the original V102 evidence profile. Resource/integrity
//! checks only: these bytes are not approval, provenance or execution evidence.
use crate::component_revision::REVISION_LIMITS;
use tokio_postgres::Transaction;
use uuid::Uuid;

#[derive(thiserror::Error)]
pub enum EvidenceReadError {
    #[error("component evidence database read failed")]
    Database(#[source] tokio_postgres::Error),
    #[error("component evidence requires its original captured reader")]
    CapturedProfile,
    #[error("component evidence exceeds its historical reader capacity")]
    Capacity,
    #[error("component evidence original integrity differs")]
    Integrity,
}
impl std::fmt::Debug for EvidenceReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}

/// Existing closed installation/association readers consume their historical
/// profile only. Authenticate the small header before copying a whole record.
/// A present unsupported profile is an error, never a missing original that
/// would authorize requalification. Callers still authenticate their own scope.
pub async fn read_legacy_in_transaction(
    tx: &Transaction<'_>,
    id: Uuid,
    max_bytes: usize,
) -> Result<Option<(String, String)>, EvidenceReadError> {
    let Some(header)=tx.query_opt("SELECT octet_length(evidence_bytes),preparation_bytes IS NULL AND preparation_checksum IS NULL,
        CASE WHEN octet_length(checksum)=64 THEN checksum END FROM reborn_component_review_evidence WHERE evidence_id=$1",&[&id])
        .await.map_err(EvidenceReadError::Database)? else {return Ok(None);};
    if !header.get::<_, bool>(1) {
        return Err(EvidenceReadError::CapturedProfile);
    }
    let length = header.get::<_, i32>(0);
    let size = usize::try_from(length).map_err(|_| EvidenceReadError::Integrity)?;
    if size == 0 || size > max_bytes.min(REVISION_LIMITS.max_bytes) {
        return Err(EvidenceReadError::Capacity);
    }
    let checksum = header
        .get::<_, Option<String>>(2)
        .ok_or(EvidenceReadError::Integrity)?;
    let row=tx.query_opt("SELECT evidence_bytes FROM reborn_component_review_evidence WHERE evidence_id=$1 AND octet_length(evidence_bytes)=$2",&[&id,&length])
        .await.map_err(EvidenceReadError::Database)?.ok_or(EvidenceReadError::Integrity)?;
    let bytes: String = row.get(0);
    use sha2::{Digest, Sha256};
    if format!("{:x}", Sha256::digest(bytes.as_bytes())) != checksum {
        return Err(EvidenceReadError::Integrity);
    }
    Ok(Some((bytes, checksum)))
}
