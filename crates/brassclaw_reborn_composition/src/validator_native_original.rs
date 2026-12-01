//! Bounded reads of the actual parser invocation journal. Semantic verification
//! stays in the inventory owner; this adapter grants no verdict or approval.
use brassclaw_pg::PgPool;
use brassclaw_resources::PgResourceStoreSettingsSource;
use tokio_postgres::{IsolationLevel, Row};
use uuid::Uuid;

use crate::{RebornBuildError, review_work_confirmation::ConfirmationIo};

pub(crate) const ORIGINAL_SQL: &str = "SELECT selection_bytes,selection_checksum,arguments_bytes,arguments_checksum,answer_bytes,answer_checksum,attempt_count,phase FROM brassclaw_monty_tool_invocations WHERE run_id=$1 AND recipe_id=$2 AND step_id=$3";

// The controlled observer retains this complete historical projection. Count
// all invocations of the same original run in this one coherent snapshot.
pub(super) const JOURNAL_SQL: &str = "SELECT invocation_id,selection_bytes,arguments_bytes,answer_bytes,phase,attempt_count,data_max_depth,data_max_nodes,data_max_bytes,selection_checksum,arguments_checksum,answer_checksum,(SELECT count(*) FROM brassclaw_monty_tool_invocations WHERE run_id=$1) FROM brassclaw_monty_tool_invocations WHERE run_id=$1 AND recipe_id=$2 AND step_id=$3";

/// Bind controlled qualification to these actual transitive readers/owners.
/// Historical records retain their original manifest and are never relabelled.
pub(super) fn owner_checksum() -> String {
    crate::bootstrap_evidence::checksum(&serde_json::json!({
        "read": crate::bootstrap_evidence::checksum(include_str!("validator_native_original.rs")),
        "custody": crate::bootstrap_evidence::checksum(include_str!("review_confirmation_io.rs")),
        "retirement": crate::bootstrap_evidence::checksum(include_str!("../../brassclaw_pg/src/transaction_retirement.rs")),
        "connection": crate::bootstrap_evidence::checksum(include_str!("../../brassclaw_pg/src/transaction_client.rs")),
    }).to_string())
}

#[derive(Debug, thiserror::Error)]
pub(super) enum NativeInventoryError {
    #[error("native inventory original is invalid")]
    Invalid(#[source] Box<RebornBuildError>),
    #[error("native inventory original storage policy unavailable: {0}")]
    Policy(&'static str),
    #[error("native inventory original retirement is unresolved")]
    Retirement(#[source] brassclaw_pg::transaction_client::retirement::RetirementUnresolved),
    #[error("native inventory original exchange is unavailable")]
    Exchange(#[source] brassclaw_turns::run_profile::AgentLoopDriverError),
    #[error("native inventory original read failed")]
    Database(#[source] tokio_postgres::Error),
    #[error("native inventory original read deadline elapsed")]
    Deadline,
    #[error("native inventory original read failed: {operation}; retirement failed: {cleanup}")]
    ReadAndRetirement {
        #[source]
        operation: Box<NativeInventoryError>,
        cleanup: brassclaw_turns::run_profile::AgentLoopDriverError,
    },
    #[error("native inventory original operation failed: {operation}; cleanup failed: {cleanup}")]
    Cleanup {
        #[source]
        operation: Box<RebornBuildError>,
        cleanup: brassclaw_turns::run_profile::AgentLoopDriverError,
    },
}

/// Controlled observers have already joined their actual service/callbacks.
/// Preserve both operation and physical-cleanup failures before Turn cleanup.
pub(super) async fn close_original_reads<T>(
    io: &ConfirmationIo,
    storage: &dyn PgResourceStoreSettingsSource,
    operation: Result<T, RebornBuildError>,
) -> Result<T, RebornBuildError> {
    match (operation, io.close(storage).await) {
        (operation, Ok(())) => operation,
        (Ok(_), Err(cleanup)) => Err(NativeInventoryError::Exchange(cleanup).into_build_error()),
        (Err(operation), Err(cleanup)) => Err(NativeInventoryError::Cleanup {
            operation: Box::new(operation),
            cleanup,
        }
        .into_build_error()),
    }
}
impl From<RebornBuildError> for NativeInventoryError {
    fn from(error: RebornBuildError) -> Self {
        Self::Invalid(Box::new(error))
    }
}
impl NativeInventoryError {
    pub(super) fn into_build_error(self) -> RebornBuildError {
        match self {
            Self::Invalid(error) => *error,
            error => RebornBuildError::NativeInventoryOriginal {
                source: Box::new(error),
            },
        }
    }
}

pub(super) async fn read_original(
    pool: &PgPool,
    storage: &dyn PgResourceStoreSettingsSource,
    io: &ConfirmationIo,
    run: Uuid,
    recipe: Uuid,
    step: &str,
) -> Result<Vec<Row>, NativeInventoryError> {
    read_projection(pool, storage, io, run, recipe, step, ORIGINAL_SQL).await
}

pub(super) async fn read_journal_original(
    pool: &PgPool,
    storage: &dyn PgResourceStoreSettingsSource,
    io: &ConfirmationIo,
    run: Uuid,
    recipe: Uuid,
    step: &str,
) -> Result<Vec<Row>, NativeInventoryError> {
    read_projection(pool, storage, io, run, recipe, step, JOURNAL_SQL).await
}

// Only this module chooses the two closed projections. Both retain identical
// deadline, caller-liveness and physical connection ownership.
async fn read_projection(
    pool: &PgPool,
    storage: &dyn PgResourceStoreSettingsSource,
    io: &ConfirmationIo,
    run: Uuid,
    recipe: Uuid,
    step: &str,
    query: &'static str,
) -> Result<Vec<Row>, NativeInventoryError> {
    let policy = storage
        .snapshot()
        .and_then(|policy| policy.validate())
        .map_err(NativeInventoryError::Policy)?;
    let scope = io
        .register(pool, policy)
        .map_err(NativeInventoryError::Exchange)?;
    let retirement = &scope.retirement;
    #[cfg(test)]
    crate::pg_validator_q1_evidence::test_probe::before_native_original_read(run, policy).await;
    let result = tokio::time::timeout(policy.timeout, async {
        let mut client = retirement
            .acquire()
            .await
            .map_err(NativeInventoryError::Retirement)?;
        retirement
            .capture_backend(&client)
            .await
            .map_err(NativeInventoryError::Retirement)?;
        let tx = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(NativeInventoryError::Database)?;
        let rows = tx
            .query(query, &[&run, &recipe, &step])
            .await
            .map_err(NativeInventoryError::Database)?;
        tx.commit().await.map_err(NativeInventoryError::Database)?;
        client.recycle_after_commit();
        Ok(rows)
    })
    .await
    .unwrap_or(Err(NativeInventoryError::Deadline));
    match (result, io.joined(retirement).await) {
        (result, Ok(())) => result,
        (Ok(_), Err(cleanup)) => Err(NativeInventoryError::Exchange(cleanup)),
        (Err(operation), Err(cleanup)) => Err(NativeInventoryError::ReadAndRetirement {
            operation: Box::new(operation),
            cleanup,
        }),
    }
}
