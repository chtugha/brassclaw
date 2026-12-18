//! One original-plan case-set reader shared by operator projection and native
//! input preparation. Completion here is factual custody, never a Q1 verdict.
use super::observations;
use brassclaw_product_workflow::{PureBehaviorPlanView, PureBehaviorPlannedCaseView};
use brassclaw_skills::value_contract::ContractLimits;
use brassclaw_skills::{
    review_submission_store::selection::SourceProofReference, value_contract::strict_json,
};
use serde::Serialize;
use serde_json::Value;
use std::sync::Arc;
use tokio_postgres::Transaction;

use crate::{
    RebornBuildError,
    bootstrap_reply_validation::invalid,
    pure_behavior_plan::CheckedPureBehaviorPlan,
    validator_inventory_review::{CheckedPureSourceOriginal, QualifiedSourceReview},
};

#[derive(Serialize)]
struct CaseReference {
    id: uuid::Uuid,
    original_checksum: String,
    settlement_checksum: String,
}
#[derive(Serialize)]
struct References {
    format: &'static str,
    plan: SourceProofReference,
    source_delivery: SourceProofReference,
    source_confirmation: SourceProofReference,
    /// Accepted bindings only. Rejected bindings remain exact facts in the
    /// original plan; they have no candidate invocation or settlement record.
    cases: Vec<CaseReference>,
}
struct Complete {
    references: References,
    observations: Vec<Value>,
}
impl Complete {
    fn require(
        &self,
        source: &CheckedPureSourceOriginal,
        plan: &CheckedPureBehaviorPlan,
    ) -> Result<(), RebornBuildError> {
        if self.references.plan.id != plan.id()
            || self.references.plan.checksum != hex::encode(plan.checksum())
            || self.references.source_delivery != source.delivery_reference()
            || &self.references.source_confirmation != source.confirmation_reference()
            || self.observations.len() != self.references.cases.len()
            || self.references.cases.len()
                != plan
                    .cases()
                    .iter()
                    .filter(|case| case.bound_inputs.is_some())
                    .count()
            || self
                .observations
                .iter()
                .zip(&self.references.cases)
                .any(|(case, reference)| {
                    case.get("case_id").and_then(Value::as_str)
                        != Some(reference.id.to_string().as_str())
                })
        {
            return Err(invalid("complete original Pure case-set binding differs"));
        }
        Ok(())
    }
}
/// No deserializer or caller constructor: only the coherent original reader
/// below supplies this value. A complete case set still grants no approval.
pub(super) struct OriginalPlanRead {
    source: CheckedPureSourceOriginal,
    plan: CheckedPureBehaviorPlan,
    views: Vec<PureBehaviorPlannedCaseView>,
    complete: Option<Complete>,
    review: Arc<QualifiedSourceReview>,
}
impl OriginalPlanRead {
    pub(super) fn into_view(self) -> Result<PureBehaviorPlanView, RebornBuildError> {
        let comparison_inputs = self
            .complete
            .as_ref()
            .map(|complete| {
                complete.require(&self.source, &self.plan)?;
                self.plan
                    .comparison_inputs(&self.source, &complete.observations)
            })
            .transpose()?;
        Ok(PureBehaviorPlanView {
            plan_id: self.plan.id().to_string(),
            submission_id: self.plan.submission().to_string(),
            plan_bytes: self.plan.bytes().into(),
            plan_checksum: hex::encode(self.plan.checksum()),
            cases: self.views,
            comparison_inputs,
        })
    }
    /// Complete internal facts for explicit checking qualification and the later
    /// phase-input producer. The product getter remains a native acceptance seam;
    /// these facts create no positive phase, candidate approval or public API.
    pub(super) fn complete_inputs(self) -> Result<Option<OriginalInputs>, RebornBuildError> {
        let Some(complete) = self.complete else {
            return Ok(None);
        };
        complete.require(&self.source, &self.plan)?;
        let inputs = self
            .plan
            .checking_inputs(&self.source, &complete.observations)?;
        let limits =
            crate::pg_review_admission_source::validator_input_limits(&self.plan.preparation());
        let references = crate::pure_case_evidence::encode_original(
            &complete.references,
            u64::try_from(limits.max_bytes).map_err(invalid)?,
        )
        .map_err(invalid)?;
        strict_json(&references, limits).map_err(invalid)?;
        Ok(Some(OriginalInputs {
            source: self.source,
            plan: self.plan,
            inputs,
            references,
            limits,
            review: self.review,
        }))
    }
}
pub(crate) struct OriginalInputs {
    source: CheckedPureSourceOriginal,
    plan: CheckedPureBehaviorPlan,
    inputs: Value,
    references: String,
    limits: ContractLimits,
    review: Arc<QualifiedSourceReview>,
}
impl OriginalInputs {
    pub(crate) fn qualification_reference(&self) -> Value {
        serde_json::json!({"format":"original-pure-checking-inputs/1",
            "source_delivery":self.source.delivery_reference(),
            "source_confirmation":self.source.confirmation_reference(),
            "plan":{"id":self.plan.id(),"checksum":hex::encode(self.plan.checksum())},
            "case_set":{"bytes":self.references,"checksum":hex::encode(crate::private_work_definition::checksum(&self.references))},
            "limits":{"max_depth":self.limits.max_depth,"max_nodes":self.limits.max_nodes,"max_bytes":self.limits.max_bytes}})
    }
    /// Re-read all factual originals in this caller's coherent metadata snapshot.
    /// The shared Source owner is retained by identity, not copied/reconstructed.
    /// No current settings or latest component selection replaces original pins.
    pub(crate) async fn verify(&self, tx: &Transaction<'_>) -> Result<(), RebornBuildError> {
        crate::bootstrap_evidence::require_coherent(tx).await?;
        let source = self
            .review
            .read_positive_original(
                tx,
                self.source.subject().submission_id(),
                self.source.context(),
            )
            .await?
            .ok_or_else(|| invalid("original Pure Source acknowledgement missing"))?;
        let plan = CheckedPureBehaviorPlan::read(tx, &source, self.plan.id())
            .await?
            .ok_or_else(|| invalid("original Pure plan missing"))?;
        let current = read(tx, source, plan, self.review.clone())
            .await?
            .complete_inputs()?
            .ok_or_else(|| invalid("complete original Pure case set missing"))?;
        if current.inputs != self.inputs
            || current.references != self.references
            || current.plan.bytes() != self.plan.bytes()
            || current.limits.max_depth != self.limits.max_depth
            || current.limits.max_nodes != self.limits.max_nodes
            || current.limits.max_bytes != self.limits.max_bytes
        {
            return Err(invalid("original Pure checking inputs changed"));
        }
        Ok(())
    }
    pub(crate) fn source(&self) -> &CheckedPureSourceOriginal {
        &self.source
    }
    pub(crate) fn plan(&self) -> &CheckedPureBehaviorPlan {
        &self.plan
    }
    pub(crate) fn inputs(&self) -> &Value {
        &self.inputs
    }
    pub(crate) fn references(&self) -> &str {
        &self.references
    }
    pub(crate) fn limits(&self) -> ContractLimits {
        self.limits
    }
}

pub(super) async fn read(
    tx: &Transaction<'_>,
    source: CheckedPureSourceOriginal,
    plan: CheckedPureBehaviorPlan,
    review: Arc<QualifiedSourceReview>,
) -> Result<OriginalPlanRead, RebornBuildError> {
    let limits = crate::pg_review_admission_source::validator_input_limits(&plan.preparation());
    let mut observations = observations::Observations::new(limits)?;
    let mut views = Vec::new();
    let mut references = Vec::new();
    views
        .try_reserve_exact(plan.cases().len())
        .map_err(invalid)?;
    references
        .try_reserve_exact(plan.cases().len())
        .map_err(invalid)?;
    let mut complete = true;
    for case in plan.cases() {
        let state = tx.query_one(
            "SELECT EXISTS(SELECT 1 FROM reborn_original_pure_cases WHERE case_id=$1), EXISTS(SELECT 1 FROM reborn_original_pure_case_settlements WHERE case_id=$1)",
            &[&case.id],
        ).await.map_err(invalid)?;
        let admitted: bool = state.get(0);
        let settled = if state.get::<_, bool>(1) {
            observations::require_record_capacity(tx, case.id, limits).await?;
            crate::pure_case_settlement::read(tx, case.id, source.context(), &review)
                .await
                .map_err(invalid)?
        } else {
            None
        };
        if let Some(settled) = &settled {
            let original = settled.original();
            if case.bound_inputs.is_none()
                || original.submission_id() != plan.submission()
                || original.export() != case.export
                || serde_json::to_string(original.inputs()).map_err(invalid)?
                    != serde_json::to_string(&case.inputs).map_err(invalid)?
            {
                return Err(invalid("settled Pure case differs from original plan"));
            }
            let observation = strict_json(settled.observation_bytes(), limits).map_err(invalid)?;
            let outcome = observation
                .get("outcome")
                .ok_or_else(|| invalid("original Pure outcome missing"))?;
            observations.push(case, outcome)?;
            references.push(CaseReference {
                id: case.id,
                original_checksum: hex::encode(original.checksum()),
                settlement_checksum: hex::encode(settled.checksum()),
            });
        } else if case.bound_inputs.is_some() {
            complete = false;
        }
        if case.bound_inputs.is_none() && admitted {
            return Err(invalid("rejected binding has a candidate invocation"));
        }
        views.push(PureBehaviorPlannedCaseView {
            case_id: case.id.to_string(),
            export: case.export.clone(),
            binding_rejected: case.bound_inputs.is_none(),
            admitted,
            settled: settled.is_some(),
        });
    }
    let complete = if complete {
        Some(Complete {
            references: References {
                format: "complete-original-pure-case-set/1",
                plan: SourceProofReference {
                    id: plan.id(),
                    checksum: hex::encode(plan.checksum()),
                },
                source_delivery: source.delivery_reference(),
                source_confirmation: source.confirmation_reference().clone(),
                cases: references,
            },
            observations: observations.finish()?,
        })
    } else {
        None
    };
    Ok(OriginalPlanRead {
        source,
        plan,
        views,
        complete,
        review,
    })
}
