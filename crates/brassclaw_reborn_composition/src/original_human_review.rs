//! Read-only original review preparation in the existing operator getter's
//! coherent snapshot. This issues neither human evidence nor an approval.
use brassclaw_product_workflow::{
    ComponentHumanReviewGates, ComponentHumanReviewQueueStatus as Queue,
    ComponentHumanReviewStatus as Status, ComponentHumanReviewView,
};
use brassclaw_skills::{
    component_revision::revision_limits,
    review_submission_store::{PgReviewSubmissionStore, RetainedReviewSubmission},
    value_contract::{ContractLimits, strict_json},
};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio_postgres::Transaction;

use crate::{
    RebornBuildError, bootstrap_reply_validation::invalid,
    catalogue_review_preparation::QualifiedValidatorPhaseOriginal,
    installed_monty_catalogue::InstalledMontyCatalogue,
    review_work_confirmation::CompleteValidatorQ1, validation_queue::ValidationQueueStore,
};

/// Borrow complete originals until the aggregate envelope has been counted.
/// The immutable plan includes its exact source view and declared expectations;
/// checking_inputs includes actual accepted/refused bindings and observations.
#[derive(Serialize)]
struct Envelope<'a> {
    format: &'static str,
    subject: &'a Value,
    original_preparation_bytes: Option<&'a str>,
    plan_bytes: Option<&'a str>,
    checking_inputs: Option<&'a Value>,
    case_set_reference_bytes: Option<&'a str>,
    phase_selection_bytes: Option<&'a str>,
    phase_preparation_bytes: Option<&'a str>,
    qualification_binding_bytes: Option<&'a str>,
    phase_confirmation_bytes: Option<&'a str>,
    gates: &'a ComponentHumanReviewGates,
}

fn encode(
    envelope: &Envelope<'_>,
    limits: ContractLimits,
) -> Result<ComponentHumanReviewView, RebornBuildError> {
    let bytes = crate::pure_case_evidence::encode_original(
        envelope,
        u64::try_from(limits.max_bytes).map_err(invalid)?,
    )
    .map_err(invalid)?;
    // Per-input validity does not establish aggregate depth/node/byte capacity.
    // Reject the whole view; never truncate or claim missing facts are complete.
    strict_json(&bytes, limits).map_err(invalid)?;
    let mut digest = Sha256::new();
    digest.update(b"component-human-review/1\0");
    digest.update(bytes.as_bytes());
    Ok(ComponentHumanReviewView {
        review_bytes: bytes,
        review_checksum: hex::encode(digest.finalize()),
        gates: envelope.gates.clone(),
    })
}

pub(crate) async fn inspect(
    tx: &Transaction<'_>,
    retained: &RetainedReviewSubmission,
    queued: bool,
    owner: Option<&InstalledMontyCatalogue>,
    phase: Option<&QualifiedValidatorPhaseOriginal>,
    confirmation: Option<&CompleteValidatorQ1>,
) -> Result<ComponentHumanReviewView, RebornBuildError> {
    let supported = retained.candidate.class_code == 22 && retained.function_partner.is_none();
    let pending_inputs = if supported && phase.is_none() {
        match owner {
            Some(owner) => {
                owner
                    .complete_pure_inputs_in_transaction(tx, retained.id)
                    .await?
            }
            None => None,
        }
    } else {
        None
    };
    let inputs = phase
        .and_then(|phase| phase.inputs().pure())
        .or(pending_inputs.as_deref());
    let phase_subject = phase.map(QualifiedValidatorPhaseOriginal::subject);
    let limits = revision_limits(retained.preparation.as_ref()).map_err(invalid)?;
    let fallback = if phase_subject.is_none() && inputs.is_none() {
        PgReviewSubmissionStore::read_validator_subject_in_transaction(tx, retained.id, limits)
            .await
            .map_err(invalid)?
    } else {
        None
    };
    let subject = phase_subject
        .as_deref()
        .or_else(|| inputs.map(|inputs| inputs.source().subject()))
        .or(fallback.as_ref())
        .ok_or_else(|| invalid("original human review subject missing"))?;
    if subject.submission_id() != retained.id
        || subject.subject_checksum() != retained.checksum
        || subject.candidate() != retained.candidate
        || confirmation.is_some_and(|proof| {
            phase.is_none_or(|phase| {
                proof.original().binding_checksum() != phase.binding_checksum()
                    || proof.subject().submission_id() != retained.id
                    || proof.subject().subject_checksum() != retained.checksum
            })
        })
    {
        return Err(invalid("original human review bindings differ"));
    }
    let status = if !supported {
        Status::UnsupportedSubject
    } else if owner.is_none() {
        Status::OwnerUnavailable
    } else if retained.preparation.is_none() {
        Status::OriginalPreparationMissing
    } else if inputs.is_none() {
        Status::OriginalInputsPending
    } else {
        match confirmation {
            Some(proof) if proof.succeeded() => Status::QualifiedQ1Passed,
            Some(_) => Status::QualifiedQ1Failed,
            None => Status::QualifiedQ1Pending,
        }
    };
    let queue = if !queued {
        Queue::Unbound
    } else if ValidationQueueStore::original_q2_queue_is_current(tx, retained.id)
        .await
        .map_err(invalid)?
    {
        Queue::Q2PendingExact
    } else if ValidationQueueStore::original_queue_is_current(tx, retained.id)
        .await
        .map_err(invalid)?
    {
        Queue::Q1PendingExact
    } else {
        Queue::Changed
    };
    let decision_supported = supported
        && owner.is_some()
        && status == Status::QualifiedQ1Passed
        && queue == Queue::Q2PendingExact;
    let gates = ComponentHumanReviewGates {
        status,
        queue,
        current_base_checked: false,
        semantic_review_required: true,
        q2_decision_supported: decision_supported,
    };
    encode_original_view(retained, subject, inputs, phase, confirmation, &gates)
}

/// Reconstruct the complete immutable view for an actual successful Pure Q1.
/// Gates must come from the closed decision owner's checked original; neither
/// posted JSON nor this view grants human/own approval. No current queue read.
pub(crate) fn qualified_view(
    retained: &RetainedReviewSubmission,
    proof: &CompleteValidatorQ1,
    gates: &ComponentHumanReviewGates,
) -> Result<ComponentHumanReviewView, RebornBuildError> {
    let phase = proof.original();
    let subject = proof.subject();
    if !proof.succeeded()
        || proof.class_code() != 22
        || subject.is_function_review()
        || subject.submission_id() != retained.id
        || subject.subject_checksum() != retained.checksum
        || subject.candidate() != retained.candidate
        || gates.status != Status::QualifiedQ1Passed
        || gates.queue != Queue::Q2PendingExact
        || gates.current_base_checked
        || !gates.semantic_review_required
        || !gates.q2_decision_supported
    {
        return Err(invalid("original Pure human review gates differ"));
    }
    let inputs = phase
        .inputs()
        .pure()
        .ok_or_else(|| invalid("original Pure inputs missing"))?;
    encode_original_view(
        retained,
        &subject,
        Some(inputs),
        Some(phase),
        Some(proof),
        gates,
    )
}

fn encode_original_view(
    retained: &RetainedReviewSubmission,
    subject: &brassclaw_skills::review_submission_store::RetainedValidatorSubject,
    inputs: Option<&crate::pure_behavior_review::OriginalInputs>,
    phase: Option<&QualifiedValidatorPhaseOriginal>,
    confirmation: Option<&CompleteValidatorQ1>,
    gates: &ComponentHumanReviewGates,
) -> Result<ComponentHumanReviewView, RebornBuildError> {
    let limits = revision_limits(retained.preparation.as_ref()).map_err(invalid)?;
    let selection = phase.map(QualifiedValidatorPhaseOriginal::selection);
    let preparation = phase.map(QualifiedValidatorPhaseOriginal::preparation);
    let envelope = Envelope {
        format: "component-human-review/1",
        subject: subject.value(),
        original_preparation_bytes: retained.preparation.as_ref().map(|p| p.bytes()),
        plan_bytes: inputs.map(|inputs| inputs.plan().bytes()),
        checking_inputs: inputs.map(|inputs| inputs.inputs()),
        case_set_reference_bytes: inputs.map(|inputs| inputs.references()),
        phase_selection_bytes: selection.as_ref().map(|selection| selection.bytes()),
        phase_preparation_bytes: preparation.as_ref().map(|p| p.bytes()),
        qualification_binding_bytes: phase.map(QualifiedValidatorPhaseOriginal::binding_bytes),
        phase_confirmation_bytes: confirmation.map(CompleteValidatorQ1::bytes),
        gates,
    };
    // Respect all participating original captures rather than adopting today's
    // settings or silently raising a cap for the larger human-review envelope.
    let mut limits = limits;
    if let Some(inputs) = inputs {
        let captured = inputs.limits();
        limits.max_bytes = limits.max_bytes.min(captured.max_bytes);
        limits.max_nodes = limits.max_nodes.min(captured.max_nodes);
        limits.max_depth = limits.max_depth.min(captured.max_depth);
    }
    if let Some(preparation) = preparation.as_ref() {
        let captured = revision_limits(Some(preparation.original())).map_err(invalid)?;
        limits.max_bytes = limits.max_bytes.min(captured.max_bytes);
        limits.max_nodes = limits.max_nodes.min(captured.max_nodes);
        limits.max_depth = limits.max_depth.min(captured.max_depth);
    }
    encode(&envelope, limits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_envelope_requires_aggregate_capacity_and_binds_its_gates() {
        let subject = serde_json::json!({"candidate":{"nested":[1,2,3]}});
        let gates = ComponentHumanReviewGates {
            status: Status::OriginalInputsPending,
            queue: Queue::Q1PendingExact,
            current_base_checked: false,
            semantic_review_required: true,
            q2_decision_supported: false,
        };
        let mut envelope = Envelope {
            format: "component-human-review/1",
            subject: &subject,
            original_preparation_bytes: None,
            plan_bytes: None,
            checking_inputs: None,
            case_set_reference_bytes: None,
            phase_selection_bytes: None,
            phase_preparation_bytes: None,
            qualification_binding_bytes: None,
            phase_confirmation_bytes: None,
            gates: &gates,
        };
        let limits = brassclaw_skills::component_revision::REVISION_LIMITS;
        let view = encode(&envelope, limits).unwrap();
        let exact = view.review_bytes.len();
        assert!(
            encode(
                &envelope,
                ContractLimits {
                    max_bytes: exact,
                    ..limits
                }
            )
            .is_ok()
        );
        assert!(
            encode(
                &envelope,
                ContractLimits {
                    max_bytes: exact - 1,
                    ..limits
                }
            )
            .is_err()
        );
        assert!(
            encode(
                &envelope,
                ContractLimits {
                    max_nodes: 3,
                    ..limits
                }
            )
            .is_err()
        );
        assert!(
            encode(
                &envelope,
                ContractLimits {
                    max_depth: 2,
                    ..limits
                }
            )
            .is_err()
        );
        let changed = ComponentHumanReviewGates {
            queue: Queue::Changed,
            ..gates.clone()
        };
        envelope.gates = &changed;
        assert_ne!(
            encode(&envelope, limits).unwrap().review_checksum,
            view.review_checksum
        );
    }
}
