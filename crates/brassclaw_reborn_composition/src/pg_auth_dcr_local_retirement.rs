//! Local-only DCR retirement under the retained removal's transaction fence.
use super::*;
use crate::auth_flow_custody::StoredAuthFlow;
use brassclaw_auth::{
    DcrArtifactSlot, DcrRegistrationAction, DcrRegistrationOriginal, DcrRetirementOutcome,
    DcrRetirementSelection, DcrRetirementUpdate,
};
use brassclaw_extensions::ExtensionRemoval;
use brassclaw_secrets::SecretCustodyMetadata;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

type Observation = (DcrRetirementSelection, Option<SecretCustodyMetadata>);

fn confirmed(action: &DcrRegistrationAction, observations: &[Observation]) -> bool {
    action.retirement.as_ref().is_some_and(|plan| {
        plan.confirmed()
            && observations.len() == DcrArtifactSlot::ALL.len()
            && observations.iter().all(|(selection, metadata)| {
                plan.entries.iter().any(|entry| {
                    entry.selection == *selection
                        && metadata.as_ref().is_some_and(|actual| {
                            matches!(&entry.outcome, DcrRetirementOutcome::Confirmed { closed_reference }
                                if closed_reference == &actual.reference)
                                && actual.handle == selection.handle
                                && crate::auth_dcr_retirement::closure(action, selection)
                                    .accepts(&action.original.scope.resource, actual)
                        })
                })
            })
    })
}

async fn save(
    tx: &tokio_postgres::Transaction<'_>,
    document: &StoredAuthFlow,
    revision: i64,
) -> Result<i64, AuthProductError> {
    let data = serde_json::to_value(document).map_err(|_| AuthProductError::BackendUnavailable)?;
    let next = revision
        .checked_add(1)
        .ok_or(AuthProductError::BackendUnavailable)?;
    let changed = tx
        .execute(
            "UPDATE brassclaw_product_auth_flows SET data=$3,revision=revision+1,updated_at=now()
             WHERE tenant_id=$1 AND id=$2 AND revision=$4",
            &[
                &document.flow.scope.resource.tenant_id.as_str(),
                &document.flow.id.to_string(),
                &data,
                &revision,
            ],
        )
        .await
        .map_err(db_err)?;
    if changed != 1 {
        return Err(AuthProductError::BackendConflict);
    }
    Ok(next)
}

impl PgAuthProductServices {
    async fn dcr_retirement_observations(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        action: &DcrRegistrationAction,
    ) -> Result<Vec<Observation>, AuthProductError> {
        let scope = &action.original.scope.resource;
        let mut metadata = BTreeMap::new();
        for slot in DcrArtifactSlot::ALL {
            let handle = action.original.artifact_handle(slot)?;
            let actual = self
                .secret_store
                .custody_in_transaction(tx, scope, &handle)
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?;
            if actual.is_none()
                && self
                    .secret_store
                    .inspect_record_reference_in_transaction(tx, scope, &handle)
                    .await
                    .map_err(|_| AuthProductError::BackendUnavailable)?
                    .is_some()
            {
                return Err(AuthProductError::BackendConflict);
            }
            metadata.insert(slot, actual);
        }
        DcrArtifactSlot::ALL
            .into_iter()
            .map(|slot| {
                let actual = metadata
                    .get(&slot)
                    .ok_or(AuthProductError::BackendConflict)?
                    .clone();
                let parent = slot
                    .source_slot()
                    .map(|parent| {
                        metadata
                            .get(&parent)
                            .cloned()
                            .ok_or(AuthProductError::BackendConflict)
                    })
                    .transpose()?
                    .flatten();
                let selected = crate::auth_dcr_retirement::select_from_metadata(
                    action,
                    slot,
                    actual.clone(),
                    parent,
                )?;
                Ok((selected, actual))
            })
            .collect()
    }

    /// No provider lookup or issuer operation. A confirmed old result remains
    /// readable; every fresh local closure requires the current removal fence.
    pub(crate) async fn retire_completed_dcr_original_for_uninstall(
        &self,
        removal: &ExtensionRemoval,
        original: &DcrRegistrationOriginal,
    ) -> Result<(), AuthProductError> {
        if removal.tenant_id() != &original.scope.resource.tenant_id {
            return Err(AuthProductError::CrossScopeDenied);
        }
        let mut client = crate::pg_transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(pool_err)?,
        );
        let tx = client.transaction().await.map_err(db_err)?;
        let tenant = original.scope.resource.tenant_id.as_str();
        let extension = removal.installation().extension_id();
        let row = tx
            .query_opt(
                "SELECT generation,installation_id,extension_id,initiated_by,phase,
                 accounts_complete,auth_originals_complete FROM brassclaw_extension_removals
                 WHERE tenant_id=$1 AND removal_id=$2 FOR UPDATE",
                &[&tenant, &removal.removal_id()],
            )
            .await
            .map_err(db_err)?
            .ok_or(AuthProductError::BackendConflict)?;
        let initiator: brassclaw_host_api::ResourceScope =
            serde_json::from_value(row.try_get("initiated_by").map_err(db_err)?)
                .map_err(|_| AuthProductError::BackendUnavailable)?;
        let generation = removal
            .installation()
            .generation()
            .ok_or(AuthProductError::BackendConflict)?
            .as_uuid();
        let phase: String = row.try_get("phase").map_err(db_err)?;
        if &initiator != removal.initiated_by()
            || initiator.tenant_id != original.scope.resource.tenant_id
            || row.try_get::<_, uuid::Uuid>("generation").map_err(db_err)? != generation
            || row
                .try_get::<_, String>("installation_id")
                .map_err(db_err)?
                != removal.installation().installation_id().as_str()
            || row.try_get::<_, String>("extension_id").map_err(db_err)? != extension.as_str()
            || !row
                .try_get::<_, bool>("accounts_complete")
                .map_err(db_err)?
            || !matches!(phase.as_str(), "removing" | "removed")
        {
            return Err(AuthProductError::BackendConflict);
        }
        let closing_allowed = phase == "removing"
            && !row
                .try_get::<_, bool>("auth_originals_complete")
                .map_err(db_err)?;
        let row = tx
            .query_opt(
                "SELECT data,revision,user_id FROM brassclaw_product_auth_flows
                 WHERE tenant_id=$1 AND id=$2 FOR UPDATE",
                &[&tenant, &original.flow_id.to_string()],
            )
            .await
            .map_err(db_err)?
            .ok_or(AuthProductError::BackendConflict)?;
        let mut document: StoredAuthFlow =
            serde_json::from_value(row.try_get("data").map_err(db_err)?)
                .map_err(|_| AuthProductError::BackendUnavailable)?;
        let revision: i64 = row.try_get("revision").map_err(db_err)?;
        if document.flow.id != original.flow_id
            || document.flow.scope != original.scope
            || original.scope.resource.user_id.as_str()
                != row.try_get::<_, String>("user_id").map_err(db_err)?
        {
            return Err(AuthProductError::CrossScopeDenied);
        }
        let mut state = document
            .auth_custody
            .dcr_original_state(&document.flow, original)?
            .ok_or(AuthProductError::BackendConflict)?;
        let disposition = state
            .action
            .uninstall_cleanup
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?
            .clone();
        if !state.action.cleanup.remote_confirmed()
            || disposition.removal_id != removal.removal_id()
            || disposition.removal_generation != generation
            || disposition.tenant_id != *removal.tenant_id()
            || disposition.extension_id != *extension
        {
            return Err(AuthProductError::BackendConflict);
        }
        let observed = self.dcr_retirement_observations(&tx, &state.action).await?;
        if confirmed(&state.action, &observed) {
            tx.commit().await.map_err(db_err)?;
            client.recycle_after_commit();
            return Ok(());
        }
        if !closing_allowed {
            return Err(AuthProductError::BackendConflict);
        }
        let row = tx
            .query_opt(
                "SELECT data,user_id,revision FROM brassclaw_product_auth_accounts
                 WHERE tenant_id=$1 AND id=$2 FOR UPDATE",
                &[&tenant, &disposition.account_id.to_string()],
            )
            .await
            .map_err(db_err)?
            .ok_or(AuthProductError::CredentialMissing)?;
        let account: account_installation::StoredAccount =
            serde_json::from_value(row.try_get("data").map_err(db_err)?)
                .map_err(|_| AuthProductError::BackendUnavailable)?;
        account.validate(&original.scope, disposition.account_id)?;
        if u64::try_from(row.try_get::<_, i64>("revision").map_err(db_err)?)
            .map_err(|_| AuthProductError::BackendConflict)?
            < disposition.account_revision
        {
            return Err(AuthProductError::BackendConflict);
        }
        if account.account.scope.resource.user_id.as_str()
            != row.try_get::<_, String>("user_id").map_err(db_err)?
            || account.account.provider != original.provider
            || account.account.ownership != CredentialOwnership::ExtensionOwned
            || account.account.owner_extension.as_ref() != Some(extension)
            || account.account.status != CredentialAccountStatus::Revoked
            || account.account.access_secret.is_some()
            || account.account.refresh_secret.is_some()
        {
            return Err(AuthProductError::CrossScopeDenied);
        }
        let mut selected_receipt = None;
        for receipt in &account.auth_lifecycle_cleanup {
            if receipt.confirmed()
                && receipt.extension_id == *extension
                && receipt.account_id == disposition.account_id
                && receipt.provider == original.provider
                && !receipt.handles().is_empty()
            {
                let bytes = serde_json::to_vec(receipt)
                    .map_err(|_| AuthProductError::BackendUnavailable)?;
                if format!("{:x}", Sha256::digest(bytes)) == disposition.account_cleanup_sha256 {
                    selected_receipt = Some(receipt);
                    break;
                }
            }
        }
        let receipt = selected_receipt.ok_or(AuthProductError::BackendConflict)?;
        let handles = DcrArtifactSlot::ALL
            .into_iter()
            .map(|slot| original.artifact_handle(slot))
            .collect::<Result<Vec<_>, _>>()?;
        let mut locks: Vec<_> = handles
            .iter()
            .map(|handle| (&original.scope.resource, handle))
            .collect();
        locks.extend(
            receipt
                .targets
                .iter()
                .map(|target| (&target.scope, &target.handle)),
        );
        self.secret_store
            .lock_record_references_in_transaction(&tx, &locks)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?;
        for target in &receipt.targets {
            let actual = self
                .secret_store
                .custody_in_transaction(&tx, &target.scope, &target.handle)
                .await
                .map_err(|_| AuthProductError::BackendUnavailable)?
                .ok_or(AuthProductError::BackendConflict)?;
            if actual.handle != target.handle
                || target.confirmed.as_ref() != Some(&actual.reference)
                || !target.expected.accepts(&target.scope, &actual)
            {
                return Err(AuthProductError::BackendConflict);
            }
        }
        let observed = self.dcr_retirement_observations(&tx, &state.action).await?;
        if state.action.retirement.is_none() {
            state = document.auth_custody.update_dcr_retirement(
                &document.flow,
                original,
                DcrRetirementUpdate::Plan(observed.iter().map(|(s, _)| s.clone()).collect()),
                crate::clock::auth_now()?,
            )?;
        }
        for (selection, metadata) in &observed {
            let entry = state
                .action
                .retirement
                .as_ref()
                .and_then(|plan| {
                    plan.entries
                        .iter()
                        .find(|e| e.selection.slot == selection.slot)
                })
                .ok_or(AuthProductError::BackendConflict)?
                .clone();
            if entry.selection != *selection {
                state = document.auth_custody.update_dcr_retirement(
                    &document.flow,
                    original,
                    DcrRetirementUpdate::Refine {
                        before: entry.selection,
                        selected: selection.clone(),
                    },
                    crate::clock::auth_now()?,
                )?;
            }
            if let DcrRetirementOutcome::Confirmed { closed_reference } = &entry.outcome
                && !metadata.as_ref().is_some_and(|actual| {
                    actual.handle == selection.handle
                        && &actual.reference == closed_reference
                        && crate::auth_dcr_retirement::closure(&state.action, selection)
                            .accepts(&original.scope.resource, actual)
                })
            {
                return Err(AuthProductError::BackendConflict);
            }
        }
        let revision = save(&tx, &document, revision).await?;
        for (selection, metadata) in observed {
            let expected = crate::auth_dcr_retirement::closure(&state.action, &selection);
            let actual = match metadata {
                Some(actual) if expected.accepts(&original.scope.resource, &actual) => actual,
                _ => self
                    .secret_store
                    .close_identity_in_transaction(
                        &tx,
                        original.scope.resource.clone(),
                        selection.handle.clone(),
                        expected.clone(),
                    )
                    .await
                    .map_err(|_| AuthProductError::BackendUnavailable)?
                    .ok_or(AuthProductError::BackendConflict)?,
            };
            if actual.handle != selection.handle
                || !expected.accepts(&original.scope.resource, &actual)
            {
                return Err(AuthProductError::BackendConflict);
            }
            state = document.auth_custody.update_dcr_retirement(
                &document.flow,
                original,
                DcrRetirementUpdate::Record {
                    selected: selection,
                    outcome: DcrRetirementOutcome::Confirmed {
                        closed_reference: actual.reference,
                    },
                },
                crate::clock::auth_now()?,
            )?;
        }
        if state
            .action
            .retirement
            .as_ref()
            .is_none_or(|plan| !plan.confirmed())
        {
            return Err(AuthProductError::BackendConflict);
        }
        save(&tx, &document, revision).await?;
        tx.commit().await.map_err(db_err)?;
        client.recycle_after_commit();
        Ok(())
    }
}
