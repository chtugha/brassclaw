//! Exact original resolution in the existing B1 owner, shared by single GET
//! and batch consumption. Index rows are selectors, never approval evidence.
use super::{
    CompleteValidatorQ1, Error, InstalledMontyCatalogue, OwnApprovalReference,
    RetainedReviewSubmission, Transaction, Uuid, VerifiedComponentDecision, conflict,
    read_original, unavailable,
};
use brassclaw_pg::wire_capacity;
use std::collections::BTreeMap;

const SELECT: &str = "SELECT approval_id,submission_id,decision_id,component_id,candidate_version FROM reborn_component_own_approvals WHERE approval_id=ANY($1) ORDER BY approval_id";

/// Existing GET reuses its already checked subject/native proof. This single
/// reader delegates to the same batch implementation, with no second verifier.
pub(crate) async fn resolve_reference<'checked, 'connection>(
    tx: &'checked Transaction<'connection>,
    wanted: &OwnApprovalReference,
    owner: &InstalledMontyCatalogue,
    retained: Option<&RetainedReviewSubmission>,
    prepared: Option<&CompleteValidatorQ1>,
) -> Result<VerifiedComponentDecision<'checked, 'connection>, Error> {
    super::super::resolve_original_pure_own_references(
        tx,
        std::slice::from_ref(wanted),
        owner,
        retained,
        prepared,
    )
    .await?
    .remove(&wanted.approval_id())
    .ok_or_else(conflict)
}

/// Authenticate exact Pure own references in the caller's coherent transaction.
/// Callers admit the complete selection under its captured limits before using
/// this reader. PostgreSQL requests are additionally batched under the existing
/// protocol owner's finite representation bound, without a new graph quota.
///
/// Identical references share one original verification. Conflicting references
/// for one approval ID fail; distinct IDs/revisions are never collapsed by UUID.
/// Every returned fact belongs to this transaction and the same strict native
/// Q1/human/own-original verifier. No partial result escapes on failure.
/// Historical context is provenance, not selected dependency compatibility,
/// catalogue publication, workflow approval or Tool permission. Optional checked
/// facts are only supported for the single-original GET delegate.
pub(crate) async fn resolve_references<'checked, 'connection>(
    tx: &'checked Transaction<'connection>,
    wanted: &[OwnApprovalReference],
    owner: &InstalledMontyCatalogue,
    retained: Option<&RetainedReviewSubmission>,
    prepared: Option<&CompleteValidatorQ1>,
) -> Result<BTreeMap<Uuid, VerifiedComponentDecision<'checked, 'connection>>, Error> {
    let mut exact = BTreeMap::new();
    for reference in wanted {
        if reference.root().class_code != 22 {
            return Err(conflict());
        }
        if exact
            .insert(reference.approval_id(), reference)
            .is_some_and(|previous| previous != reference)
        {
            return Err(conflict());
        }
    }
    if exact.len() != 1 && (retained.is_some() || prepared.is_some()) {
        return Err(conflict());
    }
    let mut ids = Vec::new();
    ids.try_reserve_exact(exact.len())
        .map_err(|_| unavailable("own-reference selection capacity"))?;
    ids.extend(exact.keys().copied());
    let capacity = wire_capacity::binary_selection_batch_capacity(SELECT.len())
        .filter(|capacity| *capacity > 0)
        .ok_or_else(conflict)?;
    let mut checked = BTreeMap::new();
    for batch in ids.chunks(capacity) {
        let rows = tx.query(SELECT, &[&batch]).await.map_err(unavailable)?;
        if rows.len() != batch.len() {
            return Err(conflict());
        }
        for row in rows {
            let id: Uuid = row.get(0);
            if batch.binary_search(&id).is_err() || checked.contains_key(&id) {
                return Err(conflict());
            }
            let wanted = exact.get(&id).ok_or_else(conflict)?;
            if row.get::<_, Uuid>(3) != wanted.root().uuid
                || u64::try_from(row.get::<_, i64>(4)).ok() != Some(wanted.root().version)
            {
                return Err(conflict());
            }
            // The complete native original verifier has a large async frame.
            // Keep each sequential verification behind one pointer so the
            // batch/GET callers do not multiply its compiler layout depth.
            let verified = Box::pin(read_original(
                tx,
                row.get(1),
                row.get(2),
                None,
                owner,
                prepared,
                retained,
            ))
            .await?
            .ok_or_else(conflict)?;
            let own = verified.own_approval().ok_or_else(conflict)?;
            if own.root() != wanted.root()
                || own.approval_id() != id
                || own.approval_checksum() != wanted.approval_checksum()
                || own.subject_checksum() != wanted.subject_checksum()
            {
                return Err(conflict());
            }
            checked.insert(id, verified);
        }
    }
    if checked.len() != exact.len() {
        return Err(conflict());
    }
    Ok(checked)
}
