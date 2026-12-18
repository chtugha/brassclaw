//! Neutral correlation for a later validator phase in the existing Work owner.
//! Domain qualification, original inputs and admission stay in Composition.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Only currently supported later phases have a wire identity. Original
/// structural Work retains its historical variant and submission/run IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrivateValidatorPhase {
    Q1,
}
impl PrivateValidatorPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Q1 => "q1",
        }
    }
}

/// Stable correlation only, never evidence or dispatch permission. The domain
/// owner authenticates the positive preparation binding before admitting Work.
///
/// Framing: UTF-8 `validator-phase-work/1:` + 16 raw submission UUID bytes +
/// UTF-8 `:` + phase + `:` + 32 raw qualification-binding SHA-256 bytes. Take
/// the first16 digest bytes and set custom UUIDv8/RFC variant bits. PostgreSQL
/// checks the same byte framing; no uuid-ossp or platform string encoding.
pub fn validator_phase_work_id(
    submission: Uuid,
    phase: PrivateValidatorPhase,
    qualification_checksum: [u8; 32],
) -> Uuid {
    let mut digest = Sha256::new();
    digest.update(b"validator-phase-work/1:");
    digest.update(submission.as_bytes());
    digest.update(b":");
    digest.update(phase.as_str().as_bytes());
    digest.update(b":");
    digest.update(qualification_checksum);
    let hash = digest.finalize();
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&hash[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x80;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Uuid::from_bytes(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identity_matches_independent_sha256_framing_vectors_and_keeps_originals_distinct() {
        let submission = Uuid::parse_str("00112233-4455-6677-8899-aabbccddeeff").unwrap();
        for (checksum, expected) in [
            ([0; 32], "8729f222-7b41-8a18-8eb7-8a0675e3ef85"),
            ([0xab; 32], "ff5bed23-d807-854b-aea0-6b37cac62639"),
        ] {
            let actual = validator_phase_work_id(submission, PrivateValidatorPhase::Q1, checksum);
            assert_eq!(actual, Uuid::parse_str(expected).unwrap());
            assert_ne!(actual, submission, "original Work ID remains separate");
        }
        assert!(serde_json::from_str::<PrivateValidatorPhase>("\"original\"").is_err());
        assert!(serde_json::from_str::<PrivateValidatorPhase>("\"q2\"").is_err());
        assert_eq!(
            serde_json::to_string(&PrivateValidatorPhase::Q1).unwrap(),
            "\"q1\""
        );
    }
}
