//! Exact selected-variant structural and step-execution observations.
//! These are not semantic approval, root-task completion, protected-root trust,
//! association approval or an active catalogue. No public success-write API.

use std::{collections::BTreeMap, sync::Arc};

use brassclaw_engine::executor::{
    retained_recipe::{
        RetainedRecipeExecution, RetainedStepFailure, port_answer_checksum_with_limits,
        typed_value_checksum_with_limits,
    },
    retained_source::InspectedRetainedProgram,
};
use brassclaw_monty_host::process::PortAnswer;
use brassclaw_pg::PgPool;
use brassclaw_skills::value_contract::validate_data_bounds;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio_postgres::{IsolationLevel, types::Type};
use uuid::Uuid;

use super::pg_retained_q1::{
    ExpectedStepResult, RetainedReviewPersistenceError, StructuralReviewFailure,
};
use crate::installed_monty_catalogue::PreparationCapture;

const REVIEW_INSERT: &str = "INSERT INTO reborn_workflow_review_evidence
    (evidence_id,recipe_id,recipe_version,selection_bytes,selection_checksum,evidence_kind,evidence_bytes,checksum,preparation_bytes,preparation_checksum)
    VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) ON CONFLICT (evidence_id) DO NOTHING";

/// Expectations are authoring data. Only comparisons with executor-owned
/// observations determine the persisted result, including negative cases.
#[allow(dead_code)] // wired by validator Step 6/9 admission path
pub(crate) struct WorkflowStepExpectation {
    pub(crate) inputs: Value,
    pub(crate) tool: Option<(Value, PortAnswer)>,
    pub(crate) result: ExpectedStepResult,
}
#[allow(dead_code)] // wired by validator Step 6/9 admission path
pub(crate) enum ExpectedWorkflowTermination {
    CompletedSteps,
    FailedStep {
        step: String,
        failure: RetainedStepFailure,
    },
}

/// Private construction retains the exact inspected program and actual derived
/// evidence. No arbitrary JSON, approval flag or latest-version lookup enters.
pub(crate) struct WorkflowReview {
    inspected: Arc<InspectedRetainedProgram>,
    id: Uuid,
    selection: String,
    selection_checksum: String,
    kind: &'static str,
    bytes: String,
    checksum: String,
    preparation: Option<PreparationCapture>,
}
impl WorkflowReview {
    /// Historical contained fixtures keep their original bounded profile.
    #[cfg(test)]
    pub(crate) fn structural(
        inspected: Arc<InspectedRetainedProgram>,
    ) -> Result<Self, StructuralReviewFailure> {
        Self::structural_record(inspected, None)
    }
    pub(crate) fn structural_captured(
        inspected: Arc<InspectedRetainedProgram>,
        preparation: PreparationCapture,
    ) -> Result<Self, StructuralReviewFailure> {
        let original = preparation.limits();
        let actual = inspected.preparation_limits();
        if actual.bounds != original.bounds
            || actual.process.hard_memory_bytes != original.process.hard_memory_bytes
            || actual.process.max_frame_bytes != original.process.max_frame_bytes
            || actual.process.response_timeout != original.process.response_timeout
            || actual.max_native_artifact_bytes != original.max_native_artifact_bytes
        {
            return Err(StructuralReviewFailure::Integrity);
        }
        preparation.original().require_canonical().map_err(|_| {
            StructuralReviewFailure::Preparation("workflow original preparation is not canonical")
        })?;
        Self::structural_record(inspected, Some(preparation))
    }
    fn structural_record(
        inspected: Arc<InspectedRetainedProgram>,
        preparation: Option<PreparationCapture>,
    ) -> Result<Self, StructuralReviewFailure> {
        #[derive(serde::Serialize)]
        struct SourceFacts<'a> {
            python_code_uuid: Uuid,
            observations: &'a brassclaw_monty_host::source_structure::SourceStructure,
        }
        let mut sources = BTreeMap::new();
        let program = inspected.program();
        if program.program().steplist.is_empty() {
            return Err(StructuralReviewFailure::Preparation(
                "nonempty Recipe workflow required",
            ));
        }
        for step in &program.program().steplist {
            let reference = program
                .inputs()
                .components()
                .get(&step.step_id)
                .ok_or(StructuralReviewFailure::Integrity)?;
            let source = inspected
                .source_checks()
                .get(&reference.uuid)
                .filter(|source| source.component() == *reference)
                .ok_or(StructuralReviewFailure::Integrity)?;
            sources.insert(
                step.step_id.clone(),
                SourceFacts {
                    python_code_uuid: reference.uuid,
                    observations: source.observations(),
                },
            );
        }
        // Repeated static steps may share one inspected source. Bound the
        // complete borrowed inventory before JSON duplicates those facts.
        let limits = brassclaw_skills::component_revision::revision_limits(
            preparation.as_ref().map(PreparationCapture::original),
        )
        .map_err(|_| {
            StructuralReviewFailure::Preparation("workflow original value profile unsupported")
        })?;
        brassclaw_common::json::count_json_bytes(
            &sources,
            Some(u64::try_from(limits.max_bytes).map_err(|_| StructuralReviewFailure::Integrity)?),
        )
        .map_err(|_| {
            StructuralReviewFailure::Preparation("workflow source inventory exceeds capacity")
        })?;
        let report = json!({"scope":"selected-variant-structure", "semantic_approval":false,
            "task_completion":false, "sources":sources});
        Self::record(inspected, "q1", true, report, preparation)
    }

    #[allow(dead_code)] // behavior path — wired by Step 9
    pub(crate) fn behavior(
        execution: &RetainedRecipeExecution,
        expected: &BTreeMap<String, WorkflowStepExpectation>,
        termination: ExpectedWorkflowTermination,
    ) -> Result<Self, StructuralReviewFailure> {
        let inspected = execution.inspected_program();
        let order = execution
            .observation_order()
            .ok_or(StructuralReviewFailure::Observation)?;
        let selected: Vec<_> = inspected
            .program()
            .program()
            .steplist
            .iter()
            .map(|step| step.step_id.clone())
            .collect();
        let expected_order = match &termination {
            ExpectedWorkflowTermination::CompletedSteps => selected.as_slice(),
            ExpectedWorkflowTermination::FailedStep { step, .. } => {
                let position = selected
                    .iter()
                    .position(|id| id == step)
                    .ok_or(StructuralReviewFailure::Observation)?;
                &selected[..=position]
            }
        };
        // This adapter currently executes each selected occurrence once. Do not
        // manufacture proof for missing/reordered steps, branches or retries.
        if order.is_empty()
            || order != expected_order
            || expected.len() != order.len()
            || execution.observations().len() != order.len()
            || execution.transport_failure().is_some()
        {
            return Err(StructuralReviewFailure::Observation);
        }
        let mut succeeded = true;
        let mut observations = Vec::new();
        for (index, step) in order.iter().enumerate() {
            let observed = execution
                .observations()
                .get(step)
                .filter(|case| case.settled() && case.observation_error().is_none())
                .ok_or(StructuralReviewFailure::Observation)?;
            let wanted = expected
                .get(step)
                .ok_or(StructuralReviewFailure::Observation)?;
            let input = typed_value_checksum_with_limits(&wanted.inputs, observed.data_limits())
                .map_err(|_| {
                    StructuralReviewFailure::Preparation("expected inputs exceed capacity")
                })?;
            let (arguments, answer) = match &wanted.tool {
                Some((arguments, answer)) => (
                    Some(
                        typed_value_checksum_with_limits(arguments, observed.data_limits())
                            .map_err(|_| {
                                StructuralReviewFailure::Preparation(
                                    "expected Tool arguments exceed capacity",
                                )
                            })?,
                    ),
                    Some(
                        port_answer_checksum_with_limits(answer, observed.data_limits()).map_err(
                            |_| {
                                StructuralReviewFailure::Preparation(
                                    "expected Tool answer exceeds capacity",
                                )
                            },
                        )?,
                    ),
                ),
                None => (None, None),
            };
            let (result, failure) = match &wanted.result {
                ExpectedStepResult::Return(value) => (
                    Some(
                        typed_value_checksum_with_limits(value, observed.data_limits()).map_err(
                            |_| {
                                StructuralReviewFailure::Preparation(
                                    "expected result exceeds capacity",
                                )
                            },
                        )?,
                    ),
                    None,
                ),
                ExpectedStepResult::Failure(failure) => (None, Some(*failure)),
            };
            let terminal = match &termination {
                ExpectedWorkflowTermination::CompletedSteps => None,
                ExpectedWorkflowTermination::FailedStep { failure, .. }
                    if index + 1 == order.len() =>
                {
                    Some(*failure)
                }
                ExpectedWorkflowTermination::FailedStep { .. } => None,
            };
            // A negative expectation cannot count a failure at another step as
            // an observed successful workflow, even if its checksum matches.
            let passed = observed.input_checksum() == input
                && observed.arguments_checksum() == arguments
                && observed.answer_checksum() == answer
                && observed.result_checksum() == result
                && observed.failure() == failure
                && failure == terminal;
            succeeded &= passed;
            observations.push(json!({
                "step_id":step,
                "data_limits":{"max_depth":observed.data_limits().max_depth,"max_nodes":observed.data_limits().max_nodes,"max_bytes":observed.data_limits().max_bytes},
                "inputs_checksum":hex(observed.input_checksum()),
                "arguments_checksum":observed.arguments_checksum().map(hex),
                "answer_checksum":observed.answer_checksum().map(hex),
                "result_checksum":observed.result_checksum().map(hex),
                "failure":observed.failure().map(RetainedStepFailure::reason_kind),
                "expected":{"inputs_checksum":hex(input),"arguments_checksum":arguments.map(hex),
                    "answer_checksum":answer.map(hex),"result_checksum":result.map(hex),
                    "failure":failure.map(RetainedStepFailure::reason_kind)},
                "succeeded":passed,
            }));
        }
        Self::record(
            inspected,
            "behavior",
            succeeded,
            json!({
                "scope":"selected-variant-step-execution", "semantic_approval":false,
                "task_completion":false, "execution_order":order, "observations":observations,
            }),
            None,
        )
    }

    fn record(
        inspected: Arc<InspectedRetainedProgram>,
        kind: &'static str,
        succeeded: bool,
        mut report: Value,
        preparation: Option<PreparationCapture>,
    ) -> Result<Self, StructuralReviewFailure> {
        if inspected
            .program()
            .inputs()
            .instruction()
            .recipe()
            .class_code
            != 21
        {
            return Err(StructuralReviewFailure::Preparation(
                "Recipe-variant evidence cannot certify protected roots",
            ));
        }
        let selected = inspected
            .program()
            .inputs()
            .instruction()
            .retained_selection()
            .map_err(|_| {
                StructuralReviewFailure::Preparation(
                    "retained workflow selection is invalid or exceeds capacity",
                )
            })?;
        let selection = selected.exact_bytes().to_owned();
        let selection_checksum = hex(selected.checksum());
        if let Some(original) = &preparation {
            report["record_profile"] = json!("captured-structure/1");
            report["preparation_checksum"] = json!(original.checksum());
        }
        let limits = brassclaw_skills::component_revision::revision_limits(
            preparation.as_ref().map(PreparationCapture::original),
        )
        .map_err(|_| {
            StructuralReviewFailure::Preparation("workflow original value profile unsupported")
        })?;
        validate_data_bounds(&report, limits).map_err(|_| {
            StructuralReviewFailure::Preparation("workflow report exceeds capacity")
        })?;
        brassclaw_common::json::count_json_bytes(
            &report,
            Some(u64::try_from(limits.max_bytes).map_err(|_| StructuralReviewFailure::Integrity)?),
        )
        .map_err(|_| {
            StructuralReviewFailure::Preparation("serialized workflow report exceeds capacity")
        })?;
        let id = if kind == "q1" {
            // These facts certify the exact selected variant's structure, not
            // a task/candidate execution. Reconstructing the same inspection
            // after an uncertain acknowledgement must recover identical bytes.
            let namespace = Uuid::new_v5(
                &Uuid::NAMESPACE_OID,
                if preparation.is_some() {
                    b"brassclaw/workflow-selected-variant-structure-captured/1"
                } else {
                    b"brassclaw/workflow-selected-variant-structure/1"
                },
            );
            Uuid::new_v5(
                &namespace,
                format!(
                    "{kind}:{succeeded}:{selection_checksum}:{}",
                    digest(&report.to_string())
                )
                .as_bytes(),
            )
        } else {
            // Behavioral evidence keeps its existing distinct execution meaning.
            Uuid::new_v4()
        };
        let evidence = json!({"format":"workflow-review-evidence/1", "evidence_id":id,
            "kind":kind,"validation_mode":"authored", "selection_checksum":selection_checksum,
            "succeeded":succeeded,"report":report});
        validate_data_bounds(&evidence, limits).map_err(|_| {
            StructuralReviewFailure::Preparation("workflow evidence exceeds capacity")
        })?;
        let expected_bytes = brassclaw_common::json::count_json_bytes(
            &evidence,
            Some(u64::try_from(limits.max_bytes).map_err(|_| StructuralReviewFailure::Integrity)?),
        )
        .map_err(|_| {
            StructuralReviewFailure::Preparation("serialized workflow evidence exceeds capacity")
        })?;
        let expected_bytes =
            usize::try_from(expected_bytes).map_err(|_| StructuralReviewFailure::Integrity)?;
        storage_capacity(
            selection.len(),
            expected_bytes,
            kind.len(),
            preparation.as_ref(),
        )?;
        let bytes = evidence.to_string();
        if bytes.len() != expected_bytes {
            return Err(StructuralReviewFailure::Preparation(
                "workflow evidence serialization differs from counted bytes",
            ));
        }
        let checksum = digest(&bytes);
        Ok(Self {
            inspected,
            id,
            selection,
            selection_checksum,
            kind,
            bytes,
            checksum,
            preparation,
        })
    }
    #[allow(dead_code)] // used by behavior path and evidence accessor
    pub(crate) fn id(&self) -> Uuid {
        self.id
    }
    #[allow(dead_code)] // used by evidence accessor path
    pub(crate) fn evidence(&self) -> &str {
        &self.bytes
    }
}

pub(crate) async fn persist_workflow_review(
    pool: &PgPool,
    review: Arc<WorkflowReview>,
    storage: &dyn brassclaw_resources::PgResourceStoreSettingsSource,
) -> Result<(), RetainedReviewPersistenceError<WorkflowReview>> {
    persist(pool, &review, storage)
        .await
        .map_err(|failure| RetainedReviewPersistenceError {
            failure,
            retained: review,
        })
}
async fn persist(
    pool: &PgPool,
    review: &WorkflowReview,
    storage: &dyn brassclaw_resources::PgResourceStoreSettingsSource,
) -> Result<(), StructuralReviewFailure> {
    let deadline = storage
        .snapshot()
        .and_then(|policy| policy.validate())
        .map_err(|_| {
            StructuralReviewFailure::Preparation(
                "acknowledged workflow evidence store policy unavailable",
            )
        })?
        .timeout;
    // One metadata write only. Its future and custody-aware client have ended
    // before a fresh bounded checkout can resolve an unknown commit.
    if let Err(primary) = within_deadline(deadline, write(pool, review)).await {
        match within_deadline(deadline, read(pool, review)).await {
            Ok(true) => {}
            Ok(false) => return Err(primary),
            Err(error) => return Err(error),
        }
    }
    Ok(())
}
async fn write(pool: &PgPool, review: &WorkflowReview) -> Result<(), StructuralReviewFailure> {
    let mut client = crate::pg_transaction_client::TransactionClient::from_client(
        pool.get()
            .await
            .map_err(StructuralReviewFailure::Connection)?,
    );
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .start()
        .await
        .map_err(StructuralReviewFailure::Database)?;
    let instruction = review.inspected.program().inputs().instruction();
    let graph = instruction.snapshot();
    let mut ids = Vec::new();
    let mut versions = Vec::new();
    let mut classes = Vec::new();
    let mut checksums = Vec::new();
    for revision in graph.revisions().values() {
        let reference = revision.reference();
        ids.push(reference.uuid);
        versions.push(
            i64::try_from(reference.version).map_err(|_| StructuralReviewFailure::Integrity)?,
        );
        classes.push(
            i16::try_from(reference.class_code).map_err(|_| StructuralReviewFailure::Integrity)?,
        );
        checksums.push(hex(reference.checksum));
    }
    let complete: bool = tx.query_one("SELECT count(*) = cardinality($1::uuid[]) FROM
        unnest($1::uuid[],$2::bigint[],$3::smallint[],$4::text[]) AS e(id,version,class_code,checksum)
        JOIN reborn_component_revisions r ON r.component_id=e.id AND r.version=e.version
            AND r.class_code=e.class_code AND r.checksum=e.checksum", &[&ids,&versions,&classes,&checksums])
        .await.map_err(StructuralReviewFailure::Database)?.get(0);
    if !complete || ids.is_empty() {
        return Err(StructuralReviewFailure::Integrity);
    }
    let recipe = instruction.recipe();
    let version = i64::try_from(recipe.version).map_err(|_| StructuralReviewFailure::Integrity)?;
    let preparation_bytes = review.preparation.as_ref().map(PreparationCapture::bytes);
    let preparation_checksum = review
        .preparation
        .as_ref()
        .map(PreparationCapture::checksum);
    // Explicit types use the existing unnamed-protocol capacity calculation.
    tx.execute_typed(
        REVIEW_INSERT,
        &[
            (&review.id, Type::UUID),
            (&recipe.uuid, Type::UUID),
            (&version, Type::INT8),
            (&review.selection, Type::TEXT),
            (&review.selection_checksum, Type::TEXT),
            (&review.kind, Type::TEXT),
            (&review.bytes, Type::TEXT),
            (&review.checksum, Type::TEXT),
            (&preparation_bytes, Type::TEXT),
            (&preparation_checksum, Type::TEXT),
        ],
    )
    .await
    .map_err(StructuralReviewFailure::Database)?;
    if !require_original(&tx, review).await? {
        return Err(StructuralReviewFailure::Integrity);
    }
    tx.commit()
        .await
        .map_err(StructuralReviewFailure::Database)?;
    client.recycle_after_commit();
    Ok(())
}
async fn read(pool: &PgPool, review: &WorkflowReview) -> Result<bool, StructuralReviewFailure> {
    let mut client = crate::pg_transaction_client::TransactionClient::from_client(
        pool.get()
            .await
            .map_err(StructuralReviewFailure::Connection)?,
    );
    let tx = client
        .build_transaction()
        .isolation_level(IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .map_err(StructuralReviewFailure::Database)?;
    let found = require_original(&tx, review).await?;
    tx.commit()
        .await
        .map_err(StructuralReviewFailure::Database)?;
    client.recycle_after_commit();
    Ok(found)
}
async fn require_original(
    tx: &tokio_postgres::Transaction<'_>,
    review: &WorkflowReview,
) -> Result<bool, StructuralReviewFailure> {
    // Authenticate the small original carrier and exact lengths first. The
    // second query cannot copy an unrelated large record into host memory.
    let carrier = i32::try_from(
        brassclaw_host_api::task_preparation::RetainedPreparation::maximum_canonical_bytes()
            .map_err(|_| StructuralReviewFailure::Integrity)?,
    )
    .map_err(|_| StructuralReviewFailure::Integrity)?;
    let Some(existing) = tx.query_typed_opt("SELECT recipe_id,recipe_version,octet_length(selection_bytes),selection_checksum,evidence_kind,octet_length(evidence_bytes),checksum,
        CASE WHEN octet_length(preparation_bytes)<=$2 THEN preparation_bytes END,
        CASE WHEN octet_length(preparation_checksum)=64 THEN preparation_checksum END,
        preparation_bytes IS NULL AND preparation_checksum IS NULL
        FROM reborn_workflow_review_evidence WHERE evidence_id=$1", &[(&review.id,Type::UUID),(&carrier,Type::INT4)])
        .await.map_err(StructuralReviewFailure::Database)? else { return Ok(false); };
    let recipe = review.inspected.program().inputs().instruction().recipe();
    let version = i64::try_from(recipe.version).map_err(|_| StructuralReviewFailure::Integrity)?;
    let selection_bytes =
        i32::try_from(review.selection.len()).map_err(|_| StructuralReviewFailure::Integrity)?;
    let evidence_bytes =
        i32::try_from(review.bytes.len()).map_err(|_| StructuralReviewFailure::Integrity)?;
    let original_bytes = review.preparation.as_ref().map(PreparationCapture::bytes);
    let original_checksum = review
        .preparation
        .as_ref()
        .map(PreparationCapture::checksum);
    if existing.get::<_, Uuid>(0) != recipe.uuid
        || existing.get::<_, i64>(1) != version
        || existing.get::<_, i32>(2) != selection_bytes
        || existing.get::<_, &str>(3) != review.selection_checksum
        || existing.get::<_, &str>(4) != review.kind
        || existing.get::<_, i32>(5) != evidence_bytes
        || existing.get::<_, &str>(6) != review.checksum
        || existing.get::<_, Option<&str>>(7) != original_bytes
        || existing.get::<_, Option<&str>>(8) != original_checksum
        || existing.get::<_, bool>(9) != review.preparation.is_none()
    {
        return Err(StructuralReviewFailure::Integrity);
    }
    let bytes = tx.query_typed_opt("SELECT selection_bytes,evidence_bytes FROM reborn_workflow_review_evidence
        WHERE evidence_id=$1 AND octet_length(selection_bytes)=$2 AND octet_length(evidence_bytes)=$3",
        &[(&review.id,Type::UUID),(&selection_bytes,Type::INT4),(&evidence_bytes,Type::INT4)])
        .await.map_err(StructuralReviewFailure::Database)?.ok_or(StructuralReviewFailure::Integrity)?;
    if bytes.get::<_, &str>(0) != review.selection || bytes.get::<_, &str>(1) != review.bytes {
        return Err(StructuralReviewFailure::Integrity);
    }
    Ok(true)
}

fn storage_capacity(
    selection: usize,
    evidence: usize,
    kind: usize,
    preparation: Option<&PreparationCapture>,
) -> Result<(), StructuralReviewFailure> {
    let carrier = preparation.map_or(0, |original| original.bytes().len());
    let digest = preparation.map_or(0, |original| original.checksum().len());
    let request = brassclaw_pg::wire_capacity::unnamed_typed_request_bytes(
        REVIEW_INSERT.len(),
        &[
            16, 16, 8, selection, 64, kind, evidence, 64, carrier, digest,
        ],
    )
    .ok_or(StructuralReviewFailure::Preparation(
        "workflow evidence PostgreSQL request unrepresentable",
    ))?;
    let response = brassclaw_pg::wire_capacity::binary_data_row_bytes(&[
        Some(16),
        Some(8),
        Some(selection),
        Some(64),
        Some(kind),
        Some(evidence),
        Some(64),
        preparation.map(|original| original.bytes().len()),
        preparation.map(|original| original.checksum().len()),
    ])
    .ok_or(StructuralReviewFailure::Preparation(
        "workflow evidence PostgreSQL response unrepresentable",
    ))?;
    if let Some(original) = preparation
        && (u64::try_from(request).map_err(|_| StructuralReviewFailure::Integrity)?
            > original.policy().max_ipc_frame_bytes
            || u64::try_from(response).map_err(|_| StructuralReviewFailure::Integrity)?
                > original.policy().max_ipc_frame_bytes)
    {
        return Err(StructuralReviewFailure::Preparation(
            "workflow evidence exceeds original frame capacity",
        ));
    }
    Ok(())
}
async fn within_deadline<T>(
    deadline: std::time::Duration,
    operation: impl std::future::Future<Output = Result<T, StructuralReviewFailure>>,
) -> Result<T, StructuralReviewFailure> {
    tokio::time::timeout(deadline, operation)
        .await
        .map_err(|_| StructuralReviewFailure::Unresolved)?
}
fn hex(checksum: [u8; 32]) -> String {
    checksum.iter().map(|byte| format!("{byte:02x}")).collect()
}
fn digest(bytes: &str) -> String {
    format!("{:x}", Sha256::digest(bytes.as_bytes()))
}

#[cfg(all(test, feature = "postgres", feature = "skills-db"))]
#[path = "pg_workflow_review_tests.rs"]
mod tests;
