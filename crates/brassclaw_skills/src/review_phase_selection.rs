//! Passive subsequent review preparations. No value here is a Q1 verdict,
//! qualified review source, dispatch authority or component approval.
use brassclaw_host_api::task_preparation::RetainedPreparation;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio_postgres::Transaction;
use uuid::Uuid;

use super::{
    PgReviewSubmissionStore, Reference, RetainedValidatorSelection, SubmissionStoreError, database,
    hex, verify_program_selection,
};
use crate::{
    review_submission_store::preparation_value_limits,
    validator_components::{ValidatorCoverageDeclaration, ValidatorSubjectKind},
    value_contract::{ContractLimits, strict_json},
};

/// Closed storage identity. Original formats and their historical execution
/// owners remain separate from a proposed later Q1 graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReviewSelectionPhase {
    Original,
    Q1,
}
impl ReviewSelectionPhase {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Q1 => "q1",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PhaseSelection {
    format: String,
    scope: String,
    phase: String,
    submission_id: Uuid,
    subject_checksum: String,
    candidate: Reference,
    validator_selection_bytes: String,
    validator_selection_checksum: String,
    preparation_bytes: String,
    preparation_checksum: String,
}

async fn verify(
    tx: &Transaction<'_>,
    bytes: &str,
    preparation: &RetainedPreparation,
) -> Result<RetainedValidatorSelection, SubmissionStoreError> {
    preparation
        .require_canonical()
        .map_err(|_| SubmissionStoreError::Invalid)?;
    let limits = preparation_value_limits(preparation)?;
    let value: PhaseSelection = serde_json::from_value(
        strict_json(bytes, limits).map_err(|_| SubmissionStoreError::Invalid)?,
    )
    .map_err(|_| SubmissionStoreError::Invalid)?;
    if value.format != "component-validator-selection/4"
        || value.scope != "phase-preparation-only"
        || value.phase != ReviewSelectionPhase::Q1.as_str()
        || value.preparation_bytes != preparation.bytes()
        || value.preparation_checksum != preparation.checksum()
        || value.validator_selection_checksum
            != hex(Sha256::digest(value.validator_selection_bytes.as_bytes()).into())
    {
        return Err(SubmissionStoreError::Invalid);
    }
    let subject = PgReviewSubmissionStore::read_in_transaction(tx, value.submission_id)
        .await?
        .ok_or(SubmissionStoreError::Invalid)?;
    if subject.checksum != value.subject_checksum
        || subject.candidate != value.candidate.parsed()?
    {
        return Err(SubmissionStoreError::Invalid);
    }
    let (selection, snapshot) = verify_program_selection(
        tx,
        &value.validator_selection_bytes,
        subject.candidate.class_code,
        limits,
    )
    .await?;
    let recipe_id = selection["recipe"]["uuid"]
        .as_str()
        .and_then(|value| Uuid::parse_str(value).ok())
        .ok_or(SubmissionStoreError::Invalid)?;
    let recipe = snapshot
        .revisions()
        .get(&recipe_id)
        .ok_or(SubmissionStoreError::Invalid)?;
    let coverage = ValidatorCoverageDeclaration::from_value(
        &recipe.draft().document()["validator_coverage"],
        subject.candidate.class_code,
    )
    .map_err(|_| SubmissionStoreError::Invalid)?;
    if (coverage.subject_kind() == ValidatorSubjectKind::Function)
        != subject.function_partner.is_some()
    {
        return Err(SubmissionStoreError::Invalid);
    }
    Ok(RetainedValidatorSelection {
        phase: ReviewSelectionPhase::Q1,
        preparation: Some(preparation.clone()),
        submission_id: value.submission_id,
        subject_checksum: value.subject_checksum,
        bytes: bytes.to_owned(),
        validator_bytes: value.validator_selection_bytes,
        selection,
        snapshot,
        qualification: None,
        parsing_limits: limits,
    })
}

/// Store a subsequent passive phase with its actual acknowledged capture.
/// Original formats must use the original-only API. Commit acknowledgement and
/// connection custody belong to the caller's existing transaction owner.
pub async fn retain_phase_in_transaction(
    tx: &Transaction<'_>,
    phase: ReviewSelectionPhase,
    bytes: &str,
    preparation: &RetainedPreparation,
) -> Result<(), SubmissionStoreError> {
    if phase != ReviewSelectionPhase::Q1 {
        return Err(SubmissionStoreError::Invalid);
    }
    let checked = verify(tx, bytes, preparation).await?;
    let checksum = hex(Sha256::digest(bytes.as_bytes()).into());
    let id = checked.submission_id;
    tx.execute("INSERT INTO reborn_component_validator_selections(submission_id,phase,selection_bytes,checksum)
        VALUES($1,$2,$3,$4) ON CONFLICT(submission_id,phase) DO NOTHING",
        &[&id, &phase.as_str(), &bytes, &checksum]).await.map_err(database)?;
    let row = tx.query_one("SELECT selection_bytes,checksum FROM reborn_component_validator_selections WHERE submission_id=$1 AND phase=$2",
        &[&id, &phase.as_str()]).await.map_err(database)?;
    if row.get::<_, String>(0) != bytes || row.get::<_, String>(1) != checksum {
        return Err(SubmissionStoreError::Conflict);
    }
    Ok(())
}

/// Restore the small numeric policy carrier before fetching/decoding the large
/// phase graph, in the same caller snapshot. Today's limits never replace it.
pub async fn read_phase_in_transaction(
    tx: &Transaction<'_>,
    id: Uuid,
    phase: ReviewSelectionPhase,
    legacy_limits: ContractLimits,
) -> Result<Option<RetainedValidatorSelection>, SubmissionStoreError> {
    if phase == ReviewSelectionPhase::Original {
        return super::read_preparation_in_transaction(tx, id, legacy_limits).await;
    }
    PgReviewSubmissionStore::read_review_request_in_transaction(tx, id)
        .await?
        .ok_or(SubmissionStoreError::Invalid)?;
    let maximum = i32::try_from(
        RetainedPreparation::maximum_canonical_bytes()
            .map_err(|_| SubmissionStoreError::Invalid)?,
    )
    .map_err(|_| SubmissionStoreError::Capacity)?;
    let Some(row) = tx.query_opt("SELECT selection_bytes::jsonb->>'format',
        CASE WHEN octet_length(selection_bytes::jsonb->>'preparation_bytes')<=$3 THEN selection_bytes::jsonb->>'preparation_bytes' END,
        CASE WHEN octet_length(selection_bytes::jsonb->>'preparation_checksum')=64 THEN selection_bytes::jsonb->>'preparation_checksum' END
        FROM reborn_component_validator_selections WHERE submission_id=$1 AND phase=$2",
        &[&id, &phase.as_str(), &maximum]).await.map_err(database)? else { return Ok(None) };
    if row.get::<_, &str>(0) != "component-validator-selection/4" {
        return Err(SubmissionStoreError::Invalid);
    }
    let preparation = RetainedPreparation::restore_original(
        row.get::<_, Option<&str>>(1)
            .ok_or(SubmissionStoreError::Invalid)?,
        row.get::<_, Option<&str>>(2)
            .ok_or(SubmissionStoreError::Invalid)?,
    )
    .map_err(|_| SubmissionStoreError::Invalid)?;
    preparation
        .require_canonical()
        .map_err(|_| SubmissionStoreError::Invalid)?;
    let maximum = i64::try_from(preparation_value_limits(&preparation)?.max_bytes)
        .map_err(|_| SubmissionStoreError::Capacity)?;
    let row = tx.query_one("SELECT CASE WHEN octet_length(selection_bytes)<=$3::bigint THEN selection_bytes END,checksum
        FROM reborn_component_validator_selections WHERE submission_id=$1 AND phase=$2",
        &[&id, &phase.as_str(), &maximum]).await.map_err(database)?;
    let bytes: String = row
        .get::<_, Option<String>>(0)
        .ok_or(SubmissionStoreError::Capacity)?;
    if hex(Sha256::digest(bytes.as_bytes()).into()) != row.get::<_, String>(1) {
        return Err(SubmissionStoreError::Invalid);
    }
    let checked = verify(tx, &bytes, &preparation).await?;
    if checked.submission_id != id {
        return Err(SubmissionStoreError::Invalid);
    }
    Ok(Some(checked))
}
