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

/// The unchanged original occupies two string fields in the existing /1 wire
/// contract. Escape that string once, then let Serde copy its own encoded value
/// into both fields. RawValue is created by Serde here, never from caller JSON.
/// Overlay bindings keep the ordinary serializer, and historical readers still
/// compare against the original Binding serializer.
fn encode_binding(binding: &Binding) -> Result<String, serde_json::Error> {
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
    let binding = Binding {
        format: "component-review-queue-binding/1".into(),
        queue_id,
        submission_id: subject.id,
        subject_checksum: subject.checksum.clone(),
        candidate: candidate.into(),
        base: base.map(Into::into),
        component_bytes,
        queue_bytes,
        reviewed_bytes,
    };
    let bytes = encode_binding(&binding).map_err(|_| SubmissionStoreError::Invalid)?;
    let checksum = hex(Sha256::digest(bytes.as_bytes()).into());
    if let Some(existing) = read_in_transaction(tx, queue_id).await? {
        if existing.bytes != bytes || existing.checksum != checksum {
            return Err(SubmissionStoreError::Conflict);
        }
        return Ok(existing);
    }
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
    let Some(row)=tx.query_opt("SELECT submission_id,component_id,binding_bytes,checksum FROM reborn_component_review_queue_bindings WHERE queue_id=$1",&[&queue_id]).await.map_err(database)? else {return Ok(None)};
    let bytes: String = row.get(2);
    let checksum: String = row.get(3);
    // This host-generated seal contains multiple escaped copies of already
    // validated inputs and unbounded legacy row fields. Applying revision or
    // snapshot byte/node quotas to that expansion rejects legal originals.
    // Serde's struct rejects duplicate/unknown fields; PostgreSQL TEXT and the
    // existing ingress/revision owners remain the technical transport limits.
    let binding: Binding =
        serde_json::from_str(&bytes).map_err(|_| SubmissionStoreError::Invalid)?;
    let subject = super::PgReviewSubmissionStore::read_in_transaction(tx, binding.submission_id)
        .await?
        .ok_or(SubmissionStoreError::Invalid)?;
    let (candidate, base) = root(&subject, row.get(1))?;
    require_request_membership(tx, &binding, &subject).await?;

    if serde_json::to_string(&binding).map_err(|_| SubmissionStoreError::Invalid)? != bytes
        || binding.format != "component-review-queue-binding/1"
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
    let row = tx
        .query_one(
            "SELECT review_queue_agrees($1::smallint,$2::jsonb,$3::jsonb)",
            &[
                &class,
                document,
                &serde_json::from_str::<serde_json::Value>(&binding.reviewed_bytes)
                    .map_err(|_| SubmissionStoreError::Invalid)?,
            ],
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

#[cfg(test)]
mod encoding_tests {
    use super::*;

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
                }
            }
        }
    }
}
