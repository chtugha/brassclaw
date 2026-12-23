use async_trait::async_trait;
use brassclaw_host_api::{ExtensionId, TenantId};
use serde::{Deserialize, Serialize};

use crate::{AuthProductError, CredentialAccountId, scope::AuthProductScope};

/// Lifecycle event that drives credential/session cleanup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SecretCleanupAction {
    Deactivate,
    Uninstall,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretCleanupRequest {
    /// Select the existing stable account owner across setup/request invocation
    /// IDs and surfaces. Keep declared thread/session restrictions. Exact flow
    /// and selected secret identities remain unchanged by this lifecycle event.
    pub scope: AuthProductScope,
    pub extension_id: ExtensionId,
    pub action: SecretCleanupAction,
}

/// Privileged extension-uninstall selection, distinct from owner-scoped auth
/// cleanup. The lifecycle owner supplies the authenticated tenant and retains
/// its removal operation before using this port. This is not a credential API
/// request and grants no caller authority by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TenantSecretCleanupPageRequest {
    pub tenant_id: TenantId,
    pub extension_id: ExtensionId,
    pub after_account: Option<CredentialAccountId>,
}

/// One existing account-list page of redacted cleanup results. A quarantine
/// must be reconciled before the lifecycle owner advances its durable cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TenantSecretCleanupPage {
    pub report: SecretCleanupReport,
    pub next_account: Option<CredentialAccountId>,
}

/// Redacted cleanup report. It carries account ids only, never secret handles or
/// backend diagnostic details.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretCleanupReport {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub revoked_accounts: Vec<CredentialAccountId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub retained_accounts: Vec<CredentialAccountId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed_grants: Vec<CredentialAccountId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quarantined_accounts: Vec<SecretCleanupQuarantine>,
}

/// Stable redacted cleanup quarantine category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SecretCleanupQuarantineReason {
    RevokeFailed,
    GrantRevokeFailed,
    TombstoneFailed,
    BackendUnavailable,
}

/// Redacted cleanup diagnostic. It names only the affected account and stable
/// failure category, never backend strings, secret handles, or host paths.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretCleanupQuarantine {
    pub account_id: CredentialAccountId,
    pub reason: SecretCleanupQuarantineReason,
}

#[async_trait]
pub trait SecretCleanupService: Send + Sync {
    async fn cleanup_for_lifecycle(
        &self,
        request: SecretCleanupRequest,
    ) -> Result<SecretCleanupReport, AuthProductError>;

    /// Revoke extension-owned accounts across all users/agents/projects in one
    /// tenant, removing this extension's grants from reusable/shared accounts
    /// without destroying those accounts or their material. Backends lacking a
    /// tenant enumeration boundary fail closed; an owner scan is not a fallback.
    async fn cleanup_tenant_uninstall_page(
        &self,
        _request: TenantSecretCleanupPageRequest,
    ) -> Result<TenantSecretCleanupPage, AuthProductError> {
        Err(AuthProductError::BackendUnavailable)
    }
}
