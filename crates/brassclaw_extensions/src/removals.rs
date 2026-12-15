//! Installation-owner removal originals. These records grant no Auth authority
//! and are never public route DTOs. Callers must establish actual authenticated
//! context and settle each owning service before advancing persisted progress.
use crate::{ExtensionInstallation, ExtensionInstallationGeneration, ExtensionInstallationId};
use brassclaw_host_api::{ResourceScope, TenantId};
use uuid::Uuid;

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
    pub fn files_removed(&self) -> bool {
        self.files_removed
    }
}
