use std::path::PathBuf;
use std::sync::Arc;

use brassclaw_auth::{AuthProductError, CredentialAccountLabel, OAuthClientId, OAuthRedirectUri};
use brassclaw_host_api::runtime_policy::ProcessBackendKind;
use brassclaw_host_api::runtime_policy::{
    EffectiveRuntimePolicy, FilesystemBackendKind, NetworkMode, SecretMode,
};
use brassclaw_host_runtime::{SchedulerTurnRunWakeNotifier, TenantSandboxProcessPort};
use brassclaw_trust::HostTrustPolicy;

use secrecy::SecretString;

use crate::RebornProductAuthServicePorts;
use crate::google_oauth::google_provider_spec;
use crate::notion_oauth::notion_provider_spec;
use crate::oauth_dcr::OAuthDcrProviderConfig;
use crate::oauth_provider_client::HostOAuthProviderSpec;

/// Composition-time OAuth client metadata.
///
/// `RebornBuildInput` owns this seam for product/bootstrap-provided values
/// until a settings-backed source exists.
#[derive(Clone)]
pub struct OAuthClientConfig {
    pub client_id: OAuthClientId,
    pub client_secret: Option<SecretString>,
    pub redirect_uri: OAuthRedirectUri,
    pub hosted_domain_hint: Option<String>,
}

impl OAuthClientConfig {
    pub fn new(
        client_id: impl Into<String>,
        redirect_uri: impl Into<String>,
        client_secret: Option<SecretString>,
    ) -> Result<Self, AuthProductError> {
        Ok(Self {
            client_id: OAuthClientId::new(client_id)?,
            client_secret,
            redirect_uri: OAuthRedirectUri::new(redirect_uri)?,
            hosted_domain_hint: None,
        })
    }

    pub fn with_hosted_domain_hint(mut self, hosted_domain_hint: impl Into<String>) -> Self {
        self.hosted_domain_hint = Some(hosted_domain_hint.into());
        self
    }
}

impl std::fmt::Debug for OAuthClientConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OAuthClientConfig")
            .field("client_id", &self.client_id.as_str())
            .field(
                "client_secret",
                &self.client_secret.as_ref().map(|_| "[REDACTED]"),
            )
            .field("redirect_uri", &self.redirect_uri)
            .field(
                "hosted_domain_hint",
                &self.hosted_domain_hint.as_ref().map(|_| "[REDACTED]"),
            )
            .finish()
    }
}

#[derive(Debug, Clone)]
pub(crate) struct OAuthProviderBackendConfig {
    pub(crate) spec: HostOAuthProviderSpec,
    pub(crate) client: OAuthClientConfig,
}

#[derive(Debug, Clone)]
pub(crate) struct OAuthDcrProviderBackendConfig {
    pub(crate) config: OAuthDcrProviderConfig,
}

#[derive(Clone, Debug, Default)]
pub enum RebornRuntimeProcessBinding {
    #[default]
    None,
    TenantSandbox {
        process_port: Arc<TenantSandboxProcessPort>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RebornRuntimeProcessBindingError {
    MissingTenantSandboxProcessPort,
    UnexpectedTenantSandboxProcessPort { process_backend: ProcessBackendKind },
}

impl std::fmt::Display for RebornRuntimeProcessBindingError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingTenantSandboxProcessPort => formatter.write_str(
                "production tenant-sandbox process backend requires a tenant sandbox process binding",
            ),
            Self::UnexpectedTenantSandboxProcessPort { process_backend } => write!(
                formatter,
                "production runtime policy uses {process_backend:?} but a tenant sandbox process binding was supplied"
            ),
        }
    }
}

impl RebornRuntimeProcessBinding {
    pub fn none() -> Self {
        Self::default()
    }

    pub fn tenant_sandbox(process_port: Arc<TenantSandboxProcessPort>) -> Self {
        Self::TenantSandbox { process_port }
    }

    pub(crate) fn validate_for_production_policy(
        &self,
        runtime_policy: &EffectiveRuntimePolicy,
    ) -> Result<(), RebornRuntimeProcessBindingError> {
        match (runtime_policy.process_backend, self) {
            (
                ProcessBackendKind::TenantSandbox,
                RebornRuntimeProcessBinding::TenantSandbox { .. },
            ) => Ok(()),
            (ProcessBackendKind::TenantSandbox, RebornRuntimeProcessBinding::None) => {
                Err(RebornRuntimeProcessBindingError::MissingTenantSandboxProcessPort)
            }
            (_, RebornRuntimeProcessBinding::TenantSandbox { .. }) => Err(
                RebornRuntimeProcessBindingError::UnexpectedTenantSandboxProcessPort {
                    process_backend: runtime_policy.process_backend,
                },
            ),
            (_, RebornRuntimeProcessBinding::None) => Ok(()),
        }
    }
}

pub struct RebornBuildInput {
    pub(crate) owner_id: String,
    /// Tenant scope for Postgres-backed durable stores (secret store,
    /// credential broker, product-auth tables).  `None` in pure local-dev
    /// (test) builds where the filesystem backend is used instead.
    pub(crate) tenant_id: Option<String>,
    pub(crate) storage: RebornStorageInput,
    pub(crate) production_trust_policy: Option<Arc<HostTrustPolicy>>,
    pub(crate) runtime_policy: Option<EffectiveRuntimePolicy>,
    pub(crate) turn_run_wake_notifier: Option<Arc<SchedulerTurnRunWakeNotifier>>,
    pub(crate) runtime_process_binding: RebornRuntimeProcessBinding,
    pub(crate) required_runtime_backends: Vec<brassclaw_host_api::RuntimeKind>,
    pub(crate) require_runtime_http_egress: bool,
    pub(crate) product_auth_ports: Option<RebornProductAuthServicePorts>,
    pub(crate) oauth_provider_configs: Vec<OAuthProviderBackendConfig>,
    pub(crate) oauth_dcr_provider_configs: Vec<OAuthDcrProviderBackendConfig>,
    /// Tests only: mirrors the factory's hardened HTTP attachment before any
    /// Auth or Tool ports are captured. The host still executes real HTTP with
    /// the same Reqwest transport and acknowledged client-cache control.
    #[cfg(test)]
    pub(crate) http_network_fixture: Option<Arc<HttpNetworkFixture>>,
}

#[cfg(test)]
pub(crate) type HttpNetworkFixture = dyn Fn(
        &brassclaw_network::NetworkHttpRequest,
    ) -> Result<(String, Vec<std::net::IpAddr>), brassclaw_network::NetworkHttpError>
    + Send
    + Sync;

pub(crate) enum RebornStorageInput {
    Disabled,
    LocalDev {
        root: PathBuf,
        workspace_root: Option<PathBuf>,
        host_home_root: Option<PathBuf>,
    },
    #[cfg(feature = "postgres")]
    Postgres {
        pool: deadpool_postgres::Pool,
        /// Exact endpoint for dedicated runtime-owned PostgreSQL listeners.
        /// The event store continues to reuse the shared pool.
        url: brassclaw_secrets::SecretMaterial,
        /// Pre-resolved master key (takes priority over per-boot table lookup).
        #[allow(dead_code)]
        secret_master_key: Option<brassclaw_secrets::SecretMaterial>,
        /// `$BRASSCLAW_REBORN_HOME` path, used by per-boot master-key resolution
        /// to locate the raw-key file when `secret_master_key` is `None`, and by
        /// `build_reborn_runtime` to seed the system-prompt storage root on the
        /// pure-postgres path.
        reborn_home: PathBuf,
        /// Hybrid-path parity (Phase A.5 upgrade): optional override for the
        /// local-dev filesystem substrate's workspace root, which backs the
        /// `/workspace` workdir alias. `None` falls back to
        /// `reborn_home.join("db").join("workspace")` (the default hybrid
        /// substrate root). `transfer_build_input_extras` threads this into the
        /// inner `LocalDev` input so an explicit override is honored on the
        /// production hybrid path, not just on pure `LocalDev` storage.
        workspace_root: Option<PathBuf>,
        /// Hybrid-path parity (Phase A.5 upgrade): optional confirmed host-home
        /// root backing the `/host` workdir alias, required when the runtime
        /// policy uses `FilesystemBackendKind::HostWorkspaceAndHome`. Threaded
        /// into the inner `LocalDev` input by `transfer_build_input_extras`.
        host_home_root: Option<PathBuf>,
    },
}

impl RebornBuildInput {
    /// Owner id (string form). Used by the assembled runtime to mint the
    /// `UserId` actor for inbound CLI messages.
    pub fn owner_id(&self) -> &str {
        &self.owner_id
    }

    /// Override the owner id after construction.
    ///
    /// The WebChat v2 serve path uses this to pin the runtime owner to the
    /// authenticated WebUI user *after* the runtime input (and its host-access
    /// disclosure gate) has been built, so the turn-runner loop host reads
    /// thread context from the same `owners/<user>` subtree the v2 facade
    /// wrote to.
    pub fn with_owner_id(mut self, owner_id: impl Into<String>) -> Self {
        self.owner_id = owner_id.into();
        self
    }

    /// Build a disabled (no-op) input, typically used in tests that do not
    /// need a running runtime.
    pub fn disabled(owner_id: impl Into<String>) -> Self {
        Self::new(owner_id, RebornStorageInput::Disabled)
    }

    pub fn local_dev(owner_id: impl Into<String>, root: PathBuf) -> Self {
        Self::new(
            owner_id,
            RebornStorageInput::LocalDev {
                root,
                workspace_root: None,
                host_home_root: None,
            },
        )
    }

    /// Override the workspace root backing the `/workspace` workdir alias.
    ///
    /// Applies to both the pure `LocalDev` storage variant and the hybrid
    /// `Postgres` storage variant (Phase A.5 upgrade — hybrid-path parity).
    /// On the hybrid path `transfer_build_input_extras` threads this into the
    /// inner `LocalDev` substrate so the `/workspace` alias honors the override.
    pub fn with_local_dev_workspace_root(mut self, workspace_root: PathBuf) -> Self {
        match &mut self.storage {
            RebornStorageInput::LocalDev {
                workspace_root: root,
                ..
            } => {
                *root = Some(workspace_root);
            }
            #[cfg(feature = "postgres")]
            RebornStorageInput::Postgres {
                workspace_root: root,
                ..
            } => {
                *root = Some(workspace_root);
            }
            _ => {}
        }
        self
    }

    /// Override the confirmed host-home root backing the `/host` workdir alias,
    /// required when the runtime policy uses `HostWorkspaceAndHome`.
    ///
    /// Applies to both the pure `LocalDev` storage variant and the hybrid
    /// `Postgres` storage variant (Phase A.5 upgrade — hybrid-path parity).
    /// On the hybrid path `transfer_build_input_extras` threads this into the
    /// inner `LocalDev` substrate so the `/host` alias honors the override.
    pub fn with_local_dev_confirmed_host_home_root(mut self, host_home_root: PathBuf) -> Self {
        match &mut self.storage {
            RebornStorageInput::LocalDev {
                host_home_root: root,
                ..
            } => {
                *root = Some(host_home_root);
            }
            #[cfg(feature = "postgres")]
            RebornStorageInput::Postgres {
                host_home_root: root,
                ..
            } => {
                *root = Some(host_home_root);
            }
            _ => {}
        }
        self
    }

    /// Return the Postgres pool from this build input, if one is present.
    ///
    /// Returns `Some` only when the input was created via one of the
    /// `postgres*` constructors. Returns `None` for `local_dev` and `disabled`
    /// inputs. Used by the serve path to extract the pool for access-store
    /// wiring without requiring callers to match on the internal storage enum.
    #[cfg(feature = "postgres")]
    pub fn pg_pool(&self) -> Option<&deadpool_postgres::Pool> {
        match &self.storage {
            RebornStorageInput::Postgres { pool, .. } => Some(pool),
            _ => None,
        }
    }

    /// Return the `reborn_home` path from a Postgres build input, if present.
    ///
    /// Used by `build_reborn_runtime` to derive the system-prompt storage root
    /// on the pure-postgres path (no local-dev substrate).
    #[cfg(feature = "postgres")]
    pub(crate) fn pg_reborn_home(&self) -> Option<&std::path::Path> {
        match &self.storage {
            RebornStorageInput::Postgres { reborn_home, .. } => Some(reborn_home.as_path()),
            _ => None,
        }
    }

    pub fn requires_local_dev_confirmed_host_home_root(&self) -> bool {
        self.runtime_policy.as_ref().is_some_and(|policy| {
            policy.filesystem_backend == FilesystemBackendKind::HostWorkspaceAndHome
        })
    }

    pub fn grants_trusted_laptop_access(&self) -> bool {
        self.runtime_policy.as_ref().is_some_and(|policy| {
            policy.filesystem_backend == FilesystemBackendKind::HostWorkspaceAndHome
                || policy.network_mode == NetworkMode::Direct
                || policy.secret_mode == SecretMode::InheritedEnv
        })
    }

    #[cfg(feature = "postgres")]
    pub fn postgres(
        owner_id: impl Into<String>,
        pool: deadpool_postgres::Pool,
        url: brassclaw_secrets::SecretMaterial,
        secret_master_key: brassclaw_secrets::SecretMaterial,
        reborn_home: PathBuf,
    ) -> Self {
        Self::new(
            owner_id,
            RebornStorageInput::Postgres {
                pool,
                url,
                secret_master_key: Some(secret_master_key),
                reborn_home,
                workspace_root: None,
                host_home_root: None,
            },
        )
    }

    /// Build a Postgres input that resolves the master key at boot time from
    /// `brassclaw_secrets_master` using the ceremony selector (§4.4).
    ///
    /// `reborn_home` is the resolved `$BRASSCLAW_REBORN_HOME` path, required
    /// for the raw-key-on-disk ceremony to locate `.secrets-master-key`.
    #[cfg(feature = "postgres")]
    pub fn postgres_with_reborn_home(
        owner_id: impl Into<String>,
        pool: deadpool_postgres::Pool,
        url: brassclaw_secrets::SecretMaterial,
        reborn_home: PathBuf,
    ) -> Self {
        Self::new(
            owner_id,
            RebornStorageInput::Postgres {
                pool,
                url,
                secret_master_key: None,
                reborn_home,
                workspace_root: None,
                host_home_root: None,
            },
        )
    }

    /// Change an already resolved local input's persistence without rebuilding
    /// its authority, filesystem mounts, authentication or technical requirements.
    /// Existing PostgreSQL inputs (including their master-key choice) and
    /// disabled inputs must not be silently replaced by this transition.
    #[cfg(feature = "postgres")]
    pub fn into_postgres_with_reborn_home(
        mut self,
        pool: deadpool_postgres::Pool,
        url: brassclaw_secrets::SecretMaterial,
        reborn_home: PathBuf,
    ) -> Result<Self, crate::RebornBuildError> {
        if self.runtime_policy.is_none() {
            return Err(crate::RebornBuildError::MissingRuntimePolicy);
        }
        let RebornStorageInput::LocalDev {
            workspace_root,
            host_home_root,
            ..
        } = &mut self.storage
        else {
            return Err(crate::RebornBuildError::InvalidConfig {
                reason: "Postgres storage transition requires an existing LocalDev input".into(),
            });
        };
        self.storage = RebornStorageInput::Postgres {
            pool,
            url,
            secret_master_key: None,
            reborn_home,
            workspace_root: workspace_root.take(),
            host_home_root: host_home_root.take(),
        };
        Ok(self)
    }

    pub fn with_required_runtime_backends(
        mut self,
        backends: impl IntoIterator<Item = brassclaw_host_api::RuntimeKind>,
    ) -> Self {
        self.required_runtime_backends = backends.into_iter().collect();
        self
    }

    pub fn with_production_trust_policy(mut self, policy: Arc<HostTrustPolicy>) -> Self {
        self.production_trust_policy = Some(policy);
        self
    }

    pub fn with_runtime_policy(mut self, policy: EffectiveRuntimePolicy) -> Self {
        self.runtime_policy = Some(policy);
        self
    }

    pub fn runtime_policy(&self) -> Option<&EffectiveRuntimePolicy> {
        self.runtime_policy.as_ref()
    }

    pub fn with_turn_run_wake_notifier(
        mut self,
        notifier: Arc<SchedulerTurnRunWakeNotifier>,
    ) -> Self {
        self.turn_run_wake_notifier = Some(notifier);
        self
    }

    pub fn with_runtime_process_binding(mut self, binding: RebornRuntimeProcessBinding) -> Self {
        self.runtime_process_binding = binding;
        self
    }

    pub fn require_runtime_http_egress(mut self) -> Self {
        self.require_runtime_http_egress = true;
        self
    }

    /// Inject Reborn-native product-auth service ports.
    ///
    /// Production callers should provide durable implementations here. The
    /// composition root attaches the turn-continuation dispatcher after it has
    /// composed the profile's [`brassclaw_turns::TurnCoordinator`], so OAuth
    /// continuations cannot accidentally bypass the active coordinator.
    pub fn with_product_auth_ports(mut self, ports: RebornProductAuthServicePorts) -> Self {
        self.product_auth_ports = Some(ports);
        self
    }

    /// Record product/bootstrap-provided Google OAuth metadata on the build input.
    ///
    /// `RebornBuildInput` owns this composition seam until a settings-backed
    /// source exists.
    pub fn with_google_oauth_backend(mut self, config: OAuthClientConfig) -> Self {
        self.push_oauth_provider_config(google_provider_spec(), config);
        self
    }

    /// Record product/bootstrap-provided Notion MCP OAuth metadata on the build input.
    ///
    /// This keeps Notion OAuth in the Reborn product-auth provider path; callers
    /// that use dynamic client registration can pass the client metadata they
    /// registered for this host callback URL.
    pub fn with_notion_oauth_backend(mut self, config: OAuthClientConfig) -> Self {
        self.push_oauth_provider_config(notion_provider_spec(), config);
        self
    }

    /// Enable Dynamic Client Registration for the bundled Notion MCP OAuth provider.
    ///
    /// Callers provide the public origin that serves the Reborn product-auth
    /// callback route. Local loopback HTTP origins are accepted; non-loopback
    /// deployments must use HTTPS.
    pub fn with_notion_dcr_oauth_backend(
        mut self,
        callback_origin: impl Into<String>,
        client_name: impl Into<String>,
    ) -> Result<Self, brassclaw_auth::AuthProductError> {
        self.push_oauth_dcr_provider_config(OAuthDcrProviderConfig {
            spec: notion_provider_spec(),
            callback_origin: callback_origin.into(),
            client_name: client_name.into(),
            account_label: CredentialAccountLabel::new("notion")?,
            scopes: Vec::new(),
        });
        Ok(self)
    }

    fn push_oauth_provider_config(
        &mut self,
        spec: HostOAuthProviderSpec,
        client: OAuthClientConfig,
    ) {
        if let Some(existing) = self
            .oauth_provider_configs
            .iter_mut()
            .find(|existing| existing.spec.provider_id == spec.provider_id)
        {
            existing.spec = spec;
            existing.client = client;
            return;
        }
        self.oauth_provider_configs
            .push(OAuthProviderBackendConfig { spec, client });
    }

    fn push_oauth_dcr_provider_config(&mut self, config: OAuthDcrProviderConfig) {
        if let Some(existing) = self
            .oauth_dcr_provider_configs
            .iter_mut()
            .find(|existing| existing.config.spec.provider_id == config.spec.provider_id)
        {
            existing.config = config;
            return;
        }
        self.oauth_dcr_provider_configs
            .push(OAuthDcrProviderBackendConfig { config });
    }

    /// Set the tenant identifier for Postgres-backed durable stores.
    ///
    /// When present on a `local_dev` build input that also carries a PG pool
    /// (the hybrid serve path), `build_local_dev` uses `PgCredentialBroker`
    /// and `PgAuthProductServices` instead of `FilesystemAuthProductServices`.
    pub fn with_tenant_id(mut self, tenant_id: impl Into<String>) -> Self {
        self.tenant_id = Some(tenant_id.into());
        self
    }

    fn new(owner_id: impl Into<String>, storage: RebornStorageInput) -> Self {
        Self {
            owner_id: owner_id.into(),
            tenant_id: None,
            storage,
            production_trust_policy: None,
            runtime_policy: None,
            turn_run_wake_notifier: None,
            runtime_process_binding: RebornRuntimeProcessBinding::default(),
            required_runtime_backends: Vec::new(),
            require_runtime_http_egress: false,
            product_auth_ports: None,
            oauth_provider_configs: Vec::new(),
            oauth_dcr_provider_configs: Vec::new(),
            #[cfg(test)]
            http_network_fixture: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use brassclaw_auth::InMemoryAuthProductServices;

    use super::*;

    #[test]
    fn with_product_auth_ports_records_injected_ports() {
        let product_auth = RebornProductAuthServicePorts::from_shared(Arc::new(
            InMemoryAuthProductServices::new(),
        ));

        let input =
            RebornBuildInput::disabled("test-owner").with_product_auth_ports(product_auth.clone());

        assert!(input.product_auth_ports.is_some());
    }

    #[cfg(feature = "postgres")]
    #[test]
    fn postgres_transition_preserves_resolved_local_contract() {
        use crate::{RebornLocalRuntimeProfileOptions, local_runtime_build_input_for_profile};
        use brassclaw_host_api::{RuntimeKind, runtime_policy::RuntimeProfile};

        // Building a real lazy pool exercises the data transition only. No
        // connection or database behavior is claimed by this test.
        let pool = brassclaw_pg::pool::build_pool("postgresql://unused@127.0.0.1:1/unused")
            .expect("unconnected pool");
        for profile in [
            RuntimeProfile::Full,
            RuntimeProfile::LocalYolo,
            RuntimeProfile::LocalSafe,
        ] {
            let root = PathBuf::from("explicit-local-root");
            let workspace = root.join("chosen-workspace");
            let home = root.join("confirmed-home");
            let oauth = OAuthClientConfig::new(
                "explicit-client",
                "http://localhost:8123/oauth/callback",
                Some(SecretString::from("explicit-secret")),
            )
            .expect("OAuth metadata")
            .with_hosted_domain_hint("example.test");
            let mut input = local_runtime_build_input_for_profile(
                profile,
                "original-owner",
                root,
                RebornLocalRuntimeProfileOptions {
                    confirm_host_access: profile == RuntimeProfile::LocalYolo,
                },
            )
            .expect("resolved policy")
            .with_local_dev_workspace_root(workspace.clone())
            .with_tenant_id("original-tenant")
            .with_google_oauth_backend(oauth)
            .with_required_runtime_backends([RuntimeKind::Mcp, RuntimeKind::FirstParty])
            .require_runtime_http_egress();
            if profile != RuntimeProfile::LocalSafe {
                input = input.with_local_dev_confirmed_host_home_root(home.clone());
            }
            let policy = input.runtime_policy.clone();
            let reborn_home = PathBuf::from("explicit-reborn-home");
            let input = input
                .into_postgres_with_reborn_home(
                    pool.clone(),
                    SecretString::from("postgresql://unused@127.0.0.1:1/unused"),
                    reborn_home.clone(),
                )
                .expect("storage transition");
            assert_eq!(input.runtime_policy, policy);
            assert_eq!(input.owner_id, "original-owner");
            assert_eq!(input.tenant_id.as_deref(), Some("original-tenant"));
            assert_eq!(
                input.required_runtime_backends,
                [RuntimeKind::Mcp, RuntimeKind::FirstParty]
            );
            assert!(input.require_runtime_http_egress);
            assert_eq!(input.oauth_provider_configs.len(), 1);
            let retained = &input.oauth_provider_configs[0];
            assert_eq!(
                retained.spec.provider_id,
                google_provider_spec().provider_id
            );
            assert_eq!(retained.client.client_id.as_str(), "explicit-client");
            assert_eq!(
                retained.client.redirect_uri.as_str(),
                "http://localhost:8123/oauth/callback"
            );
            assert_eq!(
                retained.client.hosted_domain_hint.as_deref(),
                Some("example.test")
            );
            assert!(retained.client.client_secret.is_some());
            let RebornStorageInput::Postgres {
                workspace_root,
                host_home_root,
                reborn_home: actual_home,
                secret_master_key,
                ..
            } = &input.storage
            else {
                panic!("actual Postgres input required")
            };
            assert_eq!(workspace_root.as_ref(), Some(&workspace));
            assert_eq!(
                host_home_root.as_ref(),
                (profile != RuntimeProfile::LocalSafe).then_some(&home)
            );
            assert_eq!(actual_home, &reborn_home);
            assert!(secret_master_key.is_none());
            let input = input.with_tenant_id("cli-runtime-tenant");
            assert_eq!(input.tenant_id.as_deref(), Some("cli-runtime-tenant"));
            assert_eq!(input.owner_id, "original-owner");
        }
    }

    #[cfg(feature = "postgres")]
    #[test]
    fn postgres_transition_rejects_missing_policy_and_nonlocal_storage() {
        let url = "postgresql://unused@127.0.0.1:1/unused";
        let pool = brassclaw_pg::pool::build_pool(url).expect("unconnected pool");
        let missing = RebornBuildInput::local_dev("owner", PathBuf::from("local"))
            .into_postgres_with_reborn_home(
                pool.clone(),
                SecretString::from(url),
                PathBuf::from("pg"),
            );
        assert!(matches!(
            missing,
            Err(crate::RebornBuildError::MissingRuntimePolicy)
        ));
        let policy = crate::local_dev_runtime_policy().expect("resolved policy");
        for input in [
            RebornBuildInput::disabled("owner").with_runtime_policy(policy.clone()),
            RebornBuildInput::postgres(
                "owner",
                pool.clone(),
                SecretString::from(url),
                SecretString::from("existing-master-key"),
                PathBuf::from("existing-home"),
            )
            .with_runtime_policy(policy.clone()),
        ] {
            assert!(matches!(
                input.into_postgres_with_reborn_home(
                    pool.clone(),
                    SecretString::from(url),
                    PathBuf::from("replacement")
                ),
                Err(crate::RebornBuildError::InvalidConfig { .. })
            ));
        }
    }
}
