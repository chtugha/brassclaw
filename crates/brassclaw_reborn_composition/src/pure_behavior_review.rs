//! Operator management of declared original cases. This owner materializes
//! explicit Work requests; the existing Case Recipe/global VM executes them.
use brassclaw_product_workflow::{
    PureBehaviorPlanView, PureBehaviorPlannedCaseView, PureBehaviorSourceView, RecipeStoreError,
    SubmitPureBehaviorPlanRequest,
};
use brassclaw_skills::value_contract::strict_json;
#[path = "pure_behavior_observations.rs"]
mod observations;
use tokio_postgres::IsolationLevel;
use uuid::Uuid;

use crate::{
    installed_monty_catalogue::{InstalledMontyCatalogue, PreparationCapture},
    pg_transaction_client::TransactionClient,
    pure_behavior_plan::{CheckedPureBehaviorPlan, source_view},
};

fn unavailable(_: impl std::fmt::Display) -> RecipeStoreError {
    RecipeStoreError::Unavailable(
        "original Pure behavior metadata unavailable; retry the original request".into(),
    )
}
fn identifier(value: &str) -> Result<Uuid, RecipeStoreError> {
    let id = Uuid::parse_str(value).map_err(|_| {
        RecipeStoreError::Invalid("canonical original Pure identifier required".into())
    })?;
    if id.is_nil() || id.to_string() != value {
        return Err(RecipeStoreError::Invalid(
            "canonical original Pure identifier required".into(),
        ));
    }
    Ok(id)
}
impl InstalledMontyCatalogue {
    pub(crate) async fn prepare_pure_behavior_plan(
        &self,
        submission: &str,
    ) -> Result<PureBehaviorSourceView, RecipeStoreError> {
        let submission = identifier(submission)?;
        let timeout = self
            .resource_store_settings
            .snapshot()
            .map_err(unavailable)?
            .validate()
            .map_err(unavailable)?
            .timeout;
        tokio::time::timeout(timeout, async {
            let mut client =
                TransactionClient::from_client(self.pool.get().await.map_err(unavailable)?);
            let tx = client
                .build_transaction()
                .isolation_level(IsolationLevel::RepeatableRead)
                .read_only(true)
                .start()
                .await
                .map_err(unavailable)?;
            let context = self
                .pure_case_context(&tx, submission)
                .await
                .map_err(unavailable)?;
            let source = self
                .source_review
                .read_positive_original(&tx, submission, &context)
                .await
                .map_err(unavailable)?
                .ok_or_else(|| {
                    RecipeStoreError::Conflict(
                        "positive original Pure Source is not settled".into(),
                    )
                })?;
            let view = source_view(&source).map_err(unavailable)?;
            tx.commit().await.map_err(unavailable)?;
            client.recycle_after_commit();
            Ok(view)
        })
        .await
        .map_err(unavailable)?
    }
    pub(crate) async fn submit_pure_behavior_plan(
        &self,
        reviewer: &str,
        request: SubmitPureBehaviorPlanRequest,
        preparation: Option<brassclaw_host_api::task_preparation::RetainedPreparation>,
    ) -> Result<PureBehaviorPlanView, RecipeStoreError> {
        let id = identifier(&request.plan_id)?;
        let submission = identifier(&request.submission_id)?;
        // Historical retry before current task settings, admission or inspection.
        if let Some(plan) = self
            .read_pure_behavior_plan(id, Some((reviewer, &request)))
            .await?
        {
            return Ok(plan);
        }
        let preparation = match preparation {
            Some(p) => PreparationCapture::from_original(p).map_err(unavailable)?,
            None => self.capture_task_preparation().await.map_err(unavailable)?,
        };
        let timeout = self
            .resource_store_settings
            .snapshot()
            .map_err(unavailable)?
            .validate()
            .map_err(unavailable)?
            .timeout;
        let write = tokio::time::timeout(timeout, async {
            let mut client =
                TransactionClient::from_client(self.pool.get().await.map_err(unavailable)?);
            let tx = client
                .build_transaction()
                .isolation_level(IsolationLevel::RepeatableRead)
                .start()
                .await
                .map_err(unavailable)?;
            let context = self
                .pure_case_context(&tx, submission)
                .await
                .map_err(unavailable)?;
            let source = self
                .source_review
                .read_positive_original(&tx, submission, &context)
                .await
                .map_err(unavailable)?
                .ok_or_else(|| {
                    RecipeStoreError::Conflict(
                        "positive original Pure Source is not settled".into(),
                    )
                })?;
            if source_view(&source)
                .map_err(unavailable)?
                .source_view_checksum
                != request.source_view_checksum
            {
                return Err(RecipeStoreError::Conflict(
                    "displayed original Pure Source changed".into(),
                ));
            }
            let plan =
                CheckedPureBehaviorPlan::capture(&tx, &source, reviewer, &request, preparation)
                    .await
                    .map_err(|_| {
                        RecipeStoreError::Invalid(
                            "invalid original Pure behavior plan or captured bounds".into(),
                        )
                    })?;
            plan.retain(&tx, &source).await.map_err(unavailable)?;
            tx.commit().await.map_err(unavailable)?;
            client.recycle_after_commit();
            Ok(())
        })
        .await
        .map_err(unavailable)
        .and_then(|r| r);
        // The write connection is gone before readback, including unknown commit.
        // Never repeat a write/execute because its acknowledgement was lost.
        match self
            .read_pure_behavior_plan(id, Some((reviewer, &request)))
            .await?
        {
            Some(view) => Ok(view),
            None => {
                write?;
                Err(unavailable("plan absent after acknowledged write"))
            }
        }
    }
    pub(crate) async fn get_pure_behavior_plan(
        &self,
        id: &str,
    ) -> Result<PureBehaviorPlanView, RecipeStoreError> {
        self.read_pure_behavior_plan(identifier(id)?, None)
            .await?
            .ok_or_else(|| RecipeStoreError::NotFound("original Pure behavior plan missing".into()))
    }
    async fn read_pure_behavior_plan(
        &self,
        id: Uuid,
        retry: Option<(&str, &SubmitPureBehaviorPlanRequest)>,
    ) -> Result<Option<PureBehaviorPlanView>, RecipeStoreError> {
        let timeout = self
            .resource_store_settings
            .snapshot()
            .map_err(unavailable)?
            .validate()
            .map_err(unavailable)?
            .timeout;
        tokio::time::timeout(timeout, async {
            let mut client =
                TransactionClient::from_client(self.pool.get().await.map_err(unavailable)?);
            let tx = client
                .build_transaction()
                .isolation_level(IsolationLevel::RepeatableRead)
                .read_only(true)
                .start()
                .await
                .map_err(unavailable)?;
            let Some(row) = tx
                .query_opt(
                    "SELECT submission_id FROM reborn_pure_behavior_plans WHERE plan_id=$1",
                    &[&id],
                )
                .await
                .map_err(unavailable)?
            else {
                tx.commit().await.map_err(unavailable)?;
                client.recycle_after_commit();
                return Ok(None);
            };
            let submission: Uuid = row.get(0);
            let context = self
                .pure_case_context(&tx, submission)
                .await
                .map_err(unavailable)?;
            let source = self
                .source_review
                .read_positive_original(&tx, submission, &context)
                .await
                .map_err(unavailable)?
                .ok_or_else(|| unavailable("original Pure Source not acknowledged"))?;
            let plan = CheckedPureBehaviorPlan::read(&tx, &source, id)
                .await
                .map_err(unavailable)?
                .ok_or_else(|| unavailable("original Pure plan missing"))?;
            if let Some((reviewer, request)) = retry {
                plan.require_request(reviewer, request).map_err(|_| {
                    RecipeStoreError::Conflict("original Pure plan retry differs".into())
                })?;
            }
            let mut cases = Vec::new();
            let limits =
                crate::pg_review_admission_source::validator_input_limits(&plan.preparation());
            let mut observations = observations::Observations::new(limits).map_err(unavailable)?;
            let mut complete = true;
            for case in plan.cases() {
                let state = tx
                    .query_one(
                        "SELECT EXISTS(SELECT 1 FROM reborn_original_pure_cases WHERE case_id=$1), EXISTS(SELECT 1 FROM reborn_original_pure_case_settlements WHERE case_id=$1)",
                        &[&case.id],
                    )
                    .await
                    .map_err(unavailable)?;
                let admitted: bool = state.get(0);
                let settled = if state.get::<_, bool>(1) {
                    observations::require_record_capacity(&tx, case.id, limits)
                        .await
                        .map_err(unavailable)?;
                    crate::pure_case_settlement::read(&tx, case.id, &context, &self.source_review)
                        .await
                        .map_err(unavailable)?
                } else {
                    None
                };
                if let Some(settled) = &settled {
                    let original = settled.original();
                    if case.bound_inputs.is_none()
                        || original.submission_id() != submission
                        || original.export() != case.export
                        || serde_json::to_string(original.inputs()).map_err(unavailable)?
                            != serde_json::to_string(&case.inputs).map_err(unavailable)?
                    {
                        return Err(unavailable("settled Pure case differs from original plan"));
                    }
                    let observation = strict_json(settled.observation_bytes(), limits)
                    .map_err(unavailable)?;
                    let outcome = observation
                        .get("outcome")
                        .ok_or_else(|| unavailable("original Pure outcome missing"))?;
                    observations.push(case, outcome).map_err(unavailable)?;
                } else if case.bound_inputs.is_some() {
                    complete = false;
                }
                if case.bound_inputs.is_none() && admitted {
                    return Err(unavailable("rejected binding has a candidate invocation"));
                }
                cases.push(PureBehaviorPlannedCaseView {
                    case_id: case.id.to_string(),
                    export: case.export.clone(),
                    binding_rejected: case.bound_inputs.is_none(),
                    admitted,
                    settled: settled.is_some(),
                });
            }
            let comparison_inputs = if complete {
                Some(
                    plan.comparison_inputs(&source, observations.finish().map_err(unavailable)?)
                        .map_err(unavailable)?,
                )
            } else {
                None
            };
            let view = PureBehaviorPlanView {
                plan_id: plan.id().to_string(),
                submission_id: submission.to_string(),
                plan_bytes: plan.bytes().into(),
                plan_checksum: hex::encode(plan.checksum()),
                cases,
                comparison_inputs,
            };
            tx.commit().await.map_err(unavailable)?;
            client.recycle_after_commit();
            Ok(Some(view))
        })
        .await
        .map_err(unavailable)?
    }
    /// Materialize only explicit original single-case requests. No parent task,
    /// child wait, workflow loop or candidate invocation is introduced here.
    pub(crate) async fn admit_pure_behavior_plan_cases(
        &self,
        id: &str,
    ) -> Result<PureBehaviorPlanView, RecipeStoreError> {
        let id = identifier(id)?;
        let timeout = self
            .resource_store_settings
            .snapshot()
            .map_err(unavailable)?
            .validate()
            .map_err(unavailable)?
            .timeout;
        let (submission, entries, preparation) = tokio::time::timeout(timeout, async {
            let mut client =
                TransactionClient::from_client(self.pool.get().await.map_err(unavailable)?);
            let tx = client
                .build_transaction()
                .isolation_level(IsolationLevel::RepeatableRead)
                .read_only(true)
                .start()
                .await
                .map_err(unavailable)?;
            let row = tx
                .query_opt(
                    "SELECT submission_id FROM reborn_pure_behavior_plans WHERE plan_id=$1",
                    &[&id],
                )
                .await
                .map_err(unavailable)?
                .ok_or_else(|| RecipeStoreError::NotFound("original Pure plan missing".into()))?;
            let submission: Uuid = row.get(0);
            let context = self
                .pure_case_context(&tx, submission)
                .await
                .map_err(unavailable)?;
            let source = self
                .source_review
                .read_positive_original(&tx, submission, &context)
                .await
                .map_err(unavailable)?
                .ok_or_else(|| unavailable("original Pure Source not acknowledged"))?;
            let plan = CheckedPureBehaviorPlan::read(&tx, &source, id)
                .await
                .map_err(unavailable)?
                .ok_or_else(|| unavailable("original Pure plan missing"))?;
            let entries = plan
                .cases()
                .iter()
                .filter(|c| c.bound_inputs.is_some())
                .map(|c| (c.id, c.export.clone(), c.inputs.clone()))
                .collect::<Vec<_>>();
            let preparation = plan.preparation();
            tx.commit().await.map_err(unavailable)?;
            client.recycle_after_commit();
            Ok::<_, RecipeStoreError>((submission, entries, preparation))
        })
        .await
        .map_err(unavailable)??;
        for (case, export, inputs) in entries {
            self.prepare_private_pure_case(
                case,
                submission,
                &export,
                &inputs,
                Some(preparation.clone()),
            )
            .await
            .map_err(|error| error.into_store_error())?;
        }
        self.get_pure_behavior_plan(&id.to_string()).await
    }
}
