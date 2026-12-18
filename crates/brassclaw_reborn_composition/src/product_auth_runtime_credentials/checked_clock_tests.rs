#![cfg(test)]

use super::*;
use brassclaw_auth::{
    CredentialAccountLabel, CredentialAccountService, InMemoryAuthProductServices,
    NewCredentialAccount,
};
use brassclaw_host_api::{
    ExtensionId, InvocationId, ResourceScope, RuntimeCredentialAccountProviderId, SecretHandle,
    Timestamp, UserId,
};
use brassclaw_secrets::{InMemorySecretStore, SecretStore};

fn unavailable() -> Option<Timestamp> {
    None
}
fn epoch() -> Option<Timestamp> {
    brassclaw_host_api::checked_timestamp_from_system_time(std::time::UNIX_EPOCH)
}

async fn account(
    accounts: &InMemoryAuthProductServices,
    secrets: &InMemorySecretStore,
    scope: &AuthProductScope,
    label: &str,
    expiry: Option<Timestamp>,
) -> CredentialAccount {
    let handle = SecretHandle::new(label).unwrap();
    secrets
        .put_with_expiry(
            scope.resource.clone(),
            handle.clone(),
            "controlled-runtime-material".into(),
            expiry,
        )
        .await
        .unwrap();
    accounts
        .create_account(NewCredentialAccount {
            scope: scope.clone(),
            provider: AuthProviderId::new("example").unwrap(),
            label: CredentialAccountLabel::new(label).unwrap(),
            status: CredentialAccountStatus::Configured,
            ownership: CredentialOwnership::UserReusable,
            owner_extension: None,
            granted_extensions: Vec::new(),
            access_secret: Some(handle),
            access_expires_at: expiry,
            refresh_secret: None,
            scopes: Vec::new(),
        })
        .await
        .unwrap()
}

fn scope() -> AuthProductScope {
    AuthProductScope::new(
        ResourceScope::local_default(UserId::new("runtime-clock").unwrap(), InvocationId::new())
            .unwrap(),
        AuthSurface::Api,
    )
}
fn lookup(scope: &AuthProductScope) -> RuntimeCredentialAccountSelectionRequest {
    RuntimeCredentialAccountSelectionRequest::new(
        CredentialAccountSelectionRequest::new(
            scope.clone(),
            AuthProviderId::new("example").unwrap(),
        )
        .for_extension(ExtensionId::new("example-extension").unwrap()),
        scope.clone(),
        Vec::new(),
    )
}

#[tokio::test]
async fn unavailable_runtime_clock_is_backend_failure_and_recovers_the_original_account() {
    let accounts = Arc::new(InMemoryAuthProductServices::new());
    let secrets = Arc::new(InMemorySecretStore::new());
    let scope = scope();
    let original = account(
        accounts.as_ref(),
        secrets.as_ref(),
        &scope,
        "clock-original",
        Some("2100-01-01T00:00:00Z".parse().unwrap()),
    )
    .await;
    let mut selector = ProductAuthRuntimeCredentialAccountSelector::new(accounts.clone());
    selector.clock = unavailable;
    assert_eq!(
        selector
            .select_unique_configured_runtime_account(lookup(&scope))
            .await,
        Err(AuthProductError::BackendUnavailable)
    );
    selector.clock = epoch;
    assert_eq!(
        selector
            .select_unique_configured_runtime_account(lookup(&scope))
            .await
            .unwrap(),
        original
    );
    // The final resolver check also covers independently supplied selection ports.
    let mut resolver = ProductAuthRuntimeCredentialResolver::new(Arc::new(selector), secrets);
    resolver.clock = unavailable;
    let provider = RuntimeCredentialAccountProviderId::new("example").unwrap();
    let requester = ExtensionId::new("example-extension").unwrap();
    let request = || RuntimeCredentialAccountRequest {
        requirement: None,
        scope: &scope.resource,
        provider: &provider,
        provider_scopes: &[],
        requester_extension: &requester,
    };
    assert!(matches!(
        resolver.resolve_access_secret(request()).await,
        Err(CredentialStageError::Backend)
    ));
    resolver.clock = epoch;
    let selected = resolver.resolve_access_secret(request()).await.unwrap();
    assert_eq!(selected.handle, original.access_secret.clone().unwrap());
    assert_eq!(selected.access_expires_at, original.access_expires_at);
    assert_eq!(
        accounts.account_record(&scope, original.id).await.unwrap(),
        Some(original)
    );
}

#[tokio::test]
async fn runtime_candidates_share_one_observation_and_nonexpiring_accounts_need_none() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static OBSERVATIONS: AtomicUsize = AtomicUsize::new(0);
    fn once() -> Option<Timestamp> {
        (OBSERVATIONS.fetch_add(1, Ordering::SeqCst) == 0)
            .then(epoch)
            .flatten()
    }
    let accounts = Arc::new(InMemoryAuthProductServices::new());
    let secrets = InMemorySecretStore::new();
    let scope = scope();
    let expiry = Some("2100-01-01T00:00:00Z".parse().unwrap());
    account(accounts.as_ref(), &secrets, &scope, "clock-first", expiry).await;
    account(accounts.as_ref(), &secrets, &scope, "clock-second", expiry).await;
    let mut selector = ProductAuthRuntimeCredentialAccountSelector::new(accounts);
    selector.clock = once;
    OBSERVATIONS.store(0, Ordering::SeqCst);
    assert_eq!(
        selector
            .select_unique_configured_runtime_account(lookup(&scope))
            .await,
        Err(AuthProductError::AccountSelectionRequired)
    );
    assert_eq!(OBSERVATIONS.load(Ordering::SeqCst), 1);

    let accounts = Arc::new(InMemoryAuthProductServices::new());
    let original = account(accounts.as_ref(), &secrets, &scope, "without-expiry", None).await;
    let mut selector = ProductAuthRuntimeCredentialAccountSelector::new(accounts);
    selector.clock = unavailable;
    assert_eq!(
        selector
            .select_unique_configured_runtime_account(lookup(&scope))
            .await
            .unwrap(),
        original
    );
}
