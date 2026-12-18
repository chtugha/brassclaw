//! Read-only inspection of passive later preparations. Checking-program
//! qualification is a prerequisite, never a candidate verdict or dispatch grant.
use crate::{RebornBuildError, bootstrap_reply_validation::invalid};
use brassclaw_engine::memory::retained_validator::RetainedValidatorCoverage;
use brassclaw_product_workflow::{
    ReviewCheckerPrerequisiteView, ReviewPhasePreparationView, ReviewPhaseQualificationStatus,
    ReviewPhaseQualificationView, ReviewQualificationOrigin, ReviewQualificationReference,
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

pub(crate) struct OriginalPhaseInspection {
    pub(crate) view: Option<ReviewPhasePreparationView>,
    pub(crate) original: Option<
        std::sync::Arc<crate::catalogue_review_preparation::QualifiedValidatorPhaseOriginal>,
    >,
    pub(crate) confirmation: Option<crate::review_work_confirmation::CompleteValidatorQ1>,
}
impl OriginalPhaseInspection {
    fn without_confirmation(view: Option<ReviewPhasePreparationView>) -> Self {
        Self {
            view,
            original: None,
            confirmation: None,
        }
    }
}
#[cfg(test)]
pub(crate) async fn inspect(
    tx: &Transaction<'_>,
    submission: Uuid,
    catalogue: Option<&crate::installed_monty_catalogue::InstalledMontyCatalogue>,
) -> Result<Option<ReviewPhasePreparationView>, RebornBuildError> {
    Ok(inspect_original(tx, submission, catalogue).await?.view)
}
pub(crate) async fn inspect_original(
    tx: &Transaction<'_>,
    submission: Uuid,
    catalogue: Option<&crate::installed_monty_catalogue::InstalledMontyCatalogue>,
) -> Result<OriginalPhaseInspection, RebornBuildError> {
    let Some(saved) = selection::read_phase_in_transaction(
        tx,
        submission,
        ReviewSelectionPhase::Q1,
        REVISION_LIMITS,
    )
    .await
    .map_err(invalid)?
    else {
        return Ok(OriginalPhaseInspection::without_confirmation(None));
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
        qualification_binding: None,
        work: None,
    };
    let Some(catalogue) = catalogue else {
        return Ok(OriginalPhaseInspection::without_confirmation(Some(view)));
    };
    use crate::catalogue_review_preparation::ReadBinding;
    let binding =
        crate::catalogue_review_preparation::read_with_phase(tx, &saved, catalogue).await?;
    let projected = match binding {
        ReadBinding::Missing => None,
        ReadBinding::Unsupported {
            checksum,
            profile,
            scope,
        } => Some((
            ReviewPhaseQualificationStatus::UnsupportedOriginalProfile,
            checksum,
            profile,
            scope,
        )),
        ReadBinding::Checked(original) => Some((
            ReviewPhaseQualificationStatus::CheckedPreparation,
            original.checksum().to_owned(),
            original.profile().clone(),
            original.scope(),
        )),
    };
    if let Some((status, binding_checksum, profile, scope)) = projected {
        view.qualification_binding = Some(ReviewPhaseQualificationView {
            scope: scope.into(),
            status,
            binding_checksum,
            profile: ReviewQualificationReference {
                id: profile.id.to_string(),
                checksum: profile.checksum,
            },
        });
    }
    let mut confirmation = None;
    let original =
        crate::catalogue_review_preparation::read_phase_original(tx, submission, catalogue).await?;
    if let Some(original) = &original
        && original.execution_context(catalogue)?.is_some()
        && let Some(state) = catalogue
            .read_catalogue_phase_work_in_transaction(tx, original)
            .await?
    {
        use brassclaw_product_workflow::{ReviewPhaseWorkStatus as Status, ReviewPhaseWorkView};
        use brassclaw_turns::private_work::PrivateWorkStatus;
        let mut work = ReviewPhaseWorkView {
            status: match state.status {
                PrivateWorkStatus::AwaitingPreparation => Status::AwaitingPreparation,
                PrivateWorkStatus::Ready => Status::Ready,
                PrivateWorkStatus::Claimed => Status::Running,
                PrivateWorkStatus::ReconciliationRequired => Status::ReconciliationRequired,
                PrivateWorkStatus::Cancelled => Status::Cancelled,
                PrivateWorkStatus::Settled => Status::NativeTerminalUnacknowledged,
            },
            work_id: state.request.work_id().to_string(),
            run_id: state.request.run_id().as_uuid().to_string(),
            delivery_checksum: None,
            confirmation_checksum: None,
            checks_succeeded: None,
            q1_qualified: false,
        };
        if let Some(delivery) = crate::pg_monty_admission::PgMontyAdmission::read_private_delivery(
            tx,
            state.request.work_id(),
            state.request.context(),
        )
        .await
        .map_err(invalid)?
        {
            work.delivery_checksum = Some(hex::encode(delivery.checksum()));
            work.status = Status::DeliveryAwaitingConfirmation;
            if let Some(proof) =
                crate::review_work_confirmation::read_checked_phase(tx, submission, catalogue)
                    .await
                    .map_err(invalid)?
            {
                let passed = proof.succeeded();
                work.confirmation_checksum = Some(hex::encode(proof.checksum()));
                confirmation = Some(proof);
                work.checks_succeeded = Some(passed);
                work.q1_qualified = passed;
                work.status = if passed {
                    Status::QualifiedQ1Passed
                } else {
                    Status::QualifiedQ1Failed
                };
            }
        }
        view.work = Some(work);
    }
    if let Some(program) = catalogue.behavior_checkers.profile_program() {
        let selection = program
            .inputs()
            .instruction()
            .retained_selection()
            .map_err(invalid)?;
        if saved.validator_bytes() == selection.exact_bytes()
            && let Some(profile) = catalogue
                .behavior_checkers
                .qualified_profile(tx, &catalogue.worker_image, saved.validator_bytes())
                .await?
        {
            // Decode only the already authenticated closed profile. This is a
            // read-only projection, never a descriptor-to-authority conversion.
            let descriptor: serde_json::Value =
                serde_json::from_str(profile.descriptor()).map_err(invalid)?;
            let proofs =
                |key: &str| -> Result<Vec<ReviewQualificationReference>, RebornBuildError> {
                    descriptor[key]
                        .as_array()
                        .ok_or_else(|| invalid("Pure profile proof group missing"))?
                        .iter()
                        .map(|value| {
                            let proof: SourceProofReference =
                                serde_json::from_value(value.clone()).map_err(invalid)?;
                            Ok(ReviewQualificationReference {
                                id: proof.id.to_string(),
                                checksum: proof.checksum,
                            })
                        })
                        .collect()
                };
            let mut workflows = proofs("literal_workflow")?;
            workflows.extend(proofs("original_workflow")?);
            view.checker_prerequisite = Some(ReviewCheckerPrerequisiteView {
                scope: "pure-behavior-checking-only".into(),
                validator_selection_checksum: checksum(selection.exact_bytes()),
                worker_checksum: hex::encode(catalogue.worker_image.checksum()),
                workflow_origin: if descriptor["literal_origin"] == "provisioning"
                    && descriptor["original_origin"] == "provisioning"
                {
                    ReviewQualificationOrigin::Provisioning
                } else {
                    ReviewQualificationOrigin::NativeDevelopment
                },
                checking_functions: proofs("checking_functions")?,
                checking_workflows: workflows,
            });
            return Ok(OriginalPhaseInspection {
                view: Some(view),
                original,
                confirmation,
            });
        }
    }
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
        return Ok(OriginalPhaseInspection {
            view: Some(view),
            original,
            confirmation,
        });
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
    Ok(OriginalPhaseInspection {
        view: Some(view),
        original,
        confirmation,
    })
}
