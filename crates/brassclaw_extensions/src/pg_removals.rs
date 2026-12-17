//! Native removal-original persistence in the existing installation store.
use super::*;
use crate::{
    ExtensionInstallationGeneration, ExtensionRemoval, ExtensionRemovalPhase,
    ExtensionRemovalProgress, ExtensionRemovalRequest,
};
use brassclaw_host_api::TenantId;
use uuid::Uuid;

enum RemovalUpdate {
    Progress(ExtensionRemovalProgress),
    AuthCheckpoint(crate::ExtensionRemovalAuthCheckpoint),
}

fn removal_error() -> ExtensionInstallationError {
    ExtensionInstallationError::InvalidInstallation {
        reason: "installation removal original is unavailable or conflicts with its selection"
            .into(),
    }
}

async fn read_removal(
    client: &(impl GenericClient + Sync),
    tenant: &str,
    generation: ExtensionInstallationGeneration,
) -> Result<Option<ExtensionRemoval>, ExtensionInstallationError> {
    let row = client
        .query_opt(
            "SELECT removal_id,revision,tenant_id,initiated_by,installation_id AS id,extension_id AS name,
         generation,original_activation_state AS activation_state,original_config AS config,
         account_cursor,accounts_complete,auth_checkpoint,auth_originals_complete,files_removed,phase
         FROM brassclaw_extension_removals WHERE tenant_id=$1 AND generation=$2",
            &[&tenant, &generation.as_uuid()],
        )
        .await
        .map_err(|_| removal_error())?;
    let Some(row) = row else {
        return Ok(None);
    };
    let phase = match row.get::<_, &str>("phase") {
        "removing" => ExtensionRemovalPhase::Removing,
        "removed" => ExtensionRemovalPhase::Removed,
        _ => return Err(removal_error()),
    };
    let removal = ExtensionRemoval {
        removal_id: row.get("removal_id"),
        revision: u64::try_from(row.get::<_, i64>("revision")).map_err(|_| removal_error())?,
        tenant_id: TenantId::new(row.get::<_, String>("tenant_id")).map_err(|_| removal_error())?,
        initiated_by: serde_json::from_value(row.get("initiated_by"))
            .map_err(|_| removal_error())?,
        phase,
        account_cursor: row.get("account_cursor"),
        accounts_complete: row.get("accounts_complete"),
        auth_checkpoint: row
            .get::<_, Option<Value>>("auth_checkpoint")
            .map(serde_json::from_value)
            .transpose()
            .map_err(|_| removal_error())?,
        auth_originals_complete: row.get("auth_originals_complete"),
        files_removed: row.get("files_removed"),
        installation: installation_from_row(row)?,
    };
    if removal.removal_id.is_nil()
        || removal.revision == 0
        || removal.initiated_by.tenant_id != removal.tenant_id
        || removal.installation.generation() != Some(generation)
    {
        return Err(removal_error());
    }
    if let Some(checkpoint) = &removal.auth_checkpoint {
        checkpoint.validate()?;
        if removal.auth_originals_complete && checkpoint.has_unsettled_inventory() {
            return Err(removal_error());
        }
    }
    Ok(Some(removal))
}

impl PgExtensionInstallationStore {
    pub(super) async fn read_installation_removal(
        &self,
        installation: &ExtensionInstallation,
    ) -> Result<Option<ExtensionRemoval>, ExtensionInstallationError> {
        let generation = installation.generation().ok_or_else(removal_error)?;
        let client = self.pool.get().await.map_err(|_| removal_error())?;
        let original = read_removal(&**client, &self.tenant_id, generation).await?;
        if let Some(original) = &original
            && (original.installation.installation_id() != installation.installation_id()
                || original.installation.extension_id() != installation.extension_id())
        {
            return Err(removal_error());
        }
        // Do not look up the current reusable installation id. Old originals
        // remain readable after retention or a successor incarnation appears.
        Ok(original)
    }

    pub(super) async fn advance_removal_original(
        &self,
        scope: brassclaw_host_api::ResourceScope,
        removal_id: Uuid,
        expected_revision: u64,
        progress: ExtensionRemovalProgress,
    ) -> Result<ExtensionRemoval, ExtensionInstallationError> {
        self.update_removal_original(
            scope,
            removal_id,
            expected_revision,
            RemovalUpdate::Progress(progress),
        )
        .await
    }

    pub(super) async fn checkpoint_removal_auth_original(
        &self,
        scope: brassclaw_host_api::ResourceScope,
        removal_id: Uuid,
        expected_revision: u64,
        checkpoint: crate::ExtensionRemovalAuthCheckpoint,
    ) -> Result<ExtensionRemoval, ExtensionInstallationError> {
        checkpoint.validate()?;
        self.update_removal_original(
            scope,
            removal_id,
            expected_revision,
            RemovalUpdate::AuthCheckpoint(checkpoint),
        )
        .await
    }

    async fn update_removal_original(
        &self,
        scope: brassclaw_host_api::ResourceScope,
        removal_id: Uuid,
        expected_revision: u64,
        update: RemovalUpdate,
    ) -> Result<ExtensionRemoval, ExtensionInstallationError> {
        if scope.tenant_id.as_str() != self.tenant_id
            || removal_id.is_nil()
            || expected_revision == 0
        {
            return Err(removal_error());
        }
        let revision = i64::try_from(expected_revision).map_err(|_| removal_error())?;
        let mut client = brassclaw_pg::transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(|_| removal_error())?,
        );
        let transaction = client.transaction().await.map_err(|_| removal_error())?;
        let row = transaction
            .query_opt(
                "SELECT generation FROM brassclaw_extension_removals
                 WHERE tenant_id=$1 AND removal_id=$2 FOR UPDATE",
                &[&self.tenant_id, &removal_id],
            )
            .await
            .map_err(|_| removal_error())?
            .ok_or_else(removal_error)?;
        let generation = ExtensionInstallationGeneration::from_uuid(row.get(0))?;
        let mut original = read_removal(&*transaction, &self.tenant_id, generation)
            .await?
            .ok_or_else(removal_error)?;
        if original.removal_id != removal_id || original.revision != expected_revision {
            return Err(removal_error());
        }
        if original.phase == ExtensionRemovalPhase::Removed {
            if !matches!(
                update,
                RemovalUpdate::Progress(ExtensionRemovalProgress::Finish)
            ) {
                return Err(removal_error());
            }
            transaction.commit().await.map_err(|_| removal_error())?;
            client.recycle_after_commit();
            return Ok(original);
        }
        match update {
            RemovalUpdate::AuthCheckpoint(checkpoint) => {
                if !original.accounts_complete || original.auth_originals_complete {
                    return Err(removal_error());
                }
                original.auth_checkpoint = Some(checkpoint);
            }
            RemovalUpdate::Progress(ExtensionRemovalProgress::Accounts { next_account }) => {
                if original.accounts_complete {
                    return Err(removal_error());
                }
                if let Some(next) = next_account {
                    if next.is_nil() || original.account_cursor.is_some_and(|old| next <= old) {
                        return Err(removal_error());
                    }
                    original.account_cursor = Some(next);
                } else {
                    original.accounts_complete = true;
                }
            }
            RemovalUpdate::Progress(ExtensionRemovalProgress::AuthOriginalsSettled) => {
                if original
                    .auth_checkpoint
                    .as_ref()
                    .is_some_and(|checkpoint| checkpoint.has_unsettled_inventory())
                {
                    return Err(removal_error());
                }
                original.auth_originals_complete = true;
            }
            RemovalUpdate::Progress(ExtensionRemovalProgress::FilesRemoved) => {
                original.files_removed = true
            }
            RemovalUpdate::Progress(ExtensionRemovalProgress::Finish) => {
                if !(original.accounts_complete
                    && original.auth_originals_complete
                    && original.files_removed)
                {
                    return Err(removal_error());
                }
                let affected = transaction
                    .execute(
                        "UPDATE brassclaw_extensions SET removed_at=COALESCE(removed_at,now()),
                         updated_at=now() WHERE tenant_id=$1 AND id=$2 AND generation=$3
                         AND activation_state='disabled'",
                        &[
                            &self.tenant_id,
                            &original.installation.installation_id().as_str(),
                            &generation.as_uuid(),
                        ],
                    )
                    .await
                    .map_err(|_| removal_error())?;
                if affected != 1 {
                    return Err(removal_error());
                }
                original.phase = ExtensionRemovalPhase::Removed;
            }
        }
        let phase = match original.phase {
            ExtensionRemovalPhase::Removing => "removing",
            ExtensionRemovalPhase::Removed => "removed",
        };
        let auth_checkpoint = original
            .auth_checkpoint
            .as_ref()
            .map(serde_json::to_value)
            .transpose()
            .map_err(|_| removal_error())?;
        let affected = transaction
            .execute(
                "UPDATE brassclaw_extension_removals SET account_cursor=$4,accounts_complete=$5,
             auth_originals_complete=$6,files_removed=$7,phase=$8,revision=revision+1,
             auth_checkpoint=$9,updated_at=now() WHERE tenant_id=$1 AND removal_id=$2 AND revision=$3",
                &[
                    &self.tenant_id,
                    &removal_id,
                    &revision,
                    &original.account_cursor,
                    &original.accounts_complete,
                    &original.auth_originals_complete,
                    &original.files_removed,
                    &phase,
                    &auth_checkpoint,
                ],
            )
            .await
            .map_err(|_| removal_error())?;
        if affected != 1 {
            return Err(removal_error());
        }
        let original = read_removal(&*transaction, &self.tenant_id, generation)
            .await?
            .ok_or_else(removal_error)?;
        transaction.commit().await.map_err(|_| removal_error())?;
        client.recycle_after_commit();
        Ok(original)
    }

    pub(super) async fn claim_removal_original(
        &self,
        request: ExtensionRemovalRequest,
    ) -> Result<ExtensionRemoval, ExtensionInstallationError> {
        // The authenticated lifecycle scope must match this composed store.
        // A generation selector never widens the configured tenant partition.
        if request.scope.tenant_id.as_str() != self.tenant_id {
            return Err(removal_error());
        }
        let client = self.pool.get().await.map_err(|_| removal_error())?;
        // Retry the selected original before looking at a reusable current id.
        // A terminal old-generation response must not touch a new installation.
        if let Some(original) = read_removal(&**client, &self.tenant_id, request.generation).await?
        {
            if original.installation.installation_id() != &request.installation_id {
                return Err(removal_error());
            }
            return Ok(original);
        }
        let mut client = brassclaw_pg::transaction_client::TransactionClient::from_client(client);
        let transaction = client.transaction().await.map_err(|_| removal_error())?;
        // Inspect only to name the serialization boundary. The row locked below
        // still establishes the actual captured incarnation; this read grants
        // no authority and cannot select a replacement generation.
        let boundary = transaction.query_opt(
            "SELECT name FROM brassclaw_extensions WHERE tenant_id=$1 AND id=$2 AND generation=$3 AND removed_at IS NULL",
            &[&self.tenant_id, &request.installation_id.as_str(), &request.generation.as_uuid()],
        ).await.map_err(|_| removal_error())?;
        let Some(boundary) = boundary else {
            // Another claimant may have finished between the first original
            // read and this statement. Its retained result precedes any current
            // installation lookup or mutation, including after reinstall.
            let original = read_removal(&*transaction, &self.tenant_id, request.generation)
                .await?
                .ok_or_else(removal_error)?;
            if original.installation.installation_id() != &request.installation_id {
                return Err(removal_error());
            }
            transaction.commit().await.map_err(|_| removal_error())?;
            client.recycle_after_commit();
            return Ok(original);
        };
        let boundary_extension =
            crate::ExtensionId::new(boundary.get::<_, String>(0)).map_err(|_| removal_error())?;
        super::generation_guard::lock_removal_boundary(
            &transaction,
            &self.tenant_id,
            &boundary_extension,
        )
        .await
        .map_err(|_| removal_error())?;
        let current = transaction
            .query_opt(
                "SELECT id,name,config,activation_state,generation FROM brassclaw_extensions
             WHERE tenant_id=$1 AND id=$2 AND generation=$3 AND removed_at IS NULL FOR UPDATE",
                &[
                    &self.tenant_id,
                    &request.installation_id.as_str(),
                    &request.generation.as_uuid(),
                ],
            )
            .await
            .map_err(|_| removal_error())?;
        // Recheck after the current-row lock: another real claimant may have
        // retained the same original while this request was waiting.
        if let Some(original) =
            read_removal(&*transaction, &self.tenant_id, request.generation).await?
        {
            if original.installation.installation_id() != &request.installation_id {
                return Err(removal_error());
            }
            transaction.commit().await.map_err(|_| removal_error())?;
            client.recycle_after_commit();
            return Ok(original);
        }
        let current = current.ok_or_else(removal_error)?;
        let config: Value = current.get("config");
        let state: String = current.get("activation_state");
        let installation = installation_from_row(current)?;
        if installation.generation() != Some(request.generation)
            || installation.extension_id() != &boundary_extension
        {
            return Err(removal_error());
        }
        let removal_id = Uuid::new_v4();
        let initiated_by = serde_json::to_value(&request.scope).map_err(|_| removal_error())?;
        transaction
            .execute(
                "INSERT INTO brassclaw_extension_removals
             (removal_id,tenant_id,installation_id,generation,extension_id,initiated_by,
              original_activation_state,original_config) VALUES($1,$2,$3,$4,$5,$6,$7,$8)",
                &[
                    &removal_id,
                    &self.tenant_id,
                    &request.installation_id.as_str(),
                    &request.generation.as_uuid(),
                    &installation.extension_id().as_str(),
                    &initiated_by,
                    &state,
                    &config,
                ],
            )
            .await
            .map_err(|_| removal_error())?;
        let changed = transaction
            .execute(
                "UPDATE brassclaw_extensions SET activation_state='disabled'
             WHERE tenant_id=$1 AND id=$2 AND generation=$3 AND removed_at IS NULL",
                &[
                    &self.tenant_id,
                    &request.installation_id.as_str(),
                    &request.generation.as_uuid(),
                ],
            )
            .await
            .map_err(|_| removal_error())?;
        if changed != 1 {
            return Err(removal_error());
        }
        let original = read_removal(&*transaction, &self.tenant_id, request.generation)
            .await?
            .ok_or_else(removal_error)?;
        transaction.commit().await.map_err(|_| removal_error())?;
        client.recycle_after_commit();
        Ok(original)
    }
}
