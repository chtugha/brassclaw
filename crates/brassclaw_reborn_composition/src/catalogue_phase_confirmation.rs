//! Full Catalogue Q1 consumes its genuine native post-Factory delivery and
//! exact positive checking-profile original. No passive record can issue this.
use super::*;
use crate::catalogue_review_preparation::{QualifiedValidatorPhaseOriginal, read_phase_original};
use std::sync::Arc;

const PHASE_CONFIRMATION_INSERT: &str = "INSERT INTO reborn_component_review_phase_confirmations(submission_id,phase,work_id,delivery_checksum,confirmation_bytes,checksum) VALUES($1,'q1',$2,$3,$4,$5)";

pub(crate) struct CompleteValidatorQ1 {
    original: Arc<QualifiedValidatorPhaseOriginal>,
    delivery: crate::pg_monty_admission::DeliveredPrivateCompletion,
    queues: Vec<Uuid>,
    succeeded: bool,
    errors: Vec<String>,
    record: Value,
    bytes: String,
    checksum: [u8; 32],
}
impl CompleteValidatorQ1 {
    pub(crate) fn original(&self) -> &QualifiedValidatorPhaseOriginal {
        &self.original
    }
    pub(crate) fn bytes(&self) -> &str {
        &self.bytes
    }
    pub(crate) fn checksum(&self) -> [u8; 32] {
        self.checksum
    }
    pub(crate) fn class_code(&self) -> i32 {
        self.original.inputs().class_code()
    }
    pub(crate) fn subject(
        &self,
    ) -> Arc<brassclaw_skills::review_submission_store::RetainedValidatorSubject> {
        self.original.subject()
    }
    pub(crate) fn contains_queue(&self, id: Uuid) -> bool {
        self.queues.contains(&id)
    }
    pub(crate) fn succeeded(&self) -> bool {
        self.succeeded
    }
    pub(crate) fn errors(&self) -> &[String] {
        &self.errors
    }
}
async fn prepare_phase(
    tx: &Transaction<'_>,
    id: Uuid,
    owner: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
) -> Result<Option<CompleteValidatorQ1>, AgentLoopDriverError> {
    let Some(original) = read_phase_original(tx, id, owner)
        .await
        .map_err(|_| invalid())?
    else {
        return Ok(None);
    };
    let Some(context) = original.execution_context(owner).map_err(|_| invalid())? else {
        return Ok(None);
    };
    let Some(delivery) = crate::pg_monty_admission::PgMontyAdmission::read_private_delivery(
        tx,
        original.work_id(),
        &context,
    )
    .await?
    else {
        return Ok(None);
    };
    original
        .require_request(owner, delivery.original().request())
        .map_err(|_| invalid())?;
    let verdict =
        crate::pg_validator_q1_evidence::read_delivered_catalogue_q1(tx, &original, &delivery)
            .await
            .map_err(|_| invalid())?;
    let subject = original.subject();
    let ids: Vec<Uuid> = tx
        .query_one(
            "SELECT queue_ids FROM reborn_component_review_queue_requests WHERE submission_id=$1",
            &[&id],
        )
        .await
        .map_err(database)?
        .get(0);
    if ids.len() != 1 {
        return Err(invalid());
    }
    let mut bindings = Vec::new();
    for queue_id in &ids {
        let binding = queue::read_in_transaction(tx, *queue_id)
            .await
            .map_err(|_| invalid())?
            .ok_or_else(invalid)?;
        binding.require_subject(&subject).map_err(|_| invalid())?;
        bindings.push(json!({"queue_id":queue_id,"checksum":binding.checksum()}));
    }
    let record = json!({"format":"component-review-phase-confirmation/1","scope":original.inputs().confirmation_scope(),
        "submission_id":id,"subject_checksum":subject.subject_checksum(),"phase":"q1",
        "work_id":original.work_id(),"run_id":delivery.original().request().run_id().as_uuid(),
        "delivery_checksum":delivery.checksum(),"phase_selection_checksum":hex::encode(original.selection_checksum()),
        "qualification_checksum":hex::encode(original.binding_checksum()),
        "validator_selection_checksum":hex::encode(Sha256::digest(original.selection().validator_bytes().as_bytes())),
        "evidence_id":verdict.evidence_id,"evidence_checksum":verdict.evidence_checksum,
        "checks_succeeded":verdict.succeeded,"errors":verdict.errors,"queue_bindings":bindings,
        "complete":true,"q1_qualified":verdict.succeeded,"human_q2":false,"activation":false});
    let bytes = serde_json::to_string(&record).map_err(|_| invalid())?;
    brassclaw_skills::value_contract::validate_data_bounds(
        &record,
        brassclaw_skills::component_revision::revision_limits(Some(
            original.preparation().original(),
        ))
        .map_err(|_| invalid())?,
    )
    .map_err(|_| invalid())?;
    let frame = brassclaw_pg::wire_capacity::binary_data_row_bytes(&[Some(bytes.len()), Some(32)])
        .ok_or_else(invalid)?;
    let request = brassclaw_pg::wire_capacity::unnamed_typed_request_bytes(
        PHASE_CONFIRMATION_INSERT.len(),
        &[16, 16, 32, bytes.len(), 32],
    )
    .ok_or_else(invalid)?;
    if u64::try_from(frame.max(request)).map_err(|_| invalid())?
        > original.preparation().policy().max_ipc_frame_bytes
    {
        return Err(invalid());
    }
    let checksum = Sha256::digest(bytes.as_bytes()).into();
    Ok(Some(CompleteValidatorQ1 {
        original,
        delivery,
        queues: ids,
        succeeded: verdict.succeeded,
        errors: verdict.errors,
        record,
        bytes,
        checksum,
    }))
}
async fn read_exact(
    tx: &Transaction<'_>,
    proof: &CompleteValidatorQ1,
) -> Result<bool, AgentLoopDriverError> {
    let id = proof.subject().submission_id();
    let Some(row)=tx.query_opt("SELECT octet_length(confirmation_bytes),checksum FROM reborn_component_review_phase_confirmations WHERE submission_id=$1 AND phase='q1'",
        &[&id]).await.map_err(database)? else {return Ok(false);};
    if usize::try_from(row.get::<_, i32>(0)).ok() != Some(proof.bytes.len())
        || row.get::<_, Vec<u8>>(1).as_slice() != proof.checksum
    {
        return Err(invalid());
    }
    let body=tx.query_one("SELECT confirmation_bytes FROM reborn_component_review_phase_confirmations WHERE submission_id=$1 AND phase='q1' AND octet_length(confirmation_bytes)=$2",
        &[&id,&i32::try_from(proof.bytes.len()).map_err(|_|invalid())?]).await.map_err(database)?;
    if body.get::<_, &str>(0) != proof.bytes {
        return Err(invalid());
    }
    Ok(true)
}
/// Native/history authentication only; no mutable queue required after delivery.
pub(crate) async fn read_checked_phase(
    tx: &Transaction<'_>,
    id: Uuid,
    owner: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
) -> Result<Option<CompleteValidatorQ1>, AgentLoopDriverError> {
    let Some(proof) = prepare_phase(tx, id, owner).await? else {
        return Ok(None);
    };
    if read_exact(tx, &proof).await? {
        Ok(Some(proof))
    } else {
        Ok(None)
    }
}
#[cfg(test)]
pub(crate) async fn read_catalogue_phase(
    tx: &Transaction<'_>,
    id: Uuid,
    owner: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
) -> Result<Option<Value>, AgentLoopDriverError> {
    Ok(read_checked_phase(tx, id, owner)
        .await?
        .map(|proof| proof.record))
}
pub(super) async fn exchange_in_transaction(
    tx: &Transaction<'_>,
    id: Uuid,
    owner: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
    write: bool,
) -> Result<Option<Value>, AgentLoopDriverError> {
    let Some(proof) = prepare_phase(tx, id, owner).await? else {
        return Ok(None);
    };
    if write {
        tx.query_one(
            "SELECT pg_advisory_xact_lock(hashtextextended($1,0))",
            &[&format!("review-phase-confirmation:{id}:q1")],
        )
        .await
        .map_err(database)?;
    }
    if read_exact(tx, &proof).await? {
        return Ok(Some(proof.record));
    }
    if !write {
        return Ok(None);
    }
    for queue_id in &proof.queues {
        let row=tx.query_one("SELECT tenant_id,user_id,agent_id,project_id,component_id FROM reborn_validation_queue WHERE id=$1",
            &[queue_id]).await.map_err(database)?;
        let scope = ComponentScope {
            tenant_id: row.get(0),
            user_id: row.get(1),
            agent_id: row.get(2),
            project_id: row.get(3),
        };
        let candidate =
            crate::validation_queue::ValidationQueueStore::capture_candidate_in_transaction(
                tx,
                &scope,
                row.get(4),
            )
            .await
            .map_err(|_| invalid())?;
        crate::validation_queue::ValidationQueueStore::record_phase_q1_in_transaction(
            tx, &scope, &candidate, &proof,
        )
        .await
        .map_err(|_| invalid())?;
    }
    tx.execute(
        PHASE_CONFIRMATION_INSERT,
        &[
            &id,
            &proof.original.work_id(),
            &&proof.delivery.checksum()[..],
            &proof.bytes,
            &&proof.checksum[..],
        ],
    )
    .await
    .map_err(database)?;
    Ok(Some(proof.record))
}
pub(crate) async fn confirm_catalogue_phase(
    owner: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
    id: Uuid,
) -> Result<Option<Value>, AgentLoopDriverError> {
    confirm_catalogue_phase_on(owner, id, &owner.pool).await
}
#[cfg(test)]
pub(crate) async fn confirm_catalogue_phase_using_write_pool(
    owner: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
    id: Uuid,
    pool: &brassclaw_pg::PgPool,
) -> Result<Option<Value>, AgentLoopDriverError> {
    confirm_catalogue_phase_on(owner, id, pool).await
}
async fn confirm_catalogue_phase_on(
    owner: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
    id: Uuid,
    write_pool: &brassclaw_pg::PgPool,
) -> Result<Option<Value>, AgentLoopDriverError> {
    let policy = owner
        .resource_store_settings
        .snapshot()
        .and_then(|policy| policy.validate())
        .map_err(|_| database_unavailable())?;
    match exchange_subject(
        write_pool,
        owner.confirmation_io.as_ref(),
        policy,
        ConfirmationSubject::Catalogue { id, owner },
        true,
    )
    .await
    {
        Ok(value) => Ok(value),
        Err(ExchangeFailure::Operation(primary)) => exchange_subject(
            &owner.pool,
            owner.confirmation_io.as_ref(),
            policy,
            ConfirmationSubject::Catalogue { id, owner },
            false,
        )
        .await
        .map_err(ExchangeFailure::into_driver)?
        .map(Some)
        .ok_or(primary),
        Err(ExchangeFailure::Unresolved(error)) => Err(error),
    }
}
