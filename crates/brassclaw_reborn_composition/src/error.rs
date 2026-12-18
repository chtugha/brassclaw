use thiserror::Error;

#[derive(Debug, Error)]
pub enum RebornBuildError {
    #[cfg(feature = "postgres")]
    #[error("Catalogue Q1 database operation failed")]
    CatalogueDatabase(#[source] tokio_postgres::Error),
    #[error("native source inventory original could not be verified")]
    NativeInventoryOriginal {
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    #[error("original shipped Pure qualification remains unresolved")]
    OriginalShippedPure {
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    #[error("original Pure receipt encoder qualification failed: {diagnostic}")]
    OriginalPureEncoderQualification {
        diagnostic: String,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    #[error("original Pure case qualification containment/integrity is unresolved: {diagnostic}")]
    OriginalPureCaseQualification {
        diagnostic: String,
        #[source]
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    #[error("invalid reborn composition configuration: {reason}")]
    InvalidConfig { reason: String },
    #[error("reborn composition requires database handle for {backend}")]
    MissingDatabaseHandle { backend: &'static str },
    #[error("reborn composition requires configured production trust policy")]
    MissingProductionTrustPolicy,
    #[error("reborn composition requires resolved runtime policy")]
    MissingRuntimePolicy,
    #[error("reborn composition production trust policy must contain at least one source")]
    EmptyProductionTrustPolicy,
    #[error("reborn composition requires live turn scheduler wake notifier")]
    MissingTurnRunWakeNotifier,
    #[error(
        "reborn production composition requires a configured or keychain-resolvable secret master key"
    )]
    MissingSecretMasterKey,
    #[error("reborn planned run-profile resolver build failed: {reason}")]
    PlannedRunProfileResolver { reason: String },
    #[error("reborn composition failed production validation")]
    ProductionWiring {
        report: brassclaw_host_runtime::ProductionWiringReport,
    },
    #[error("reborn host runtime build failed")]
    HostRuntime(#[from] brassclaw_host_runtime::HostRuntimeError),
    #[error("reborn event store build failed")]
    EventStore(#[from] brassclaw_reborn_event_store::RebornEventStoreError),
    #[error("reborn secret store build failed")]
    Secret(#[from] brassclaw_secrets::SecretError),
    #[error("reborn filesystem build failed")]
    Filesystem(#[from] brassclaw_filesystem::FilesystemError),
    #[error("reborn resource governor build failed")]
    Resource(#[from] brassclaw_resources::ResourceError),
    #[error("reborn run state build failed")]
    RunState(#[from] brassclaw_run_state::RunStateError),
    #[error("reborn capability lease store build failed")]
    CapabilityLease(#[from] brassclaw_authorization::CapabilityLeaseError),
    #[error("reborn turn state build failed")]
    Turn(#[from] brassclaw_turns::TurnError),
    #[error("reborn mount view construction failed")]
    Mount(#[from] brassclaw_host_api::HostApiError),
    #[cfg(feature = "postgres")]
    #[error("content integrity check failed: {0}")]
    ContentIntegrity(#[from] crate::content_integrity::ContentIntegrityError),
}

impl From<brassclaw_host_runtime::ProductionWiringReport> for crate::RebornCompositionError {
    fn from(report: brassclaw_host_runtime::ProductionWiringReport) -> Self {
        Self::ProductionWiring { report }
    }
}

impl From<brassclaw_host_runtime::ProductionWiringReport> for RebornBuildError {
    fn from(report: brassclaw_host_runtime::ProductionWiringReport) -> Self {
        Self::ProductionWiring { report }
    }
}

impl From<crate::RebornCompositionError> for RebornBuildError {
    fn from(error: crate::RebornCompositionError) -> Self {
        match error {
            crate::RebornCompositionError::MissingSecretMasterKey => Self::MissingSecretMasterKey,
            crate::RebornCompositionError::Mount(error) => Self::Mount(error),
            crate::RebornCompositionError::Filesystem(error) => Self::Filesystem(error),
            crate::RebornCompositionError::Resource(error) => Self::Resource(error),
            crate::RebornCompositionError::RunState(error) => Self::RunState(error),
            crate::RebornCompositionError::CapabilityLease(error) => Self::CapabilityLease(error),
            crate::RebornCompositionError::Secret(error) => Self::Secret(error),
            crate::RebornCompositionError::EventStore(error) => Self::EventStore(error),
            crate::RebornCompositionError::Turn(error) => Self::Turn(error),
            crate::RebornCompositionError::RunProfile(error) => Self::PlannedRunProfileResolver {
                reason: error.to_string(),
            },
            crate::RebornCompositionError::ProductionWiring { report } => {
                Self::ProductionWiring { report }
            }
            error @ crate::RebornCompositionError::MissingTenantSandboxProcessPort
            | error @ crate::RebornCompositionError::UnexpectedTenantSandboxProcessPort { .. } => {
                Self::InvalidConfig {
                    reason: error.to_string(),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RebornBuildError;

    #[test]
    fn composition_missing_secret_master_key_stays_typed_for_facade_errors() {
        let error = RebornBuildError::from(crate::RebornCompositionError::MissingSecretMasterKey);

        assert!(matches!(error, RebornBuildError::MissingSecretMasterKey));
    }

    #[test]
    fn composition_missing_tenant_sandbox_process_port_becomes_invalid_config() {
        let error =
            RebornBuildError::from(crate::RebornCompositionError::MissingTenantSandboxProcessPort);

        assert!(
            matches!(error, RebornBuildError::InvalidConfig { reason } if reason == "production tenant-sandbox process backend requires a tenant sandbox process binding")
        );
    }

    #[test]
    fn composition_unexpected_tenant_sandbox_process_port_becomes_invalid_config() {
        let error = RebornBuildError::from(
            crate::RebornCompositionError::UnexpectedTenantSandboxProcessPort {
                process_backend: brassclaw_host_api::ProcessBackendKind::LocalHost,
            },
        );

        assert!(
            matches!(error, RebornBuildError::InvalidConfig { reason } if reason == "production runtime policy uses LocalHost but a tenant sandbox process binding was supplied")
        );
    }

    #[test]
    fn composition_run_profile_becomes_planned_run_profile_resolver() {
        let error = RebornBuildError::from(crate::RebornCompositionError::RunProfile(
            brassclaw_turns::run_profile::RunProfileRegistryError::InvalidProfile {
                reason: "broken run profile".to_string(),
            },
        ));

        assert!(
            matches!(error, RebornBuildError::PlannedRunProfileResolver { reason } if reason == "invalid run profile: broken run profile")
        );
    }
}
