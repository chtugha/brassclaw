//! Immutable original queue/subject seals. No work claim, approval or Tool grant.
use super::{Reference, RetainedReviewSubmission, SubmissionStoreError, database, hex};
use crate::association_contract::ComponentRevisionRef;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio_postgres::Transaction;
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    format: String,
    queue_id: Uuid,
    submission_id: Uuid,
    subject_checksum: String,
    candidate: Reference,
    base: Option<Reference>,
    component_bytes: String,
    queue_bytes: String,
    reviewed_bytes: String,
}

// /2 stores an identical reviewed carrier once. A JSON null explicitly refers
// to component_bytes; an absent field is invalid. The expanded in-memory value
// and every native projection check remain the same as the historical /1.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StoredBinding {
    format: String,
    queue_id: Uuid,
    submission_id: Uuid,
    subject_checksum: String,
    candidate: Reference,
    base: Option<Reference>,
    component_bytes: String,
    queue_bytes: String,
    #[serde(deserialize_with = "required_reviewed_bytes")]
    reviewed_bytes: Option<String>,
}

fn required_reviewed_bytes<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    Option::<String>::deserialize(deserializer)
}

fn decode_binding(bytes: &str) -> Result<Binding, SubmissionStoreError> {
    let stored: StoredBinding =
        serde_json::from_str(bytes).map_err(|_| SubmissionStoreError::Invalid)?;
    let reviewed_bytes = match (stored.format.as_str(), stored.reviewed_bytes) {
        ("component-review-queue-binding/1", Some(reviewed))
        | ("component-review-queue-binding/2", Some(reviewed)) => reviewed,
        ("component-review-queue-binding/2", None) => stored.component_bytes.clone(),
        _ => return Err(SubmissionStoreError::Invalid),
    };
    Ok(Binding {
        format: stored.format,
        queue_id: stored.queue_id,
        submission_id: stored.submission_id,
        subject_checksum: stored.subject_checksum,
        candidate: stored.candidate,
        base: stored.base,
        component_bytes: stored.component_bytes,
        queue_bytes: stored.queue_bytes,
        reviewed_bytes,
    })
}

/// The unchanged original occupies two string fields in the existing /1 wire
/// contract. Escape that string once, then let Serde copy its own encoded value
/// into both fields. RawValue is created by Serde here, never from caller JSON.
/// Overlay bindings keep the ordinary serializer, and historical readers still
/// compare against the original Binding serializer.
fn encode_binding(binding: &Binding) -> Result<String, serde_json::Error> {
    if binding.format == "component-review-queue-binding/2" {
        #[derive(Serialize)]
        struct CompactBinding<'a> {
            format: &'a str,
            queue_id: Uuid,
            submission_id: Uuid,
            subject_checksum: &'a str,
            candidate: &'a Reference,
            base: Option<&'a Reference>,
            component_bytes: &'a str,
            queue_bytes: &'a str,
            reviewed_bytes: Option<&'a str>,
        }
        return serde_json::to_string(&CompactBinding {
            format: &binding.format,
            queue_id: binding.queue_id,
            submission_id: binding.submission_id,
            subject_checksum: &binding.subject_checksum,
            candidate: &binding.candidate,
            base: binding.base.as_ref(),
            component_bytes: &binding.component_bytes,
            queue_bytes: &binding.queue_bytes,
            reviewed_bytes: (binding.component_bytes != binding.reviewed_bytes)
                .then_some(binding.reviewed_bytes.as_str()),
        });
    }
    if binding.component_bytes != binding.reviewed_bytes {
        return serde_json::to_string(binding);
    }
    #[derive(Serialize)]
    struct OriginalBinding<'a> {
        format: &'a str,
        queue_id: Uuid,
        submission_id: Uuid,
        subject_checksum: &'a str,
        candidate: &'a Reference,
        base: Option<&'a Reference>,
        component_bytes: &'a serde_json::value::RawValue,
        queue_bytes: &'a str,
        reviewed_bytes: &'a serde_json::value::RawValue,
    }
    let original = serde_json::value::to_raw_value(&binding.component_bytes)?;
    serde_json::to_string(&OriginalBinding {
        format: &binding.format,
        queue_id: binding.queue_id,
        submission_id: binding.submission_id,
        subject_checksum: &binding.subject_checksum,
        candidate: &binding.candidate,
        base: binding.base.as_ref(),
        component_bytes: &original,
        queue_bytes: &binding.queue_bytes,
        reviewed_bytes: &original,
    })
}

/// Private construction requires immutable readback and complete subject checks.
/// Historical reads work after Q2 removes the mutable queue.
pub struct RetainedQueueReview {
    binding: Binding,
    bytes: String,
    checksum: String,
}
impl RetainedQueueReview {
    pub fn submission_id(&self) -> Uuid {
        self.binding.submission_id
    }
    pub fn queue_id(&self) -> Uuid {
        self.binding.queue_id
    }
    pub fn subject_checksum(&self) -> &str {
        &self.binding.subject_checksum
    }
    pub fn checksum(&self) -> &str {
        &self.checksum
    }
    pub fn component_bytes(&self) -> &str {
        &self.binding.component_bytes
    }
    pub fn queue_bytes(&self) -> &str {
        &self.binding.queue_bytes
    }
    pub fn candidate(&self) -> Result<ComponentRevisionRef, SubmissionStoreError> {
        self.binding.candidate.parsed()
    }
    pub fn require_subject(
        &self,
        subject: &super::RetainedValidatorSubject,
    ) -> Result<(), SubmissionStoreError> {
        if self.submission_id() != subject.submission_id()
            || self.subject_checksum() != subject.subject_checksum()
        {
            return Err(SubmissionStoreError::Conflict);
        }
        Ok(())
    }
}
fn root(
    subject: &RetainedReviewSubmission,
    component: Uuid,
) -> Result<(ComponentRevisionRef, Option<ComponentRevisionRef>), SubmissionStoreError> {
    if subject.candidate.uuid == component {
        return Ok((subject.candidate, subject.base));
    }
    subject
        .function_partner
        .filter(|p| p.changed && p.reference.uuid == component)
        .map(|p| (p.reference, p.base))
        .ok_or(SubmissionStoreError::Invalid)
}

/// Retain only captures taken under queue-before-component locks in this same
/// author transaction. The DB independently compares the real subject and rows.
pub async fn retain_in_transaction(
    tx: &Transaction<'_>,
    subject: &RetainedReviewSubmission,
    queue_id: Uuid,
    component: Uuid,
    component_bytes: String,
    queue_bytes: String,
    reviewed_bytes: String,
) -> Result<RetainedQueueReview, SubmissionStoreError> {
    let (candidate, base) = root(subject, component)?;
    let mut binding = Binding {
        format: "component-review-queue-binding/2".into(),
        queue_id,
        submission_id: subject.id,
        subject_checksum: subject.checksum.clone(),
        candidate: candidate.into(),
        base: base.map(Into::into),
        component_bytes,
        queue_bytes,
        reviewed_bytes,
    };
    if let Some(existing) = read_in_transaction(tx, queue_id).await? {
        // An identical retry retains its original format, bytes and checksum.
        // Only new originals use /2; no migration rewrites a historical seal.
        binding.format.clone_from(&existing.binding.format);
        let bytes = encode_binding(&binding).map_err(|_| SubmissionStoreError::Invalid)?;
        let checksum = hex(Sha256::digest(bytes.as_bytes()).into());
        if existing.bytes != bytes || existing.checksum != checksum {
            return Err(SubmissionStoreError::Conflict);
        }
        return Ok(existing);
    }
    let bytes = encode_binding(&binding).map_err(|_| SubmissionStoreError::Invalid)?;
    let checksum = hex(Sha256::digest(bytes.as_bytes()).into());
    // The INSERT trigger checks the complete actual subject/queue/component
    // projection under the same locks. Its CHECK constraint independently hashes
    // the stored bytes and rejects a different checksum. Read back these stored
    // identities/checksum, rather than echoing the potentially large
    // escaped seal across the wire and decoding/encoding it again. Existing
    // originals still use the full strict reader above. This value remains
    // transactional: deferred completeness guards and COMMIT belong to the caller.
    let stored = tx.query_one("INSERT INTO reborn_component_review_queue_bindings(queue_id,submission_id,component_id,binding_bytes,checksum) VALUES($1,$2,$3,$4,$5)
        RETURNING queue_id,submission_id,component_id,checksum",
        &[&queue_id,&subject.id,&component,&bytes,&checksum]).await.map_err(database)?;
    if stored.get::<_, Uuid>(0) != queue_id
        || stored.get::<_, Uuid>(1) != subject.id
        || stored.get::<_, Uuid>(2) != component
        || stored.get::<_, &str>(3) != checksum
    {
        return Err(SubmissionStoreError::Invalid);
    }
    require_request_membership(tx, &binding, subject).await?;
    Ok(RetainedQueueReview {
        binding,
        bytes,
        checksum,
    })
}

async fn require_request_membership(
    tx: &Transaction<'_>,
    binding: &Binding,
    subject: &RetainedReviewSubmission,
) -> Result<(), SubmissionStoreError> {
    let expected = if subject.function_partner.is_some_and(|p| p.changed) {
        2_i64
    } else {
        1_i64
    };
    let request=tx.query_opt("SELECT queue_ids, (SELECT count(*) FROM reborn_component_review_queue_bindings WHERE submission_id=$1) FROM reborn_component_review_queue_requests WHERE submission_id=$1",&[&binding.submission_id]).await.map_err(database)?
        .ok_or(SubmissionStoreError::Invalid)?;
    let targets: Vec<Uuid> = request.get(0);
    // During an author transaction the second changed-root binding is not yet
    // inserted. Final callers require the complete set through the deferred DB
    // constraint at commit; this reader still verifies exact original membership.
    if !targets.contains(&binding.queue_id)
        || targets.len() as i64 != expected
        || request.get::<_, i64>(1) > expected
    {
        return Err(SubmissionStoreError::Invalid);
    }

    Ok(())
}

/// Read the original operation, including after queue removal. Current-state
/// CAS is intentionally separate and mandatory for every queue mutation.
pub async fn read_in_transaction(
    tx: &Transaction<'_>,
    queue_id: Uuid,
) -> Result<Option<RetainedQueueReview>, SubmissionStoreError> {
    super::require_snapshot(tx).await?;
    read_with_subject(tx, queue_id, None).await
}

/// Reuse this owner's fully checked original from the same open transaction.
/// The queue seal still receives every identity, canonical-byte, checksum,
/// membership and actual projection check; this only avoids restoring the same
/// retained component graph a second time during an identical retry.
pub async fn read_from_checked_in_transaction(
    tx: &Transaction<'_>,
    queue_id: Uuid,
    checked: &super::CheckedReviewSubmission<'_, '_>,
) -> Result<Option<RetainedQueueReview>, SubmissionStoreError> {
    checked.require_transaction(tx)?;
    read_with_subject(tx, queue_id, Some(checked.subject())).await
}

async fn read_with_subject(
    tx: &Transaction<'_>,
    queue_id: Uuid,
    checked: Option<&RetainedReviewSubmission>,
) -> Result<Option<RetainedQueueReview>, SubmissionStoreError> {
    let Some(row)=tx.query_opt("SELECT submission_id,component_id,binding_bytes,checksum FROM reborn_component_review_queue_bindings WHERE queue_id=$1",&[&queue_id]).await.map_err(database)? else {return Ok(None)};
    let bytes: String = row.get(2);
    let checksum: String = row.get(3);
    // This host-generated seal contains multiple escaped copies of already
    // validated inputs and unbounded legacy row fields. Applying revision or
    // snapshot byte/node quotas to that expansion rejects legal originals.
    // Serde's struct rejects duplicate/unknown fields; PostgreSQL TEXT and the
    // existing ingress/revision owners remain the technical transport limits.
    let binding = decode_binding(&bytes)?;
    let restored;
    let subject = match checked {
        Some(subject) => subject,
        None => {
            restored =
                super::PgReviewSubmissionStore::read_in_transaction(tx, binding.submission_id)
                    .await?
                    .ok_or(SubmissionStoreError::Invalid)?;
            &restored
        }
    };
    if binding.submission_id != subject.id {
        return Err(SubmissionStoreError::Invalid);
    }
    let (candidate, base) = root(subject, row.get(1))?;
    require_request_membership(tx, &binding, subject).await?;

    if encode_binding(&binding).map_err(|_| SubmissionStoreError::Invalid)? != bytes
        || binding.queue_id != queue_id
        || binding.submission_id != row.get::<_, Uuid>(0)
        || binding.subject_checksum != subject.checksum
        || binding.candidate.parsed()? != candidate
        || binding.base.as_ref().map(Reference::parsed).transpose()? != base
        || checksum != hex(Sha256::digest(bytes.as_bytes()).into())
    {
        return Err(SubmissionStoreError::Invalid);
    }
    // Recheck the projection against actual retained revision bytes, not JSON
    // supplied by the binding caller. All remaining v3 metadata stays in subject.
    let document = subject.snapshot.revisions()[&candidate.uuid]
        .draft()
        .document();
    let class = i16::try_from(candidate.class_code).map_err(|_| SubmissionStoreError::Invalid)?;
    let reviewed = agreement_document(document, &binding.reviewed_bytes)?;
    let row = tx
        .query_one(
            "SELECT review_queue_agrees($1::smallint,$2::jsonb,$3::jsonb)",
            &[&class, document, &reviewed],
        )
        .await
        .map_err(database)?;
    if row.get::<_, Option<bool>>(0) != Some(true) {
        return Err(SubmissionStoreError::Invalid);
    }
    Ok(Some(RetainedQueueReview {
        binding,
        bytes,
        checksum,
    }))
}

fn agreement_document(
    document: &serde_json::Value,
    reviewed_bytes: &str,
) -> Result<serde_json::Value, SubmissionStoreError> {
    let mut reviewed: serde_json::Value =
        serde_json::from_str(reviewed_bytes).map_err(|_| SubmissionStoreError::Invalid)?;
    // review_queue_agrees requires every class field in document, then compares
    // those fields and every other key shared with document (V232). Additional
    // actual-only fields cannot affect that predicate. Keep the same full JSON
    // decoder/refusals and all shared keys, including arbitrary metadata; avoid
    // re-encoding/transferring large derived caches absent from the revision.
    // The complete seal, canonical bytes and whole-byte hash remain above.
    if let (Some(expected), Some(actual)) = (document.as_object(), reviewed.as_object_mut()) {
        actual.retain(|key, _| expected.contains_key(key));
    }
    Ok(reviewed)
}

#[cfg(test)]
mod encoding_tests {
    use super::*;

    #[test]
    fn agreement_preserves_every_shared_value_and_original_json_refusal() {
        let document = serde_json::json!({"content":"original", "extra":null,
            "nested":{"values":[1,null,"quoted\\\"value"]}});
        let actual = serde_json::json!({"content":"changed", "extra":false,
            "nested":{"values":[2,null,"different"]},
            "formatted_content":"derived\\\"cache".repeat(32_768)});
        let bytes = actual.to_string();
        let compared = agreement_document(&document, &bytes).unwrap();
        assert_eq!(
            compared,
            serde_json::json!({"content":"changed", "extra":false,
            "nested":{"values":[2,null,"different"]}})
        );
        assert!(compared.to_string().len() * 100 < bytes.len());
        // Missing and null stay distinct; a class field absent from the actual
        // carrier is not supplied from the expected revision.
        assert_eq!(
            agreement_document(&document, "{}").unwrap(),
            serde_json::json!({})
        );
        for raw in ["null", "[]", "1", "\"scalar\""] {
            let value: serde_json::Value = serde_json::from_str(raw).unwrap();
            assert_eq!(agreement_document(&document, raw).unwrap(), value);
            assert_eq!(agreement_document(&value, &bytes).unwrap(), actual);
        }
        for invalid in ["", "{", "{} trailing", "{\"ignored\":1e999}"] {
            assert!(agreement_document(&document, invalid).is_err());
        }
    }

    #[test]
    fn original_and_overlay_bindings_preserve_exact_historical_wire_bytes() {
        let controls: String = (0_u8..=31).map(char::from).collect();
        let escaped = format!("{controls}é猫\\\"\n\r\t}}],\"candidate\":null");
        let large = escaped.repeat(32_768);
        for component in ["", "null", escaped.as_str(), large.as_str()] {
            for reviewed in [component, "a different overlay"] {
                for has_base in [false, true] {
                    let candidate = Reference {
                        uuid: Uuid::from_u128(1),
                        class_code: 22,
                        version: 2,
                        checksum: "ab".repeat(32),
                    };
                    let binding = Binding {
                        format: "component-review-queue-binding/1".into(),
                        queue_id: Uuid::from_u128(2),
                        submission_id: Uuid::from_u128(3),
                        subject_checksum: "cd".repeat(32),
                        base: has_base.then(|| candidate.clone()),
                        candidate,
                        component_bytes: component.into(),
                        queue_bytes: escaped.clone(),
                        reviewed_bytes: reviewed.into(),
                    };
                    let original = serde_json::to_string(&binding).unwrap();
                    let encoded = encode_binding(&binding).unwrap();
                    assert_eq!(encoded, original);
                    let decoded: Binding = serde_json::from_str(&encoded).unwrap();
                    assert_eq!(decoded.component_bytes, component);
                    assert_eq!(decoded.reviewed_bytes, reviewed);
                    assert_eq!(decoded.queue_bytes, escaped);
                    assert_eq!(decoded.candidate.uuid, Uuid::from_u128(1));
                    assert_eq!(decoded.base.is_some(), has_base);
                    assert_eq!(
                        Sha256::digest(encoded.as_bytes()),
                        Sha256::digest(original.as_bytes())
                    );
                    let mut compact = binding;
                    compact.format = "component-review-queue-binding/2".into();
                    let compact_bytes = encode_binding(&compact).unwrap();
                    let decoded = decode_binding(&compact_bytes).unwrap();
                    assert_eq!(decoded.component_bytes, component);
                    assert_eq!(decoded.reviewed_bytes, reviewed);
                    assert_eq!(decoded.queue_bytes, escaped);
                    assert_eq!(encode_binding(&decoded).unwrap(), compact_bytes);
                    assert_eq!(decoded.candidate.uuid, Uuid::from_u128(1));
                    assert_eq!(decoded.base.is_some(), has_base);
                    if component == reviewed && component.len() > 1024 {
                        assert!(compact_bytes.len() < encoded.len());
                        assert!(
                            serde_json::from_str::<serde_json::Value>(&compact_bytes).unwrap()
                                ["reviewed_bytes"]
                                .is_null()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn compact_binding_requires_explicit_reference_and_strict_original_fields() {
        let binding = Binding {
            format: "component-review-queue-binding/2".into(),
            queue_id: Uuid::from_u128(2),
            submission_id: Uuid::from_u128(3),
            subject_checksum: "cd".repeat(32),
            candidate: Reference {
                uuid: Uuid::from_u128(1),
                class_code: 22,
                version: 2,
                checksum: "ab".repeat(32),
            },
            base: None,
            component_bytes: "exact original".into(),
            queue_bytes: "exact queue".into(),
            reviewed_bytes: "exact original".into(),
        };
        let bytes = encode_binding(&binding).unwrap();
        let value: serde_json::Value = serde_json::from_str(&bytes).unwrap();
        for field in ["reviewed_bytes", "component_bytes", "candidate"] {
            let mut missing = value.clone();
            missing.as_object_mut().unwrap().remove(field);
            assert!(decode_binding(&missing.to_string()).is_err(), "{field}");
        }
        for invalid in [
            serde_json::json!({}),
            serde_json::json!(1),
            serde_json::json!(true),
        ] {
            let mut malformed = value.clone();
            malformed["reviewed_bytes"] = invalid;
            assert!(decode_binding(&malformed.to_string()).is_err());
        }
        let mut legacy_null = value.clone();
        legacy_null["format"] = serde_json::json!("component-review-queue-binding/1");
        assert!(decode_binding(&legacy_null.to_string()).is_err());
        let mut unknown = value;
        unknown["extra"] = serde_json::Value::Null;
        assert!(decode_binding(&unknown.to_string()).is_err());
        let duplicate = bytes.replacen('{', "{\"reviewed_bytes\":null,", 1);
        assert!(decode_binding(&duplicate).is_err());
    }
}
