//! Read-only inspection of passive later preparations. Checking-program
//! qualification is a prerequisite, never a candidate verdict or dispatch grant.
use crate::{RebornBuildError, bootstrap_reply_validation::invalid};
use brassclaw_engine::memory::retained_validator::RetainedValidatorCoverage;
use brassclaw_product_workflow::{
    ReviewCheckerPrerequisiteView, ReviewPhasePreparationView, ReviewQualificationOrigin,
    ReviewQualificationReference,
};
use brassclaw_skills::{
    component_revision::REVISION_LIMITS,
    review_submission_store::selection::{self, ReviewSelectionPhase, SourceProofReference},
};
use sha2::{Digest, Sha256};
use tokio_postgres::Transaction;
use uuid::Uuid;

fn checksum(bytes: &str) -> String {
    hex::encode(Sha256::digest(bytes.as_bytes()))
}

pub(crate) async fn inspect(
    tx: &Transaction<'_>,
    submission: Uuid,
    catalogue: Option<&crate::installed_monty_catalogue::InstalledMontyCatalogue>,
) -> Result<Option<ReviewPhasePreparationView>, RebornBuildError> {
    let Some(saved) = selection::read_phase_in_transaction(
        tx,
        submission,
        ReviewSelectionPhase::Q1,
        REVISION_LIMITS,
    )
    .await
    .map_err(invalid)?
    else {
        return Ok(None);
    };
    // Reuse the full retained inspector's preparation reconstruction, not just
    // a JSON rule list. No candidate or checking function is executed here.
    RetainedValidatorCoverage::restore_preparation(&saved).map_err(invalid)?;
    let preparation = saved
        .phase_preparation()
        .ok_or_else(|| invalid("passive phase original policy missing"))?;
    let mut view = ReviewPhasePreparationView {
        phase: saved.phase().as_str().into(),
        selection_checksum: checksum(saved.bytes()),
        preparation_checksum: preparation.checksum().into(),
        checker_prerequisite: None,
    };
    let Some(catalogue) = catalogue else {
        return Ok(Some(view));
    };
    let Some(checked) = catalogue
        .catalogue_checkers
        .qualified_check_set(
            tx,
            &catalogue.checker_prerequisites,
            &catalogue.worker_image,
            saved.validator_bytes(),
        )
        .await?
    else {
        return Ok(Some(view));
    };
    let validator_bytes = checked
        .program()
        .inputs()
        .instruction()
        .retained_selection()
        .map_err(invalid)?;
    let reference = |proof: &SourceProofReference| ReviewQualificationReference {
        id: proof.id.to_string(),
        checksum: proof.checksum.clone(),
    };
    view.checker_prerequisite = Some(ReviewCheckerPrerequisiteView {
        scope: "catalogue-structural-checking-only".into(),
        validator_selection_checksum: checksum(validator_bytes.exact_bytes()),
        worker_checksum: hex::encode(checked.worker_checksum()),
        workflow_origin: if checked.transferred_workflow() {
            ReviewQualificationOrigin::Provisioning
        } else {
            ReviewQualificationOrigin::NativeDevelopment
        },
        checking_functions: checked.checker_proofs().iter().map(reference).collect(),
        checking_workflows: checked.workflow_proofs().iter().map(reference).collect(),
    });
    Ok(Some(view))
}
