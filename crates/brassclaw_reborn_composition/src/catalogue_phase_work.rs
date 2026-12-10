//! Later metadata Q1 uses the existing private Work/claim/native delivery owner.
//! An immutable positive preparation is a prerequisite; it never completes Q1.
use super::*;
use crate::bootstrap_reply_validation::invalid;
use crate::{
    catalogue_review_preparation::{QualifiedValidatorPhaseOriginal, read_phase_original},
    pg_review_admission_source::{PreparedValidatorReview, ValidatorInputCapture},
    private_work_definition::{
        DefinitionCapture, DomainCapture, PrivateWorkDefinition, checksum, decode_checksum,
    },
};
use brassclaw_turns::{
    PgTurnStateStore, TurnRunId,
    private_work::{
        PrivatePreparationReason, PrivateWorkRequest, PrivateWorkState, PrivateWorkStatus,
    },
};

#[path = "catalogue_phase_io.rs"]
mod phase_io;
use phase_io::MetadataExchange;

impl InstalledMontyCatalogue {
    /// Direct metadata Q1 preparation, without a fabricated Source Work or chat.
    /// All original/profile/queue reads precede native inspection and release
    /// their connection. The real worker alone later claims and executes Work.
    pub(crate) async fn prepare_catalogue_phase_work(
        &self,
        id: Uuid,
    ) -> Result<Option<PrivateWorkState>, RebornBuildError> {
        self.prepare_catalogue_phase_work_on(id, &self.pool).await
    }
    #[cfg(test)]
    pub(crate) async fn prepare_catalogue_phase_work_using_write_pool(
        &self,
        id: Uuid,
        pool: &PgPool,
    ) -> Result<Option<PrivateWorkState>, RebornBuildError> {
        self.prepare_catalogue_phase_work_on(id, pool).await
    }
    async fn prepare_catalogue_phase_work_on(
        &self,
        id: Uuid,
        write_pool: &PgPool,
    ) -> Result<Option<PrivateWorkState>, RebornBuildError> {
        let exchange =
            MetadataExchange::new(self, &self.pool, "catalogue_phase_work_original", id)?;
        let captured=tokio::time::timeout(exchange.timeout(),async {
            let mut client=exchange.acquire().await?;
            let tx=client.build_transaction().isolation_level(IsolationLevel::RepeatableRead)
                .read_only(true).start().await.map_err(invalid)?;
            let result=match read_phase_original(&tx,id,self).await? {
                Some(original) if original.execution_context(self)?.is_some() => {
                    let root=brassclaw_skills::revision_store::PgComponentRevisionStore::read_revision_in_transaction(
                        &tx,self.root_reference).await.map_err(invalid)?;
                    Some((original,root))
                }
                _=>None,
            };
            tx.commit().await.map_err(invalid)?;client.recycle_after_commit();Ok(result)
        }).await;
        let captured = exchange.finish(captured).await??;
        let Some((original, root)) = captured else {
            return Ok(None);
        };
        if let Some(state) = self.read_catalogue_phase_work(&original).await?
            && state.status != PrivateWorkStatus::AwaitingPreparation
        {
            return Ok(Some(state));
        }
        // Technical native inspection reconstructs this exact immutable graph;
        // no checking function, candidate code or Tool effect runs here.
        let prepared = PreparedValidatorReview::prepare_qualified_phase(
            original.clone(),
            self.worker_image.clone(),
        )
        .await?;
        let capture = prepared.input_capture();
        let request = PrivateWorkRequest::V1 {
            work_id: original.work_id(),
            run_id: TurnRunId::from_uuid(original.work_id()),
            original: original.original_ref(),
            context: original
                .execution_context(self)?
                .ok_or_else(|| invalid("Catalogue phase worker scope changed"))?,
            original_preparation_checksum: Some(decode_checksum(capture.preparation().checksum())?),
            original_workflow_checksum: Some(decode_checksum(capture.validator_checksum())?),
        };
        let store = PgTurnStateStore::new(self.pool.clone(), request.context().tenant_id.as_str());
        let exchange = MetadataExchange::new(self, write_pool, "catalogue_phase_work_bind", id)?;
        let write = tokio::time::timeout(exchange.timeout(), async {
            let mut client = exchange.acquire().await?;
            let tx = client
                .build_transaction()
                .isolation_level(IsolationLevel::RepeatableRead)
                .start()
                .await
                .map_err(invalid)?;
            tx.query_one(
                "SELECT pg_advisory_xact_lock(hashtextextended($1,0))",
                &[&format!("brassclaw-validator-phase-work:{id}:q1")],
            )
            .await
            .map_err(invalid)?;
            original.require_current_queue(&tx).await?;
            // Repeat authentication in the actual mutation snapshot. A previously
            // read graph or caller-selected checksum cannot grant admission.
            let current = read_phase_original(&tx, id, self)
                .await?
                .ok_or_else(|| invalid("Catalogue phase qualification unavailable"))?;
            if current.binding_bytes() != original.binding_bytes() {
                return Err(invalid("Catalogue phase original conflicts"));
            }
            let request_checksum = store
                .submit_private_work_in_transaction(
                    &tx,
                    &request,
                    PrivatePreparationReason::PreparationPending,
                    self,
                )
                .await
                .map_err(invalid)?;
            let state = store
                .get_private_work_state_in_transaction(&tx, request.work_id())
                .await
                .map_err(invalid)?
                .ok_or_else(|| invalid("Catalogue phase Work original missing"))?;
            original.require_request(self, &state.request)?;
            if state.status == PrivateWorkStatus::AwaitingPreparation {
                let definition = PrivateWorkDefinition::capture(DefinitionCapture {
                    request: &request,
                    request_checksum,
                    preparation: capture.preparation().clone(),
                    worker_checksum: self.worker_image.checksum(),
                    root: &root,
                    workflow_checksum: decode_checksum(capture.validator_checksum())?,
                    input_checksum: decode_checksum(capture.input_checksum())?,
                    domain: DomainCapture::ValidatorPhaseV1 {
                        capture_bytes: capture.bytes().to_owned(),
                        capture_checksum: decode_checksum(capture.checksum())?,
                    },
                })?;
                self.retain_private_definition(&tx, &definition, &store, &state)
                    .await?;
            }
            tx.commit().await.map_err(invalid)?;
            client.recycle_after_commit();
            Ok(())
        })
        .await;
        let write = exchange.finish(write).await?;
        // Retire uncertain transport ownership before an independently bounded
        // original read. This never repeats native execution or resets attempts.
        match self.read_catalogue_phase_work(&original).await {
            Ok(Some(state)) if state.status != PrivateWorkStatus::AwaitingPreparation => {
                if let Err(error) = write {
                    tracing::debug!(%id,%error,"Catalogue phase Work recovered through exact original");
                }
                if state.status == PrivateWorkStatus::Ready
                    && let Some(wake) = self.private_work_wake.get()
                {
                    wake.wake();
                }
                Ok(Some(state))
            }
            Ok(_) => {
                write?;
                Err(invalid("Catalogue phase Work commit unresolved"))
            }
            Err(error) => {
                if let Err(primary) = write {
                    tracing::warn!(%id,%primary,readback_error=%error,"Catalogue phase Work remains unresolved");
                }
                Err(error)
            }
        }
    }

    /// Original read projection, not a claim, replay or current queue test.
    /// Running/settled tasks keep their original after later queue transitions.
    pub(crate) async fn read_catalogue_phase_work(
        &self,
        original: &QualifiedValidatorPhaseOriginal,
    ) -> Result<Option<PrivateWorkState>, RebornBuildError> {
        let exchange = MetadataExchange::new(
            self,
            &self.pool,
            "catalogue_phase_work_readback",
            original.work_id(),
        )?;
        let result = tokio::time::timeout(exchange.timeout(), async {
            let mut client = exchange.acquire().await?;
            let tx = client
                .build_transaction()
                .isolation_level(IsolationLevel::RepeatableRead)
                .read_only(true)
                .start()
                .await
                .map_err(invalid)?;
            let state = self
                .read_catalogue_phase_work_in_transaction(&tx, original)
                .await?;
            tx.commit().await.map_err(invalid)?;
            client.recycle_after_commit();
            Ok(state)
        })
        .await;
        exchange.finish(result).await?
    }
    pub(crate) async fn read_catalogue_phase_work_in_transaction(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        original: &QualifiedValidatorPhaseOriginal,
    ) -> Result<Option<PrivateWorkState>, RebornBuildError> {
        crate::bootstrap_evidence::require_coherent(tx).await?;
        let context = original
            .execution_context(self)?
            .ok_or_else(|| invalid("Catalogue phase original scope unavailable"))?;
        let state = PgTurnStateStore::read_private_work_state_in_transaction(
            tx,
            context.tenant_id.as_str(),
            original.work_id(),
        )
        .await
        .map_err(invalid)?;
        if let Some(state) = &state {
            original.require_request(self, &state.request)?;
            let sealed=tx.query_one("SELECT EXISTS(SELECT 1 FROM brassclaw_monty_private_preparations WHERE work_id=$1)",
                    &[&state.request.work_id()]).await.map_err(invalid)?.get::<_,bool>(0);
            if sealed
                || !matches!(
                    state.status,
                    PrivateWorkStatus::AwaitingPreparation | PrivateWorkStatus::Cancelled
                )
            {
                let definition = PrivateWorkDefinition::read_original(
                    tx,
                    &state.request,
                    state.request_checksum,
                    None,
                )
                .await?;
                if definition.worker_checksum() != original.worker_checksum()
                    || definition.workflow_checksum()
                        != checksum(original.selection().validator_bytes())
                {
                    return Err(invalid("Catalogue phase retained definition differs"));
                }
                ValidatorInputCapture::verify_historical_phase(original, &definition)?;
            }
        }
        Ok(state)
    }
}
