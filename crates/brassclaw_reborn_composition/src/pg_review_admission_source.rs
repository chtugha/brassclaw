//! Sealed validator admission source for the `capture_internal` path.
//!
//! `ReviewAdmissionSource` implements [`InternalRecipeSource`] for a single
//! retained validator Recipe execution. The calling owner must:
//!
//! 1. Verify the submission exists and is active before constructing this source.
//! 2. Supply the exact `RetainedValidatorSelection` read from sealed storage.
//! 3. Prepare or restore `PreparedValidatorReview` with the original catalogue
//!    `PreparationCapture` and retained worker image, then use `from_prepared`.
//!    That owner restores exact IBS, inspects it and derives typed inputs once.
//! 4. Call `capture_internal` only on a `trusted_internal_turn` whose `user_input`
//!    equals `Self::reference_for(submission_id)`.
//!
//! # Receipt format
//!
//! The Python orchestrator for the structural validator must post its internal
//! receipt as a JSON string of the form:
//! ```json
//! {"format": "validator-structural-receipt/1", "results": {"step_id": <value>, …}}
//! ```
//! where each `step_id` key maps to the actual return value produced by that
//! step. `verify_receipt` performs the following sequence, in strict order:
//!
//! 1. Verifies that the executed programme matches the one sealed at admission
//!    by comparing their `RetainedRecipeSelection` checksums.
//! 2. Parses the receipt JSON and extracts the per-step `results` map.
//! 3. **Verifies the receipt-step fingerprint**: the raw receipt string is the
//!    typed value Python returned at the separately declared receipt step, so
//!    `proof.result_checksum()` must equal
//!    `typed_value_checksum_with_limits(&json!(receipt), proof.data_limits())`.
//!    This is the tamper-evidence link between the receipt payload and the sealed
//!    execution record. Any mismatch causes an immediate `Err` before any writes.
//! 4. Calls `RetainedValidatorCoverage::observe_subject` with the parsed
//!    per-step results map, the sealed subject, the sealed selection and the
//!    completed execution to produce `ObservedSubjectValidatorChecks`. This
//!    additionally verifies per-step input and result fingerprints across all steps.
//! 5. Persists a `WorkflowReview::structural` record via `persist_workflow_review`,
//!    recording the selected-variant structure of the executed programme.
//! 6. Calls `persist_validator_q1_evidence` to write the durable Q1 evidence row.
//!
//! Steps 5 and 6 must both succeed before `Ok(())` is returned. No writes occur
//! before step 3 passes. A failed persist leaves the task in an
//! incomplete-evidence state; neither Q1 success nor a fabricated pass is
//! synthesised from a persistence error.
//!
//! # Reference string
//!
//! The canonical reference string for a validator review task is
//! `validator-review:<submission_id_hyphenated>` — lowercase canonical UUID.
//! The `capture_internal` implementation in `InstalledMontyCatalogue` must match
//! on this prefix before delegating here.
//!
//! # Feature gate
//!
//! Requires the `postgres` and `skills-db` features.

#![forbid(unsafe_code)]

use std::{collections::BTreeMap, sync::Arc};

use async_trait::async_trait;
use brassclaw_engine::{
    executor::{
        retained_recipe::{
            RetainedProgram, RetainedRecipeExecution, typed_value_checksum_with_limits,
        },
        retained_source::InspectedRetainedProgram,
    },
    memory::retained_validator::RetainedValidatorCoverage,
};
use brassclaw_monty_host::service::PortFailure;
use brassclaw_pg::PgPool;
use brassclaw_skills::{
    review_submission_store::{RetainedValidatorSubject, selection::RetainedValidatorSelection},
    value_contract::ContractLimits,
};
use serde_json::Value;
use uuid::Uuid;

use crate::global_recipe_ports::{InternalRecipeSource, SelectedMontyRecipe};
use crate::pg_retained_q1::StructuralReviewFailure;
use crate::pg_workflow_review::{WorkflowReview, persist_workflow_review};

#[path = "validator_input_capture.rs"]
mod validator_input_capture;
#[cfg(test)]
pub(crate) use validator_input_capture::assert_original_capture;
pub(crate) use validator_input_capture::limits as validator_input_limits;
pub(crate) use validator_input_capture::{
    PreparedValidatorReview, StructuralCaptureDocument, ValidatorInputCapture,
    canonical_structural_document,
};

/// Retain and verify the original review worker bytes for both authored task
/// preparation and contained native source observations.
pub(crate) async fn verified_worker(
    worker: &brassclaw_host_runtime::PackagedExecutableImage,
    max_bytes: u64,
) -> Result<Arc<brassclaw_host_runtime::PackagedExecutableImage>, crate::RebornBuildError> {
    let copy = brassclaw_host_runtime::PackagedExecutableImage::capture(&worker.path(), max_bytes)
        .await
        .map_err(crate::bootstrap_reply_validation::invalid)?;
    if copy.checksum() != worker.checksum() {
        return Err(crate::bootstrap_reply_validation::invalid(
            "retained review worker bytes changed",
        ));
    }
    Ok(Arc::new(copy))
}

/// Canonical reference prefix for validator review internal tasks.
pub(crate) const VALIDATOR_REVIEW_PREFIX: &str = "validator-review:";

/// Build the canonical `user_input` reference for a validator review task.
///
/// The admitted `TaskInput::user_input` must equal this value for the task to
/// be routed through `ReviewAdmissionSource`.
pub(crate) fn validator_review_reference(submission_id: Uuid) -> String {
    format!("{VALIDATOR_REVIEW_PREFIX}{submission_id}")
}

/// Sealed single-class structural Q1 review — one submission, one validator.
///
/// Constructed only by the trusted `capture_internal` path in
/// `InstalledMontyCatalogue`. No public API or arbitrary JSON supplies the
/// sealed fields; the pool and subject come from durable storage reads.
pub(crate) struct ReviewAdmissionSource {
    reference: String,
    prepared: Arc<PreparedValidatorReview>,
    pool: Arc<PgPool>,
    storage: Arc<dyn brassclaw_resources::PgResourceStoreSettingsSource>,
}
impl ReviewAdmissionSource {
    pub(crate) fn from_prepared(
        prepared: Arc<PreparedValidatorReview>,
        pool: Arc<PgPool>,
        storage: Arc<dyn brassclaw_resources::PgResourceStoreSettingsSource>,
    ) -> Result<Self, &'static str> {
        if prepared.phase_original().is_some() {
            return Err("qualified phase cannot use the original structural source");
        }
        Self::from_checked(prepared, pool, storage)
    }
    pub(crate) fn from_qualified_phase(
        prepared: Arc<PreparedValidatorReview>,
        pool: Arc<PgPool>,
        storage: Arc<dyn brassclaw_resources::PgResourceStoreSettingsSource>,
    ) -> Result<Self, &'static str> {
        if prepared.phase_original().is_none() {
            return Err("positive Catalogue phase original required");
        }
        Self::from_checked(prepared, pool, storage)
    }
    fn from_checked(
        prepared: Arc<PreparedValidatorReview>,
        pool: Arc<PgPool>,
        storage: Arc<dyn brassclaw_resources::PgResourceStoreSettingsSource>,
    ) -> Result<Self, &'static str> {
        let inspected = prepared.inspected();
        let RetainedProgram::Tools(program) = inspected.program() else {
            return Err("validator programme must be a Tools programme");
        };
        if !program.bindings().is_empty() {
            return Err("structural validator must have zero Tool bindings");
        }
        Ok(Self {
            reference: match prepared.phase_original() {
                Some(original) => format!("validator-phase-review:{}", original.work_id()),
                None => validator_review_reference(prepared.subject().submission_id()),
            },
            prepared,
            pool,
            storage,
        })
    }
    pub(crate) fn input_capture(&self) -> &ValidatorInputCapture {
        self.prepared.input_capture()
    }
}

#[async_trait]
impl InternalRecipeSource for ReviewAdmissionSource {
    fn name(&self) -> &str {
        if self.prepared.phase_original().is_some() {
            "validator-phase-review"
        } else {
            "validator-structural-review"
        }
    }

    fn reference(&self) -> &str {
        &self.reference
    }

    fn captured_program(&self) -> Option<Arc<InspectedRetainedProgram>> {
        Some(self.prepared.inspected.clone())
    }

    /// Pure validators have zero Tool bindings; binding native runtimes is a
    /// no-op. Already verified at construction, checked again defensively here.
    fn bind_native_runtimes(&self) -> Result<(), PortFailure> {
        let RetainedProgram::Tools(program) = self.prepared.inspected.program() else {
            return Err(failure("validator_binding_program_type"));
        };
        if !program.bindings().is_empty() {
            return Err(failure("validator_binding_unexpected_tools"));
        }
        Ok(())
    }

    /// Step observations are required so that `verify_receipt` can verify the
    /// actual executor observation fingerprints against the parsed receipt results.
    fn requires_step_observations(&self) -> bool {
        true
    }

    /// Return the sealed inspected programme and typed inputs. No new DB read.
    async fn select(&self) -> Result<SelectedMontyRecipe, PortFailure> {
        Ok(SelectedMontyRecipe {
            normal_match: None,
            inspected: self.prepared.inspected.clone(),
            inputs: Some(self.input_capture().inputs().clone()),
            // Pure structural validators have no Tool port.
            tools: None,
        })
    }

    /// Persist the sealed Q1 evidence after verifying the receipt.
    ///
    /// The Python orchestrator posts a receipt string of the form:
    /// `{"format": "validator-structural-receipt/1", "results": {"step_id": <value>, …}}`
    ///
    /// Exact verification sequence — see module-level doc for the full contract:
    /// 1. Programme identity (RetainedRecipeSelection checksum).
    /// 2. Receipt JSON parsing and envelope format.
    /// 3. Receipt-step fingerprint: the raw receipt string is the value Python
    ///    returned at the separately declared receipt step; its checksum must match the executor's
    ///    sealed observation before any writes occur.
    /// 4. `observe_subject`: per-step input + result fingerprint verification across
    ///    all steps, producing sealed `ObservedSubjectValidatorChecks`.
    /// 5. `WorkflowReview::structural` + `persist_workflow_review`.
    /// 6. `persist_validator_q1_evidence`.
    ///
    /// No writes occur before step 3 passes. Neither a partial write nor a
    /// fabricated pass is synthesised from any individual failure.
    async fn verify_receipt(
        &self,
        receipt: &str,
        selected: &InspectedRetainedProgram,
        execution: &RetainedRecipeExecution,
    ) -> Result<(), PortFailure> {
        let receipt_subject = ValidatorReceiptSubject {
            subject: &self.prepared.subject,
            selection: &self.prepared.selection,
            inspected: &self.prepared.inspected,
            coverage: &self.prepared.coverage,
            limits: validator_input_capture::limits(self.input_capture().preparation()),
        };
        let (checks, _) = match self
            .prepared
            .phase_original()
            .and_then(|p| p.inputs().pure())
        {
            Some(original) => {
                receipt_subject.observe_original(original.inputs(), receipt, selected, execution)
            }
            None => receipt_subject.observe(
                if self.prepared.phase_original().is_some() {
                    ValidatorReceiptProfile::QualifiedCatalogue
                } else {
                    ValidatorReceiptProfile::Structural
                },
                receipt,
                selected,
                execution,
            ),
        }
        .map_err(failure)?;

        // Step 5: persist structural workflow-review evidence. WorkflowReview::structural
        // derives its report from the sealed inspected programme — no receipt values
        // are needed for this record. Placed after observe_subject so no structural
        // evidence is written unless the fingerprint and observations are consistent.
        let structural_review = WorkflowReview::structural_captured(
            Arc::clone(&self.prepared.inspected),
            self.input_capture().preparation().clone(),
        )
        .map_err(|e| match e {
            StructuralReviewFailure::Preparation(reason) => {
                tracing::warn!(reason, "validator structural review preparation failed");
                failure("validator_receipt_structural_review_failed")
            }
            StructuralReviewFailure::Integrity | StructuralReviewFailure::Observation => {
                failure("validator_receipt_structural_review_integrity")
            }
            StructuralReviewFailure::Connection(_)
            | StructuralReviewFailure::Database(_)
            | StructuralReviewFailure::Unresolved => {
                failure("validator_receipt_structural_review_failed")
            }
        })?;
        persist_workflow_review(
            &self.pool,
            Arc::new(structural_review),
            self.storage.as_ref(),
        )
        .await
        .map_err(|error| match error.failure {
            StructuralReviewFailure::Connection(_)
            | StructuralReviewFailure::Database(_)
            | StructuralReviewFailure::Unresolved => PortFailure::review_completion_storage(
                brassclaw_monty_host::service::ReviewCompletionStorageFailure::StructuralReview,
            ),
            _ => failure("validator_receipt_structural_review_persist_failed"),
        })?;

        // Step 6: persist the durable Q1 evidence row.
        // TaskHandle wraps Uuid and only exposes Display; the hyphenated form
        // produced by Display always round-trips through Uuid::parse_str without error.
        let task_handle = Uuid::parse_str(&execution.task_handle().to_string())
            .map_err(|_| failure("validator_receipt_task_handle_invalid"))?;
        let result = match self.prepared.phase_original() {
            Some(original) => {
                crate::pg_validator_q1_evidence::persist_catalogue_phase_evidence(
                    &self.pool,
                    original,
                    &checks,
                    task_handle,
                    self.storage.as_ref(),
                )
                .await
            }
            None => {
                crate::pg_validator_q1_evidence::persist_validator_q1_evidence(
                    &self.pool,
                    &self.prepared.subject,
                    &self.prepared.selection,
                    &checks,
                    task_handle,
                    self.input_capture().preparation(),
                    self.storage.as_ref(),
                )
                .await
            }
        };
        result
        .map(|_| ())
        .map_err(|error| match error {
            crate::pg_validator_q1_evidence::ValidatorQ1EvidenceError::Connection(_)
            | crate::pg_validator_q1_evidence::ValidatorQ1EvidenceError::Database(_)
            | crate::pg_validator_q1_evidence::ValidatorQ1EvidenceError::Unresolved => {
                PortFailure::review_completion_storage(
                    brassclaw_monty_host::service::ReviewCompletionStorageFailure::ComponentEvidence,
                )
            }
            _ => failure("validator_receipt_evidence_persist_failed"),
        })
    }
}

/// Shared original-subject/receipt authentication. The profile selects the
/// existing wire grammar, never permissions, Q1 or terminal settlement.
#[derive(Clone, Copy)]
pub(crate) enum ValidatorReceiptProfile {
    Structural,
    Inventory,
    QualifiedCatalogue,
    QualifiedPure,
}
pub(crate) struct ValidatorReceiptSubject<'a> {
    pub(crate) subject: &'a RetainedValidatorSubject,
    pub(crate) selection: &'a RetainedValidatorSelection,
    pub(crate) inspected: &'a InspectedRetainedProgram,
    pub(crate) coverage: &'a RetainedValidatorCoverage,
    pub(crate) limits: ContractLimits,
}
impl ValidatorReceiptSubject<'_> {
    pub(crate) fn observe(
        self,
        profile: ValidatorReceiptProfile,
        receipt: &str,
        selected: &InspectedRetainedProgram,
        execution: &RetainedRecipeExecution,
    ) -> Result<
        (
            brassclaw_engine::memory::retained_validator::ObservedSubjectValidatorChecks,
            BTreeMap<String, Value>,
        ),
        &'static str,
    > {
        self.observe_checked(profile, None, receipt, selected, execution)
    }
    pub(crate) fn observe_original(
        self,
        inputs: &Value,
        receipt: &str,
        selected: &InspectedRetainedProgram,
        execution: &RetainedRecipeExecution,
    ) -> Result<
        (
            brassclaw_engine::memory::retained_validator::ObservedSubjectValidatorChecks,
            BTreeMap<String, Value>,
        ),
        &'static str,
    > {
        self.observe_checked(
            ValidatorReceiptProfile::QualifiedPure,
            Some(inputs),
            receipt,
            selected,
            execution,
        )
    }
    fn observe_checked(
        self,
        profile: ValidatorReceiptProfile,
        original_inputs: Option<&Value>,
        receipt: &str,
        selected: &InspectedRetainedProgram,
        execution: &RetainedRecipeExecution,
    ) -> Result<
        (
            brassclaw_engine::memory::retained_validator::ObservedSubjectValidatorChecks,
            BTreeMap<String, Value>,
        ),
        &'static str,
    > {
        if self.selection.submission_id() != self.subject.submission_id()
            || self.selection.subject_checksum() != self.subject.subject_checksum()
        {
            return Err("validator_selection_subject_mismatch");
        }
        let results = receipt_results(
            profile,
            receipt,
            selected,
            execution,
            self.inspected,
            self.coverage,
            self.limits,
        )?;
        let checks = match (profile, original_inputs) {
            (ValidatorReceiptProfile::QualifiedPure, Some(inputs)) => {
                self.coverage.observe_original_subject(
                    brassclaw_engine::memory::retained_validator::OriginalValidatorInputView {
                        subject: self.subject,
                        inputs,
                    },
                    self.selection,
                    execution,
                    &results,
                    self.limits,
                )
            }
            (ValidatorReceiptProfile::QualifiedPure, None) | (_, Some(_)) => {
                return Err("validator_original_input_scope_differs");
            }
            (_, None) => self.coverage.observe_subject(
                self.subject,
                self.selection,
                execution,
                &results,
                self.limits,
            ),
        }
        .map_err(|_| "validator_receipt_observation_failed")?;
        Ok((checks, results))
    }
}

pub(crate) struct InstallationReceiptSubject<'a> {
    pub(crate) subject:&'a brassclaw_skills::review_submission_store::installation::RetainedInstallationValidatorSubject,
    pub(crate) selection:&'a brassclaw_skills::review_submission_store::installation::RetainedInstallationValidatorSelection,
    pub(crate) inspected:&'a InspectedRetainedProgram,
    pub(crate) coverage:&'a RetainedValidatorCoverage,
    pub(crate) limits:ContractLimits,
}
impl InstallationReceiptSubject<'_> {
    pub(crate) fn observe(
        self,
        receipt: &str,
        selected: &InspectedRetainedProgram,
        execution: &RetainedRecipeExecution,
    ) -> Result<
        (
            brassclaw_engine::memory::retained_validator::ObservedInstallationValidatorChecks,
            BTreeMap<String, Value>,
        ),
        &'static str,
    > {
        if self.selection.subject() != self.subject.reference() {
            return Err("installation_selection_subject_mismatch");
        }
        let results = receipt_results(
            ValidatorReceiptProfile::Inventory,
            receipt,
            selected,
            execution,
            self.inspected,
            self.coverage,
            self.limits,
        )?;
        let checks = self.coverage.observe_installation_subject(
            self.subject,
            self.selection,
            execution,
            &results,
            self.limits,
        )?;
        Ok((checks, results))
    }
}
fn receipt_results(
    profile: ValidatorReceiptProfile,
    receipt: &str,
    selected: &InspectedRetainedProgram,
    execution: &RetainedRecipeExecution,
    inspected: &InspectedRetainedProgram,
    coverage: &RetainedValidatorCoverage,
    limits: ContractLimits,
) -> Result<BTreeMap<String, Value>, &'static str> {
    let original = inspected
        .program()
        .inputs()
        .instruction()
        .retained_selection()
        .map_err(|_| "validator_receipt_selection_invalid")?;
    let actual = selected
        .program()
        .inputs()
        .instruction()
        .retained_selection()
        .map_err(|_| "validator_receipt_selection_invalid")?;
    if actual.exact_bytes() != original.exact_bytes() {
        return Err("validator_receipt_programme_mismatch");
    }
    let receipt_step = coverage.receipt_step();
    let expected = selected
        .program()
        .program()
        .steplist
        .iter()
        .filter(|s| s.step_id != receipt_step)
        .map(|s| s.step_id.as_str())
        .collect::<Vec<_>>();
    let results = recorded_receipt_results(profile, receipt, &expected, receipt_step, limits)?;
    let proof = execution
        .observations()
        .get(receipt_step)
        .ok_or("validator_receipt_observation_missing")?;
    if proof.result_checksum()
        != Some(
            typed_value_checksum_with_limits(&serde_json::json!(receipt), proof.data_limits())
                .map_err(|_| "validator_receipt_checksum_overflow")?,
        )
    {
        return Err("validator_receipt_fingerprint_mismatch");
    }
    Ok(results)
}
/// Shared receipt grammar for actual execution and trusted original records.
/// This returns typed data only; executor/native seals remain separate.
pub(crate) fn recorded_receipt_results(
    profile: ValidatorReceiptProfile,
    receipt: &str,
    expected: &[&str],
    receipt_step: &str,
    limits: ContractLimits,
) -> Result<BTreeMap<String, Value>, &'static str> {
    let value = match profile {
        ValidatorReceiptProfile::Structural => {
            serde_json::from_str(receipt).map_err(|_| "validator_receipt_parse_failed")?
        }
        ValidatorReceiptProfile::Inventory
        | ValidatorReceiptProfile::QualifiedCatalogue
        | ValidatorReceiptProfile::QualifiedPure => {
            brassclaw_skills::value_contract::strict_json(receipt, limits)
                .map_err(|_| "validator_receipt_parse_failed")?
        }
    };
    let expected_format = match profile {
        ValidatorReceiptProfile::Structural
        | ValidatorReceiptProfile::QualifiedCatalogue
        | ValidatorReceiptProfile::QualifiedPure => "validator-structural-receipt/1",
        ValidatorReceiptProfile::Inventory => "validator-step-results/1",
    };
    if value["format"] != expected_format {
        return Err("validator_receipt_format_invalid");
    }
    let values = value
        .get("results")
        .and_then(Value::as_object)
        .ok_or("validator_receipt_results_missing")?;
    if matches!(
        profile,
        ValidatorReceiptProfile::Inventory
            | ValidatorReceiptProfile::QualifiedCatalogue
            | ValidatorReceiptProfile::QualifiedPure
    ) && (value.as_object().is_none_or(|object| object.len() != 2)
        || values.len() != expected.len()
        || expected.iter().any(|step| !values.contains_key(*step)))
    {
        return Err("validator_receipt_steps_invalid");
    }
    let mut results: BTreeMap<_, _> = values
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    results.insert(receipt_step.to_owned(), serde_json::json!(receipt));
    Ok(results)
}

fn failure(reason: &'static str) -> PortFailure {
    PortFailure::new(reason).expect("static classified reason")
}

/// Build the typed input object for the structural validator Recipe.
///
/// The structural validator Recipe's `input_layout` expects a `subject_json`
/// field containing the complete serialised subject as a JSON string. This
/// is produced by `RetainedValidatorCoverage::subject_task_inputs`.
///
/// All values come from the sealed subject's candidate revision document.
/// No source substitution occurs; values are typed data.
pub(crate) fn subject_validator_task_inputs(
    coverage: &RetainedValidatorCoverage,
    subject: &RetainedValidatorSubject,
    inspected: &InspectedRetainedProgram,
    limits: ContractLimits,
) -> Result<brassclaw_host_api::JsonValue, &'static str> {
    coverage
        .subject_task_inputs(subject, inspected.program().inputs(), limits)
        .map(|v| v.into())
}

#[cfg(test)]
mod routing_tests {
    use super::{VALIDATOR_REVIEW_PREFIX, validator_review_reference};
    use uuid::Uuid;

    /// The prefix constant has the exact expected form used by capture_internal.
    #[test]
    fn validator_review_prefix_has_expected_form() {
        assert_eq!(VALIDATOR_REVIEW_PREFIX, "validator-review:");
    }

    /// A user_input matching the prefix + valid UUID is detected as a validator
    /// review admission. This mirrors the starts_with check in capture_internal.
    #[test]
    fn user_input_with_prefix_and_valid_uuid_is_detected_as_validator_review() {
        let id = Uuid::new_v4();
        let reference = validator_review_reference(id);
        assert!(
            reference.starts_with(VALIDATOR_REVIEW_PREFIX),
            "reference must start with VALIDATOR_REVIEW_PREFIX"
        );
        // The suffix after stripping the prefix must be a valid UUID.
        let suffix = reference
            .strip_prefix(VALIDATOR_REVIEW_PREFIX)
            .expect("suffix must exist");
        let parsed = Uuid::parse_str(suffix).expect("suffix must be a valid UUID");
        assert_eq!(parsed, id, "round-trip UUID must match original");
    }

    /// A user_input that does not match the prefix is NOT detected as a
    /// validator review admission. This mirrors the early-return in capture_internal.
    #[test]
    fn user_input_without_prefix_is_not_detected_as_validator_review() {
        let inputs = [
            "",
            "ordinary-chat-message",
            "prefix-job:some-uuid",
            // Malformed: missing the colon separator
            &format!("validator-review{}", Uuid::new_v4()),
            // Correct prefix but no UUID
            "validator-review:",
            // Correct prefix but invalid UUID
            "validator-review:not-a-uuid",
        ];
        for input in inputs {
            assert!(
                !input.starts_with(VALIDATOR_REVIEW_PREFIX)
                    || Uuid::parse_str(input.strip_prefix(VALIDATOR_REVIEW_PREFIX).unwrap_or(""))
                        .is_err(),
                "input {:?} must not be detected as a valid validator review reference",
                input
            );
        }
    }
}
