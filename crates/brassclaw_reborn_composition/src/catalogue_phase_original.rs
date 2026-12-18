//! Closed original for the existing private phase Work owner. Only the exact
//! positively bound current checking profile issues this admission prerequisite.
//! It is neither a candidate verdict nor a native claim or Tool permission.
use super::*;
use crate::{
    installed_monty_catalogue::{InstalledMontyCatalogue, PreparationCapture},
    private_work_definition::{checksum as binary_checksum, decode_checksum},
};
use brassclaw_engine::memory::retrieval_source::ComponentScope;
use brassclaw_turns::{
    TurnActor,
    private_work::{
        PrivateExecutionContext, PrivateOriginalRef, PrivateValidatorPhase, PrivateWorkRequest,
        validator_phase_work_id,
    },
};

pub(crate) struct QualifiedValidatorPhaseOriginal {
    binding: Box<CheckedPreparation>,
    selected: Arc<RetainedValidatorSelection>,
    preparation: PreparationCapture,
    actor: brassclaw_host_api::UserId,
    scope: ComponentScope,
    subject_checksum: [u8; 32],
    selection_checksum: [u8; 32],
    qualification_checksum: [u8; 32],
    worker_checksum: [u8; 32],
}
impl QualifiedValidatorPhaseOriginal {
    /// Original component scope, independent of the later human reviewer.
    pub(crate) fn review_scope(&self) -> &ComponentScope {
        &self.scope
    }
    pub(crate) fn inputs(&self) -> &profiles::PhaseInputs {
        &self.binding.inputs
    }
    pub(crate) fn input_references(&self) -> Option<&serde_json::Value> {
        self.binding.binding.original_pure_inputs.as_ref()
    }
    pub(crate) fn subject(&self) -> Arc<RetainedValidatorSubject> {
        self.binding.subject.clone()
    }
    pub(crate) fn selection(&self) -> Arc<RetainedValidatorSelection> {
        self.selected.clone()
    }
    pub(crate) fn preparation(&self) -> PreparationCapture {
        self.preparation.clone()
    }
    pub(crate) fn binding_bytes(&self) -> &str {
        &self.binding.bytes
    }
    pub(crate) fn binding_checksum(&self) -> [u8; 32] {
        self.qualification_checksum
    }
    pub(crate) fn selection_checksum(&self) -> [u8; 32] {
        self.selection_checksum
    }
    pub(crate) fn worker_checksum(&self) -> [u8; 32] {
        self.worker_checksum
    }
    pub(crate) fn work_id(&self) -> Uuid {
        validator_phase_work_id(
            self.selected.submission_id(),
            PrivateValidatorPhase::Q1,
            self.qualification_checksum,
        )
    }
    pub(crate) fn original_ref(&self) -> PrivateOriginalRef {
        PrivateOriginalRef::ValidatorPhaseV1 {
            submission_id: self.selected.submission_id(),
            subject_checksum: self.subject_checksum,
            phase: PrivateValidatorPhase::Q1,
            selection_checksum: self.selection_checksum,
            qualification_checksum: self.qualification_checksum,
        }
    }
    /// The original submitting operator remains the actor, independently of
    /// component storage ownership. A worker cannot adopt a foreign
    /// tenant/agent or explicitly different project through a discovered row.
    /// A runtime without a project retains that original execution scope while
    /// checking metadata from its tenant/agent's separately scoped catalogue.
    pub(crate) fn execution_context(
        &self,
        owner: &InstalledMontyCatalogue,
    ) -> Result<Option<PrivateExecutionContext>, RebornBuildError> {
        let mut context = owner.source_work_context()?;
        if context.tenant_id.as_str() != self.scope.tenant_id
            || context.agent_id.as_ref().map(|id| id.as_str()) != Some(self.scope.agent_id.as_str())
            || context
                .project_id
                .as_ref()
                .is_some_and(|id| id.as_str() != self.scope.project_id)
        {
            return Ok(None);
        }
        context.actor = Some(TurnActor::new(self.actor.clone()));
        Ok(Some(context))
    }
    /// Reuse the queue owner's real queue-before-component locked capture.
    /// A read-only freshness projection cannot authorize fresh Work across a
    /// concurrent edit between the last read and COMMIT.
    pub(crate) async fn require_current_queue(
        &self,
        tx: &Transaction<'_>,
    ) -> Result<(), RebornBuildError> {
        let subject = self.subject();
        let candidate =
            crate::validation_queue::ValidationQueueStore::capture_candidate_in_transaction(
                tx,
                &self.scope,
                subject.candidate().uuid,
            )
            .await
            .map_err(invalid)?;
        let binding = candidate.original().map_err(invalid)?;
        binding.require_subject(&subject).map_err(invalid)?;
        if self.binding.binding.queue_bindings.len() != 1
            || binding.queue_id() != self.binding.binding.queue_bindings[0].id
        {
            return Err(invalid("Catalogue phase fresh queue original differs"));
        }
        Ok(())
    }

    pub(crate) fn require_request(
        &self,
        owner: &InstalledMontyCatalogue,
        request: &PrivateWorkRequest,
    ) -> Result<(), RebornBuildError> {
        let Some(context) = self.execution_context(owner)? else {
            return Err(invalid("Catalogue phase worker scope is unsupported"));
        };
        if request.original() != &self.original_ref()
            || request.work_id() != self.work_id()
            || request.run_id().as_uuid() != self.work_id()
            || request.context() != &context
            || request.original_preparation_checksum()
                != Some(decode_checksum(self.preparation.checksum())?)
            || request.original_workflow_checksum()
                != Some(binary_checksum(self.selected.validator_bytes()))
        {
            return Err(invalid(
                "Catalogue phase Work differs from its qualified original",
            ));
        }
        Ok(())
    }
}

/// Authenticates in one coherent snapshot without requiring a current mutable
/// queue. Fresh admission/queue CAS check freshness separately; historical Work
/// must not lose its original merely because later metadata or queue state moved.
pub(crate) async fn read_phase_original(
    tx: &Transaction<'_>,
    id: Uuid,
    owner: &InstalledMontyCatalogue,
) -> Result<Option<Arc<QualifiedValidatorPhaseOriginal>>, RebornBuildError> {
    crate::bootstrap_evidence::require_coherent(tx).await?;
    let Some(selected) =
        selection::read_phase_in_transaction(tx, id, ReviewSelectionPhase::Q1, REVISION_LIMITS)
            .await
            .map_err(invalid)?
    else {
        return Ok(None);
    };
    let binding = match read_with_phase(tx, &selected, owner).await? {
        ReadBinding::Missing | ReadBinding::Unsupported { .. } => return Ok(None),
        ReadBinding::Checked(binding) => binding,
    };
    let preparation = PreparationCapture::from_original(
        selected
            .phase_preparation()
            .cloned()
            .ok_or_else(|| invalid("Catalogue phase original policy missing"))?,
    )
    .map_err(invalid)?;
    let queue_id = binding.binding.queue_bindings[0].id;
    let queue = queue::read_in_transaction(tx, queue_id)
        .await
        .map_err(invalid)?
        .ok_or_else(|| invalid("Catalogue phase original queue missing"))?;
    let scope = strict_json(queue.queue_bytes(), selected.parsing_limits()).map_err(invalid)?;
    let field = |key| {
        scope
            .get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| invalid("Catalogue phase original scope differs"))
    };
    let scope = ComponentScope {
        tenant_id: field("tenant_id")?,
        user_id: field("user_id")?,
        agent_id: field("agent_id")?,
        project_id: field("project_id")?,
    };
    let actor: String = tx
        .query_one(
            "SELECT actor FROM reborn_component_review_submissions WHERE submission_id=$1",
            &[&id],
        )
        .await
        .map_err(invalid)?
        .get(0);
    let actor = brassclaw_host_api::UserId::new(actor).map_err(invalid)?;
    let selection_checksum = decode_checksum(&binding.binding.selection_checksum)?;
    let qualification_checksum = decode_checksum(&binding.checksum)?;
    let subject_checksum = decode_checksum(binding.subject.subject_checksum())?;
    Ok(Some(Arc::new(QualifiedValidatorPhaseOriginal {
        binding,
        selected: Arc::new(selected),
        preparation,
        actor,
        scope,
        subject_checksum,
        selection_checksum,
        qualification_checksum,
        worker_checksum: owner.worker_image.checksum(),
    })))
}
