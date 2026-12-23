//! PRIVATE036: existing native Auth owner, request-local access consumption.
//! The `NativeCodexSourceSupplier` is now the live call-site bridge; it is
//! constructed per-resolved-selection by `resolve_captured_provider_selection`.
use super::PgAuthProductServices;
use std::sync::Arc;

use async_trait::async_trait;
use brassclaw_auth::{CredentialAccount, CredentialAccountSnapshotRef, CredentialAccountStatus};
use brassclaw_host_api::SecretHandle;
use brassclaw_host_api::Timestamp;
use brassclaw_llm::{
    CodexHostSession, CodexHostSessionSource, LlmError, ProviderDispatchGuard,
    ProviderDispatchState, ProviderRequestFacts,
};

use crate::provider_codex_credentials::{self, AccountRead};

fn changed() -> LlmError {
    LlmError::ConfigurationChanged {
        provider: "native Codex credential".into(),
    }
}

/// A timeless captured source needs no clock. Each finite-deadline guard keeps
/// one real observation and treats its absence as technical unavailability.
fn require_access_deadlines(
    deadlines: [Option<Timestamp>; 2],
    observe: impl FnOnce() -> Option<Timestamp>,
) -> Result<(), LlmError> {
    let mut deadlines = deadlines.into_iter().flatten();
    let Some(first) = deadlines.next() else {
        return Ok(());
    };
    let now = observe().ok_or_else(changed)?;
    if first <= now || deadlines.any(|expiry| expiry <= now) {
        return Err(changed());
    }
    Ok(())
}

fn require_fresh_account(account: &CredentialAccount) -> Result<(), LlmError> {
    match account.effective_status().map_err(|_| changed())? {
        CredentialAccountStatus::Configured => Ok(()),
        CredentialAccountStatus::Expired => Err(LlmError::SessionExpired {
            provider: "openai_codex".into(),
        }),
        _ => Err(LlmError::AuthFailed {
            provider: "openai_codex".into(),
        }),
    }
}

/// Only the original token consumer constructs this immutable metadata. No
/// shared mutable credential pointer, refresh permission or secret value lives
/// here. Its account digest and encrypted reference bind the returned token.
struct SelectedAccess {
    namespace: String,
    provider_id: String,
    head_reference: String,
    api_base_url: String,
    account_reference: CredentialAccountSnapshotRef,
    access_handle: SecretHandle,
    access_reference: String,
    account_expires_at: Option<Timestamp>,
    secret_expires_at: Option<Timestamp>,
}

struct NativeCodexAccessGuard {
    owner: Arc<PgAuthProductServices>,
    selected: SelectedAccess,
    provider_guard: Arc<dyn ProviderDispatchGuard>,
}

impl std::fmt::Debug for NativeCodexAccessGuard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NativeCodexAccessGuard")
            .finish_non_exhaustive()
    }
}

impl NativeCodexAccessGuard {
    fn require_unexpired(&self) -> Result<(), LlmError> {
        require_access_deadlines(
            [
                self.selected.account_expires_at,
                self.selected.secret_expires_at,
            ],
            crate::clock::observe,
        )
    }

    async fn verify_selected_access(&self) -> Result<(), LlmError> {
        // The encrypted generation includes the secret expiry. A matching
        // reference keeps this captured expiry meaningful without decrypting
        // token material again or issuing another lease during final dispatch.
        self.require_unexpired()?;
        let mut client = self.owner.pool.get().await.map_err(|_| changed())?;
        let transaction = tokio_postgres::Client::build_transaction(&mut client)
            .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(|_| changed())?;
        let current = provider_codex_credentials::current_access(
            &transaction,
            &self.owner.secret_store,
            &self.selected.namespace,
            &self.selected.provider_id,
            &self.selected.head_reference,
            &self.selected.api_base_url,
            AccountRead::Snapshot,
        )
        .await
        .map_err(|_| changed())?;
        require_fresh_account(&current.account).map_err(|_| changed())?;
        if current.account.snapshot_ref().map_err(|_| changed())? != self.selected.account_reference
            || current.access_handle != self.selected.access_handle
            || current.access_reference != self.selected.access_reference
        {
            return Err(changed());
        }
        transaction.commit().await.map_err(|_| changed())?;
        Ok(())
    }
}

#[async_trait]
impl ProviderDispatchGuard for NativeCodexAccessGuard {
    async fn check(
        &self,
        facts: ProviderRequestFacts<'_>,
    ) -> Result<ProviderDispatchState, LlmError> {
        let state = self.provider_guard.check(facts).await?;
        // Provider reads are effect-free but may wait. Authenticate the exact
        // token generation after that await, not before an arbitrary DB wait.
        self.verify_selected_access().await?;
        self.require_unexpired()?;
        Ok(state)
    }

    async fn check_preparation(
        &self,
        facts: ProviderRequestFacts<'_>,
    ) -> Result<ProviderDispatchState, LlmError> {
        let state = self.provider_guard.check_preparation(facts).await?;
        self.verify_selected_access().await?;
        self.require_unexpired()?;
        Ok(state)
    }
}

impl PgAuthProductServices {
    /// Consume the currently published access generation for this captured
    /// login lineage. The complete source handles an eligible original refresh
    /// separately; this method never refreshes, switches login or uses files.
    pub(crate) async fn take_codex_access_session(
        self: &Arc<Self>,
        namespace: &str,
        provider_id: &str,
        head_reference: &str,
        api_base_url: &str,
        provider_guard: Arc<dyn ProviderDispatchGuard>,
    ) -> Result<CodexHostSession, LlmError> {
        let mut client = self.pool.get().await.map_err(|_| changed())?;
        let transaction = client.transaction().await.map_err(|_| changed())?;
        let current = provider_codex_credentials::current_access(
            &transaction,
            &self.secret_store,
            namespace,
            provider_id,
            head_reference,
            api_base_url,
            AccountRead::ForUpdate,
        )
        .await
        .map_err(|_| changed())?;
        require_fresh_account(&current.account)?;
        let scope = &current.account.scope.resource;
        let lease = self
            .secret_store
            .lease_once_if_record_reference_in_transaction(
                &transaction,
                scope,
                &current.access_handle,
                &current.access_reference,
            )
            .await
            .map_err(|error| match error {
                brassclaw_secrets::SecretStoreError::SecretExpired => LlmError::SessionExpired {
                    provider: "openai_codex".into(),
                },
                _ => changed(),
            })?
            .ok_or_else(changed)?;
        // Leasing may upgrade legacy storage under its row lock. Capture the
        // actual post-upgrade generation, not the pre-upgrade inspection ref.
        let access_reference = self
            .secret_store
            .inspect_record_reference_in_transaction(&transaction, scope, &current.access_handle)
            .await
            .map_err(|_| changed())?
            .ok_or_else(changed)?;
        let account_reference = current.account.snapshot_ref().map_err(|_| changed())?;
        let token = self
            .secret_store
            .consume_in_transaction(&transaction, scope, lease.id)
            .await
            .map_err(|_| changed())?;
        let selected = SelectedAccess {
            namespace: namespace.into(),
            provider_id: provider_id.into(),
            head_reference: current.registration.head_reference,
            api_base_url: api_base_url.into(),
            account_reference,
            access_handle: current.access_handle,
            access_reference,
            account_expires_at: current.account.access_expires_at,
            secret_expires_at: lease.secret_expires_at,
        };
        // No token reaches the SDK after an uncertain lease-consumption commit.
        // A final immutable guard still rechecks this exact source before send.
        transaction.commit().await.map_err(|_| changed())?;
        Ok(CodexHostSession::new(
            token,
            Arc::new(NativeCodexAccessGuard {
                owner: Arc::clone(self),
                selected,
                provider_guard,
            }),
        ))
    }
}

/// Per-selection bridge from the authenticated PG owner to the SDK's host port.
/// Constructed once per resolved Codex selection; each `session()` call consumes
/// one token generation and pins a new immutable `NativeCodexAccessGuard`.
pub(crate) struct NativeCodexSourceSupplier {
    owner: crate::auth::native_codex::NativeCodexSessionOwner,
    namespace: String,
    provider_id: String,
    head_reference: String,
    api_base_url: String,
    provider_guard: Arc<dyn ProviderDispatchGuard>,
    refresh_margin_secs: u64,
}

impl std::fmt::Debug for NativeCodexSourceSupplier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NativeCodexSourceSupplier")
            .finish_non_exhaustive()
    }
}

impl NativeCodexSourceSupplier {
    pub(crate) fn new(
        owner: crate::auth::native_codex::NativeCodexSessionOwner,
        namespace: impl Into<String>,
        provider_id: impl Into<String>,
        head_reference: impl Into<String>,
        api_base_url: impl Into<String>,
        refresh_margin_secs: u64,
        provider_guard: Arc<dyn ProviderDispatchGuard>,
    ) -> Self {
        Self {
            owner,
            namespace: namespace.into(),
            provider_id: provider_id.into(),
            head_reference: head_reference.into(),
            api_base_url: api_base_url.into(),
            provider_guard,
            refresh_margin_secs,
        }
    }
}

#[async_trait]
impl CodexHostSessionSource for NativeCodexSourceSupplier {
    async fn session(&self) -> Result<CodexHostSession, LlmError> {
        self.owner
            .auth
            .prepare_codex_access(
                &self.owner.ports,
                self.owner.settings.clone(),
                super::codex_refresh::CodexAccessSelection {
                    namespace: &self.namespace,
                    provider_id: &self.provider_id,
                    head: &self.head_reference,
                    api_base_url: &self.api_base_url,
                    margin_secs: self.refresh_margin_secs,
                },
            )
            .await?;
        self.owner
            .auth
            .take_codex_access_session(
                &self.namespace,
                &self.provider_id,
                &self.head_reference,
                &self.api_base_url,
                Arc::clone(&self.provider_guard),
            )
            .await
    }
}

#[cfg(test)]
mod temporal_tests {
    use super::*;

    #[test]
    fn captured_access_deadlines_are_lazy_single_observation_and_technical() {
        let now: Timestamp = "2026-01-01T00:00:00Z".parse().unwrap();
        let future = now.checked_add(time::SignedDuration::seconds(1)).unwrap();
        assert!(
            require_access_deadlines([None, None], || panic!("timeless source queried clock"))
                .is_ok()
        );
        let mut observations = 0;
        assert!(
            require_access_deadlines([Some(future), Some(future)], || {
                observations += 1;
                Some(now)
            })
            .is_ok()
        );
        assert_eq!(observations, 1);
        assert!(matches!(
            require_access_deadlines([Some(future), None], || None),
            Err(LlmError::ConfigurationChanged { .. })
        ));
        assert!(matches!(
            require_access_deadlines([Some(future), Some(now)], || Some(now)),
            Err(LlmError::ConfigurationChanged { .. })
        ));
    }
}
