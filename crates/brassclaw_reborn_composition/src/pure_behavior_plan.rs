//! Immutable operator-authored case plans. Native code authenticates originals
//! and observes input binding; checking components own coverage and comparison.
//! No plan, label, binding observation or settlement here grants approval.
use std::collections::BTreeMap;

use brassclaw_product_workflow::{PureBehaviorSourceView, SubmitPureBehaviorPlanRequest};
use brassclaw_skills::value_contract::{InputContract, strict_json, validate_data_bounds};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio_postgres::Transaction;
use uuid::Uuid;

use crate::{
    RebornBuildError, bootstrap_reply_validation::invalid,
    installed_monty_catalogue::PreparationCapture, private_work_definition::checksum,
    validator_inventory_review::CheckedPureSourceOriginal,
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PlannedCase {
    pub id: Uuid,
    pub export: String,
    pub ordinal: usize,
    pub inputs: Value,
    /// None means an actual contract refusal, not a candidate execution.
    pub bound_inputs: Option<Value>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Original {
    format: String,
    request: SubmitPureBehaviorPlanRequest,
    reviewer: String,
    source_view_bytes: String,
    preparation_bytes: String,
    preparation_checksum: String,
    cases: Vec<PlannedCase>,
}
pub(crate) struct CheckedPureBehaviorPlan {
    original: Original,
    id: Uuid,
    bytes: String,
    checksum: [u8; 32],
    preparation: PreparationCapture,
}

#[derive(Serialize)]
struct SourceView<'a> {
    format: &'static str,
    subject: &'a Value,
    selection_bytes: &'a str,
    delivery: brassclaw_skills::review_submission_store::selection::SourceProofReference,
    confirmation: &'a brassclaw_skills::review_submission_store::selection::SourceProofReference,
    worker_checksum: [u8; 32],
    context: &'a brassclaw_turns::private_work::PrivateExecutionContext,
}

pub(super) fn source_view(
    source: &CheckedPureSourceOriginal,
) -> Result<PureBehaviorSourceView, RebornBuildError> {
    if source.subject().candidate().class_code != 22 || source.subject().is_function_review() {
        return Err(invalid("standalone Pure Source original required"));
    }
    let view = SourceView {
        format: "pure-behavior-source-view/1",
        subject: source.subject().value(),
        selection_bytes: source.selection().bytes(),
        delivery: source.delivery_reference(),
        confirmation: source.confirmation_reference(),
        worker_checksum: source.worker_checksum(),
        context: source.context(),
    };
    let limits =
        crate::pg_review_admission_source::validator_input_limits(source.original_preparation());
    brassclaw_common::json::count_json_bytes(
        &view,
        Some(u64::try_from(limits.max_bytes).map_err(invalid)?),
    )
    .map_err(invalid)?;
    let bytes = serde_json::to_string(&view).map_err(invalid)?;
    Ok(PureBehaviorSourceView {
        submission_id: source.subject().submission_id().to_string(),
        source_view_checksum: hex::encode(checksum(&bytes)),
        source_view_bytes: bytes,
    })
}

/// Reuse the native evidence encoder's bounded, reserved, guarded writer.
/// Parsing enforces aggregate nodes/depth before deserializing another DTO.
fn bounded_request(
    request: &SubmitPureBehaviorPlanRequest,
    limits: brassclaw_skills::value_contract::ContractLimits,
) -> Result<SubmitPureBehaviorPlanRequest, RebornBuildError> {
    // These are borrowed iterative traversals. A direct facade caller must not
    // reach recursive serialization before its individual data depth is bounded.
    // The strict envelope reader below still owns the aggregate node budget.
    for entries in request.exports.values() {
        for entry in entries {
            validate_data_bounds(&entry.inputs, limits).map_err(invalid)?;
            validate_data_bounds(&entry.expected, limits).map_err(invalid)?;
        }
    }
    let bytes = crate::pure_case_evidence::encode_original(
        request,
        u64::try_from(limits.max_bytes).map_err(invalid)?,
    )
    .map_err(invalid)?;
    serde_json::from_value(strict_json(&bytes, limits).map_err(invalid)?).map_err(invalid)
}

impl CheckedPureBehaviorPlan {
    pub(super) async fn capture(
        tx: &Transaction<'_>,
        source: &CheckedPureSourceOriginal,
        reviewer: &str,
        request: &SubmitPureBehaviorPlanRequest,
        preparation: PreparationCapture,
    ) -> Result<Self, RebornBuildError> {
        let view = source_view(source)?;
        let id = Uuid::parse_str(&request.plan_id).map_err(invalid)?;
        if id.is_nil()
            || id.to_string() != request.plan_id
            || request.submission_id != view.submission_id
            || request.plan_id == request.submission_id
            || reviewer.is_empty()
            || request.source_view_checksum != view.source_view_checksum
        {
            return Err(invalid("original Pure plan/source view differs"));
        }
        let limits = crate::pg_review_admission_source::validator_input_limits(&preparation);
        limits.validate_binding_limits().map_err(invalid)?;
        // Guard serialization and reject the complete aggregate before copying
        // the DTO or any case graph, including direct authenticated facade calls.
        let request = bounded_request(request, limits)?;
        let snapshot = source.snapshot(tx).await?;
        let root = snapshot
            .revisions()
            .get(&source.subject().candidate().uuid)
            .ok_or_else(|| invalid("original Pure candidate missing"))?;
        let document = root.draft().document();
        let exports = document["preload"]["exports"]
            .as_object()
            .filter(|e| !e.is_empty())
            .ok_or_else(|| invalid("original public Pure exports required"))?;
        if request.exports.is_empty() || request.exports.keys().any(|e| !exports.contains_key(e)) {
            return Err(invalid("declared original Pure exports required"));
        }
        let contract =
            InputContract::from_value(&document["input_contract"], root.draft().parsing_limits())
                .map_err(invalid)?;
        let mut cases = Vec::new();
        for (export, entries) in &request.exports {
            for (ordinal, entry) in entries.iter().enumerate() {
                validate_data_bounds(&entry.inputs, limits).map_err(invalid)?;
                let bound_inputs = match contract.bind_with_limits(&entry.inputs, limits) {
                    Ok(bound) => Some(Value::Object(bound)),
                    Err(error) if !error.is_technical_bound() => None,
                    Err(error) => return Err(invalid(error)),
                };
                let key =
                    serde_json::to_string(&json!(["pure-behavior-plan-case/1", export, ordinal]))
                        .map_err(invalid)?;
                let case = Uuid::new_v5(&id, key.as_bytes());
                if case == id || case == source.subject().submission_id() {
                    return Err(invalid("Pure plan case identity collision"));
                }
                cases.push(PlannedCase {
                    id: case,
                    export: export.clone(),
                    ordinal,
                    inputs: entry.inputs.clone(),
                    bound_inputs,
                });
            }
        }
        if cases.is_empty() {
            return Err(invalid("nonempty original Pure plan required"));
        }
        let original = Original {
            format: "original-pure-behavior-plan/1".into(),
            request,
            reviewer: reviewer.into(),
            source_view_bytes: view.source_view_bytes,
            preparation_bytes: preparation.bytes().into(),
            preparation_checksum: preparation.checksum().into(),
            cases,
        };
        brassclaw_common::json::count_json_bytes(
            &original,
            Some(u64::try_from(limits.max_bytes).map_err(invalid)?),
        )
        .map_err(invalid)?;
        let bytes = serde_json::to_string(&original).map_err(invalid)?;
        strict_json(&bytes, limits).map_err(invalid)?;
        Ok(Self {
            original,
            id,
            checksum: checksum(&bytes),
            bytes,
            preparation,
        })
    }
    pub(super) fn id(&self) -> Uuid {
        self.id
    }
    pub(super) fn submission(&self) -> Uuid {
        // capture/read require the canonical ID, retained as typed data in Source.
        Uuid::parse_str(&self.original.request.submission_id).expect("checked original submission")
    }
    pub(super) fn bytes(&self) -> &str {
        &self.bytes
    }
    pub(super) fn checksum(&self) -> [u8; 32] {
        self.checksum
    }
    pub(super) fn cases(&self) -> &[PlannedCase] {
        &self.original.cases
    }
    pub(super) fn preparation(&self) -> PreparationCapture {
        self.preparation.clone()
    }
    pub(super) fn require_request(
        &self,
        reviewer: &str,
        request: &SubmitPureBehaviorPlanRequest,
    ) -> Result<(), RebornBuildError> {
        // Historical retry uses the original bound, including before comparing
        // an untrusted replacement graph. Canonical encoding keeps signed zero.
        let request = bounded_request(
            request,
            crate::pg_review_admission_source::validator_input_limits(&self.preparation),
        )?;
        if reviewer != self.original.reviewer
            || serde_json::to_string(&request).map_err(invalid)?
                != serde_json::to_string(&self.original.request).map_err(invalid)?
        {
            return Err(invalid("original Pure plan retry differs"));
        }
        Ok(())
    }
    pub(super) async fn read(
        tx: &Transaction<'_>,
        source: &CheckedPureSourceOriginal,
        id: Uuid,
    ) -> Result<Option<Self>, RebornBuildError> {
        let Some(row)=tx.query_opt("SELECT plan_bytes,checksum,preparation_bytes,preparation_checksum FROM reborn_pure_behavior_plans WHERE plan_id=$1",&[&id]).await.map_err(invalid)? else {return Ok(None)};
        let bytes: String = row.get(0);
        let preparation =
            PreparationCapture::restore_original(row.get(2), row.get(3)).map_err(invalid)?;
        let value = strict_json(
            &bytes,
            crate::pg_review_admission_source::validator_input_limits(&preparation),
        )
        .map_err(invalid)?;
        let original: Original = serde_json::from_value(value).map_err(invalid)?;
        if checksum(&bytes).as_slice() != row.get::<_, Vec<u8>>(1)
            || original.format != "original-pure-behavior-plan/1"
            || original.preparation_bytes != preparation.bytes()
            || original.preparation_checksum != preparation.checksum()
        {
            return Err(invalid("original Pure plan integrity differs"));
        }
        let expected = Self::capture(
            tx,
            source,
            &original.reviewer,
            &original.request,
            preparation,
        )
        .await?;
        if expected.id != id || expected.bytes != bytes {
            return Err(invalid("original Pure plan capture differs"));
        }
        let reserved=tx.query(r#"SELECT case_id,export,ordinal,inputs_bytes,bound_inputs_bytes FROM reborn_pure_behavior_plan_cases pc JOIN reborn_pure_behavior_case_identities i USING(case_id) WHERE pc.plan_id=$1 AND i.plan_id=$1 ORDER BY export COLLATE "C",ordinal"#,&[&id]).await.map_err(invalid)?;
        if reserved.len() != expected.cases().len() {
            return Err(invalid("complete original Pure plan reservations required"));
        }
        for (row, case) in reserved.iter().zip(expected.cases()) {
            if row.get::<_, Uuid>(0) != case.id
                || row.get::<_, &str>(1) != case.export
                || row.get::<_, i64>(2) != i64::try_from(case.ordinal).map_err(invalid)?
                || row.get::<_, &str>(3) != serde_json::to_string(&case.inputs).map_err(invalid)?
                || row.get::<_, Option<String>>(4)
                    != case
                        .bound_inputs
                        .as_ref()
                        .map(serde_json::to_string)
                        .transpose()
                        .map_err(invalid)?
            {
                return Err(invalid("original Pure plan case reservation differs"));
            }
        }
        Ok(Some(expected))
    }
    pub(super) async fn retain(
        &self,
        tx: &Transaction<'_>,
        source: &CheckedPureSourceOriginal,
    ) -> Result<(), RebornBuildError> {
        if source_view(source)?.source_view_bytes != self.original.source_view_bytes {
            return Err(invalid("original Pure plan Source changed"));
        }
        tx.execute("INSERT INTO reborn_pure_behavior_plans(plan_id,submission_id,subject_checksum,source_delivery_checksum,source_confirmation_checksum,source_selection_checksum,reviewer,source_view_bytes,source_view_checksum,preparation_bytes,preparation_checksum,plan_bytes,checksum) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13) ON CONFLICT(plan_id) DO NOTHING",
            &[&self.id,&self.submission(),&source.subject().subject_checksum(),
                &&hex::decode(source.delivery_reference().checksum).map_err(invalid)?[..],
                &&hex::decode(&source.confirmation_reference().checksum).map_err(invalid)?[..],
                &hex::encode(checksum(source.selection().bytes())),&self.original.reviewer,&self.original.source_view_bytes,
                &self.original.request.source_view_checksum,&self.original.preparation_bytes,&self.original.preparation_checksum,&self.bytes,&&self.checksum[..]]).await.map_err(invalid)?;
        for case in self.cases() {
            tx.execute("INSERT INTO reborn_pure_behavior_plan_cases(case_id,plan_id,export,ordinal,inputs_bytes,bound_inputs_bytes) VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT(case_id) DO NOTHING",
                &[&case.id,&self.id,&case.export,&i64::try_from(case.ordinal).map_err(invalid)?,
                    &serde_json::to_string(&case.inputs).map_err(invalid)?,&case.bound_inputs.as_ref().map(serde_json::to_string).transpose().map_err(invalid)?]).await.map_err(invalid)?;
        }
        let stored = Self::read(tx, source, self.id)
            .await?
            .ok_or_else(|| invalid("original Pure plan write missing"))?;
        if stored.bytes != self.bytes {
            return Err(invalid("original Pure plan write conflict"));
        }
        Ok(())
    }
    pub(super) fn comparison_inputs(
        &self,
        source: &CheckedPureSourceOriginal,
        observed: &[Value],
    ) -> Result<Value, RebornBuildError> {
        self.consumer_inputs(source, observed, None)
    }
    /// The fixed checking Recipe additionally consumes the original operator
    /// plan. Count its full escaped carrier before allocating copied strings.
    #[cfg(test)]
    pub(super) fn checking_inputs(
        &self,
        source: &CheckedPureSourceOriginal,
        observed: &[Value],
    ) -> Result<Value, RebornBuildError> {
        self.consumer_inputs(source, observed, Some(self.bytes()))
    }
    fn consumer_inputs(
        &self,
        source: &CheckedPureSourceOriginal,
        observed: &[Value],
        original_plan_json: Option<&str>,
    ) -> Result<Value, RebornBuildError> {
        #[derive(Serialize)]
        struct Case<'a> {
            case_id: Uuid,
            inputs: &'a Value,
            expected: &'a Value,
        }
        #[derive(Serialize)]
        struct Plan<'a> {
            format: &'static str,
            subject_checksum: &'a str,
            candidate: &'a Value,
            exports: BTreeMap<&'a str, Vec<Case<'a>>>,
        }
        #[derive(Serialize)]
        struct Observations<'a> {
            format: &'static str,
            subject_checksum: &'a str,
            candidate: &'a Value,
            cases: &'a [Value],
        }
        #[derive(Serialize)]
        struct Inputs<'a> {
            subject_json: &'a str,
            plan_json: &'a str,
            observations_json: &'a str,
            #[serde(skip_serializing_if = "Option::is_none")]
            original_plan_json: Option<&'a str>,
        }
        let limits = crate::pg_review_admission_source::validator_input_limits(&self.preparation);
        let maximum = u64::try_from(limits.max_bytes).map_err(invalid)?;
        let mut exports: BTreeMap<&str, Vec<Case<'_>>> = BTreeMap::new();
        for case in self.cases().iter().filter(|c| c.bound_inputs.is_some()) {
            let entry = &self.original.request.exports[&case.export][case.ordinal];
            exports.entry(&case.export).or_default().push(Case {
                case_id: case.id,
                inputs: &case.inputs,
                expected: &entry.expected,
            });
        }
        let subject_json =
            crate::pure_case_evidence::encode_original(source.subject().value(), maximum)
                .map_err(invalid)?;
        let plan_json = crate::pure_case_evidence::encode_original(
            &Plan {
                format: "pure-behavior-plan/1",
                subject_checksum: source.subject().subject_checksum(),
                candidate: &source.subject().value()["candidate"]["reference"],
                exports,
            },
            maximum,
        )
        .map_err(invalid)?;
        let observations_json = crate::pure_case_evidence::encode_original(
            &Observations {
                format: "pure-behavior-observations/1",
                subject_checksum: source.subject().subject_checksum(),
                candidate: &source.subject().value()["candidate"]["reference"],
                cases: observed,
            },
            maximum,
        )
        .map_err(invalid)?;
        // Checking functions parse these strings as data. Include each full
        // inner envelope's keys/depth in the original aggregate budget too.
        for original in [&subject_json, &plan_json, &observations_json]
            .into_iter()
            .map(String::as_str)
            .chain(original_plan_json)
        {
            strict_json(original, limits).map_err(invalid)?;
        }
        // Bound the actual consumer envelope before copying those
        // strings into a new Value graph, including JSON escaping overhead.
        let bytes = crate::pure_case_evidence::encode_original(
            &Inputs {
                subject_json: &subject_json,
                plan_json: &plan_json,
                observations_json: &observations_json,
                original_plan_json,
            },
            maximum,
        )
        .map_err(invalid)?;
        strict_json(&bytes, limits).map_err(invalid)
    }
}
