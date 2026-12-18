//! Immutable positive binding to a passive metadata-Q1 preparation. A checked
//! value authenticates preparation only; it is no candidate verdict, claim,
//! settled execution, human approval or permission to dispatch.
use crate::{RebornBuildError, bootstrap_reply_validation::invalid};
use brassclaw_engine::memory::retained_validator::RetainedValidatorCoverage;
use brassclaw_skills::{
    component_revision::REVISION_LIMITS,
    review_submission_store::{
        PgReviewSubmissionStore, RetainedValidatorSubject, queue,
        selection::{self, RetainedValidatorSelection, ReviewSelectionPhase, SourceProofReference},
    },
    value_contract::strict_json,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio_postgres::Transaction;
use uuid::Uuid;

#[path = "validator_phase_profile.rs"]
mod profiles;
use profiles::{Kind, Profile};
#[path = "catalogue_phase_original.rs"]
mod phase;
pub(crate) use phase::{QualifiedValidatorPhaseOriginal, read_phase_original};

#[cfg(test)]
#[path = "catalogue_review_preparation_tests.rs"]
pub(crate) mod tests;

fn checksum(bytes: &str) -> String {
    crate::bootstrap_evidence::checksum(bytes)
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    format: String,
    phase: String,
    submission_id: Uuid,
    subject_checksum: String,
    selection_checksum: String,
    preparation_checksum: String,
    profile: SourceProofReference,
    profile_bytes: String,
    queue_bindings: Vec<SourceProofReference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    original_pure_inputs: Option<serde_json::Value>,
}

pub(crate) enum ReadBinding {
    Missing,
    /// Preserved original; do not capture today's settings or overwrite it.
    Unsupported {
        checksum: String,
        profile: SourceProofReference,
        scope: &'static str,
    },
    Checked(Box<CheckedPreparation>),
}
pub(crate) struct CheckedPreparation {
    binding: Binding,
    bytes: String,
    checksum: String,
    subject: Arc<RetainedValidatorSubject>,
    inputs: profiles::PhaseInputs,
}
impl CheckedPreparation {
    pub(crate) fn scope(&self) -> &'static str {
        self.inputs.binding_scope()
    }
    pub(crate) fn checksum(&self) -> &str {
        &self.checksum
    }
    pub(crate) fn profile(&self) -> &SourceProofReference {
        &self.binding.profile
    }
}

async fn original_queues(
    tx: &Transaction<'_>,
    subject: &RetainedValidatorSubject,
) -> Result<Vec<SourceProofReference>, RebornBuildError> {
    Kind::subject(subject)?;
    let row = tx
        .query_opt(
            "SELECT queue_ids FROM reborn_component_review_queue_requests WHERE submission_id=$1",
            &[&subject.submission_id()],
        )
        .await
        .map_err(invalid)?
        .ok_or_else(|| invalid("Catalogue original queue request missing"))?;
    let ids: Vec<Uuid> = row.get(0);
    if ids.len() != 1 {
        return Err(invalid("Catalogue Q1 requires one nonempty original queue"));
    }
    let binding = queue::read_in_transaction(tx, ids[0])
        .await
        .map_err(invalid)?
        .ok_or_else(|| invalid("Catalogue original queue binding missing"))?;
    binding.require_subject(subject).map_err(invalid)?;
    if binding.candidate().map_err(invalid)? != subject.candidate() {
        return Err(invalid("Catalogue original queue root differs"));
    }
    Ok(vec![SourceProofReference {
        id: ids[0],
        checksum: binding.checksum().into(),
    }])
}

/// Same coherent, policy-first reader for preparation, reconciliation and
/// read-only inspection. No current queue is required to preserve a historical
/// preparation; fresh retention and later admission require their own CAS.
pub(crate) async fn read(
    tx: &Transaction<'_>,
    id: Uuid,
    owner: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
) -> Result<ReadBinding, RebornBuildError> {
    read_selected(tx, id, owner, None).await
}
async fn read_selected(
    tx: &Transaction<'_>,
    id: Uuid,
    owner: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
    expected: Option<Profile<'_>>,
) -> Result<ReadBinding, RebornBuildError> {
    crate::bootstrap_evidence::require_coherent(tx).await?;
    let Some(metadata) = tx
        .query_opt(
            "SELECT checksum,profile_id,octet_length(binding_bytes)
        FROM reborn_component_review_phase_qualifications WHERE submission_id=$1 AND phase='q1'",
            &[&id],
        )
        .await
        .map_err(invalid)?
    else {
        return Ok(ReadBinding::Missing);
    };
    let saved =
        selection::read_phase_in_transaction(tx, id, ReviewSelectionPhase::Q1, REVISION_LIMITS)
            .await
            .map_err(invalid)?
            .ok_or_else(|| invalid("Catalogue positive binding lost its passive selection"))?;
    read_bound(tx, owner, &saved, metadata, expected).await
}

/// Inspection already owns this exact decoded phase in the same snapshot.
/// Reuse it instead of transferring and reconstructing its graph a second time.
pub(crate) async fn read_with_phase(
    tx: &Transaction<'_>,
    saved: &RetainedValidatorSelection,
    owner: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
) -> Result<ReadBinding, RebornBuildError> {
    crate::bootstrap_evidence::require_coherent(tx).await?;
    let Some(metadata) = tx
        .query_opt(
            "SELECT checksum,profile_id,octet_length(binding_bytes)
        FROM reborn_component_review_phase_qualifications WHERE submission_id=$1 AND phase='q1'",
            &[&saved.submission_id()],
        )
        .await
        .map_err(invalid)?
    else {
        return Ok(ReadBinding::Missing);
    };
    read_bound(tx, owner, saved, metadata, None).await
}

async fn read_bound(
    tx: &Transaction<'_>,
    owner: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
    saved: &RetainedValidatorSelection,
    metadata: tokio_postgres::Row,
    expected: Option<Profile<'_>>,
) -> Result<ReadBinding, RebornBuildError> {
    if saved.phase() != ReviewSelectionPhase::Q1 {
        return Err(invalid("Catalogue positive binding requires Q1"));
    }
    let id = saved.submission_id();
    let preparation = saved
        .phase_preparation()
        .ok_or_else(|| invalid("Catalogue phase original policy missing"))?;
    let maximum = i64::try_from(saved.parsing_limits().max_bytes).map_err(invalid)?;
    let row = tx
        .query_one(
            "SELECT CASE WHEN octet_length(binding_bytes)<=$2::bigint THEN binding_bytes END
        FROM reborn_component_review_phase_qualifications WHERE submission_id=$1 AND phase='q1'",
            &[&id, &maximum],
        )
        .await
        .map_err(invalid)?;
    let bytes: String = row
        .get::<_, Option<String>>(0)
        .ok_or_else(|| invalid("Catalogue binding exceeds its original policy"))?;
    let binding: Binding =
        serde_json::from_value(strict_json(&bytes, saved.parsing_limits()).map_err(invalid)?)
            .map_err(invalid)?;
    let digest = checksum(&bytes);
    let subject = PgReviewSubmissionStore::read_validator_subject_in_transaction(
        tx,
        id,
        saved.parsing_limits(),
    )
    .await
    .map_err(invalid)?
    .ok_or_else(|| invalid("Catalogue phase subject original missing"))?;
    // The selection store authenticated its exact graph and captured policy.
    // A checked result below additionally requires byte identity with the
    // already compiled complete profile; unsupported originals grant nothing.
    let kind = Kind::subject(&subject)?;
    let pins = match kind {
        Kind::Catalogue => crate::bootstrap_validator_approval::require_catalogue_profile_wire(
            &binding.profile_bytes,
            saved.parsing_limits(),
        )?,
        Kind::Pure => crate::bootstrap_validator_approval::require_pure_profile_wire(
            &binding.profile_bytes,
            saved.parsing_limits(),
        )?,
    };
    let inputs = profiles::originals(tx, owner, &subject)
        .await?
        .ok_or_else(|| invalid("complete original phase prerequisites missing"))?;
    if inputs.references() != binding.original_pure_inputs {
        return Err(invalid("qualified phase original input references differ"));
    }
    crate::bootstrap_validator_approval::verify_catalogue_profile_pins(tx, &pins).await?;
    let profile_metadata = tx
        .query_opt(
            "SELECT checksum FROM reborn_component_review_evidence WHERE evidence_id=$1",
            &[&binding.profile.id],
        )
        .await
        .map_err(invalid)?
        .ok_or_else(|| invalid("Catalogue profile original is missing"))?;
    if binding.format != kind.binding_format()
        || binding.phase != "q1"
        || binding.submission_id != id
        || binding.subject_checksum != subject.subject_checksum()
        || saved.subject_checksum() != subject.subject_checksum()
        || binding.selection_checksum != checksum(saved.bytes())
        || binding.preparation_checksum != preparation.checksum()
        || digest != metadata.get::<_, String>(0)
        || binding.profile.id != metadata.get::<_, Uuid>(1)
        || binding.profile.checksum != profile_metadata.get::<_, String>(0)
        || usize::try_from(metadata.get::<_, i32>(2)).ok() != Some(bytes.len())
        || binding.queue_bindings != original_queues(tx, &subject).await?
        || serde_json::to_string(&serde_json::to_value(&binding).map_err(invalid)?)
            .map_err(invalid)?
            != bytes
    {
        return Err(invalid("Catalogue phase binding original differs"));
    }
    // Unknown supported-old identity is not absence. Never manufacture a fresh
    // current profile under that immutable original's key.
    let profile = match expected {
        Some(profile)
            if profile.kind() == kind
                && profile.matches(saved.validator_bytes(), &owner.worker_image)? =>
        {
            profile.verify(tx).await?;
            Some(profile)
        }
        Some(_) => None,
        None => profiles::current(owner, tx, kind, saved.validator_bytes()).await?,
    };
    let Some(profile) = profile else {
        return Ok(ReadBinding::Unsupported {
            checksum: digest,
            profile: binding.profile,
            scope: inputs.binding_scope(),
        });
    };
    if profile.reference() != binding.profile || profile.descriptor() != binding.profile_bytes {
        return Ok(ReadBinding::Unsupported {
            checksum: digest,
            profile: binding.profile,
            scope: inputs.binding_scope(),
        });
    }
    Ok(ReadBinding::Checked(Box::new(CheckedPreparation {
        binding,
        bytes,
        checksum: digest,
        subject: Arc::new(subject),
        inputs,
    })))
}

/// Only this writer's authenticated checked owner can supply qualification.
/// Transaction lifetime/COMMIT acknowledgement and original readback belong to
/// the surrounding installed-catalogue producer. SQL repeats the original CAS.
async fn retain(
    tx: &Transaction<'_>,
    id: Uuid,
    owner: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
) -> Result<CheckedPreparation, RebornBuildError> {
    let saved =
        selection::read_phase_in_transaction(tx, id, ReviewSelectionPhase::Q1, REVISION_LIMITS)
            .await
            .map_err(invalid)?
            .ok_or_else(|| invalid("Catalogue passive Q1 preparation missing"))?;
    let subject = PgReviewSubmissionStore::read_validator_subject_in_transaction(
        tx,
        id,
        saved.parsing_limits(),
    )
    .await
    .map_err(invalid)?
    .ok_or_else(|| invalid("phase original subject missing"))?;
    let profile = profiles::current(owner, tx, Kind::subject(&subject)?, saved.validator_bytes())
        .await?
        .ok_or_else(|| invalid("original checking profile unavailable"))?;
    retain_checked_profile(tx, id, owner, profile).await
}

/// Used by ordinary preparation and the existing explicit native qualification
/// owner. The supplied profile is a closed genuinely checked value, never a
/// caller DTO, label, serialized descriptor or alternate approval route.
#[cfg(test)]
pub(crate) async fn retain_with_profile(
    tx: &Transaction<'_>,
    id: Uuid,
    owner: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
    profile: &crate::bootstrap_validator_approval::QualifiedCatalogueProfile,
) -> Result<CheckedPreparation, RebornBuildError> {
    retain_checked_profile(tx, id, owner, Profile::Catalogue(profile)).await
}
async fn retain_checked_profile(
    tx: &Transaction<'_>,
    id: Uuid,
    owner: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
    profile: Profile<'_>,
) -> Result<CheckedPreparation, RebornBuildError> {
    match read_selected(tx, id, owner, Some(profile)).await? {
        ReadBinding::Checked(original) => return Ok(*original),
        ReadBinding::Unsupported { .. } => {
            return Err(invalid(
                "Catalogue original profile requires compatible recovery",
            ));
        }
        ReadBinding::Missing => {}
    }
    let saved =
        selection::read_phase_in_transaction(tx, id, ReviewSelectionPhase::Q1, REVISION_LIMITS)
            .await
            .map_err(invalid)?
            .ok_or_else(|| invalid("Catalogue passive Q1 preparation missing"))?;
    let subject = PgReviewSubmissionStore::read_validator_subject_in_transaction(
        tx,
        id,
        saved.parsing_limits(),
    )
    .await
    .map_err(invalid)?
    .ok_or_else(|| invalid("Catalogue original subject missing"))?;
    let kind = Kind::subject(&subject)?;
    let inputs = profiles::originals(tx, owner, &subject)
        .await?
        .ok_or_else(|| invalid("complete original phase prerequisites missing"))?;
    if profile.kind() != kind || !profile.matches(saved.validator_bytes(), &owner.worker_image)? {
        return Err(invalid(
            "Catalogue checked profile/worker selection differs",
        ));
    }
    profile.verify(tx).await?;
    let preparation = saved
        .phase_preparation()
        .ok_or_else(|| invalid("Catalogue original policy missing"))?;
    let binding = Binding {
        format: kind.binding_format().into(),
        phase: "q1".into(),
        submission_id: id,
        subject_checksum: subject.subject_checksum().into(),
        selection_checksum: checksum(saved.bytes()),
        preparation_checksum: preparation.checksum().into(),
        profile: profile.reference(),
        profile_bytes: profile.descriptor().into(),
        queue_bindings: original_queues(tx, &subject).await?,
        original_pure_inputs: inputs.references(),
    };
    let bytes = serde_json::to_value(&binding).map_err(invalid)?.to_string();
    strict_json(&bytes, saved.parsing_limits()).map_err(invalid)?;
    let digest = checksum(&bytes);
    tx.execute(
        "INSERT INTO reborn_component_review_phase_qualifications
        (submission_id,phase,binding_bytes,checksum,profile_id) VALUES($1,'q1',$2,$3,$4)
        ON CONFLICT(submission_id,phase) DO NOTHING",
        &[&id, &bytes, &digest, &binding.profile.id],
    )
    .await
    .map_err(RebornBuildError::CatalogueDatabase)?;
    match read_selected(tx, id, owner, Some(profile)).await? {
        ReadBinding::Checked(original) if original.bytes == bytes => Ok(*original),
        _ => Err(invalid("Catalogue Q1 preparation original conflicts")),
    }
}

struct Pending {
    subject: Arc<RetainedValidatorSubject>,
    phase: Option<RetainedValidatorSelection>,
    program: Arc<brassclaw_engine::memory::retained_tools::RetainedToolProgram>,
}
impl crate::installed_monty_catalogue::InstalledMontyCatalogue {
    /// Existing reconciliation owner prepares metadata Q1 directly. It never
    /// creates an artificial Source Work or executes the submitted Catalogue.
    pub(crate) async fn prepare_catalogue_q1(&self, id: Uuid) -> Result<(), RebornBuildError> {
        self.prepare_catalogue_q1_using_write_pool(id, &self.pool)
            .await
    }

    // The ordinary caller supplies its own pool. Contained native tests use
    // the existing loopback ACK-cut transport for this write exchange only;
    // original discovery and uncertain-COMMIT readback keep the real pool.
    async fn prepare_catalogue_q1_using_write_pool(
        &self,
        id: Uuid,
        write_pool: &Arc<brassclaw_pg::PgPool>,
    ) -> Result<(), RebornBuildError> {
        use crate::bootstrap_evidence::io;
        use tokio_postgres::IsolationLevel;
        let pending = io::bounded_for(
            self.resource_store_settings.as_ref(),
            "catalogue_phase_original",
            id,
            async {
                let mut client = io::acquire(&self.pool).await?;
                let tx = client
                    .build_transaction()
                    .isolation_level(IsolationLevel::RepeatableRead)
                    .read_only(true)
                    .start()
                    .await
                    .map_err(invalid)?;
                let result = self.pending_catalogue_q1(&tx, id).await?;
                tx.commit().await.map_err(invalid)?;
                client.recycle_after_commit();
                Ok(result)
            },
        )
        .await?;
        let Some(pending) = pending else {
            return Ok(());
        };
        // All connections are released before settings capture/native technical
        // inspection. Existing phases keep their exact original capture/bytes.
        let (bytes, preparation) = match pending.phase {
            Some(saved) => (
                saved.bytes().to_owned(),
                saved
                    .phase_preparation()
                    .cloned()
                    .ok_or_else(|| invalid("Catalogue phase captured policy missing"))?,
            ),
            None => {
                let capture = self.capture_task_preparation().await?;
                let inspected=brassclaw_engine::executor::retained_source::InspectedRetainedProgram::inspect_with_limits(
                    brassclaw_engine::executor::retained_recipe::RetainedProgram::Tools(pending.program),
                    &self.worker_image.path(),capture.limits()).await.map_err(invalid)?;
                let bytes = RetainedValidatorCoverage::phase_preparation_bytes(
                    &pending.subject,
                    &inspected,
                    capture.original(),
                )
                .map_err(invalid)?;
                (bytes, capture.original().clone())
            }
        };
        let write = io::bounded_for(
            self.resource_store_settings.as_ref(),
            "catalogue_phase_bind",
            id,
            async {
                let mut client = io::acquire(write_pool).await?;
                let tx = client
                    .build_transaction()
                    .isolation_level(IsolationLevel::RepeatableRead)
                    .start()
                    .await
                    .map_err(invalid)?;
                tx.query_one(
                    "SELECT pg_advisory_xact_lock(hashtextextended($1,0))",
                    &[&format!("brassclaw-validator-original:{id}")],
                )
                .await
                .map_err(invalid)?;
                match read(&tx, id, self).await? {
                    ReadBinding::Missing => {
                        selection::retain_phase_in_transaction(
                            &tx,
                            ReviewSelectionPhase::Q1,
                            &bytes,
                            &preparation,
                        )
                        .await
                        .map_err(invalid)?;
                        retain(&tx, id, self).await?;
                    }
                    ReadBinding::Checked(_) => {}
                    ReadBinding::Unsupported { .. } => {
                        return Err(invalid(
                            "Catalogue original profile requires compatible recovery",
                        ));
                    }
                }
                tx.commit().await.map_err(invalid)?;
                client.recycle_after_commit();
                Ok(())
            },
        )
        .await;
        // Retire the uncertain connection before a fresh coherent readback.
        // No native validation is restarted after a missing COMMIT response.
        let readback = io::bounded_for(
            self.resource_store_settings.as_ref(),
            "catalogue_phase_readback",
            id,
            async {
                let mut client = io::acquire(&self.pool).await?;
                let tx = client
                    .build_transaction()
                    .isolation_level(IsolationLevel::RepeatableRead)
                    .read_only(true)
                    .start()
                    .await
                    .map_err(invalid)?;
                let original = read(&tx, id, self).await?;
                tx.commit().await.map_err(invalid)?;
                client.recycle_after_commit();
                Ok(original)
            },
        )
        .await;
        let original = match readback {
            Ok(original) => original,
            Err(error) => {
                if let Err(primary) = &write {
                    tracing::warn!(%id,%primary,readback_error=%error,"Catalogue phase original remains unresolved");
                }
                return Err(error);
            }
        };
        match original {
            ReadBinding::Checked(_) => {
                if let Err(error) = write {
                    tracing::debug!(%error,%id,"Catalogue phase binding resolved through its original");
                }
                Ok(())
            }
            ReadBinding::Unsupported { .. } => {
                if let Err(error) = write {
                    tracing::debug!(%id,%error,"Catalogue phase original retained for compatible recovery");
                }
                Ok(())
            }
            ReadBinding::Missing => {
                write?;
                Err(invalid("Catalogue phase original commit unresolved"))
            }
        }
    }

    async fn pending_catalogue_q1(
        &self,
        tx: &Transaction<'_>,
        id: Uuid,
    ) -> Result<Option<Pending>, RebornBuildError> {
        match read(tx, id, self).await? {
            ReadBinding::Missing => {}
            ReadBinding::Checked(_) | ReadBinding::Unsupported { .. } => return Ok(None),
        }
        let original = PgReviewSubmissionStore::read_in_transaction(tx, id)
            .await
            .map_err(invalid)?
            .ok_or_else(|| invalid("Catalogue review original missing"))?;
        if !matches!(original.candidate.class_code, 22 | 23) || original.function_partner.is_some()
        {
            return Ok(None);
        }
        let queues=tx.query_opt("SELECT queue_ids FROM reborn_component_review_queue_requests WHERE submission_id=$1",
            &[&id]).await.map_err(invalid)?;
        // Standalone inspection keeps its supported historical scope. It cannot
        // enter queued Q1 through vacuous agreement with an empty set.
        if queues.is_none_or(|row| row.get::<_, Vec<Uuid>>(0).is_empty()) {
            return Ok(None);
        }
        let limits = original
            .preparation
            .as_ref()
            .map(brassclaw_skills::review_submission_store::preparation_value_limits)
            .transpose()
            .map_err(invalid)?
            .unwrap_or(REVISION_LIMITS);
        let subject =
            PgReviewSubmissionStore::read_validator_subject_in_transaction(tx, id, limits)
                .await
                .map_err(invalid)?
                .ok_or_else(|| invalid("Catalogue complete original missing"))?;
        original_queues(tx, &subject).await?;
        if !crate::validation_queue::ValidationQueueStore::original_queue_is_current(tx, id)
            .await
            .map_err(invalid)?
        {
            return Ok(None);
        }
        let pending: bool = tx
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM reborn_component_review_queue_bindings b
            JOIN reborn_validation_queue q ON q.id=b.queue_id WHERE b.submission_id=$1
                AND q.state=1 AND q.original_binding_required)",
                &[&id],
            )
            .await
            .map_err(invalid)?
            .get(0);
        if !pending {
            return Ok(None);
        }
        let phase =
            selection::read_phase_in_transaction(tx, id, ReviewSelectionPhase::Q1, REVISION_LIMITS)
                .await
                .map_err(invalid)?;
        let kind = Kind::subject(&subject)?;
        if profiles::originals(tx, self, &subject).await?.is_none() {
            return Ok(None);
        }
        let Some(program) = profiles::program(self, kind) else {
            return Ok(None);
        };
        let selected = program
            .inputs()
            .instruction()
            .retained_selection()
            .map_err(invalid)?;
        let bytes = phase
            .as_ref()
            .map_or_else(|| selected.exact_bytes(), |p| p.validator_bytes());
        if profiles::current(self, tx, kind, bytes).await?.is_none() {
            tracing::debug!(%id,"Catalogue preparation deferred: original checking profile unavailable");
            return Ok(None);
        }
        Ok(Some(Pending {
            subject: Arc::new(subject),
            phase,
            program,
        }))
    }
}
