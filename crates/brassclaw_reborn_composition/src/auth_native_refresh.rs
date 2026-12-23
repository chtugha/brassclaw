//! Private attachment to the existing shared account service. The actual
//! factory Auth owner and provider view are retained together; no lower port or
//! serialized request can construct this attachment.
use super::*;

struct NativeRefreshOwner {
    owner: Arc<crate::pg_auth_product_services::PgAuthProductServices>,
    provider: Option<crate::product_auth_providers::NativeOAuthProviderClient>,
}
pub(super) fn original_owner(
    owner: Arc<crate::pg_auth_product_services::PgAuthProductServices>,
    provider: Option<crate::product_auth_providers::NativeOAuthProviderClient>,
) -> Arc<dyn brassclaw_auth::CredentialRefreshOriginalOwner> {
    Arc::new(NativeRefreshOwner { owner, provider })
}
#[async_trait]
impl brassclaw_auth::CredentialRefreshOriginalOwner for NativeRefreshOwner {
    async fn account_for_refresh(
        &self,
        request: &CredentialRefreshRequest,
    ) -> Result<brassclaw_auth::CredentialAccount, AuthProductError> {
        let account = self.owner.read_refresh_account(request).await?;
        if !account.matches_refresh_scope(&request.scope)
            || account.provider != request.provider
            || !account.is_authorized_for_requester(request.requester_extension.as_ref())
        {
            return Err(AuthProductError::CrossScopeDenied);
        }
        // Recovery still needs the actual account after expiry or revocation.
        // Fresh admission independently validates status and exact snapshots.
        Ok(account)
    }

    async fn read_original(
        &self,
        request: &CredentialRefreshRequest,
    ) -> Result<Option<brassclaw_auth::CredentialRefreshAction>, AuthProductError> {
        self.owner.recover_native_refresh(request).await
    }
    async fn try_refresh(
        &self,
        request: &CredentialRefreshRequest,
        expected: &brassclaw_auth::CredentialAccount,
    ) -> Result<Option<brassclaw_auth::CredentialRefreshAction>, AuthProductError> {
        self.owner
            .try_native_refresh(request, expected, self.provider.as_ref())
            .await
    }
}
