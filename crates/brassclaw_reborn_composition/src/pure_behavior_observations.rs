//! Bound the complete projected observation set before allocating its JSON
//! value graph. A per-case limit alone cannot bound N accumulated outcomes.
use brassclaw_skills::value_contract::{ContractLimits, strict_json};
use serde::Serialize;
use serde_json::Value;

use crate::{RebornBuildError, bootstrap_reply_validation::invalid};

#[derive(Serialize)]
struct Projection<'a> {
    case_id: uuid::Uuid,
    export: &'a str,
    inputs: &'a Value,
    outcome: &'a Value,
}

/// A reserved case may have entered through the independent Case API with a
/// wider execution policy. Inspect lengths without transferring payloads before
/// the narrower plan projection enters the full original-custody reader.
pub(super) async fn require_record_capacity(
    tx: &tokio_postgres::Transaction<'_>,
    case: uuid::Uuid,
    limits: ContractLimits,
) -> Result<(), RebornBuildError> {
    let maximum = i64::try_from(
        limits
            .max_bytes
            .min(brassclaw_pg::wire_capacity::maximum_text_content_bytes()),
    )
    .map_err(invalid)?;
    let excessive: bool = tx.query_one(
        "SELECT EXISTS(SELECT 1 FROM (
            SELECT octet_length(case_bytes)::bigint AS bytes FROM reborn_original_pure_cases WHERE case_id=$1
            UNION ALL SELECT octet_length(execution_bytes)::bigint FROM reborn_original_pure_case_executions WHERE case_id=$1
            UNION ALL SELECT octet_length(observation_bytes)::bigint FROM reborn_original_pure_case_observations WHERE case_id=$1
            UNION ALL SELECT octet_length(native_receipts_bytes)::bigint FROM reborn_original_pure_case_observations WHERE case_id=$1
            UNION ALL SELECT sum(octet_length(receipt_bytes)) FROM reborn_original_pure_case_native_receipts WHERE case_id=$1
        ) sizes WHERE sizes.bytes>$2)", &[&case,&maximum]
    ).await.map_err(invalid)?.get(0);
    if excessive {
        return Err(invalid(
            "Pure case record exceeds projection representation",
        ));
    }
    Ok(())
}

pub(super) struct Observations {
    limits: ContractLimits,
    maximum: usize,
    bytes: usize,
    parts: Vec<String>,
}
impl Observations {
    pub(super) fn new(limits: ContractLimits) -> Result<Self, RebornBuildError> {
        let maximum = limits
            .max_bytes
            .min(brassclaw_pg::wire_capacity::maximum_text_content_bytes());
        if maximum < 2 {
            return Err(invalid("Pure case-set representation unavailable"));
        }
        Ok(Self {
            limits,
            maximum,
            bytes: 2,
            parts: Vec::new(),
        })
    }
    pub(super) fn push(
        &mut self,
        case: &crate::pure_behavior_plan::PlannedCase,
        outcome: &Value,
    ) -> Result<(), RebornBuildError> {
        let separator = usize::from(!self.parts.is_empty());
        let remaining = self
            .maximum
            .checked_sub(self.bytes)
            .and_then(|n| n.checked_sub(separator))
            .ok_or_else(|| invalid("Pure case-set exceeds captured representation"))?;
        let part = crate::pure_case_evidence::encode_original(
            &Projection {
                case_id: case.id,
                export: &case.export,
                inputs: &case.inputs,
                outcome,
            },
            u64::try_from(remaining).map_err(invalid)?,
        )
        .map_err(invalid)?;
        self.parts.try_reserve(1).map_err(invalid)?;
        self.bytes += separator + part.len(); // bounded by the remaining writer above
        self.parts.push(part);
        Ok(())
    }
    pub(super) fn finish(self) -> Result<Vec<Value>, RebornBuildError> {
        let mut bytes = String::new();
        bytes.try_reserve_exact(self.bytes).map_err(invalid)?;
        bytes.push('[');
        for (index, part) in self.parts.into_iter().enumerate() {
            if index != 0 {
                bytes.push(',');
            }
            bytes.push_str(&part);
        }
        bytes.push(']');
        if bytes.len() != self.bytes {
            return Err(invalid("Pure case-set counted size differs"));
        }
        match strict_json(&bytes, self.limits).map_err(invalid)? {
            Value::Array(values) => Ok(values),
            _ => Err(invalid("Pure case-set array required")),
        }
    }
}
