//! Nonmaterial revocation custody in the existing DCR action. Only a concrete
//! lifecycle owner can authenticate the removal/account/secret receipts.
use crate::{
    AuthFlowCustody, AuthFlowRecord, AuthFlowStatus, AuthProductError, CredentialAccountId,
    CredentialOwnership, DcrCleanupReason, DcrCleanupState, DcrRegistrationAction,
    DcrRegistrationOriginal, DcrRegistrationState, Timestamp,
};
use brassclaw_host_api::{ExtensionId, TenantId};
use serde::{Deserialize, Serialize};

/// A retained owning-service result, never a request-body permission flag.
/// The native writer computes the receipt digest from its authenticated account
/// cleanup original. No caller-supplied digest can create this stored result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DcrUninstallCleanup {
    pub format: String,
    pub tenant_id: TenantId,
    pub removal_id: uuid::Uuid,
    /// The removal intent's incarnation, not reconstructed setup provenance.
    pub removal_generation: uuid::Uuid,
    pub extension_id: ExtensionId,
    pub account_id: CredentialAccountId,
    pub account_revision: u64,
    pub account_cleanup_sha256: String,
}

impl AuthFlowCustody {
    fn verify_uninstall_account(
        &self,
        flow: &AuthFlowRecord,
        action: &DcrRegistrationAction,
        selected: &DcrUninstallCleanup,
    ) -> Result<(), AuthProductError> {
        if selected.format != "dcr-uninstall-cleanup/1"
            || selected.tenant_id != flow.scope.resource.tenant_id
            || selected.removal_id.is_nil()
            || selected.removal_generation.is_nil()
            || selected.account_revision == 0
            || selected.account_cleanup_sha256.len() != 64
            || !selected
                .account_cleanup_sha256
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
            || flow.status != AuthFlowStatus::Completed
            || flow.credential_account_id != Some(selected.account_id)
            || !matches!(
                action.outcome,
                crate::DcrRegistrationOutcome::Returned {
                    status: 200..=299,
                    ..
                }
            )
            || !matches!(action.publication, crate::DcrChallengePublication::Ready(_))
            || matches!(action.cleanup, DcrCleanupState::NotRegistered { .. })
        {
            return Err(AuthProductError::BackendConflict);
        }
        action.original.verify_flow(flow)?;
        let callback = self
            .oauth_callback
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        let callback_state = self
            .original_state(flow, &callback.original.reference())?
            .ok_or(AuthProductError::BackendConflict)?;
        callback_state.completed_flow()?;
        let account = callback
            .published_account
            .as_ref()
            .ok_or(AuthProductError::BackendConflict)?;
        if account.id != selected.account_id
            || account.provider != action.original.provider
            || account.ownership != CredentialOwnership::ExtensionOwned
            || account.owner_extension.as_ref() != Some(&selected.extension_id)
            || account.scope != flow.scope
        {
            return Err(AuthProductError::CrossScopeDenied);
        }
        Ok(())
    }

    pub(crate) fn verify_dcr_uninstall_cleanup(
        &self,
        flow: &AuthFlowRecord,
        action: &DcrRegistrationAction,
    ) -> Result<(), AuthProductError> {
        match &action.uninstall_cleanup {
            Some(selected) if action.cleanup.reason() == Some(DcrCleanupReason::Uninstalled) => {
                self.verify_uninstall_account(flow, action, selected)
            }
            None if action.cleanup.reason() != Some(DcrCleanupReason::Uninstalled) => Ok(()),
            _ => Err(AuthProductError::BackendConflict),
        }
    }

    /// The concrete store must verify the actual retained removal, current
    /// revoked account and confirmed encrypted closures in one transaction.
    /// This transition records that result without changing the completed flow
    /// or claiming any provider call. Existing callers cannot bypass retention.
    pub fn require_dcr_uninstall_cleanup(
        &mut self,
        flow: &AuthFlowRecord,
        original: &DcrRegistrationOriginal,
        selected: DcrUninstallCleanup,
        now: Timestamp,
    ) -> Result<DcrRegistrationState, AuthProductError> {
        let before = self
            .dcr_original_state(flow, original)?
            .ok_or(AuthProductError::BackendConflict)?;
        if let Some(retained) = &before.action.uninstall_cleanup {
            return if retained == &selected {
                Ok(before)
            } else {
                Err(AuthProductError::BackendConflict)
            };
        }
        self.verify_uninstall_account(flow, &before.action, &selected)?;
        if before.action.cleanup != DcrCleanupState::Retained || before.action.retirement.is_some()
        {
            return Err(AuthProductError::BackendConflict);
        }
        let mut action = before.action;
        action.uninstall_cleanup = Some(selected);
        action.cleanup = DcrCleanupState::Required {
            reason: DcrCleanupReason::Uninstalled,
            requested_at: now,
        };
        action.updated_at = now;
        self.dcr_registration = Some(action);
        self.dcr_original_state(flow, original)?
            .ok_or(AuthProductError::BackendConflict)
    }
}
