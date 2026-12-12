//! The existing approval owner's closed standalone Pure A-path. Actual native
//! Q1, exact original view and authenticated human decision are all required.
//! This publishes no catalogue generation and grants no Tool permission.
use super::own_interface::PublicInterface;
use brassclaw_host_api::task_preparation::RetainedPreparation;
use brassclaw_pg::{PgPool, wire_capacity};
use brassclaw_product_workflow::{
    ComponentHumanReviewGates, ComponentHumanReviewQueueStatus, ComponentHumanReviewStatus,
    ComponentHumanReviewer, ComponentReviewDecision as Decision, ComponentReviewDecisionReceipt,
    ComponentReviewDecisionRequest, RecipeStoreError as Error, WebUiAuthenticatedCaller,
};
use brassclaw_skills::{
    association_contract::ComponentRevisionRef,
    component_revision::revision_limits,
    retained_selection_contract::OwnApprovalReference,
    review_submission_store::{PgReviewSubmissionStore, RetainedReviewSubmission},
    value_contract::{ContractLimits, strict_json},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::borrow::Cow;
use tokio_postgres::Transaction;
use uuid::Uuid;

use crate::{
    installed_monty_catalogue::InstalledMontyCatalogue,
    review_work_confirmation::{CompleteValidatorQ1, read_checked_phase},
    validation_queue::{ValidationQueueStore, original_review_error},
};

fn invalid() -> Error {
    Error::Invalid("invalid original Pure human decision".into())
}
fn conflict() -> Error {
    Error::Conflict(
        "original Pure decision, view or candidate differs; refresh the original".into(),
    )
}
fn unavailable(_: impl std::fmt::Display) -> Error {
    Error::Unavailable(
        "Pure human decision unresolved; retain the exact decision ID for readback".into(),
    )
}
fn identifier(text: &str) -> Result<Uuid, Error> {
    Uuid::parse_str(text)
        .ok()
        .filter(|id| !id.is_nil() && id.to_string() == text)
        .ok_or_else(invalid)
}
fn hash(text: &str) -> String {
    hex::encode(Sha256::digest(text.as_bytes()))
}
fn validate_review(checksum: &str, semantic_review: &str) -> Result<(), Error> {
    if semantic_review.trim().is_empty()
        || checksum.len() != 64
        || !checksum
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    {
        return Err(invalid());
    }
    Ok(())
}
fn require_read_capacity(
    length: usize,
    frame: Option<usize>,
    preparation: &RetainedPreparation,
) -> Result<(), Error> {
    let frame = frame.ok_or_else(invalid)?;
    if length
        > revision_limits(Some(preparation))
            .map_err(|_| invalid())?
            .max_bytes
        || u64::try_from(frame).map_err(|_| invalid())? > preparation.policy().max_ipc_frame_bytes
    {
        return Err(invalid());
    }
    Ok(())
}
fn gates() -> ComponentHumanReviewGates {
    ComponentHumanReviewGates {
        status: ComponentHumanReviewStatus::QualifiedQ1Passed,
        queue: ComponentHumanReviewQueueStatus::Q2PendingExact,
        current_base_checked: false,
        semantic_review_required: true,
        q2_decision_supported: true,
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HumanDecision<'a> {
    format: Cow<'a, str>,
    decision_id: Uuid,
    submission_id: Uuid,
    subject_checksum: Cow<'a, str>,
    reviewer: Cow<'a, WebUiAuthenticatedCaller>,
    decision: Decision,
    semantic_review: Cow<'a, str>,
    review_bytes: Cow<'a, str>,
    review_checksum: Cow<'a, str>,
    preparation_bytes: Cow<'a, str>,
    preparation_checksum: Cow<'a, str>,
    approval_id: Option<Uuid>,
}
#[derive(Serialize)]
struct OwnApproval<'a> {
    format: &'static str,
    profile: &'static str,
    validation_mode: &'static str,
    approval_id: Uuid,
    decision_id: Uuid,
    decision_checksum: &'a str,
    submission_id: Uuid,
    subject_checksum: &'a str,
    root: ComponentRevisionRef,
    // Original subject references retain their existing hex-checksum codec.
    // Only the root uses the execution/retained-selection reference codec.
    context: &'a serde_json::Value,
    interface_bytes: &'a str,
    interface_checksum: String,
    phase_confirmation_checksum: String,
    phase_qualification_checksum: String,
    catalogue_activated: bool,
}

/// Immutable own-review facts verified by this owner in the caller's exact
/// transaction. No JSON constructor, Clone, or execution/publication permission.
/// Original context is provenance; compatibility of a later task graph belongs
/// to the catalogue owner and does not reapprove these dependencies.
pub struct VerifiedPureOwnApproval<'checked, 'connection> {
    transaction: &'checked Transaction<'connection>,
    root: ComponentRevisionRef,
    approval_id: Uuid,
    approval_checksum: [u8; 32],
    subject_checksum: [u8; 32],
    submission_id: Uuid,
    decision_id: Uuid,
    decision_checksum: [u8; 32],
    phase_confirmation_checksum: [u8; 32],
    phase_qualification_checksum: [u8; 32],
    context: Vec<ComponentRevisionRef>,
    interface: PublicInterface,
}
impl<'connection> VerifiedPureOwnApproval<'_, 'connection> {
    pub fn root(&self) -> ComponentRevisionRef {
        self.root
    }
    pub fn approval_id(&self) -> Uuid {
        self.approval_id
    }
    pub fn approval_checksum(&self) -> [u8; 32] {
        self.approval_checksum
    }
    pub fn subject_checksum(&self) -> [u8; 32] {
        self.subject_checksum
    }
    pub fn submission_id(&self) -> Uuid {
        self.submission_id
    }
    pub fn decision_id(&self) -> Uuid {
        self.decision_id
    }
    pub fn decision_checksum(&self) -> [u8; 32] {
        self.decision_checksum
    }
    pub fn phase_confirmation_checksum(&self) -> [u8; 32] {
        self.phase_confirmation_checksum
    }
    pub fn phase_qualification_checksum(&self) -> [u8; 32] {
        self.phase_qualification_checksum
    }
    pub fn original_context(&self) -> &[ComponentRevisionRef] {
        &self.context
    }
    pub fn interface_bytes(&self) -> &str {
        self.interface.bytes()
    }
    pub fn interface_checksum(&self) -> [u8; 32] {
        self.interface.checksum()
    }
    pub fn exports(&self) -> impl Iterator<Item = &str> {
        self.interface.export_names()
    }
    pub fn profile(&self) -> brassclaw_skills::retained_selection_contract::ApprovalProfile {
        brassclaw_skills::retained_selection_contract::ApprovalProfile::PureOwn
    }
    pub fn record_profile(&self) -> &'static str {
        "standalone-pure/1"
    }
    pub fn validation_mode(&self) -> brassclaw_skills::association_contract::ValidationMode {
        brassclaw_skills::association_contract::ValidationMode::Authored
    }
    /// A caller must consume this fact in the same consistent metadata snapshot.
    /// This does not acknowledge COMMIT or open an independent transaction.
    pub fn belongs_to(&self, transaction: &Transaction<'connection>) -> bool {
        std::ptr::eq(self.transaction, transaction)
    }
}

/// The same checked original used by historical GET and exact decision retry.
/// Only an approved original contains an own reference; a rejected decision
/// remains useful history without acquiring approval authority.
pub struct VerifiedComponentDecision<'checked, 'connection> {
    receipt: ComponentReviewDecisionReceipt,
    own: Option<VerifiedPureOwnApproval<'checked, 'connection>>,
}
impl<'checked, 'connection> VerifiedComponentDecision<'checked, 'connection> {
    pub fn receipt(&self) -> &ComponentReviewDecisionReceipt {
        &self.receipt
    }
    pub fn own_approval(&self) -> Option<&VerifiedPureOwnApproval<'checked, 'connection>> {
        self.own.as_ref()
    }
    fn into_receipt(self) -> ComponentReviewDecisionReceipt {
        self.receipt
    }
}

struct OwnRecord {
    bytes: String,
    interface: PublicInterface,
}

fn encode(value: &impl Serialize, limits: ContractLimits) -> Result<String, Error> {
    let bytes = crate::pure_case_evidence::encode_original(
        value,
        u64::try_from(limits.max_bytes).map_err(|_| invalid())?,
    )
    .map_err(|_| invalid())?;
    strict_json(&bytes, limits).map_err(|_| invalid())?;
    Ok(bytes)
}
fn limits(
    preparation: &RetainedPreparation,
    retained: &RetainedReviewSubmission,
) -> Result<ContractLimits, Error> {
    let a = revision_limits(Some(preparation)).map_err(|_| invalid())?;
    let b = revision_limits(retained.preparation.as_ref()).map_err(|_| invalid())?;
    Ok(ContractLimits {
        max_depth: a.max_depth.min(b.max_depth),
        max_nodes: a.max_nodes.min(b.max_nodes),
        max_bytes: a.max_bytes.min(b.max_bytes),
    })
}
fn own_record(
    retained: &RetainedReviewSubmission,
    proof: &CompleteValidatorQ1,
    decision: &HumanDecision<'_>,
    decision_checksum: &str,
    limits: ContractLimits,
) -> Result<Option<OwnRecord>, Error> {
    let Some(approval_id) = decision.approval_id else {
        return Ok(None);
    };
    if decision.decision != Decision::Approve {
        return Err(invalid());
    }
    let draft = retained
        .snapshot
        .revisions()
        .get(&retained.candidate.uuid)
        .ok_or_else(invalid)?
        .draft();
    let interface = PublicInterface::from_draft(draft).map_err(|_| invalid())?;
    let original = strict_json(&retained.subject_bytes, limits).map_err(|_| invalid())?;
    let bytes = encode(
        &OwnApproval {
            format: "component-own-approval/1",
            profile: "standalone-pure/1",
            validation_mode: "authored",
            approval_id,
            decision_id: decision.decision_id,
            decision_checksum,
            submission_id: retained.id,
            subject_checksum: &retained.checksum,
            root: retained.candidate,
            context: &original["dependencies"],
            interface_bytes: interface.bytes(),
            interface_checksum: hex::encode(interface.checksum()),
            phase_confirmation_checksum: hex::encode(proof.checksum()),
            phase_qualification_checksum: hex::encode(proof.original().binding_checksum()),
            catalogue_activated: false,
        },
        limits,
    )?;
    Ok(Some(OwnRecord { bytes, interface }))
}
fn receipt(decision: &HumanDecision<'_>) -> ComponentReviewDecisionReceipt {
    ComponentReviewDecisionReceipt {
        decision_id: decision.decision_id.to_string(),
        submission_id: decision.submission_id.to_string(),
        decision: decision.decision,
        review_checksum: decision.review_checksum.to_string(),
        approval_id: decision.approval_id.map(|id| id.to_string()),
        catalogue_activated: false,
    }
}

async fn full_q1(
    tx: &Transaction<'_>,
    id: Uuid,
    owner: &InstalledMontyCatalogue,
) -> Result<CompleteValidatorQ1, Error> {
    let proof = read_checked_phase(tx, id, owner)
        .await
        .map_err(unavailable)?
        .ok_or_else(conflict)?;
    if !proof.succeeded()
        || proof.class_code() != 22
        || proof.subject().is_function_review()
        || proof.original().inputs().pure().is_none()
    {
        return Err(conflict());
    }
    Ok(proof)
}

/// Verify an immutable committed decision before consulting current queue,
/// allocation head or execution settings. Unknown-COMMIT recovery never repeats
/// Q1, graduation, a rejection counter or version allocation.
async fn read_original<'checked, 'connection>(
    tx: &'checked Transaction<'connection>,
    id: Uuid,
    decision_id: Uuid,
    expected: Option<(&WebUiAuthenticatedCaller, &ComponentReviewDecisionRequest)>,
    owner: &InstalledMontyCatalogue,
    prepared: Option<&CompleteValidatorQ1>,
    retained: Option<&RetainedReviewSubmission>,
) -> Result<Option<VerifiedComponentDecision<'checked, 'connection>>, Error> {
    let Some(header) = tx.query_opt(
        "SELECT submission_id,octet_length(decision_bytes),checksum,approval_id FROM reborn_component_human_decisions WHERE decision_id=$1",
        &[&decision_id],
    ).await.map_err(unavailable)? else {return Ok(None);};
    if header.get::<_, Uuid>(0) != id {
        return Err(conflict());
    }
    let loaded_subject;
    let retained = match retained {
        Some(retained) if retained.id == id => retained,
        Some(_) => return Err(conflict()),
        None => {
            loaded_subject = PgReviewSubmissionStore::read_in_transaction(tx, id)
                .await
                .map_err(unavailable)?
                .ok_or_else(conflict)?;
            &loaded_subject
        }
    };
    let original_limits = revision_limits(retained.preparation.as_ref()).map_err(|_| invalid())?;
    let original_preparation = retained.preparation.as_ref().ok_or_else(invalid)?;
    let length = usize::try_from(header.get::<_, i32>(1)).map_err(|_| invalid())?;
    require_read_capacity(
        length,
        wire_capacity::binary_data_row_bytes(&[Some(length)]),
        original_preparation,
    )?;
    let bytes:String = tx.query_one("SELECT decision_bytes FROM reborn_component_human_decisions WHERE decision_id=$1 AND octet_length(decision_bytes)=$2",
        &[&decision_id,&header.get::<_,i32>(1)]).await.map_err(unavailable)?.get(0);
    let value = strict_json(&bytes, original_limits).map_err(|_| invalid())?;
    let saved: HumanDecision<'_> = serde_json::from_value(value).map_err(|_| invalid())?;
    validate_review(&saved.review_checksum, &saved.semantic_review)?;
    if saved.format != "component-human-decision/1"
        || saved.decision_id != decision_id
        || saved.submission_id != id
        || saved.subject_checksum != retained.checksum
        || saved.approval_id != header.get::<_, Option<Uuid>>(3)
        || expected.is_some_and(|(reviewer, request)| {
            saved.reviewer.as_ref() != reviewer
                || saved.decision != request.decision
                || saved.semantic_review != request.semantic_review
                || saved.review_checksum != request.review_checksum
        })
        || hash(&bytes) != header.get::<_, String>(2)
        || saved.approval_id.is_some() != (saved.decision == Decision::Approve)
    {
        return Err(conflict());
    }
    let preparation = RetainedPreparation::restore_original(
        &saved.preparation_bytes,
        &saved.preparation_checksum,
    )
    .map_err(|_| invalid())?;
    preparation.require_canonical().map_err(|_| invalid())?;
    let limits = limits(&preparation, retained)?;
    strict_json(&bytes, limits).map_err(|_| invalid())?;
    if encode(&saved, limits)? != bytes {
        return Err(invalid());
    }
    let loaded;
    let proof = match prepared {
        Some(proof) => proof,
        None => {
            loaded = full_q1(tx, id, owner).await?;
            &loaded
        }
    };
    let scope = proof.original().review_scope();
    if saved.reviewer.tenant_id.as_str() != scope.tenant_id
        || saved.reviewer.agent_id.as_ref().map(|id| id.as_str()) != Some(scope.agent_id.as_str())
        || saved
            .reviewer
            .project_id
            .as_ref()
            .is_some_and(|id| id.as_str() != scope.project_id)
    {
        return Err(conflict());
    }
    let view = crate::original_human_review::qualified_view(retained, proof, &gates())
        .map_err(|_| invalid())?;
    if saved.review_bytes != view.review_bytes || saved.review_checksum != view.review_checksum {
        return Err(conflict());
    }
    let own = own_record(retained, proof, &saved, &header.get::<_, String>(2), limits)?;
    let own = match (saved.approval_id, own) {
        (Some(approval_id), Some(expected)) => {
            let size: i32 = tx.query_opt("SELECT octet_length(approval_bytes) FROM reborn_component_own_approvals WHERE approval_id=$1", &[&approval_id])
                .await.map_err(unavailable)?.ok_or_else(conflict)?.get(0);
            let size = usize::try_from(size).map_err(|_| invalid())?;
            let frame = wire_capacity::binary_data_row_bytes(&[
                Some(size),
                Some(64),
                Some(16),
                Some(16),
                Some(16),
                Some(8),
            ]);
            require_read_capacity(size, frame, original_preparation)?;
            require_read_capacity(size, frame, &preparation)?;
            let actual=tx.query_opt("SELECT approval_bytes,checksum,decision_id,submission_id,component_id,candidate_version FROM reborn_component_own_approvals WHERE approval_id=$1",&[&approval_id]).await.map_err(unavailable)?.ok_or_else(conflict)?;
            if actual.get::<_, String>(0) != expected.bytes
                || actual.get::<_, String>(1) != hash(&expected.bytes)
                || actual.get::<_, Uuid>(2) != decision_id
                || actual.get::<_, Uuid>(3) != id
                || actual.get::<_, Uuid>(4) != retained.candidate.uuid
                || u64::try_from(actual.get::<_, i64>(5)).ok() != Some(retained.candidate.version)
            {
                return Err(conflict());
            }
            let mut context = Vec::new();
            context
                .try_reserve_exact(retained.dependencies.len())
                .map_err(|_| invalid())?;
            context.extend_from_slice(&retained.dependencies);
            let mut subject_checksum = [0; 32];
            hex::decode_to_slice(&retained.checksum, &mut subject_checksum)
                .map_err(|_| invalid())?;
            Some(VerifiedPureOwnApproval {
                transaction: tx,
                root: retained.candidate,
                approval_id,
                approval_checksum: Sha256::digest(expected.bytes.as_bytes()).into(),
                subject_checksum,
                submission_id: retained.id,
                decision_id,
                decision_checksum: Sha256::digest(bytes.as_bytes()).into(),
                phase_confirmation_checksum: proof.checksum(),
                phase_qualification_checksum: proof.original().binding_checksum(),
                context,
                interface: expected.interface,
            })
        }
        (None, None) => {
            if tx.query_one("SELECT EXISTS(SELECT 1 FROM reborn_component_own_approvals WHERE submission_id=$1)",&[&id]).await.map_err(unavailable)?.get::<_,bool>(0) {return Err(conflict());}
            None
        }
        _ => return Err(invalid()),
    };
    Ok(Some(VerifiedComponentDecision {
        receipt: receipt(&saved),
        own,
    }))
}

/// Historical original readback for the existing operator getter, sharing the
/// same strict verifier as identical decision retry. Reuse its actual checked
/// native phase proof; no mutable queue/current-head lookup and no re-execution.
pub(crate) async fn inspect(
    tx: &Transaction<'_>,
    retained: &RetainedReviewSubmission,
    owner: Option<&InstalledMontyCatalogue>,
    prepared: Option<&CompleteValidatorQ1>,
) -> Result<Option<ComponentReviewDecisionReceipt>, Error> {
    Ok(
        super::inspect_verified_original_pure_decision(tx, retained, owner, prepared)
            .await?
            .map(VerifiedComponentDecision::into_receipt),
    )
}

/// One B1-owned strict reader for B2's checker and the existing DTO projection.
/// The returned reference cannot leave this transaction or be manufactured from
/// a receipt/selection pin; all native evidence is verified in read_original.
pub(crate) async fn inspect_verified<'checked, 'connection>(
    tx: &'checked Transaction<'connection>,
    retained: &RetainedReviewSubmission,
    owner: Option<&InstalledMontyCatalogue>,
    prepared: Option<&CompleteValidatorQ1>,
) -> Result<Option<VerifiedComponentDecision<'checked, 'connection>>, Error> {
    let id = retained.id;
    let Some(row) = tx
        .query_opt(
            "SELECT d.decision_id,d.approval_id,a.checksum FROM reborn_component_human_decisions d LEFT JOIN reborn_component_own_approvals a ON a.approval_id=d.approval_id WHERE d.submission_id=$1",
            &[&id],
        )
        .await
        .map_err(unavailable)?
    else {
        return Ok(None);
    };
    let owner = owner.ok_or_else(|| unavailable("original decision owner unavailable"))?;
    if let Some(approval_id) = row.get::<_, Option<Uuid>>(1) {
        // These are untrusted index selectors, not approval. The resolver below
        // authenticates the exact full original through the same strict core.
        let checksum = row.get::<_, Option<String>>(2).ok_or_else(conflict)?;
        let reference = OwnApprovalReference::from_value(
            retained.candidate.uuid,
            &serde_json::json!({"root":retained.candidate,"approval_id":approval_id,
                "approval_checksum":checksum,"subject_checksum":retained.checksum}),
        )
        .map_err(|_| invalid())?;
        return super::resolve_original_pure_own_reference(
            tx,
            &reference,
            owner,
            Some(retained),
            prepared,
        )
        .await
        .map(Some);
    }
    read_original(tx, id, row.get(0), None, owner, prepared, Some(retained)).await
}

/// Resolve an exact passive B2 reference into this owner's checked original.
/// Metadata equality is only the final comparison: the same native Q1/human/
/// own-record verifier must succeed first. Missing or foreign records fail
/// closed; no current queue/head, write, requalification or fallback is used.
/// Optional caller facts reuse the existing GET's already checked snapshot.
pub(crate) async fn resolve_reference<'checked, 'connection>(
    tx: &'checked Transaction<'connection>,
    wanted: &OwnApprovalReference,
    owner: &InstalledMontyCatalogue,
    retained: Option<&RetainedReviewSubmission>,
    prepared: Option<&CompleteValidatorQ1>,
) -> Result<VerifiedComponentDecision<'checked, 'connection>, Error> {
    if wanted.root().class_code != 22 {
        return Err(conflict());
    }
    let row = tx.query_opt(
        "SELECT submission_id,decision_id,component_id,candidate_version FROM reborn_component_own_approvals WHERE approval_id=$1",
        &[&wanted.approval_id()],
    ).await.map_err(unavailable)?.ok_or_else(conflict)?;
    if row.get::<_, Uuid>(2) != wanted.root().uuid
        || u64::try_from(row.get::<_, i64>(3)).ok() != Some(wanted.root().version)
    {
        return Err(conflict());
    }
    let verified = read_original(tx, row.get(0), row.get(1), None, owner, prepared, retained)
        .await?
        .ok_or_else(conflict)?;
    let own = verified.own_approval().ok_or_else(conflict)?;
    if own.root() != wanted.root()
        || own.approval_id() != wanted.approval_id()
        || own.approval_checksum() != wanted.approval_checksum()
        || own.subject_checksum() != wanted.subject_checksum()
    {
        return Err(conflict());
    }
    Ok(verified)
}

const INSERT_DECISION: &str = "INSERT INTO reborn_component_human_decisions(decision_id,submission_id,approval_id,decision_bytes,checksum) VALUES($1,$2,$3,$4,$5)";
const INSERT_OWN: &str = "INSERT INTO reborn_component_own_approvals(approval_id,decision_id,submission_id,component_id,candidate_version,approval_bytes,checksum) VALUES($1,$2,$3,$4,$5,$6,$7)";

async fn write(
    tx: &Transaction<'_>,
    exchange: &Exchange<'_>,
) -> Result<ComponentReviewDecisionReceipt, Error> {
    let Exchange {
        id,
        decision_id,
        reviewer,
        request,
        preparation: supplied,
        queue,
        owner,
        ..
    } = exchange;
    let (id, decision_id) = (*id, *decision_id);
    let retained = PgReviewSubmissionStore::read_in_transaction(tx, id)
        .await
        .map_err(unavailable)?
        .ok_or_else(conflict)?;
    if retained.candidate.class_code != 22 || retained.function_partner.is_some() {
        return Err(Error::Invalid(
            "original human decision profile unsupported; standalone Pure required".into(),
        ));
    }
    let proof = full_q1(tx, id, owner).await?;
    let scope = proof.original().review_scope();
    if reviewer.tenant_id.as_str() != scope.tenant_id
        || reviewer.agent_id.as_ref().map(|id| id.as_str()) != Some(scope.agent_id.as_str())
        || reviewer
            .project_id
            .as_ref()
            .is_some_and(|id| id.as_str() != scope.project_id)
    {
        return Err(conflict());
    }
    let candidate = queue
        .capture_reviewed_q2_in_transaction(tx, scope, retained.candidate.uuid)
        .await
        .map_err(original_review_error)?;
    candidate
        .require_subject(&proof.subject())
        .map_err(original_review_error)?;
    let head=tx.query_opt("SELECT class_code,last_version FROM reborn_component_revision_heads WHERE component_id=$1 FOR UPDATE",&[&retained.candidate.uuid]).await.map_err(unavailable)?.ok_or_else(conflict)?;
    if head.get::<_, i16>(0) != 22
        || u64::try_from(head.get::<_, i64>(1)).ok() != Some(retained.candidate.version)
    {
        return Err(conflict());
    }
    let view = crate::original_human_review::qualified_view(&retained, &proof, &gates())
        .map_err(|_| invalid())?;
    if request.review_checksum != view.review_checksum {
        return Err(conflict());
    }
    let captured;
    let preparation = match *supplied {
        Some(preparation) => preparation,
        None => {
            captured = owner
                .capture_task_preparation()
                .await
                .map_err(unavailable)?;
            captured.original()
        }
    };
    preparation.require_canonical().map_err(|_| invalid())?;
    let limits = limits(preparation, &retained)?;
    let approval_id = (request.decision == Decision::Approve).then(Uuid::new_v4);
    let decision = HumanDecision {
        format: Cow::Borrowed("component-human-decision/1"),
        decision_id,
        submission_id: id,
        subject_checksum: Cow::Borrowed(&retained.checksum),
        reviewer: Cow::Borrowed(reviewer),
        decision: request.decision,
        semantic_review: Cow::Borrowed(&request.semantic_review),
        review_bytes: Cow::Borrowed(&view.review_bytes),
        review_checksum: Cow::Borrowed(&view.review_checksum),
        preparation_bytes: Cow::Borrowed(preparation.bytes()),
        preparation_checksum: Cow::Borrowed(preparation.checksum()),
        approval_id,
    };
    let bytes = encode(&decision, limits)?;
    let checksum = hash(&bytes);
    let own = own_record(&retained, &proof, &decision, &checksum, limits)?;
    let decision_frame = wire_capacity::unnamed_typed_request_bytes(
        INSERT_DECISION.len(),
        &[16, 16, approval_id.map_or(0, |_| 16), bytes.len(), 64],
    )
    .ok_or_else(invalid)?;
    let own_frame = own
        .as_ref()
        .map(|record| {
            wire_capacity::unnamed_typed_request_bytes(
                INSERT_OWN.len(),
                &[16, 16, 16, 16, 8, record.bytes.len(), 64],
            )
            .ok_or_else(invalid)
        })
        .transpose()?
        .unwrap_or(0);
    let transport = preparation.policy().max_ipc_frame_bytes.min(
        retained
            .preparation
            .as_ref()
            .ok_or_else(invalid)?
            .policy()
            .max_ipc_frame_bytes,
    );
    if u64::try_from(decision_frame.max(own_frame)).map_err(|_| invalid())? > transport {
        return Err(invalid());
    }
    tx.execute(
        INSERT_DECISION,
        &[&decision_id, &id, &approval_id, &bytes, &checksum],
    )
    .await
    .map_err(unavailable)?;
    if let (Some(approval_id), Some(record)) = (approval_id, own) {
        let bytes = record.bytes;
        let version = i64::try_from(retained.candidate.version).map_err(|_| invalid())?;
        tx.execute(
            INSERT_OWN,
            &[
                &approval_id,
                &decision_id,
                &id,
                &retained.candidate.uuid,
                &version,
                &bytes,
                &hash(&bytes),
            ],
        )
        .await
        .map_err(unavailable)?;
        candidate
            .graduate(Some("human"))
            .await
            .map_err(original_review_error)?;
    } else {
        candidate
            .reject(&request.semantic_review)
            .await
            .map_err(original_review_error)?;
    }
    Ok(receipt(&decision))
}

struct Exchange<'a> {
    pool: &'a PgPool,
    queue: &'a ValidationQueueStore,
    owner: &'a InstalledMontyCatalogue,
    id: Uuid,
    decision_id: Uuid,
    reviewer: &'a WebUiAuthenticatedCaller,
    request: &'a ComponentReviewDecisionRequest,
    preparation: Option<&'a RetainedPreparation>,
}
enum ExchangeFailure {
    Unresolved(Error),
    Operation(Error),
}
impl Exchange<'_> {
    async fn run(
        &self,
        write_new: bool,
    ) -> Result<Option<ComponentReviewDecisionReceipt>, ExchangeFailure> {
        let policy = self
            .owner
            .resource_store_settings
            .snapshot()
            .and_then(|p| p.validate())
            .map_err(|error| ExchangeFailure::Unresolved(unavailable(error)))?;
        let io = &self.owner.confirmation_io;
        let scope = io
            .register(self.pool, policy)
            .map_err(|error| ExchangeFailure::Unresolved(unavailable(error)))?;
        let retirement = &scope.retirement;
        let result = tokio::time::timeout(policy.timeout, async {
            let mut client = retirement.acquire().await.map_err(unavailable)?;
            retirement
                .capture_backend(&client)
                .await
                .map_err(unavailable)?;
            let tx = client
                .build_transaction()
                .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
                .read_only(!write_new)
                .start()
                .await
                .map_err(unavailable)?;
            let result = match read_original(
                &tx,
                self.id,
                self.decision_id,
                Some((self.reviewer, self.request)),
                self.owner,
                None,
                None,
            )
            .await?
            {
                Some(verified) => Some(verified.into_receipt()),
                None if write_new => Some(write(&tx, self).await?),
                None => None,
            };
            tx.commit().await.map_err(unavailable)?;
            client.recycle_after_commit();
            Ok(result)
        })
        .await
        .map_err(unavailable)
        .and_then(|r| r);
        // A timeout or dropped SQL future cannot authorize a fresh exchange
        // until the actual backend has physically retired.
        io.joined(retirement)
            .await
            .map_err(|error| ExchangeFailure::Unresolved(unavailable(error)))?;
        result.map_err(ExchangeFailure::Operation)
    }
}

pub(crate) async fn decide(
    pool: &PgPool,
    queue: &ValidationQueueStore,
    owner: &InstalledMontyCatalogue,
    reviewer: ComponentHumanReviewer,
    submission: &str,
    request: ComponentReviewDecisionRequest,
    preparation: Option<RetainedPreparation>,
) -> Result<ComponentReviewDecisionReceipt, Error> {
    let id = identifier(submission)?;
    let decision_id = identifier(&request.decision_id)?;
    validate_review(&request.review_checksum, &request.semantic_review)?;
    let exchange = Exchange {
        pool,
        queue,
        owner,
        id,
        decision_id,
        reviewer: reviewer.caller(),
        request: &request,
        preparation: preparation.as_ref(),
    };
    match exchange.run(true).await {
        Ok(Some(receipt)) => Ok(receipt),
        Ok(None) => Err(unavailable("decision absent")),
        Err(ExchangeFailure::Operation(primary @ Error::Unavailable(_))) => {
            match exchange.run(false).await {
                Ok(Some(receipt)) => Ok(receipt),
                Ok(None) => Err(primary),
                Err(ExchangeFailure::Unresolved(error) | ExchangeFailure::Operation(error)) => {
                    Err(error)
                }
            }
        }
        Err(ExchangeFailure::Unresolved(error) | ExchangeFailure::Operation(error)) => Err(error),
    }
}
