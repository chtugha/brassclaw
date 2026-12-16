//! Native gate setup reuses the captured installation/Auth owner. Recovery is
//! performed by the provider before these first-original capture methods run.
use super::*;
use crate::oauth_dcr::{DcrOriginalStart, OAuthDcrProvider};
use crate::oauth_gate::{GoogleOAuthGateProvider, GoogleSetupRequest};
use crate::oauth_provider_client::OAuthSetupDeadline;
use brassclaw_auth::CredentialRequirementSetup;
use brassclaw_host_api::RuntimeCredentialAuthRequirement;

/// Compare offered gate correlation with an original, without reading today's
/// installation/account selection or backfilling historical absent metadata.
pub(crate) fn verify_gate_oauth_requirement(
    scope: &AuthProductScope,
    offered: Option<&RuntimeCredentialAuthRequirement>,
    original: Option<&CredentialRequirementSetup>,
    provider: &AuthProviderId,
    scopes: &[ProviderScope],
) -> Result<(), AuthProductError> {
    let Some(offered) = offered else {
        return if original.is_none() {
            Ok(())
        } else {
            Err(AuthProductError::BackendConflict)
        };
    };
    if offered.provider.as_str() != provider.as_str()
        || offered.provider_scopes.len() != scopes.len()
        || !offered
            .provider_scopes
            .iter()
            .zip(scopes)
            .all(|(a, b)| a == b.as_str())
    {
        return Err(AuthProductError::BackendConflict);
    }
    if let Some(original) = original {
        original.verify_oauth(scope, provider, scopes)?;
        if offered.requirement.as_ref() != Some(original.requirement())
            || &offered.requester_extension != original.requirement().requester_extension()
        {
            return Err(AuthProductError::BackendConflict);
        }
    }
    Ok(())
}

impl RebornProductAuthServices {
    pub(crate) fn verify_gate_flow_owner(
        &self,
        manager: &Arc<dyn AuthFlowManager>,
    ) -> Result<(), AuthProductError> {
        if !Arc::ptr_eq(manager, &self.flow_manager) {
            return Err(AuthProductError::BackendConflict);
        }
        Ok(())
    }

    async fn capture_gate_oauth_selection(
        &self,
        scope: &AuthProductScope,
        requirement: &RuntimeCredentialAuthRequirement,
    ) -> Result<
        Option<(
            CredentialRequirementSetup,
            brassclaw_extensions::ExtensionInstallation,
        )>,
        AuthProductError,
    > {
        if self.custody_state != RebornAuthCustodyState::Native {
            return Ok(None);
        }
        let declared = requirement
            .requirement
            .as_ref()
            .ok_or(AuthProductError::BackendUnavailable)?;
        if declared.requester_extension() != &requirement.requester_extension {
            return Err(AuthProductError::CrossScopeDenied);
        }
        let (setup, _) = self
            .prepare_extension_oauth_requirement(scope, declared.clone(), None)
            .await?;
        let scopes = requirement
            .provider_scopes
            .iter()
            .cloned()
            .map(ProviderScope::new)
            .collect::<Result<Vec<_>, _>>()?;
        verify_gate_oauth_requirement(
            scope,
            Some(requirement),
            Some(&setup),
            &AuthProviderId::new(requirement.provider.as_str())?,
            &scopes,
        )?;
        let installation = self
            .extension_management
            .as_ref()
            .ok_or(AuthProductError::BackendUnavailable)?
            .selected_credential_installation(setup.requirement())
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?;
        Ok(Some((setup, installation)))
    }

    pub(crate) async fn start_google_gate_original(
        &self,
        manager: &Arc<dyn AuthFlowManager>,
        provider: &GoogleOAuthGateProvider,
        request: GoogleSetupRequest,
        requirement: &RuntimeCredentialAuthRequirement,
    ) -> Result<AuthFlowRecord, AuthProductError> {
        self.verify_gate_flow_owner(manager)?;
        if !matches!(request.deadline, OAuthSetupDeadline::GateDefault)
            || !matches!(
                request.continuation,
                AuthContinuationRef::TurnGateResume { .. }
            )
            || request.requirement_setup.is_some()
            || request.selected_installation.is_some()
            || request.update_binding.is_some()
            || request.update_account_snapshot.is_some()
        {
            return Err(AuthProductError::BackendConflict);
        }
        verify_gate_oauth_requirement(
            &request.scope,
            Some(requirement),
            None,
            &AuthProviderId::new(brassclaw_auth::GOOGLE_PROVIDER_ID)?,
            &request.requested_scopes,
        )?;
        if let Some((setup, installation)) = self
            .capture_gate_oauth_selection(&request.scope, requirement)
            .await?
        {
            #[cfg(feature = "postgres")]
            {
                let mut request = request;
                request.selected_installation = Some(
                    crate::pg_auth_product_services::oauth_installation::selection(
                        &request.scope,
                        &installation,
                    )?,
                );
                request.requirement_setup = Some(Box::new(setup));
                return Ok(self
                    .native_auth_owner
                    .as_ref()
                    .ok_or(AuthProductError::BackendUnavailable)?
                    .prepare_installed_google_original(provider, request, &installation)
                    .await?
                    .flow);
            }
            #[cfg(not(feature = "postgres"))]
            {
                let _ = (setup, installation);
                return Err(AuthProductError::BackendUnavailable);
            }
        }
        let original = provider.prepare_setup_original(request).await?;
        Ok(provider
            .restore_setup_original(manager, original, None)
            .await?
            .flow)
    }

    pub(crate) async fn start_dcr_gate_original(
        &self,
        manager: &Arc<dyn AuthFlowManager>,
        provider: &OAuthDcrProvider,
        request: DcrOriginalStart,
        requirement: &RuntimeCredentialAuthRequirement,
    ) -> Result<AuthFlowRecord, AuthProductError> {
        self.verify_gate_flow_owner(manager)?;
        if !matches!(request.deadline, OAuthSetupDeadline::GateDefault)
            || !matches!(
                request.continuation,
                AuthContinuationRef::TurnGateResume { .. }
            )
            || request.requirement_setup.is_some()
            || request.selected_installation.is_some()
            || request.update_binding.is_some()
        {
            return Err(AuthProductError::BackendConflict);
        }
        verify_gate_oauth_requirement(
            &request.scope,
            Some(requirement),
            None,
            &AuthProviderId::new(provider.spec().provider_id)?,
            &request.provider_scopes,
        )?;
        if let Some((setup, installation)) = self
            .capture_gate_oauth_selection(&request.scope, requirement)
            .await?
        {
            #[cfg(feature = "postgres")]
            {
                let mut request = request;
                request.requirement_setup = Some(Box::new(setup));
                return provider
                    .start_installed_registration(manager, request, &installation)
                    .await;
            }
            #[cfg(not(feature = "postgres"))]
            {
                let _ = (setup, installation);
                return Err(AuthProductError::BackendUnavailable);
            }
        }
        provider.start_original_registration(manager, request).await
    }
}
