//! Installation-owner removal originals. These records grant no Auth authority
//! and are never public route DTOs. Callers must establish actual authenticated
//! context and settle each owning service before advancing persisted progress.
use crate::{
    ExtensionInstallation, ExtensionInstallationError, ExtensionInstallationGeneration,
    ExtensionInstallationId,
};
use brassclaw_host_api::{ResourceScope, TenantId};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

const AUTH_CHECKPOINT_FORMAT: &str = "extension-removal-auth-checkpoint/1";
const AUTH_CURSOR_BYTES: usize = 4096;
const AUTH_QUARANTINE_BOUND: usize = 100;

/// A redacted storage disposition supplied by the actual Auth cleanup owner.
/// These categories neither authorize an issuer call nor establish settlement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtensionRemovalAuthProblem {
    UnclassifiedOwner,
    UnresolvedEffect,
    IdentityConflict,
    BackendUnavailable,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExtensionRemovalAuthQuarantine {
    opaque_reference: String,
    problem: ExtensionRemovalAuthProblem,
}

impl ExtensionRemovalAuthQuarantine {
    pub fn new(
        opaque_reference: String,
        problem: ExtensionRemovalAuthProblem,
    ) -> Result<Self, ExtensionInstallationError> {
        let value = Self {
            opaque_reference,
            problem,
        };
        value.validate()?;
        Ok(value)
    }

    fn validate(&self) -> Result<(), ExtensionInstallationError> {
        if self.opaque_reference.len() != 64
            || !self
                .opaque_reference
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        {
            return Err(checkpoint_error());
        }
        Ok(())
    }

    pub fn opaque_reference(&self) -> &str {
        &self.opaque_reference
    }
    pub fn problem(&self) -> ExtensionRemovalAuthProblem {
        self.problem
    }
}

impl std::fmt::Debug for ExtensionRemovalAuthQuarantine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ExtensionRemovalAuthQuarantine([REDACTED])")
    }
}

/// Bounded progress in the existing removal original, never a public route DTO.
/// The cursor is JSON text owned and decoded by Auth's actual inventory owner;
/// this store checks only its transport bound/shape and never interprets it as
/// a secret identity or authority. Keep raw material out of this metadata.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExtensionRemovalAuthCheckpoint {
    format: String,
    cursor: Option<String>,
    quarantine: Vec<ExtensionRemovalAuthQuarantine>,
}

impl ExtensionRemovalAuthCheckpoint {
    pub fn new(
        cursor: Option<String>,
        quarantine: Vec<ExtensionRemovalAuthQuarantine>,
    ) -> Result<Self, ExtensionInstallationError> {
        let value = Self {
            format: AUTH_CHECKPOINT_FORMAT.into(),
            cursor,
            quarantine,
        };
        value.validate()?;
        Ok(value)
    }

    pub(crate) fn validate(&self) -> Result<(), ExtensionInstallationError> {
        if self.format != AUTH_CHECKPOINT_FORMAT || self.quarantine.len() > AUTH_QUARANTINE_BOUND {
            return Err(checkpoint_error());
        }
        if let Some(cursor) = &self.cursor {
            if cursor.len() > AUTH_CURSOR_BYTES {
                return Err(checkpoint_error());
            }
            // serde_json's normal recursion limit applies. A cursor is kept as
            // bounded text so storing it never recursively serializes a foreign
            // arbitrary Value graph. Only its owning Auth reader defines fields.
            let value: Value = serde_json::from_str(cursor).map_err(|_| checkpoint_error())?;
            if !value.as_object().is_some_and(|object| !object.is_empty()) {
                return Err(checkpoint_error());
            }
        }
        let mut references = std::collections::BTreeSet::new();
        for item in &self.quarantine {
            item.validate()?;
            if !references.insert(&item.opaque_reference) {
                return Err(checkpoint_error());
            }
        }
        Ok(())
    }

    pub fn cursor(&self) -> Option<&str> {
        self.cursor.as_deref()
    }
    pub fn quarantine(&self) -> &[ExtensionRemovalAuthQuarantine] {
        &self.quarantine
    }

    /// False is only absence of a stored blocker, never proof that Auth effects
    /// are settled. The existing AuthOriginalsSettled result remains required.
    pub fn has_unsettled_inventory(&self) -> bool {
        self.cursor.is_some() || !self.quarantine.is_empty()
    }
}

impl std::fmt::Debug for ExtensionRemovalAuthCheckpoint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ExtensionRemovalAuthCheckpoint([REDACTED])")
    }
}

fn checkpoint_error() -> ExtensionInstallationError {
    ExtensionInstallationError::InvalidInstallation {
        reason: "installation removal Auth checkpoint is unavailable or invalid".into(),
    }
}

/// The lifecycle owner supplies authenticated tenant/user, never request JSON.
/// The generation is an intent selector; it supplies no cleanup permission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionRemovalRequest {
    pub scope: ResourceScope,
    pub installation_id: ExtensionInstallationId,
    pub generation: ExtensionInstallationGeneration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionRemovalPhase {
    Removing,
    Removed,
}

/// A confirmed owning-service result, never a request-body permission flag.
/// Do not advance an account page while its report contains a quarantine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionRemovalProgress {
    Accounts { next_account: Option<Uuid> },
    AuthOriginalsSettled,
    FilesRemoved,
    Finish,
}

/// One retained removal original. It is not a public route DTO and must not
/// expose its original credential bindings through a lifecycle projection.
/// Original initiator and installation remain immutable when another authorized
/// request reconciles progress. Confirmation flags describe persisted results;
/// they never grant Auth authority and cannot be set from public request fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtensionRemoval {
    pub(crate) removal_id: Uuid,
    pub(crate) revision: u64,
    pub(crate) tenant_id: TenantId,
    pub(crate) initiated_by: ResourceScope,
    pub(crate) installation: ExtensionInstallation,
    pub(crate) phase: ExtensionRemovalPhase,
    pub(crate) account_cursor: Option<Uuid>,
    pub(crate) accounts_complete: bool,
    pub(crate) auth_checkpoint: Option<ExtensionRemovalAuthCheckpoint>,
    pub(crate) auth_originals_complete: bool,
    pub(crate) files_removed: bool,
}

impl ExtensionRemoval {
    pub fn removal_id(&self) -> Uuid {
        self.removal_id
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn tenant_id(&self) -> &TenantId {
        &self.tenant_id
    }
    pub fn initiated_by(&self) -> &ResourceScope {
        &self.initiated_by
    }
    pub fn installation(&self) -> &ExtensionInstallation {
        &self.installation
    }
    pub fn phase(&self) -> ExtensionRemovalPhase {
        self.phase
    }
    pub fn account_cursor(&self) -> Option<Uuid> {
        self.account_cursor
    }
    pub fn accounts_complete(&self) -> bool {
        self.accounts_complete
    }
    pub fn auth_originals_complete(&self) -> bool {
        self.auth_originals_complete
    }
    pub fn auth_checkpoint(&self) -> Option<&ExtensionRemovalAuthCheckpoint> {
        self.auth_checkpoint.as_ref()
    }
    pub fn files_removed(&self) -> bool {
        self.files_removed
    }
}
