//! Read an observed verdict only after the original native task settled.
//! This is receipt authentication, not a second validator or approval producer.
use std::collections::BTreeSet;

use brassclaw_skills::value_contract::strict_json;
use serde_json::{Value, json};

use super::{
    Digest, REVISION_LIMITS, RetainedValidatorSelection, RetainedValidatorSubject, Sha256, Uuid,
    ValidatorQ1EvidenceError, db, invalid,
};
#[cfg(test)]
use crate::global_monty_driver::SettledInternalCompletion;
#[cfg(test)]
use brassclaw_pg::PgPool;

pub(crate) struct SettledValidatorQ1Verdict {
    pub(crate) succeeded: bool,
    pub(crate) errors: Vec<String>,
    pub(crate) evidence_id: Uuid,
    pub(crate) evidence_checksum: String,
}

/// The completion proof is issued after root/child/host-future settlement and
/// the exact factory acknowledgement. Persisted observations, a result string
/// or a caller-provided task ID cannot replace it. Read only the exact selected
/// validator and actual task; never select the latest evidence for a subject.
#[cfg(test)]
pub(crate) async fn read_settled_validator_q1(
    pool: &PgPool,
    subject: &RetainedValidatorSubject,
    selection: &RetainedValidatorSelection,
    completion: &SettledInternalCompletion,
) -> Result<SettledValidatorQ1Verdict, ValidatorQ1EvidenceError> {
    let mut client = pool
        .get()
        .await
        .map_err(ValidatorQ1EvidenceError::Connection)?;
    let tx = client
        .build_transaction()
        .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
        .read_only(true)
        .start()
        .await
        .map_err(db)?;
    let original = crate::pg_monty_admission::PgMontyAdmission::verify_private_live_completion(
        &tx, completion,
    )
    .await
    .map_err(|_| invalid("original private completion differs"))?
    .ok_or_else(|| invalid("validator completion is not private"))?;
    let delivery = crate::pg_monty_admission::PgMontyAdmission::read_private_delivery(
        &tx,
        original.request().work_id(),
        original.request().context(),
    )
    .await
    .map_err(|_| invalid("validator post-Factory delivery invalid"))?
    .ok_or_else(|| invalid("validator post-Factory delivery missing"))?;
    let verdict = read_delivered_validator_q1(&tx, subject, selection, &delivery).await?;
    tx.commit().await.map_err(db)?;
    Ok(verdict)
}

/// Read-only historical authentication. This consumes a native-owner delivery
/// attestation, never reconstructs a live receipt and never reexecutes checks.
pub(crate) async fn read_delivered_validator_q1(
    tx: &tokio_postgres::Transaction<'_>,
    subject: &RetainedValidatorSubject,
    selection: &RetainedValidatorSelection,
    delivery: &crate::pg_monty_admission::DeliveredPrivateCompletion,
) -> Result<SettledValidatorQ1Verdict, ValidatorQ1EvidenceError> {
    read_delivered_observation(tx, subject, selection, delivery, None).await
}
pub(crate) async fn read_delivered_catalogue_q1(
    tx: &tokio_postgres::Transaction<'_>,
    original: &crate::catalogue_review_preparation::QualifiedValidatorPhaseOriginal,
    delivery: &crate::pg_monty_admission::DeliveredPrivateCompletion,
) -> Result<SettledValidatorQ1Verdict, ValidatorQ1EvidenceError> {
    read_delivered_observation(
        tx,
        &original.subject(),
        &original.selection(),
        delivery,
        Some(original),
    )
    .await
}
async fn read_delivered_observation(
    tx: &tokio_postgres::Transaction<'_>,
    subject: &RetainedValidatorSubject,
    selection: &RetainedValidatorSelection,
    delivery: &crate::pg_monty_admission::DeliveredPrivateCompletion,
    phase: Option<&crate::catalogue_review_preparation::QualifiedValidatorPhaseOriginal>,
) -> Result<SettledValidatorQ1Verdict, ValidatorQ1EvidenceError> {
    use brassclaw_turns::private_work::PrivateOriginalRef;
    let request = delivery.original().request();
    if selection.submission_id() != subject.submission_id()
        || selection.subject_checksum() != subject.subject_checksum()
        || match phase {
            Some(original) => {
                request.original() != &original.original_ref()
                    || request.work_id() != original.work_id()
                    || request.run_id().as_uuid() != original.work_id()
            }
            None => {
                !matches!(request.original(),PrivateOriginalRef::ValidatorStructural{submission_id,subject_checksum}
                if *submission_id==subject.submission_id() && hex::encode(subject_checksum)==subject.subject_checksum())
            }
        }
        || delivery.original().definition().workflow_checksum()
            != <[u8; 32]>::from(Sha256::digest(selection.validator_bytes().as_bytes()))
    {
        return Err(invalid("delivered validator subject differs"));
    }
    match phase {
        Some(original) => {
            crate::pg_review_admission_source::ValidatorInputCapture::verify_historical_phase(
                original,
                delivery.original().definition(),
            )
        }
        None => crate::pg_review_admission_source::ValidatorInputCapture::verify_historical(
            subject,
            selection,
            delivery.original().definition(),
        ),
    }
    .map_err(|_| invalid("original validator input capture differs"))?;
    let review_phase = if phase.is_some() { "q1" } else { "original" };
    let task = Uuid::parse_str(&delivery.task().to_string())
        .map_err(|_| invalid("validator task identity invalid"))?;
    let selection_checksum = hex::encode(Sha256::digest(selection.validator_bytes().as_bytes()));
    let class_code = i16::try_from(subject.candidate().class_code)
        .map_err(|_| invalid("validator class invalid"))?;
    let preparation = delivery.original().definition().preparation();
    let carrier = i32::try_from(
        brassclaw_host_api::task_preparation::RetainedPreparation::maximum_canonical_bytes()
            .map_err(invalid)?,
    )
    .map_err(|_| ValidatorQ1EvidenceError::Integrity)?;
    let row = tx.query_opt("SELECT r.evidence_id,r.succeeded,octet_length(e.evidence_bytes),e.checksum,
        CASE WHEN octet_length(e.preparation_bytes)<=$5 THEN e.preparation_bytes END,
        CASE WHEN octet_length(e.preparation_checksum)=64 THEN e.preparation_checksum END,
        e.preparation_bytes IS NULL AND e.preparation_checksum IS NULL
        FROM reborn_validator_q1_runs r JOIN reborn_component_review_evidence e USING(evidence_id)
        WHERE r.submission_id=$1 AND r.validator_selection_checksum=$2 AND r.task_handle=$3 AND r.candidate_class_code=$4 AND r.review_phase=$6",
        &[&subject.submission_id(),&selection_checksum,&task,&class_code,&carrier,&review_phase]).await.map_err(db)?
        .ok_or_else(|| invalid("original delivered validator evidence missing"))?;
    let historical = row.get::<_, bool>(6);
    let length = row.get::<_, i32>(2);
    let size = usize::try_from(length).map_err(|_| ValidatorQ1EvidenceError::Integrity)?;
    let maximum = if historical {
        REVISION_LIMITS.max_bytes
    } else {
        if row.get::<_, Option<&str>>(4) != Some(preparation.bytes())
            || row.get::<_, Option<&str>>(5) != Some(preparation.checksum())
        {
            return Err(invalid(
                "observation carrier differs from delivered original",
            ));
        }
        preparation.limits().bounds.max_value_bytes
    };
    if size == 0 || size > maximum {
        return Err(invalid("observation exceeds its original record capacity"));
    }
    let frame = brassclaw_pg::wire_capacity::binary_data_row_bytes(&[Some(size)])
        .ok_or_else(|| invalid("observation response unrepresentable"))?;
    if !historical
        && u64::try_from(frame).map_err(|_| ValidatorQ1EvidenceError::Integrity)?
            > preparation.policy().max_ipc_frame_bytes
    {
        return Err(invalid("observation response exceeds original frame"));
    }
    let report = delivery.report();
    if report["recipes"].as_array().is_none_or(|recipes| {
        recipes.len() != 1
            || recipes[0]["selection_checksum"] != selection_checksum
            || recipes[0]["complete"] != true
    }) {
        return Err(invalid(
            "delivered validator execution differs from selection",
        ));
    }

    let body=tx.query_opt("SELECT evidence_bytes FROM reborn_component_review_evidence WHERE evidence_id=$1 AND octet_length(evidence_bytes)=$2",&[&row.get::<_,Uuid>(0),&length]).await.map_err(db)?.ok_or(ValidatorQ1EvidenceError::Integrity)?;
    let evidence_bytes: &str = body.get(0);
    if hex::encode(Sha256::digest(evidence_bytes.as_bytes())) != row.get::<_, &str>(3) {
        return Err(ValidatorQ1EvidenceError::Integrity);
    }
    let bounds = delivery
        .original()
        .definition()
        .preparation()
        .limits()
        .bounds;
    let evidence_limits = if !historical || selection.source_qualification().is_some() {
        brassclaw_skills::value_contract::ContractLimits {
            max_depth: bounds.max_value_depth,
            max_nodes: bounds.max_value_nodes,
            max_bytes: bounds.max_value_bytes,
        }
    } else {
        REVISION_LIMITS
    };
    let evidence = strict_json(evidence_bytes, evidence_limits)
        .map_err(|_| invalid("validator evidence violates the strict data contract"))?;
    let fields = [
        "format",
        "evidence_id",
        "kind",
        "validation_mode",
        "submission_id",
        "subject_checksum",
        "validator_selection_checksum",
        "class_code",
        "task_handle",
        "succeeded",
        "reviewed_evidence",
        "report",
    ];
    let succeeded: bool = row.get(1);
    if evidence.as_object().is_none_or(|object| {
        object.len() != fields.len() || fields.iter().any(|field| !object.contains_key(*field))
    }) || evidence["format"] != "component-review-evidence/1"
        || evidence["evidence_id"] != row.get::<_, Uuid>(0).to_string()
        || evidence["kind"] != "q1"
        || evidence["validation_mode"] != "authored"
        || evidence["submission_id"] != subject.submission_id().to_string()
        || evidence["subject_checksum"] != subject.subject_checksum()
        || evidence["validator_selection_checksum"] != selection_checksum
        || evidence["class_code"] != subject.candidate().class_code
        || evidence["task_handle"] != task.to_string()
        || evidence["succeeded"] != succeeded
        || evidence["reviewed_evidence"] != json!([])
    {
        return Err(invalid("validator evidence identity or outcome differs"));
    }
    let observed = &evidence["report"];
    if observed["format"] != "observed-subject-validator-checks/1"
        || observed["scope"] != "subject-bound-validator-execution"
        || observed["submission_id"] != subject.submission_id().to_string()
        || observed["subject_checksum"] != subject.subject_checksum()
        || observed["selection_checksum"] != selection_checksum
        || observed["class_code"] != subject.candidate().class_code
        || observed["task_handle"] != task.to_string()
        || observed["semantic_approval"] != false
        || observed["q1_qualification"] != false
        || observed["aggregation"]["pass"] != succeeded
    {
        return Err(invalid(
            "validator observations differ from the original execution",
        ));
    }
    if let Some(phase) = phase {
        require_native_phase_summary(
            phase,
            selection,
            delivery,
            observed,
            subject,
            task,
            evidence_limits,
        )?;
    }
    Ok(SettledValidatorQ1Verdict {
        succeeded,
        errors: diagnostics(&observed["aggregation"], succeeded)?,
        evidence_id: row.get(0),
        evidence_checksum: row.get(3),
    })
}

/// Reconstruct factual summary from the actual native acknowledged receipt,
/// never by running a check again or trusting an evidence-row pass flag. Only
/// the separately authenticated qualified phase can use this full-verdict path.
fn require_native_phase_summary(
    phase: &crate::catalogue_review_preparation::QualifiedValidatorPhaseOriginal,
    selection: &RetainedValidatorSelection,
    delivery: &crate::pg_monty_admission::DeliveredPrivateCompletion,
    observed: &Value,
    subject: &RetainedValidatorSubject,
    task: Uuid,
    limits: brassclaw_skills::value_contract::ContractLimits,
) -> Result<(), ValidatorQ1EvidenceError> {
    use crate::pg_review_admission_source::{ValidatorReceiptProfile, recorded_receipt_results};
    use brassclaw_engine::memory::retained_validator::RetainedValidatorCoverage;
    let program = RetainedValidatorCoverage::restore_preparation(selection).map_err(invalid)?;
    let coverage = RetainedValidatorCoverage::from_inputs(program.inputs()).map_err(invalid)?;
    coverage.require_subject(subject).map_err(invalid)?;
    let order = program
        .program()
        .steplist
        .iter()
        .map(|step| step.step_id.as_str())
        .collect::<Vec<_>>();
    let expected = order
        .iter()
        .copied()
        .filter(|step| *step != coverage.receipt_step())
        .collect::<Vec<_>>();
    let receipt = delivery.report()["internal_receipt"]
        .as_str()
        .ok_or_else(|| invalid("phase native receipt unavailable"))?;
    let results = recorded_receipt_results(
        if phase.inputs().pure().is_some() {
            ValidatorReceiptProfile::QualifiedPure
        } else {
            ValidatorReceiptProfile::QualifiedCatalogue
        },
        receipt,
        &expected,
        coverage.receipt_step(),
        limits,
    )
    .map_err(invalid)?;
    let native = &delivery.report()["recipes"][0];
    if native["completed_steps"] != json!(order)
        || native["composed"] != true
        || !native["pending_step"].is_null()
        || !native["failed_step"].is_null()
    {
        return Err(invalid("phase native execution is incomplete"));
    }
    let mut report = coverage
        .recorded_result_summary(&program, &results, limits)
        .map_err(invalid)?;
    let fields = report
        .as_object_mut()
        .ok_or_else(|| invalid("phase native summary invalid"))?;
    fields.insert(
        "format".into(),
        json!("observed-subject-validator-checks/1"),
    );
    fields.insert("scope".into(), json!("subject-bound-validator-execution"));
    fields.insert("submission_id".into(), json!(subject.submission_id()));
    fields.insert("subject_checksum".into(), json!(subject.subject_checksum()));
    fields.insert("task_handle".into(), json!(task));
    if &report != observed {
        return Err(invalid(
            "phase observation differs from actual native receipt",
        ));
    }
    Ok(())
}

fn diagnostics(
    aggregation: &Value,
    succeeded: bool,
) -> Result<Vec<String>, ValidatorQ1EvidenceError> {
    if aggregation
        .as_object()
        .is_none_or(|object| object.len() != 2)
        || aggregation["pass"] != succeeded
    {
        return Err(invalid("validator aggregate shape differs"));
    }
    let rows = aggregation["errors"]
        .as_array()
        .ok_or_else(|| invalid("validator diagnostics are missing"))?;
    if rows.is_empty() != succeeded {
        return Err(invalid("validator diagnostics contradict its outcome"));
    }
    let mut seen = BTreeSet::new();
    let mut errors = Vec::new();
    for row in rows {
        let rule = row["rule_id"]
            .as_str()
            .filter(|rule| !rule.is_empty())
            .ok_or_else(|| invalid("validator diagnostic rule is invalid"))?;
        let messages = row["errors"]
            .as_array()
            .filter(|errors| !errors.is_empty())
            .ok_or_else(|| invalid("validator diagnostic messages are missing"))?;
        if row.as_object().is_none_or(|object| object.len() != 2) || !seen.insert(rule) {
            return Err(invalid(
                "validator diagnostic rule is repeated or malformed",
            ));
        }
        for message in messages {
            let message = message
                .as_str()
                .filter(|message| !message.is_empty())
                .ok_or_else(|| invalid("validator diagnostic message is invalid"))?;
            errors.push(format!("{rule}: {message}"));
        }
    }
    Ok(errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostics_preserve_the_observed_rule_and_every_message() {
        let aggregate = json!({"pass":false,"errors":[
            {"rule_id":"class-22-structure","errors":["content is empty","export missing"]}
        ]});
        assert_eq!(
            diagnostics(&aggregate, false).unwrap(),
            [
                "class-22-structure: content is empty",
                "class-22-structure: export missing"
            ]
        );
        assert!(
            diagnostics(&json!({"pass":true,"errors":[]}), true)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn diagnostics_reject_contradiction_duplicate_rules_and_invalid_messages() {
        for aggregate in [
            json!({"pass":false,"errors":[]}),
            json!({"pass":false,"errors":[{"rule_id":"r","errors":[null]}]}),
            json!({"pass":false,"errors":[{"rule_id":"r","errors":[]}]}),
            json!({"pass":false,"errors":[{"rule_id":"r","errors":[""]}]}),
            json!({"pass":false,"errors":[
                {"rule_id":"r","errors":["first"]},{"rule_id":"r","errors":["second"]}]}),
        ] {
            assert!(diagnostics(&aggregate, false).is_err(), "{aggregate}");
        }
        assert!(
            diagnostics(
                &json!({"pass":true,"errors":[
                    {"rule_id":"r","errors":["failed"]}
                ]}),
                true
            )
            .is_err()
        );
    }
}
