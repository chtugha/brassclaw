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
    #[cfg(all(feature = "postgres", feature = "skills-db"))]
    pub(crate) fn has_native_tool_auth_owner(&self) -> bool {
        let Some(owner) = &self.native_auth_owner else {
            return false;
        };
        let flows: Arc<dyn AuthFlowManager> = owner.clone();
        let accounts: Arc<dyn brassclaw_auth::CredentialAccountRecordSource> = owner.clone();
        self.custody_state == RebornAuthCustodyState::Native
            && Arc::ptr_eq(&flows, &self.flow_manager)
            && Arc::ptr_eq(&accounts, &self.credential_account_record_source)
    }

    #[cfg(all(feature = "postgres", feature = "skills-db"))]
    pub(crate) async fn capture_native_tool_installation(
        &self,
        requirement: &brassclaw_host_api::RuntimeCredentialAccountRequirement,
    ) -> Result<brassclaw_extensions::ExtensionInstallation, AuthProductError> {
        if !self.has_native_tool_auth_owner() {
            return Err(AuthProductError::BackendUnavailable);
        }
        self.extension_management
            .as_ref()
            .ok_or(AuthProductError::BackendUnavailable)?
            .selected_credential_installation(requirement)
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)
    }

    /// Live metadata eligibility for the task's original incarnation. This
    /// grants no account, secret lease or Tool permission and selects no head.
    #[cfg(all(feature = "postgres", feature = "skills-db"))]
    pub(crate) async fn check_native_tool_installation_live(
        &self,
        scope: &AuthProductScope,
        requirement: &brassclaw_host_api::RuntimeCredentialAccountRequirement,
        installation: &brassclaw_extensions::ExtensionInstallation,
    ) -> Result<(), AuthProductError> {
        if !self.has_native_tool_auth_owner()
            || installation.extension_id() != requirement.requester_extension()
        {
            return Err(AuthProductError::BackendUnavailable);
        }
        self.native_auth_owner
            .as_ref()
            .ok_or(AuthProductError::BackendUnavailable)?
            .check_selected_installation_live(scope, installation)
            .await
    }

    /// The task supplies its already captured selection and installation, not
    /// a request to choose either from current heads when a Tool later waits.
    #[cfg(all(feature = "postgres", feature = "skills-db"))]
    pub(crate) async fn prepare_native_tool_oauth_original(
        &self,
        scope: AuthProductScope,
        run: TurnRunId,
        gate: brassclaw_auth::AuthGateRef,
        setup: CredentialRequirementSetup,
        installation: &brassclaw_extensions::ExtensionInstallation,
    ) -> Result<AuthFlowRecord, AuthProductError> {
        use brassclaw_host_api::{
            RuntimeCredentialAccountSetup, RuntimeCredentialRequirementSource,
        };
        if !self.has_native_tool_auth_owner() {
            return Err(AuthProductError::BackendUnavailable);
        }
        let RuntimeCredentialRequirementSource::ProductAuthAccount {
            provider,
            setup: RuntimeCredentialAccountSetup::OAuth { scopes },
        } = &setup.requirement().requirement().source
        else {
            return Err(AuthProductError::BackendUnavailable);
        };
        let provider = AuthProviderId::new(provider.as_str())?;
        let scopes = scopes
            .iter()
            .cloned()
            .map(ProviderScope::new)
            .collect::<Result<Vec<_>, _>>()?;
        setup.verify_oauth(&scope, &provider, &scopes)?;
        let flow_id = AuthFlowId::from_uuid(scope.resource.invocation_id.as_uuid());
        let selected =
            crate::pg_auth_product_services::oauth_installation::selection(&scope, installation)?;
        let continuation = AuthContinuationRef::TurnGateResume {
            turn_run_ref: brassclaw_auth::TurnRunRef::new(run.to_string())?,
            gate_ref: gate,
        };
        if provider.as_str() == brassclaw_auth::GOOGLE_PROVIDER_ID {
            let request = GoogleSetupRequest {
                scope,
                flow_id,
                account_label: CredentialAccountLabel::new("google")?,
                requested_scopes: scopes,
                continuation,
                requirement_setup: Some(Box::new(setup)),
                update_binding: None,
                update_account_snapshot: None,
                selected_installation: Some(selected),
                deadline: OAuthSetupDeadline::GateDefault,
            };
            if let Some(original) = self
                .flow_manager
                .read_oauth_setup(&request.scope, flow_id)
                .await?
            {
                request.verify(&original.original)?;
                return Ok(original.flow);
            }
            let google = self
                .oauth_gate_registry
                .as_ref()
                .ok_or(AuthProductError::BackendUnavailable)?
                .google_provider()?;
            return Ok(self
                .native_auth_owner
                .as_ref()
                .ok_or(AuthProductError::BackendUnavailable)?
                .prepare_installed_google_original(google, request, installation)
                .await?
                .flow);
        }
        let dcr = self
            .dcr_oauth_registry
            .as_ref()
            .and_then(|registry| registry.provider(&provider))
            .ok_or(AuthProductError::BackendUnavailable)?;
        dcr.start_installed_registration(
            &self.flow_manager,
            DcrOriginalStart {
                scope,
                flow_id,
                account_label: CredentialAccountLabel::new(provider.as_str())?,
                provider_scopes: scopes,
                continuation,
                requirement_setup: Some(Box::new(setup)),
                selected_installation: Some(selected),
                update_binding: None,
                deadline: OAuthSetupDeadline::GateDefault,
            },
            installation,
        )
        .await
    }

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
