//! Operator management of declared original cases. This owner materializes
//! explicit Work requests; the existing Case Recipe/global VM executes them.
use brassclaw_product_workflow::{
    PureBehaviorPlanView, PureBehaviorSourceView, RecipeStoreError, SubmitPureBehaviorPlanRequest,
};
#[path = "pure_behavior_observations.rs"]
mod observations;
#[path = "pure_behavior_case_set.rs"]
mod originals;
pub(crate) use originals::OriginalInputs;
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
    /// The unique immutable V228 plan and all its actual Case/Factory originals
    /// are read in this caller's coherent metadata snapshot. Missing Source,
    /// plan or settlements defer Q1; none can be supplied as caller data.
    pub(crate) async fn complete_pure_inputs_in_transaction(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        submission: Uuid,
    ) -> Result<Option<std::sync::Arc<OriginalInputs>>, crate::RebornBuildError> {
        use crate::bootstrap_reply_validation::invalid;
        crate::bootstrap_evidence::require_coherent(tx).await?;
        let Some(row) = tx
            .query_opt(
                "SELECT plan_id FROM reborn_pure_behavior_plans WHERE submission_id=$1",
                &[&submission],
            )
            .await
            .map_err(invalid)?
        else {
            return Ok(None);
        };
        let context = self.pure_case_context(tx, submission).await?;
        let Some(source) = self
            .source_review
            .read_positive_original(tx, submission, &context)
            .await?
        else {
            return Ok(None);
        };
        let plan = CheckedPureBehaviorPlan::read(tx, &source, row.get(0))
            .await?
            .ok_or_else(|| invalid("unique original Pure plan disappeared"))?;
        Ok(
            originals::read(tx, source, plan, self.source_review.clone())
                .await?
                .complete_inputs()?
                .map(std::sync::Arc::new),
        )
    }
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
        self.read_original_pure_behavior_plan(id, retry)
            .await?
            .map(originals::OriginalPlanRead::into_view)
            .transpose()
            .map_err(unavailable)
    }
    /// Native acceptance seam mirroring the same production original read.
    /// The future qualified phase input producer consumes these facts; this
    /// seam grants no positive phase qualification or Work admission.
    #[cfg(test)]
    pub(crate) async fn original_pure_behavior_inputs(
        &self,
        id: Uuid,
    ) -> Result<Option<OriginalInputs>, RecipeStoreError> {
        let Some(original) = self.read_original_pure_behavior_plan(id, None).await? else {
            return Ok(None);
        };
        original.complete_inputs().map_err(unavailable)
    }
    async fn read_original_pure_behavior_plan(
        &self,
        id: Uuid,
        retry: Option<(&str, &SubmitPureBehaviorPlanRequest)>,
    ) -> Result<Option<originals::OriginalPlanRead>, RecipeStoreError> {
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
            let original = originals::read(&tx, source, plan, self.source_review.clone())
                .await
                .map_err(unavailable)?;
            tx.commit().await.map_err(unavailable)?;
            client.recycle_after_commit();
            Ok(Some(original))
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
