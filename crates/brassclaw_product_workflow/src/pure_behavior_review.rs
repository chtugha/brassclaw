//! Operator-authored review data. None of these DTOs is Q1/Q2 or approval.
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PureBehaviorCase {
    /// Valid, invalid and boundary coverage is checked by the review workflow;
    /// these labels alone establish no adequacy or approval.
    pub categories: Vec<String>,
    pub explanation: String,
    pub inputs: Value,
    pub expected: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SubmitPureBehaviorPlanRequest {
    pub plan_id: String,
    pub submission_id: String,
    pub source_view_checksum: String,
    pub exports: BTreeMap<String, Vec<PureBehaviorCase>>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PureBehaviorSourceView {
    pub submission_id: String,
    pub source_view_bytes: String,
    pub source_view_checksum: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PureBehaviorPlannedCaseView {
    pub case_id: String,
    pub export: String,
    /// An actual native binder refusal. Such a case has no candidate invocation.
    pub binding_rejected: bool,
    pub admitted: bool,
    pub settled: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PureBehaviorPlanView {
    pub plan_id: String,
    pub submission_id: String,
    pub plan_bytes: String,
    pub plan_checksum: String,
    pub cases: Vec<PureBehaviorPlannedCaseView>,
    /// Only populated after every valid binding has a genuine Case settlement.
    /// This is original comparison data, never a successful review verdict.
    pub comparison_inputs: Option<Value>,
}
