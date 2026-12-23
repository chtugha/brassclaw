//! Actual received native answers and their original immutable journal handles.
//! Reconciliation acknowledges evidence only; it cannot dispatch or resume code.
use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

use brassclaw_engine::executor::retained_recipe::NativeResultReconciliationError as Error;
use brassclaw_host_runtime::RuntimeCapabilityOutcome;
use brassclaw_monty_host::process::PortAnswer;
use brassclaw_reborn::monty_model_capability::{
    KOHAI_COMPLETE_CAPABILITY_ID, RecipeModelResponseStore,
};

use crate::pg_monty_admission::PgMontyInvocation;

/// Same classified answer for ordinary delivery and late original retention.
pub(super) fn answer(outcome: RuntimeCapabilityOutcome) -> PortAnswer {
    match outcome {
        RuntimeCapabilityOutcome::Completed(completed) => PortAnswer::Return {
            value: completed.output.into(),
        },
        other => failure_answer(&other),
    }
}
fn failure_answer(outcome: &RuntimeCapabilityOutcome) -> PortAnswer {
    let reason = match outcome {
        RuntimeCapabilityOutcome::AuthRequired(gate) => match gate.boundary {
            brassclaw_host_api::AuthDispatchBoundary::BeforeDispatch => {
                "retained_tool_auth_required".into()
            }
            _ => "retained_tool_auth_outcome_unresolved".into(),
        },
        RuntimeCapabilityOutcome::Failed(failure) => {
            format!("retained_tool_{}", failure.kind.as_str())
        }
        RuntimeCapabilityOutcome::Completed(_)
        | RuntimeCapabilityOutcome::ApprovalRequired(_)
        | RuntimeCapabilityOutcome::ResourceBlocked(_)
        | RuntimeCapabilityOutcome::SpawnedProcess(_)
        | RuntimeCapabilityOutcome::Unknown(_) => "retained_tool_failed".into(),
    };
    PortAnswer::TerminalError {
        reason_kind: reason,
    }
}

fn borrowed_answer(
    outcome: &RuntimeCapabilityOutcome,
    limits: brassclaw_skills::value_contract::ContractLimits,
) -> Result<PortAnswer, Error> {
    match outcome {
        RuntimeCapabilityOutcome::Completed(completed) => {
            let bounds = brassclaw_common::json::JsonReadLimits {
                max_depth: limits.max_depth,
                max_nodes: limits.max_nodes,
                max_bytes: limits.max_bytes,
            };
            // Clone's resource budget counts decoded string storage. Check
            // depth/nodes first, then all encoded JSON bytes before copying;
            // arrays, numbers and escaping also consume the original byte cap.
            brassclaw_common::json::check_json_value(&completed.output, bounds)
                .map_err(|_| Error)?;
            brassclaw_common::json::count_json_bytes(
                &completed.output,
                Some(u64::try_from(limits.max_bytes).map_err(|_| Error)?),
            )
            .map_err(|_| Error)?;
            let value =
                brassclaw_common::json::clone_json(&completed.output, bounds).map_err(|_| Error)?;
            Ok(PortAnswer::Return {
                value: value.into_value().into(),
            })
        }
        RuntimeCapabilityOutcome::Failed(failure)
            if failure.kind != brassclaw_host_runtime::RuntimeFailureKind::Unknown =>
        {
            Ok(failure_answer(outcome))
        }
        // A suspension/process/unknown outcome needs its own complete original
        // handoff. The ordinary generic error projection cannot acknowledge its
        // late gate/handle or unknown-effect custody. Preserve the host receipt.
        RuntimeCapabilityOutcome::Failed(_)
        | RuntimeCapabilityOutcome::AuthRequired(_)
        | RuntimeCapabilityOutcome::ApprovalRequired(_)
        | RuntimeCapabilityOutcome::ResourceBlocked(_)
        | RuntimeCapabilityOutcome::SpawnedProcess(_)
        | RuntimeCapabilityOutcome::Unknown(_) => Err(Error),
    }
}

fn same_answer(left: &PortAnswer, right: &PortAnswer) -> bool {
    match (left, right) {
        (PortAnswer::Return { value: a }, PortAnswer::Return { value: b }) => a == b,
        (
            PortAnswer::DomainError { reason_kind: a },
            PortAnswer::DomainError { reason_kind: b },
        )
        | (
            PortAnswer::TerminalError { reason_kind: a },
            PortAnswer::TerminalError { reason_kind: b },
        ) => a == b,
        _ => false,
    }
}

#[derive(Default)]
pub(super) struct NativeToolAnswers {
    entries: Mutex<BTreeMap<String, Arc<NativeToolAnswer>>>,
}

pub(super) struct NativeToolAnswer {
    record: PgMontyInvocation,
    capability: String,
    answer: Mutex<Option<PortAnswer>>,
    acknowledged: AtomicBool,
}
impl NativeToolAnswer {
    pub(super) fn receive(&self, answer: PortAnswer) -> Result<PortAnswer, Error> {
        let mut retained = self.answer.lock().map_err(|_| Error)?;
        if retained.is_some() || self.acknowledged.load(Ordering::Acquire) {
            return Err(Error);
        }
        *retained = Some(answer.clone());
        Ok(answer)
    }

    pub(super) async fn acknowledge(&self) -> Result<(), Error> {
        // JsonValue clones share immutable payload custody; no recursive Value
        // copy/serialization or lock is held across database I/O.
        let answer = {
            let retained = self.answer.lock().map_err(|_| Error)?;
            if self.acknowledged.load(Ordering::Acquire) {
                return Ok(());
            }
            retained.as_ref().cloned().ok_or(Error)?
        };
        self.record
            .record_answer(&answer)
            .await
            .map_err(|_| Error)?;
        let mut retained = self.answer.lock().map_err(|_| Error)?;
        // Keep identity and acknowledgement, but release redundant host payload
        // only after the original exact journal write has been confirmed. The
        // dispatcher still owns the answer it will deliver to Monty. Concurrent
        // acknowledgements of this same immutable record remain idempotent.
        retained.take();
        self.acknowledged.store(true, Ordering::Release);
        Ok(())
    }

    pub(super) async fn acknowledge_withheld(
        &self,
        host: &brassclaw_reborn::monty_task_host::MontyTaskHost,
    ) -> Result<bool, Error> {
        host.reconcile_retained_tool_outcome(
            self.record.invocation_id(),
            &self.capability,
            |original| async move {
                self.acknowledge_original(original.outcome())
                    .await
                    .map_err(|_| {
                        brassclaw_turns::run_profile::AgentLoopHostError::new(
                            brassclaw_turns::run_profile::AgentLoopHostErrorKind::Unavailable,
                            "original native Tool answer acknowledgement unavailable",
                        )
                    })
            },
        )
        .await
        .map_err(|_| Error)
    }

    async fn acknowledge_original(&self, outcome: &RuntimeCapabilityOutcome) -> Result<(), Error> {
        let answer = borrowed_answer(outcome, self.record.data_limits())?;
        let acknowledged = {
            let mut retained = self.answer.lock().map_err(|_| Error)?;
            let acknowledged = self.acknowledged.load(Ordering::Acquire);
            if !acknowledged {
                match retained.as_ref() {
                    Some(previous) if !same_answer(previous, &answer) => return Err(Error),
                    Some(_) => {}
                    None => *retained = Some(answer.clone()),
                }
            }
            acknowledged
        };
        if acknowledged {
            // A concurrent/previous ACK released the duplicate in-memory payload.
            // Verify this exact actual answer against the immutable journal again.
            self.record.record_answer(&answer).await.map_err(|_| Error)
        } else {
            self.acknowledge().await
        }
    }
}
impl NativeToolAnswers {
    pub(super) fn retain(
        &self,
        step: &str,
        capability: &str,
        record: PgMontyInvocation,
    ) -> Result<Arc<NativeToolAnswer>, Error> {
        let mut entries = self.entries.lock().map_err(|_| Error)?;
        if entries.contains_key(step) {
            return Err(Error);
        }
        let received = Arc::new(NativeToolAnswer {
            record,
            capability: capability.to_owned(),
            answer: Mutex::new(None),
            acknowledged: AtomicBool::new(false),
        });
        #[cfg(test)]
        observations::retain(&received);
        entries.insert(step.to_owned(), received.clone());
        Ok(received)
    }

    pub(super) fn has_pending(&self) -> bool {
        self.entries
            .lock()
            .map(|entries| {
                entries
                    .values()
                    .any(|answer| !answer.acknowledged.load(Ordering::Acquire))
            })
            .unwrap_or(true)
    }

    pub(super) async fn reconcile(
        &self,
        model: Option<&dyn RecipeModelResponseStore>,
        host: &brassclaw_reborn::monty_task_host::MontyTaskHost,
    ) -> Result<(), Error> {
        let entries = self
            .entries
            .lock()
            .map_err(|_| Error)?
            .values()
            .cloned()
            .collect::<Vec<_>>();
        if let Some(model) = model {
            for entry in &entries {
                if entry.capability == KOHAI_COMPLETE_CAPABILITY_ID
                    && model.has_uncommitted_results()
                {
                    // This existing model-owner API also only acknowledges
                    // actual wire/provider/response bytes. Never call a model.
                    model
                        .reconcile_received_response(entry.record.invocation_id())
                        .await
                        .map_err(|_| Error)?;
                }
            }
            if model.has_uncommitted_results() {
                return Err(Error);
            }
        }
        for entry in entries {
            entry.acknowledge_withheld(host).await?;
            if !entry.acknowledged.load(Ordering::Acquire) {
                entry.acknowledge().await?;
            }
        }
        Ok(())
    }
}

// Read-only weak witnesses for the real native COMMIT regression. They do not
// retain payloads, supply results or change the production acknowledgement path.
#[cfg(test)]
pub(super) fn retains_payload_for_test(invocation: uuid::Uuid) -> Result<bool, Error> {
    observations::retains_payload(invocation)
}

#[cfg(test)]
mod observations {
    use super::*;
    use std::sync::{OnceLock, Weak};

    type Witnesses = BTreeMap<uuid::Uuid, Vec<Weak<NativeToolAnswer>>>;
    static ANSWERS: OnceLock<Mutex<Witnesses>> = OnceLock::new();

    pub(super) fn retain(answer: &Arc<NativeToolAnswer>) {
        let mut answers = ANSWERS
            .get_or_init(Mutex::default)
            .lock()
            .expect("native answer witnesses available");
        answers.retain(|_, entries| {
            entries.retain(|answer| answer.strong_count() > 0);
            !entries.is_empty()
        });
        let invocation = answer.record.invocation_id().as_uuid();
        answers
            .entry(invocation)
            .or_default()
            .push(Arc::downgrade(answer));
    }

    pub(super) fn retains_payload(invocation: uuid::Uuid) -> Result<bool, Error> {
        let answers = ANSWERS
            .get_or_init(Mutex::default)
            .lock()
            .map_err(|_| Error)?
            .get(&invocation)
            .into_iter()
            .flatten()
            .filter_map(Weak::upgrade)
            .collect::<Vec<_>>();
        for answer in answers {
            if answer.answer.lock().map_err(|_| Error)?.is_some() {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_unknown_outcome_cannot_be_acknowledged_as_a_generic_error() {
        let capability_id = brassclaw_host_api::CapabilityId::new("fixture.native.answer").unwrap();
        let outcomes = [
            RuntimeCapabilityOutcome::Unknown(brassclaw_host_runtime::RuntimeCapabilityUnknown {
                capability_id: capability_id.clone(),
                kind: "unclassified_effect".into(),
                message: None,
            }),
            RuntimeCapabilityOutcome::Failed(brassclaw_host_runtime::RuntimeCapabilityFailure {
                capability_id,
                kind: brassclaw_host_runtime::RuntimeFailureKind::Unknown,
                message: None,
            }),
        ];
        for outcome in outcomes {
            assert!(
                borrowed_answer(
                    &outcome,
                    brassclaw_skills::component_revision::REVISION_LIMITS
                )
                .is_err()
            );
        }
    }

    #[test]
    fn late_completed_answer_preserves_deep_original_and_captured_limits() {
        std::thread::Builder::new()
            .stack_size(64 * 1024)
            .spawn(|| {
                let depth = 12_000;
                let mut value = serde_json::Value::Bool(true);
                for _ in 0..depth {
                    value = serde_json::Value::Array(vec![value]);
                }
                let mut outcome = RuntimeCapabilityOutcome::Completed(Box::new(
                    brassclaw_host_runtime::RuntimeCapabilityCompleted {
                        capability_id: brassclaw_host_api::CapabilityId::new(
                            "fixture.native.answer",
                        )
                        .unwrap(),
                        output: value,
                        display_preview: None,
                        usage: brassclaw_host_api::ResourceUsage::default(),
                    },
                ));
                let limits = brassclaw_skills::value_contract::ContractLimits {
                    max_depth: depth + 1,
                    max_nodes: depth + 1,
                    max_bytes: 64 * 1024,
                };
                // Preserve iterative fixture cleanup even when an assertion
                // fails. Re-throw that failure after cleanup; never turn it
                // into a successful test or hide it behind recursive Drop.
                let checks = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let answer = borrowed_answer(&outcome, limits).unwrap();
                    let PortAnswer::Return { value } = &answer else {
                        panic!("completed original remains data");
                    };
                    let mut cursor = value.as_value();
                    for _ in 0..depth {
                        cursor = &cursor.as_array().unwrap()[0];
                    }
                    assert_eq!(cursor, &serde_json::Value::Bool(true));
                    assert!(same_answer(&answer, &answer.clone()));
                    assert!(
                        borrowed_answer(
                            &outcome,
                            brassclaw_skills::value_contract::ContractLimits {
                                max_depth: 64,
                                ..limits
                            }
                        )
                        .is_err()
                    );
                    assert!(
                        borrowed_answer(
                            &outcome,
                            brassclaw_skills::value_contract::ContractLimits {
                                max_bytes: 2 * depth + 3,
                                ..limits
                            }
                        )
                        .is_err()
                    );
                    assert!(
                        borrowed_answer(
                            &outcome,
                            brassclaw_skills::value_contract::ContractLimits {
                                max_bytes: 2 * depth + 4,
                                ..limits
                            }
                        )
                        .is_ok()
                    );
                }));
                // Fixture data owns no task/claim or execution receipt. Its raw Value
                // must also use the existing iterative final-cleanup owner.
                if let RuntimeCapabilityOutcome::Completed(completed) = &mut outcome {
                    drop(brassclaw_host_api::JsonValue::from(std::mem::take(
                        &mut completed.output,
                    )));
                }
                if let Err(failure) = checks {
                    std::panic::resume_unwind(failure);
                }
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
