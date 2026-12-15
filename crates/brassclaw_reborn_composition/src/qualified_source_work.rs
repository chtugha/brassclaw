//! Complete the existing durable Source Work from its committed originals.
//! Large capture construction holds no PostgreSQL connection or write deadline.
use super::*;
use brassclaw_turns::pg_turn_state_store::PgPrivateOriginalVerifier;
use brassclaw_turns::private_work::PrivateWorkState;

#[cfg(test)]
pub(crate) struct SourcePreparationPause {
    id: Uuid,
    seal: bool,
    pub(crate) definition: tokio::sync::Mutex<Option<(String, [u8; 32])>>,
    pub(crate) reached: tokio::sync::Notify,
    pub(crate) release: tokio::sync::Notify,
}

pub(super) struct PendingSourceWork {
    state: PrivateWorkState,
    subject: Arc<RetainedValidatorSubject>,
    selected: Arc<RetainedValidatorSelection>,
    preparation: PreparationCapture,
    root: brassclaw_skills::component_revision::RetainedComponentRevision,
}

impl InstalledMontyCatalogue {
    /// Coordinate capture construction for this original without occupying a
    /// pool connection. This grants no authority and caches no original/result;
    /// callers still reread storage and retain the cross-process SQL lock/CAS.
    pub(crate) async fn lock_source_preparation(
        &self,
        id: Uuid,
    ) -> Result<tokio::sync::OwnedMutexGuard<()>, RebornBuildError> {
        let gate = {
            let mut gates = self
                .source_preparation_gates
                .lock()
                .map_err(|_| invalid("Source preparation coordination unavailable"))?;
            gates.retain(|_, gate| gate.strong_count() > 0);
            if let Some(gate) = gates.get(&id).and_then(std::sync::Weak::upgrade) {
                gate
            } else {
                let gate = Arc::new(tokio::sync::Mutex::new(()));
                gates.insert(id, Arc::downgrade(&gate));
                gate
            }
        };
        Ok(gate.lock_owned().await)
    }

    /// Test-only pause at SourceReviewPreparation::complete, after the actual
    /// author COMMIT and before capture construction; supplies no evidence.
    #[cfg(test)]
    pub(crate) async fn pause_source_preparation(&self, id: Uuid) -> Arc<SourcePreparationPause> {
        self.pause_source_at(id, false).await
    }
    /// Pause the actual producer after construction and before its SQL seal.
    /// Only tests can retain these generated fixture bytes; this grants no ACK.
    #[cfg(test)]
    pub(crate) async fn pause_source_seal(&self, id: Uuid) -> Arc<SourcePreparationPause> {
        self.pause_source_at(id, true).await
    }
    #[cfg(test)]
    async fn pause_source_at(&self, id: Uuid, seal: bool) -> Arc<SourcePreparationPause> {
        let pause = Arc::new(SourcePreparationPause {
            id,
            seal,
            definition: tokio::sync::Mutex::new(None),
            reached: tokio::sync::Notify::new(),
            release: tokio::sync::Notify::new(),
        });
        let mut slot = self.source_preparation_pause.lock().await;
        assert!(slot.is_none());
        *slot = Some(pause.clone());
        pause
    }
    /// Authenticate a genuinely unsealed original. Ready/historical definitions
    /// keep the full existing reader; unsupported old subjects gain no defaults.
    pub(super) async fn read_pending_source_work(
        &self,
        tx: &Transaction<'_>,
        id: Uuid,
    ) -> Result<Option<PendingSourceWork>, RebornBuildError> {
        let row = tx.query_opt(
            "SELECT status,private_definition_checksum IS NULL FROM brassclaw_turns WHERE work_id=$1 AND record_kind='private_work'", &[&id],
        ).await.map_err(invalid)?;
        let Some(row) = row else { return Ok(None) };
        if !matches!(row.get::<_, &str>(0), "awaiting_preparation" | "cancelled")
            || !row.get::<_, bool>(1)
        {
            return Ok(None);
        }
        let context = self.source_work_context()?;
        let state = PgTurnStateStore::read_private_work_state_in_transaction(
            tx,
            context.tenant_id.as_str(),
            id,
        )
        .await
        .map_err(invalid)?
        .ok_or_else(|| invalid("pending Source Work context differs"))?;
        let checked = PgReviewSubmissionStore::read_checked_in_transaction(tx, id)
            .await
            .map_err(invalid)?
            .ok_or_else(|| invalid("pending Source subject missing"))?;
        let selected = selection::read_preparation_for_checked_subject_in_transaction(
            tx,
            &checked,
            REVISION_LIMITS,
        )
        .await
        .map_err(invalid)?
        .ok_or_else(|| invalid("pending Source selection missing"))?;
        let Some(qualification) = selected.source_qualification() else {
            return Ok(None);
        };
        self.require_source_selection(tx, &selected).await?;
        let subject = PgReviewSubmissionStore::validator_subject_from_checked_in_transaction(
            tx,
            &checked,
            REVISION_LIMITS,
        )
        .await
        .map_err(invalid)?;
        let preparation = PreparationCapture::from_original(
            checked
                .subject()
                .preparation
                .clone()
                .ok_or_else(|| invalid("pending Source original preparation missing"))?,
        )
        .map_err(invalid)?;
        self.verify_original(tx, &state.request)
            .await
            .map_err(invalid)?;
        if state.request.work_id() != id
            || state.request.run_id().as_uuid() != id
            || state.request.context().tenant_id != context.tenant_id
            || state.request.context().agent_id != context.agent_id
            || state.request.context().project_id != context.project_id
            || selected.subject_checksum() != subject.subject_checksum()
            || !matches!(state.request.original(), PrivateOriginalRef::ValidatorStructural {submission_id,subject_checksum}
                if *submission_id==id && hex::encode(subject_checksum)==subject.subject_checksum())
            || state.request.original_preparation_checksum()
                != Some(decode_checksum(preparation.checksum())?)
            || state.request.original_workflow_checksum()
                != Some(crate::private_work_definition::checksum(
                    selected.validator_bytes(),
                ))
            || qualification.worker_checksum != hex::encode(self.worker_image.checksum())
            || state.terminal_checksum.is_some()
        {
            return Err(invalid("pending Source original identity differs"));
        }
        let coherent: bool = tx.query_one(
            "SELECT w.private_definition_checksum IS NULL AND w.private_claim_generation=0
             AND w.private_claim_attempts=0 AND w.private_runner_id IS NULL AND w.private_claim_checksum IS NULL
             AND w.private_admission_run IS NULL AND w.private_lease_deadline IS NULL
             AND NOT EXISTS(SELECT 1 FROM brassclaw_monty_private_preparations p WHERE p.work_id=w.work_id)
             AND NOT EXISTS(SELECT 1 FROM brassclaw_monty_task_admissions a WHERE a.private_work_id=w.work_id)
             AND NOT EXISTS(SELECT 1 FROM brassclaw_monty_private_terminals t WHERE t.work_id=w.work_id)
             FROM brassclaw_turns w WHERE w.work_id=$1 AND w.record_kind='private_work'",
            &[&id],
        ).await.map_err(invalid)?.get(0);
        if !coherent
            || (state.status == PrivateWorkStatus::AwaitingPreparation
                && state.cancellation_revision != 0)
            || (state.status == PrivateWorkStatus::Cancelled && state.cancellation_revision == 0)
        {
            return Err(invalid(
                "pending Source Work has execution or contradictory cancellation",
            ));
        }
        // This is the first Root selection, before Ready/admission. An existing
        // sealed definition never enters this path or receives a replacement.
        let root = PgComponentRevisionStore::read_revision_in_transaction(tx, self.root_reference)
            .await
            .map_err(invalid)?;
        Ok(Some(PendingSourceWork {
            state,
            subject: Arc::new(subject),
            selected: Arc::new(selected),
            preparation,
            root,
        }))
    }

    pub(crate) async fn prepare_source_work(
        &self,
        id: Uuid,
        warm: Option<&SourceReviewPreparation>,
    ) -> Result<Option<PrivateWorkState>, RebornBuildError> {
        // HTTP completion and original discovery may race after author COMMIT.
        // Only one constructs this capture; a waiter reads actual state after
        // the owner finishes or is cancelled. Different originals remain free.
        let _preparation = self.lock_source_preparation(id).await?;
        let pending = crate::bootstrap_evidence::io::bounded_for(
            self.resource_store_settings.as_ref(),
            "source-work-original",
            id,
            async {
                let mut client = crate::bootstrap_evidence::io::acquire(&self.pool)
                    .await
                    .map_err(invalid)?;
                let tx = client
                    .build_transaction()
                    .isolation_level(IsolationLevel::RepeatableRead)
                    .read_only(true)
                    .start()
                    .await
                    .map_err(invalid)?;
                let pending = self.read_pending_source_work(&tx, id).await?;
                tx.commit().await.map_err(invalid)?;
                client.recycle_after_commit();
                Ok(pending)
            },
        )
        .await?;
        let Some(pending) = pending else {
            return Ok(None);
        };
        if pending.state.status == PrivateWorkStatus::Cancelled {
            return Ok(Some(pending.state));
        }
        let prepared = if let Some(warm) = warm {
            if !std::ptr::eq(self, warm.catalogue.as_ref())
                || warm.preparation.bytes() != pending.preparation.bytes()
                || warm.preparation.checksum() != pending.preparation.checksum()
            {
                return Err(invalid(
                    "Source warm preparation differs from committed original",
                ));
            }
            let coverage =
                RetainedValidatorCoverage::from_inputs(warm.inspected.program().inputs())
                    .map_err(invalid)?;
            PreparedValidatorReview::capture_qualified(
                pending.subject.clone(),
                pending.selected.clone(),
                warm.inspected.clone(),
                coverage,
                pending.preparation.clone(),
                self.worker_image.checksum(),
            )?
        } else {
            PreparedValidatorReview::prepare(
                pending.subject.clone(),
                pending.selected.clone(),
                self.worker_image.clone(),
                pending.preparation.clone(),
            )
            .await?
        };
        let capture = prepared.input_capture();
        let definition = PrivateWorkDefinition::capture(DefinitionCapture {
            request: &pending.state.request,
            request_checksum: pending.state.request_checksum,
            preparation: pending.preparation.clone(),
            worker_checksum: self.worker_image.checksum(),
            root: &pending.root,
            workflow_checksum: decode_checksum(capture.validator_checksum())?,
            input_checksum: decode_checksum(capture.input_checksum())?,
            domain: DomainCapture::ValidatorStructuralJsonV2 {
                capture: crate::pg_review_admission_source::StructuralCaptureDocument::from_bytes(
                    capture.bytes(),
                )
                .map_err(invalid)?,
                capture_checksum: decode_checksum(capture.checksum())?,
            },
        })?;
        #[cfg(test)]
        {
            let pause = self
                .source_preparation_pause
                .lock()
                .await
                .take_if(|pause| pause.id == id && pause.seal);
            if let Some(pause) = pause {
                *pause.definition.lock().await =
                    Some((definition.bytes().into(), definition.checksum()));
                pause.reached.notify_one();
                pause.release.notified().await;
            }
        }
        let store = PgTurnStateStore::new(
            self.pool.clone(),
            pending.state.request.context().tenant_id.as_str(),
        );
        let written = crate::bootstrap_evidence::io::bounded_for(
            self.resource_store_settings.as_ref(), "source-work-seal", id, async {
                #[cfg(all(test, feature = "skills-db"))]
                crate::pg_review_submission_io::native_stage("source_seal_started");
                let mut client = crate::bootstrap_evidence::io::acquire(&self.pool).await.map_err(invalid)?;
                let tx = client.build_transaction().isolation_level(IsolationLevel::RepeatableRead).start().await.map_err(invalid)?;
                tx.query_one("SELECT pg_advisory_xact_lock(hashtextextended($1,0))",
                    &[&format!("brassclaw-validator-original:{id}")]).await.map_err(invalid)?;
                let current = store.get_private_work_state_in_transaction(&tx,id).await.map_err(invalid)?
                    .ok_or_else(|| invalid("Source pending Work disappeared"))?;
                if current.request != pending.state.request || current.request_checksum != pending.state.request_checksum {
                    return Err(invalid("Source pending request changed"));
                }
                if current.status == PrivateWorkStatus::AwaitingPreparation {
                    if current.version != pending.state.version || current.cancellation_revision != 0
                        || !crate::validation_queue::ValidationQueueStore::original_queue_is_current(&tx,id).await.map_err(invalid)?
                    { return Err(invalid("Source pending original is no longer current")) }
                    self.require_source_selection(&tx,&pending.selected).await?;
                    self.verify_original(&tx,&current.request).await.map_err(invalid)?;
                    #[cfg(test)]
                    crate::pg_review_submission_io::native_stage("source_seal_original_verified");
                    self.retain_private_definition(&tx,&definition,&store,&current).await?;
                    #[cfg(test)]
                    crate::pg_review_submission_io::native_stage("source_seal_definition_retained");
                }
                #[cfg(test)]
                crate::pg_review_submission_io::native_stage("source_seal_commit_started");
                tx.commit().await.map_err(invalid)?;
                #[cfg(test)]
                crate::pg_review_submission_io::native_stage("source_seal_commit_finished");
                client.recycle_after_commit();
                Ok(())
            },
        ).await;
        // Resolve even an unknown COMMIT against this same original. Fresh
        // readback compares the already checked full definition bytes instead
        // of constructing/parsing the large input again within a SQL deadline.
        let resolved = crate::bootstrap_evidence::io::bounded_for(
            self.resource_store_settings.as_ref(), "source-work-seal-readback", id, async {
                let mut client = crate::bootstrap_evidence::io::acquire(&self.pool).await.map_err(invalid)?;
                let tx = client.build_transaction().isolation_level(IsolationLevel::RepeatableRead).read_only(true)
                    .start().await.map_err(invalid)?;
                let state = store.get_private_work_state_in_transaction(&tx,id).await.map_err(invalid)?
                    .ok_or_else(|| invalid("Source original readback missing"))?;
                if state.request != pending.state.request || state.request_checksum != pending.state.request_checksum {
                    return Err(invalid("Source original readback request differs"));
                }
                let retained = tx.query_opt("SELECT p.definition_bytes,p.checksum FROM brassclaw_monty_private_preparations p JOIN brassclaw_turns w ON w.work_id=p.work_id AND w.private_definition_checksum=p.checksum WHERE p.work_id=$1 AND w.record_kind='private_work'", &[&id])
                    .await.map_err(invalid)?;
                match retained {
                    Some(row) if row.get::<_,&str>(0)==definition.bytes()
                        && row.get::<_,Vec<u8>>(1).as_slice()==definition.checksum()
                        && state.status != PrivateWorkStatus::AwaitingPreparation => {
                        self.verify_original(&tx,&state.request).await.map_err(invalid)?;
                    }
                    Some(_) => self.verify_source_submission(&tx,id).await?,
                    None if state.status==PrivateWorkStatus::Cancelled && state.cancellation_revision>0 => {
                        self.read_pending_source_work(&tx,id).await?.ok_or_else(|| invalid("cancelled Source original differs"))?;
                    }
                    None => return Err(invalid("Source original preparation remains pending")),
                }
                tx.commit().await.map_err(invalid)?;
                client.recycle_after_commit();
                Ok(state)
            },
        ).await;
        match resolved {
            Ok(state) => {
                if let Some(wake) = self.private_work_wake.get() {
                    wake.wake();
                }
                Ok(Some(state))
            }
            Err(readback) => Err(match written {
                Ok(()) => readback,
                Err(write) => invalid(format!(
                    "Source original seal and readback failed: write={write}; readback={readback}"
                )),
            }),
        }
    }
}

impl SourceReviewPreparation {
    /// Authoring is already committed. Cancellation may leave an authenticated
    /// AwaitingPreparation original for the existing reconciler to complete.
    pub(crate) async fn complete(&self, id: Uuid) -> Result<(), RebornBuildError> {
        #[cfg(test)]
        {
            let pause = self
                .catalogue
                .source_preparation_pause
                .lock()
                .await
                .take_if(|pause| pause.id == id && !pause.seal);
            if let Some(pause) = pause {
                pause.reached.notify_one();
                pause.release.notified().await;
            }
        }
        if self
            .catalogue
            .prepare_source_work(id, Some(self))
            .await?
            .is_none()
        {
            crate::bootstrap_evidence::io::bounded_for(
                self.catalogue.resource_store_settings.as_ref(),
                "source-work-existing",
                id,
                self.catalogue.read_source_submission(id),
            )
            .await?;
        }
        Ok(())
    }
}
