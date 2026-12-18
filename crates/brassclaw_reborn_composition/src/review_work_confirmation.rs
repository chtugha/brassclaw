//! The review owner acknowledges its original delivered structural observations.
//! No full class-Q1 qualification, human Q2 or activation is produced here.
use brassclaw_engine::memory::retrieval_source::ComponentScope;
use brassclaw_skills::{
    component_revision::REVISION_LIMITS,
    review_submission_store::{PgReviewSubmissionStore, queue, selection},
};
use brassclaw_turns::{private_work::PrivateExecutionContext, run_profile::AgentLoopDriverError};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio_postgres::Transaction;
use uuid::Uuid;

#[path = "review_confirmation_io.rs"]
mod io;
pub(crate) use io::{ConfirmationIo, ExchangeScope};
#[path = "catalogue_phase_confirmation.rs"]
mod catalogue_phase;
#[cfg(test)]
pub(crate) use catalogue_phase::confirm_catalogue_phase_using_write_pool;
#[cfg(test)]
pub(crate) use catalogue_phase::read_catalogue_phase;
pub(crate) use catalogue_phase::{
    CompleteValidatorQ1, confirm_catalogue_phase, read_checked_phase,
};

fn invalid() -> AgentLoopDriverError {
    AgentLoopDriverError::Failed {
        reason_kind: "review_work_original_conflict".into(),
    }
}
fn database(_: tokio_postgres::Error) -> AgentLoopDriverError {
    AgentLoopDriverError::Unavailable {
        reason: "review work original readback unavailable".into(),
    }
}

struct Prepared {
    delivery: crate::pg_monty_admission::DeliveredPrivateCompletion,
    subject: brassclaw_skills::review_submission_store::RetainedValidatorSubject,
    queue_ids: Vec<Uuid>,
    record: Value,
    bytes: String,
    checksum: [u8; 32],
    succeeded: bool,
    errors: Vec<String>,
}
async fn prepare(
    tx: &Transaction<'_>,
    id: Uuid,
    context: &PrivateExecutionContext,
    source: Option<&crate::validator_inventory_review::QualifiedSourceReview>,
) -> Result<Option<Prepared>, AgentLoopDriverError> {
    #[cfg(all(test, feature = "skills-db"))]
    crate::pg_review_submission_io::projection_phase("confirmation_prepare", None);
    let Some(delivery) =
        crate::pg_monty_admission::PgMontyAdmission::read_private_delivery(tx, id, context).await?
    else {
        return Ok(None);
    };
    let subject =
        PgReviewSubmissionStore::read_validator_subject_in_transaction(tx, id, REVISION_LIMITS)
            .await
            .map_err(|_| invalid())?
            .ok_or_else(invalid)?;
    let selected = selection::read_preparation_in_transaction(tx, id, REVISION_LIMITS)
        .await
        .map_err(|_| invalid())?
        .ok_or_else(invalid)?;
    if selected.source_qualification().is_some() {
        source
            .ok_or_else(invalid)?
            .require_selection(tx, &selected)
            .await
            .map_err(|error| {
                #[cfg(all(test, feature = "skills-db"))]
                crate::pg_review_submission_io::projection_build_error(&error);
                let _ = error;
                invalid()
            })?;
    }
    #[cfg(all(test, feature = "skills-db"))]
    crate::pg_review_submission_io::projection_phase("confirmation_verdict", None);
    let verdict = crate::pg_validator_q1_evidence::read_delivered_validator_q1(
        tx, &subject, &selected, &delivery,
    )
    .await
    .map_err(|_| invalid())?;
    let original = tx
        .query_one(
            "SELECT q.queue_ids,s.actor FROM reborn_component_review_queue_requests q
        JOIN reborn_component_review_submissions s USING(submission_id) WHERE q.submission_id=$1",
            &[&id],
        )
        .await
        .map_err(database)?;
    let actor: String = original.get(1);
    if context.actor.as_ref().map(|actor| actor.user_id.as_str()) != Some(actor.as_str()) {
        return Err(invalid());
    }
    let queue_ids: Vec<Uuid> = original.get(0);
    let mut bindings = Vec::new();
    for queue_id in &queue_ids {
        let binding = queue::read_in_transaction(tx, *queue_id)
            .await
            .map_err(|_| invalid())?
            .ok_or_else(invalid)?;
        binding.require_subject(&subject).map_err(|_| invalid())?;
        bindings.push(json!({"queue_id":queue_id,"checksum":binding.checksum()}));
    }
    let record = json!({"format":"component-review-work-confirmation/1","scope":"structural-observations-only",
        "submission_id":id,"subject_checksum":subject.subject_checksum(),"work_id":delivery.original().request().work_id(),
        "run_id":delivery.original().request().run_id().as_uuid(),"delivery_checksum":delivery.checksum(),
        "validator_selection_checksum":hex::encode(Sha256::digest(selected.validator_bytes().as_bytes())),
        "evidence_id":verdict.evidence_id,"evidence_checksum":verdict.evidence_checksum,
        "checks_succeeded":verdict.succeeded,"errors":verdict.errors,"queue_bindings":bindings,
        "q1_qualified":false,"human_q2":false,"activation":false});
    let bytes = serde_json::to_string(&record).map_err(|_| invalid())?;
    let checksum: [u8; 32] = Sha256::digest(bytes.as_bytes()).into();
    Ok(Some(Prepared {
        delivery,
        subject,
        queue_ids,
        record,
        bytes,
        checksum,
        succeeded: verdict.succeeded,
        errors: verdict.errors,
    }))
}

async fn read_prepared(
    tx: &Transaction<'_>,
    id: Uuid,
    bytes: &str,
    checksum: [u8; 32],
) -> Result<bool, AgentLoopDriverError> {
    #[cfg(all(test, feature = "skills-db"))]
    crate::pg_review_submission_io::projection_phase("confirmation_compare", None);
    let Some(row)=tx.query_opt("SELECT confirmation_bytes,checksum FROM reborn_component_review_work_confirmations WHERE submission_id=$1",&[&id]).await.map_err(database)? else {return Ok(false);};
    if row.get::<_, &str>(0) != bytes || row.get::<_, Vec<u8>>(1).as_slice() != checksum {
        return Err(invalid());
    }
    Ok(true)
}
/// Strict readback after original mutable queues have legitimately disappeared.
#[cfg(test)]
pub(crate) async fn read(
    tx: &Transaction<'_>,
    id: Uuid,
    context: &PrivateExecutionContext,
) -> Result<Option<Value>, AgentLoopDriverError> {
    read_with_source(tx, id, context, None).await
}
pub(crate) async fn read_with_source(
    tx: &Transaction<'_>,
    id: Uuid,
    context: &PrivateExecutionContext,
    source: Option<&crate::validator_inventory_review::QualifiedSourceReview>,
) -> Result<Option<Value>, AgentLoopDriverError> {
    let Some(prepared) = prepare(tx, id, context, source).await? else {
        return Ok(None);
    };
    if read_prepared(tx, id, &prepared.bytes, prepared.checksum).await? {
        Ok(Some(prepared.record))
    } else {
        Ok(None)
    }
}
/// One bounded original write, then one fresh bounded readback on failure.
/// Both capture the same acknowledged policy; physical retirement is joined
/// before readback. The existing owner retains custody if this caller is dropped.
#[cfg(test)]
pub(crate) async fn confirm_original(
    pool: &brassclaw_pg::PgPool,
    storage: &dyn brassclaw_resources::PgResourceStoreSettingsSource,
    io: &ConfirmationIo,
    id: Uuid,
    context: &PrivateExecutionContext,
) -> Result<Option<Value>, AgentLoopDriverError> {
    confirm_original_with_source(pool, storage, io, id, context, None).await
}
pub(crate) async fn confirm_original_with_source(
    pool: &brassclaw_pg::PgPool,
    storage: &dyn brassclaw_resources::PgResourceStoreSettingsSource,
    io: &ConfirmationIo,
    id: Uuid,
    context: &PrivateExecutionContext,
    source: Option<&crate::validator_inventory_review::QualifiedSourceReview>,
) -> Result<Option<Value>, AgentLoopDriverError> {
    let policy = storage
        .snapshot()
        .and_then(|policy| policy.validate())
        .map_err(|_| database_unavailable())?;
    match exchange(pool, io, policy, id, context, source, true).await {
        Ok(result) => Ok(result),
        Err(ExchangeFailure::Operation(primary)) => {
            // No repeat write/native work. A lost COMMIT response can only be
            // resolved after this exchange's own physical acknowledgement, by
            // authenticating this same original in a fresh snapshot. Another
            // active review neither authorizes nor blocks that readback.
            exchange(pool, io, policy, id, context, source, false)
                .await
                .map_err(ExchangeFailure::into_driver)?
                .map(Some)
                .ok_or(primary)
        }
        Err(ExchangeFailure::Unresolved(error)) => Err(error),
    }
}
enum ExchangeFailure {
    Operation(AgentLoopDriverError),
    Unresolved(AgentLoopDriverError),
}
impl ExchangeFailure {
    fn into_driver(self) -> AgentLoopDriverError {
        match self {
            Self::Operation(error) | Self::Unresolved(error) => error,
        }
    }
}
async fn exchange(
    pool: &brassclaw_pg::PgPool,
    io: &ConfirmationIo,
    policy: brassclaw_resources::PgResourceStoreSettings,
    id: Uuid,
    context: &PrivateExecutionContext,
    source: Option<&crate::validator_inventory_review::QualifiedSourceReview>,
    write: bool,
) -> Result<Option<Value>, ExchangeFailure> {
    exchange_subject(
        pool,
        io,
        policy,
        ConfirmationSubject::Original {
            id,
            context,
            source,
        },
        write,
    )
    .await
}
enum ConfirmationSubject<'a> {
    Original {
        id: Uuid,
        context: &'a PrivateExecutionContext,
        source: Option<&'a crate::validator_inventory_review::QualifiedSourceReview>,
    },
    Catalogue {
        id: Uuid,
        owner: &'a crate::installed_monty_catalogue::InstalledMontyCatalogue,
    },
}
async fn exchange_subject(
    pool: &brassclaw_pg::PgPool,
    io: &ConfirmationIo,
    policy: brassclaw_resources::PgResourceStoreSettings,
    subject: ConfirmationSubject<'_>,
    write: bool,
) -> Result<Option<Value>, ExchangeFailure> {
    let scope = io
        .register(pool, policy)
        .map_err(ExchangeFailure::Unresolved)?;
    let retirement = &scope.retirement;
    let result = tokio::time::timeout(policy.timeout, async {
        let mut client = retirement
            .acquire()
            .await
            .map_err(|_| database_unavailable())?;
        retirement
            .capture_backend(&client)
            .await
            .map_err(|_| database_unavailable())?;
        let tx = client
            .build_transaction()
            .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
            .read_only(!write)
            .start()
            .await
            .map_err(database)?;
        let result = match subject {
            ConfirmationSubject::Original {
                id,
                context,
                source,
            } => {
                if write {
                    confirm_with_source(&tx, id, context, source).await?
                } else {
                    read_with_source(&tx, id, context, source).await?
                }
            }
            ConfirmationSubject::Catalogue { id, owner } => {
                catalogue_phase::exchange_in_transaction(&tx, id, owner, write).await?
            }
        };
        tx.commit().await.map_err(database)?;
        client.recycle_after_commit();
        Ok(result)
    })
    .await
    .unwrap_or_else(|_| Err(database_unavailable()));
    // Dropping a timed-out body publishes retirement synchronously. A fresh
    // connection and PID/start acknowledgement establish actual server cleanup.
    io.joined(retirement)
        .await
        .map_err(ExchangeFailure::Unresolved)?;
    result.map_err(ExchangeFailure::Operation)
}
fn database_unavailable() -> AgentLoopDriverError {
    AgentLoopDriverError::Unavailable {
        reason: "review work original readback unavailable".into(),
    }
}

/// The caller commits this original acknowledgement and any permitted negative
/// diagnostics together. Successful structural observations cannot write state 2.
#[cfg(test)]
pub(crate) async fn confirm(
    tx: &Transaction<'_>,
    id: Uuid,
    context: &PrivateExecutionContext,
) -> Result<Option<Value>, AgentLoopDriverError> {
    confirm_with_source(tx, id, context, None).await
}
async fn confirm_with_source(
    tx: &Transaction<'_>,
    id: Uuid,
    context: &PrivateExecutionContext,
    source: Option<&crate::validator_inventory_review::QualifiedSourceReview>,
) -> Result<Option<Value>, AgentLoopDriverError> {
    let Some(Prepared {
        delivery,
        subject,
        queue_ids,
        record,
        bytes,
        checksum,
        succeeded,
        errors,
    }) = prepare(tx, id, context, source).await?
    else {
        return Ok(None);
    };
    // Serializes absent receipts without introducing a worker lease or grant.
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtextextended($1,0))",
        &[&format!("review-work-confirmation:{id}")],
    )
    .await
    .map_err(database)?;
    if read_prepared(tx, id, &bytes, checksum).await? {
        return Ok(Some(record));
    }
    for queue_id in queue_ids {
        let row=tx.query_one("SELECT tenant_id,user_id,agent_id,project_id,component_id FROM reborn_validation_queue WHERE id=$1",&[&queue_id]).await.map_err(database)?;
        let scope = ComponentScope {
            tenant_id: row.get(0),
            user_id: row.get(1),
            agent_id: row.get(2),
            project_id: row.get(3),
        };
        // Component storage ownership is independent of the original submitting
        // operator. Exact immutable binding/CAS selects the candidate; private
        // execution actor correlation was checked against the subject above.
        let candidate =
            crate::validation_queue::ValidationQueueStore::capture_candidate_in_transaction(
                tx,
                &scope,
                row.get(4),
            )
            .await
            .map_err(|_| invalid())?;
        let bound = candidate.original().map_err(|_| invalid())?;
        if bound.queue_id() != queue_id {
            return Err(invalid());
        }
        bound.require_subject(&subject).map_err(|_| invalid())?;
        if !succeeded {
            crate::validation_queue::ValidationQueueStore::record_structural_failure_in_transaction(tx,&scope,&candidate,&errors).await.map_err(|_|invalid())?;
        }
    }
    tx.execute("INSERT INTO reborn_component_review_work_confirmations(submission_id,work_id,delivery_checksum,confirmation_bytes,checksum)
        VALUES($1,$2,$3,$4,$5)",&[&id,&delivery.original().request().work_id(),&&delivery.checksum()[..],&bytes,&&checksum[..]])
        .await.map_err(database)?;
    Ok(Some(record))
}
