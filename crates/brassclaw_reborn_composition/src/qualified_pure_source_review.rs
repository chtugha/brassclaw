//! Qualification-bound source inspection of an original authored subject.
//! Python W sequences the checks. This owner authenticates preparation/custody;
//! it never invokes the candidate or grants whole-class Q1, Q2 or activation.
use super::*;
use crate::bootstrap_validator_approval::{
    CheckedFunctionCheckerClosure, CheckedPureCheckerClosure,
};
use crate::installed_monty_catalogue::{InstalledMontyCatalogue, PreparationCapture};
use crate::pg_review_admission_source::PreparedValidatorReview;
use crate::private_work_definition::{
    DefinitionCapture, DomainCapture, PrivateWorkDefinition, decode_checksum,
};
use brassclaw_engine::memory::retained_validator::RetainedValidatorCoverage;
use brassclaw_skills::review_submission_store::selection::SourceProofReference;
use brassclaw_skills::{
    component_revision::REVISION_LIMITS,
    review_submission_store::{
        PgReviewSubmissionStore, ReviewSubmissionDraft,
        selection::{self, RetainedValidatorSelection, SourceQualification},
    },
    revision_store::PgComponentRevisionStore,
};
use brassclaw_turns::private_work::PrivateExecutionContext;
use brassclaw_turns::{
    PgTurnStateStore, TurnRunId,
    private_work::{
        PrivateOriginalRef, PrivatePreparationReason, PrivateWorkRequest, PrivateWorkStatus,
    },
};
use tokio_postgres::{IsolationLevel, Transaction};
use uuid::Uuid;

#[path = "qualified_source_work.rs"]
mod work;
#[cfg(test)]
pub(crate) use work::SourcePreparationPause;

pub(crate) struct QualifiedSourceReview {
    workflow: CheckedSourceWorkflow,
    checkers: Arc<CheckedPureCheckerClosure>,
    function_workflows: BTreeMap<i16, CheckedSourceWorkflow>,
    function_checkers: CheckedFunctionCheckerClosure,
}
pub(crate) struct SourceReviewPreparation {
    catalogue: Arc<InstalledMontyCatalogue>,
    inspected: Arc<InspectedRetainedProgram>,
    preparation: PreparationCapture,
}
/// A single original qualification read, usable only with this owner and the
/// exact still-borrowed transaction. No UUID/global cache or public constructor.
struct CheckedSourceQualification<'checked, 'connection> {
    tx: &'checked Transaction<'connection>,
    owner: &'checked QualifiedSourceReview,
    pins: SourceQualification,
    validator_bytes: String,
}
impl CheckedSourceQualification<'_, '_> {
    fn require(
        &self,
        tx: &Transaction<'_>,
        owner: &QualifiedSourceReview,
        selected: &RetainedValidatorSelection,
    ) -> Result<(), RebornBuildError> {
        if std::ptr::from_ref(self.tx).cast::<()>() != std::ptr::from_ref(tx).cast::<()>()
            || !std::ptr::eq(self.owner, owner)
            || selected.source_qualification() != Some(&self.pins)
            || selected.validator_bytes() != self.validator_bytes
        {
            return Err(invalid("original qualified Source selection differs"));
        }
        Ok(())
    }
}
/// Positive source-only prerequisite, issued solely by the reader below. This
/// is neither a live native completion nor behavior/Q1/Q2/activation authority.
/// Its references describe the exact original; they do not select replacements.
pub(crate) struct CheckedPureSourceOriginal {
    subject: Arc<RetainedValidatorSubject>,
    selection: Arc<RetainedValidatorSelection>,
    delivery: crate::pg_monty_admission::DeliveredPrivateCompletion,
    confirmation: SourceProofReference,
}
impl CheckedPureSourceOriginal {
    pub(crate) async fn snapshot(
        &self,
        tx: &Transaction<'_>,
    ) -> Result<
        Arc<brassclaw_skills::component_revision::RetainedComponentSnapshot>,
        RebornBuildError,
    > {
        let stored =
            PgReviewSubmissionStore::read_in_transaction(tx, self.subject().submission_id())
                .await
                .map_err(invalid)?
                .ok_or_else(|| invalid("original Pure subject missing"))?;
        if stored.checksum != self.subject().subject_checksum()
            || stored.candidate != self.subject().candidate()
            || stored.function_partner.is_some()
        {
            return Err(invalid("original Pure subject selection differs"));
        }
        Ok(Arc::new(stored.snapshot))
    }

    pub(crate) fn context(&self) -> &PrivateExecutionContext {
        self.delivery.original().request().context()
    }
    pub(crate) fn subject(&self) -> &RetainedValidatorSubject {
        &self.subject
    }
    pub(crate) fn selection(&self) -> &RetainedValidatorSelection {
        &self.selection
    }
    pub(crate) fn worker_checksum(&self) -> [u8; 32] {
        self.delivery.original().definition().worker_checksum()
    }
    pub(crate) fn original_preparation(&self) -> &PreparationCapture {
        self.delivery.original().definition().preparation()
    }
    pub(crate) fn delivery_reference(&self) -> SourceProofReference {
        SourceProofReference {
            id: self.delivery.original().request().work_id(),
            checksum: hex::encode(self.delivery.checksum()),
        }
    }
    pub(crate) fn confirmation_reference(&self) -> &SourceProofReference {
        &self.confirmation
    }
}
impl QualifiedSourceReview {
    #[cfg(test)]
    pub(crate) async fn assert_shipped_readback(&self, tx: &Transaction<'_>) {
        self.check_in_transaction(tx, 22, false).await.unwrap();
        for class in [1, 2, 3, 22] {
            self.check_in_transaction(tx, class, true).await.unwrap();
        }
    }
    pub(crate) fn new(
        workflow: CheckedSourceWorkflow,
        checkers: Arc<CheckedPureCheckerClosure>,
        function_workflows: BTreeMap<i16, CheckedSourceWorkflow>,
        function_checkers: CheckedFunctionCheckerClosure,
    ) -> Self {
        Self {
            workflow,
            checkers,
            function_workflows,
            function_checkers,
        }
    }
    fn selected_workflow(
        &self,
        class: i16,
        function: bool,
    ) -> Result<&CheckedSourceWorkflow, RebornBuildError> {
        if function {
            self.function_workflows
                .get(&class)
                .ok_or_else(|| invalid("qualified function source route missing"))
        } else if class == 22 {
            Ok(&self.workflow)
        } else {
            Err(invalid("standalone Pure source class required"))
        }
    }
    async fn check_in_transaction<'checked, 'connection>(
        &'checked self,
        tx: &'checked Transaction<'connection>,
        class: i16,
        function: bool,
    ) -> Result<CheckedSourceQualification<'checked, 'connection>, RebornBuildError> {
        #[cfg(all(test, feature = "skills-db"))]
        crate::pg_review_submission_io::projection_phase("source_qualification", None);
        let workflow = self.selected_workflow(class, function)?;
        let pins = if function {
            workflow
                .function_source_qualification(tx, &self.checkers, &self.function_checkers)
                .await?
        } else {
            workflow.source_qualification(tx, &self.checkers).await?
        };
        #[cfg(all(test, feature = "skills-db"))]
        crate::pg_review_submission_io::projection_phase("source_selection_bytes", None);
        let bytes = workflow
            .program()?
            .inputs()
            .instruction()
            .retained_selection()
            .map_err(invalid)?
            .exact_bytes()
            .to_owned();
        Ok(CheckedSourceQualification {
            tx,
            owner: self,
            pins,
            validator_bytes: bytes,
        })
    }
    pub(crate) async fn require_selection(
        &self,
        tx: &Transaction<'_>,
        selected: &RetainedValidatorSelection,
    ) -> Result<(), RebornBuildError> {
        let root = selected.selection()["recipe"]["uuid"]
            .as_str()
            .and_then(|id| Uuid::parse_str(id).ok())
            .ok_or_else(|| invalid("original Source recipe missing"))?;
        let snapshot = selected.snapshot();
        let class = snapshot
            .revisions()
            .get(&root)
            .and_then(|revision| revision.draft().document()["validates_class_code"].as_i64())
            .and_then(|class| i16::try_from(class).ok())
            .ok_or_else(|| invalid("original Source primary class missing"))?;
        let function = match selected
            .source_qualification()
            .map(|pins| pins.profile.as_str())
        {
            Some("pure_source_structure") => false,
            Some("function_source_structure") => true,
            _ => return Err(invalid("original Source qualification profile unsupported")),
        };
        let checked = self.check_in_transaction(tx, class, function).await?;
        #[cfg(all(test, feature = "skills-db"))]
        crate::pg_review_submission_io::projection_phase("source_selection_compare", None);
        checked.require(tx, self, selected)
    }
    pub(crate) fn parser(&self) -> Result<Arc<QualifiedSourceInventoryUsage>, RebornBuildError> {
        self.workflow.parser()
    }
    /// Read the complete exact-positive prerequisite in the caller's coherent
    /// RR snapshot. None means no positively acknowledged original exists yet
    /// (including a genuine negative). Corrupt or incompatible originals error.
    /// This performs no writes, native execution, requalification or recovery.
    /// Cross-package handle/image loading remains the separate recovery owner;
    /// this owner never substitutes today's package for a historical original.
    pub(crate) async fn read_positive_original(
        &self,
        tx: &Transaction<'_>,
        submission_id: Uuid,
        context: &PrivateExecutionContext,
    ) -> Result<Option<CheckedPureSourceOriginal>, RebornBuildError> {
        let subject = Arc::new(
            PgReviewSubmissionStore::read_validator_subject_in_transaction(
                tx,
                submission_id,
                REVISION_LIMITS,
            )
            .await
            .map_err(invalid)?
            .ok_or_else(|| invalid("Source prerequisite subject missing"))?,
        );
        let selection = Arc::new(
            selection::read_preparation_in_transaction(tx, submission_id, REVISION_LIMITS)
                .await
                .map_err(invalid)?
                .ok_or_else(|| invalid("Source prerequisite selection missing"))?,
        );
        if subject.candidate().class_code != 22
            || subject.is_function_review()
            || selection
                .source_qualification()
                .is_none_or(|proof| proof.profile != "pure_source_structure")
        {
            return Err(invalid("qualified Source prerequisite required"));
        }
        let Some(delivery) = PgMontyAdmission::read_private_delivery(tx, submission_id, context)
            .await
            .map_err(invalid)?
        else {
            return Ok(None);
        };
        crate::pg_review_admission_source::ValidatorInputCapture::verify_historical(
            &subject,
            &selection,
            delivery.original().definition(),
        )?;
        if selection.source_qualification().is_none_or(|q| {
            q.worker_checksum != hex::encode(delivery.original().definition().worker_checksum())
        }) {
            return Err(invalid("Source prerequisite original worker differs"));
        }
        // H01 authenticates the actual delivered verdict and reconstructs and
        // byte-compares its original /1 acknowledgement. No JSON flag by itself
        // creates the checked view, and no missing confirmation is produced.
        let Some(record) = crate::review_work_confirmation::read_with_source(
            tx,
            submission_id,
            context,
            Some(self),
        )
        .await
        .map_err(invalid)?
        else {
            return Ok(None);
        };
        if record["format"] != "component-review-work-confirmation/1"
            || record["scope"] != "structural-observations-only"
            || record["q1_qualified"] != false
            || record["human_q2"] != false
            || record["activation"] != false
        {
            return Err(invalid("Source prerequisite confirmation scope differs"));
        }
        match record["checks_succeeded"].as_bool() {
            Some(false) => return Ok(None),
            Some(true) if record["errors"] == json!([]) => {}
            _ => return Err(invalid("Source prerequisite positive verdict differs")),
        }
        let row = tx.query_opt("SELECT confirmation_bytes,checksum FROM reborn_component_review_work_confirmations WHERE submission_id=$1", &[&submission_id])
            .await.map_err(invalid)?.ok_or_else(|| invalid("Source prerequisite original confirmation missing"))?;
        let bytes: &str = row.get(0);
        let checksum: [u8; 32] = row
            .get::<_, Vec<u8>>(1)
            .try_into()
            .map_err(|_| invalid("Source prerequisite confirmation checksum invalid"))?;
        if bytes != serde_json::to_string(&record).map_err(invalid)?
            || crate::private_work_definition::checksum(bytes) != checksum
            || record["delivery_checksum"]
                != serde_json::to_value(delivery.checksum()).map_err(invalid)?
        {
            return Err(invalid("Source prerequisite original confirmation differs"));
        }
        Ok(Some(CheckedPureSourceOriginal {
            subject,
            selection,
            delivery,
            confirmation: SourceProofReference {
                id: submission_id,
                checksum: hex::encode(checksum),
            },
        }))
    }
}
impl InstalledMontyCatalogue {
    /// Reinspect only the already qualified W, outside the submission transaction.
    /// The submitted candidate is never an executable part of this programme.
    pub(crate) async fn prepare_source_submission(
        self: &Arc<Self>,
        draft: &ReviewSubmissionDraft,
        io: &crate::pg_review_submission_io::SubmissionIo,
    ) -> Result<Option<SourceReviewPreparation>, RebornBuildError> {
        if !(draft.candidate().class_code == 22
            || (draft.is_function_review() && matches!(draft.candidate().class_code, 1..=3)))
        {
            return Ok(None);
        }
        // Historical same-ID requests must not capture today's settings or
        // inspect new definitions. The transaction later compares exact bytes.
        let existing = io
            .run("source_original_recheck", async {
                let mut client = crate::pg_transaction_client::TransactionClient::from_client(
                    self.pool.get().await.map_err(invalid)?,
                );
                let tx = client
                    .build_transaction()
                    .isolation_level(IsolationLevel::RepeatableRead)
                    .read_only(true)
                    .start()
                    .await
                    .map_err(invalid)?;
                let existing =
                    PgReviewSubmissionStore::read_in_transaction(&tx, draft.submission_id())
                        .await
                        .map_err(invalid)?
                        .is_some();
                tx.commit().await.map_err(invalid)?;
                client.recycle_after_commit();
                drop(client);
                Ok::<_, RebornBuildError>(existing)
            })
            .await
            .map_err(|_| invalid("Source original recheck deadline"))??;
        if existing {
            return Ok(None);
        }
        let preparation =
            PreparationCapture::from_original(draft.preparation().cloned().ok_or_else(|| {
                invalid("fresh Source submission requires retained original preparation")
            })?)
            .map_err(invalid)?;
        io.note("source_native_artifact", "started");
        let worker = match tokio::time::timeout(
            preparation.limits().process.response_timeout,
            verified_worker(
                &self.worker_image,
                preparation.limits().max_native_artifact_bytes,
            ),
        )
        .await
        {
            Ok(result) => result.inspect_err(|_| {
                io.note("source_native_artifact", "error");
            })?,
            Err(_) => {
                io.note("source_native_artifact", "deadline");
                return Err(invalid("Source native artifact deadline"));
            }
        };
        io.note("source_native_artifact", "ok");
        io.note("source_native_inspection", "started");
        let inspected = Arc::new(
            InspectedRetainedProgram::inspect_with_limits(
                RetainedProgram::Tools(
                    self.source_review
                        .selected_workflow(
                            i16::try_from(draft.candidate().class_code).map_err(invalid)?,
                            draft.is_function_review(),
                        )?
                        .program()?,
                ),
                &worker.path(),
                preparation.limits(),
            )
            .await
            .map_err(|error| {
                io.note("source_native_inspection", "error");
                invalid(error)
            })?,
        );
        io.note("source_native_inspection", "ok");
        #[cfg(test)]
        if let Some((captured, release)) = self.capture_gate.lock().await.take() {
            captured.notify_one();
            release.notified().await;
        }
        Ok(Some(SourceReviewPreparation {
            catalogue: self.clone(),
            inspected,
            preparation,
        }))
    }
    /// Reuse the exact retained qualification before interpreting any /2 input
    /// or historical evidence. A /1 preparation keeps its original scope.
    pub(crate) async fn require_source_selection(
        &self,
        tx: &Transaction<'_>,
        selected: &RetainedValidatorSelection,
    ) -> Result<(), RebornBuildError> {
        if selected.phase() != selection::ReviewSelectionPhase::Original {
            return Err(invalid("passive phase is not an original Source selection"));
        }
        if selected.source_qualification().is_some() {
            self.source_review.require_selection(tx, selected).await?;
        }
        Ok(())
    }
    /// Strict metadata readback, including Ready/claimed originals. It never
    /// fills a missing preparation or reopens execution after an uncertain ACK.
    pub(crate) async fn verify_source_submission(
        &self,
        tx: &Transaction<'_>,
        id: Uuid,
    ) -> Result<(), RebornBuildError> {
        self.verify_source_submission_inner(tx, id, None).await
    }

    /// Reuse only the existing store owner's complete integrity check from this
    /// exact still-open transaction. The original source selection, request,
    /// definition, worker and historical-input checks below remain mandatory.
    pub(crate) async fn verify_checked_source_submission(
        &self,
        tx: &Transaction<'_>,
        checked: &brassclaw_skills::review_submission_store::CheckedReviewSubmission<'_, '_>,
    ) -> Result<(), RebornBuildError> {
        checked.require_transaction(tx).map_err(invalid)?;
        self.verify_source_submission_inner(tx, checked.subject().id, Some(checked))
            .await
    }

    async fn verify_source_submission_inner(
        &self,
        tx: &Transaction<'_>,
        id: Uuid,
        checked: Option<
            &brassclaw_skills::review_submission_store::CheckedReviewSubmission<'_, '_>,
        >,
    ) -> Result<(), RebornBuildError> {
        if self.read_pending_source_work(tx, id).await?.is_some() {
            return Ok(());
        }
        let selected = match checked {
            Some(checked) => {
                selection::read_preparation_for_checked_subject_in_transaction(
                    tx,
                    checked,
                    REVISION_LIMITS,
                )
                .await
            }
            None => selection::read_preparation_in_transaction(tx, id, REVISION_LIMITS).await,
        }
        .map_err(invalid)?;
        let Some(selected) = selected else {
            return Ok(());
        };
        if selected.source_qualification().is_none() {
            return Ok(());
        }
        self.require_source_selection(tx, &selected).await?;
        let subject = match checked {
            Some(checked) => {
                PgReviewSubmissionStore::validator_subject_from_checked_in_transaction(
                    tx,
                    checked,
                    REVISION_LIMITS,
                )
                .await
                .map_err(invalid)?
            }
            None => PgReviewSubmissionStore::read_validator_subject_in_transaction(
                tx,
                id,
                REVISION_LIMITS,
            )
            .await
            .map_err(invalid)?
            .ok_or_else(|| invalid("Source original missing"))?,
        };
        let row = tx.query_opt("SELECT w.private_request_bytes,w.private_request_checksum,p.definition_bytes,p.checksum,s.actor FROM brassclaw_turns w JOIN brassclaw_monty_private_preparations p ON p.work_id=w.work_id AND p.checksum=w.private_definition_checksum JOIN reborn_component_review_submissions s ON s.submission_id=w.validator_submission_id WHERE w.work_id=$1 AND w.record_kind='private_work'", &[&id]).await.map_err(invalid)?.ok_or_else(|| invalid("Source original Work/capture missing"))?;
        let request: PrivateWorkRequest = serde_json::from_str(row.get(0)).map_err(invalid)?;
        let checksum: [u8; 32] = row
            .get::<_, Vec<u8>>(1)
            .try_into()
            .map_err(|_| invalid("Source request digest invalid"))?;
        if crate::private_work_definition::checksum(row.get(0)) != checksum
            || !matches!(request.original(), PrivateOriginalRef::ValidatorStructural {submission_id,subject_checksum} if *submission_id==id && hex::encode(subject_checksum)==subject.subject_checksum())
            || request.context().actor.as_ref().map(|a| a.user_id.as_str())
                != Some(row.get::<_, &str>(4))
        {
            return Err(invalid("Source original request differs"));
        }
        let current = self.source_work_context()?;
        if current.tenant_id != request.context().tenant_id
            || current.agent_id != request.context().agent_id
            || current.project_id != request.context().project_id
        {
            return Err(invalid("Source original instance context differs"));
        }
        let state = PgTurnStateStore::read_private_work_state_in_transaction(
            tx,
            current.tenant_id.as_str(),
            id,
        )
        .await
        .map_err(invalid)?
        .ok_or_else(|| invalid("Source original Work state missing"))?;
        if state.request != request
            || state.request_checksum != checksum
            || state.status == PrivateWorkStatus::AwaitingPreparation
        {
            return Err(invalid("Source original Ready seal differs"));
        }
        use brassclaw_turns::pg_turn_state_store::PgPrivateOriginalVerifier;
        self.verify_original(tx, &request).await.map_err(invalid)?;
        let definition = PrivateWorkDefinition::restore(
            tx,
            &request,
            checksum,
            row.get(2),
            row.get::<_, Vec<u8>>(3)
                .try_into()
                .map_err(|_| invalid("Source definition digest invalid"))?,
        )
        .await?;
        crate::pg_review_admission_source::ValidatorInputCapture::verify_historical(
            &subject,
            &selected,
            &definition,
        )?;
        if selected
            .source_qualification()
            .is_none_or(|q| q.worker_checksum != hex::encode(definition.worker_checksum()))
        {
            return Err(invalid("Source original worker differs from qualification"));
        }
        Ok(())
    }
    pub(crate) async fn read_source_submission(&self, id: Uuid) -> Result<(), RebornBuildError> {
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(invalid)?,
        );
        let tx = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(invalid)?;
        self.verify_source_submission(&tx, id).await?;
        tx.commit().await.map_err(invalid)?;
        client.recycle_after_commit();
        Ok(())
    }
}
impl SourceReviewPreparation {
    pub(crate) async fn verify_original(
        &self,
        tx: &Transaction<'_>,
        id: Uuid,
    ) -> Result<(), RebornBuildError> {
        self.catalogue.verify_source_submission(tx, id).await
    }
    /// Joins the existing submission transaction after its immutable subject
    /// and queue binding have been sealed and re-read. No native I/O occurs.
    pub(crate) async fn retain(
        &self,
        tx: &Transaction<'_>,
        id: Uuid,
    ) -> Result<(), RebornBuildError> {
        self.retain_inner(tx, id, None).await
    }

    pub(crate) async fn retain_checked(
        &self,
        tx: &Transaction<'_>,
        checked: &brassclaw_skills::review_submission_store::CheckedReviewSubmission<'_, '_>,
    ) -> Result<(), RebornBuildError> {
        checked.require_transaction(tx).map_err(invalid)?;
        self.retain_inner(tx, checked.subject().id, Some(checked))
            .await
    }

    async fn retain_inner(
        &self,
        tx: &Transaction<'_>,
        id: Uuid,
        checked_subject: Option<
            &brassclaw_skills::review_submission_store::CheckedReviewSubmission<'_, '_>,
        >,
    ) -> Result<(), RebornBuildError> {
        let restored;
        let subject = match checked_subject {
            Some(checked) => {
                checked.require_transaction(tx).map_err(invalid)?;
                checked
            }
            None => {
                restored = PgReviewSubmissionStore::read_checked_in_transaction(tx, id)
                    .await
                    .map_err(invalid)?
                    .ok_or_else(|| invalid("Source original subject missing"))?;
                &restored
            }
        };
        let original = subject.subject();
        if tx.query_opt("SELECT submission_id FROM reborn_component_validator_selections WHERE submission_id=$1 AND phase='original'", &[&id]).await.map_err(invalid)?.is_some() {
            // A concurrent identical submission may already have sealed Ready.
            // Reuse its original preparation; never replace it with this capture.
            return self.verify_original(tx, id).await;
        }
        let checked = self
            .catalogue
            .source_review
            .check_in_transaction(
                tx,
                i16::try_from(original.candidate.class_code).map_err(invalid)?,
                original.function_partner.is_some(),
            )
            .await?;
        let value = RetainedValidatorCoverage::qualified_source_selection_for_checked_subject(
            subject,
            &self.inspected,
            &checked.pins,
            REVISION_LIMITS,
        )
        .map_err(invalid)?;
        let selected = Arc::new(
            selection::retain_preparation_for_checked_subject_in_transaction(
                tx,
                subject,
                &value,
                REVISION_LIMITS,
            )
            .await
            .map_err(invalid)?,
        );
        // The returned graph was verified against this subject and the actual
        // stored bytes. Keep it in this RR transaction; it grants no approval.
        let mut context = self.catalogue.source_work_context()?;
        context.actor = Some(brassclaw_turns::TurnActor::new(
            brassclaw_host_api::UserId::new(original.actor.clone()).map_err(invalid)?,
        ));
        let request = PrivateWorkRequest::V1 {
            work_id: id,
            run_id: TurnRunId::from_uuid(id),
            original: PrivateOriginalRef::ValidatorStructural {
                submission_id: id,
                subject_checksum: decode_checksum(&original.checksum)?,
            },
            context: context.clone(),
            original_preparation_checksum: Some(decode_checksum(self.preparation.checksum())?),
            original_workflow_checksum: Some(crate::private_work_definition::checksum(
                selected.validator_bytes(),
            )),
        };
        let store = PgTurnStateStore::new(self.catalogue.pool.clone(), context.tenant_id.as_str());
        let request_checksum = store
            .submit_private_work_in_transaction(
                tx,
                &request,
                PrivatePreparationReason::PreparationPending,
                self.catalogue.as_ref(),
            )
            .await
            .map_err(invalid)?;
        let state = store
            .get_private_work_state_in_transaction(tx, id)
            .await
            .map_err(invalid)?
            .ok_or_else(|| invalid("Source Work missing"))?;
        if state.status != PrivateWorkStatus::AwaitingPreparation {
            return Err(invalid("Source original Work already sealed"));
        }
        // This transaction retains only the original subject/selection and small
        // Work. The existing preparation owner builds the complete large capture
        // after COMMIT; AwaitingPreparation cannot be claimed or executed.
        checked.require(tx, &self.catalogue.source_review, &selected)?;
        use brassclaw_turns::pg_turn_state_store::PgPrivateOriginalVerifier;
        self.catalogue
            .verify_original(tx, &request)
            .await
            .map_err(invalid)?;
        if state.request != request
            || state.request_checksum != request_checksum
            || state.cancellation_revision != 0
            || state.terminal_checksum.is_some()
        {
            return Err(invalid("fresh Source pending original differs"));
        }
        Ok(())
    }
}
