//! One bounded phase metadata exchange under the existing installed owner's
//! physical PostgreSQL custody. Drop is not acknowledgement; the owner retains
//! an abandoned exchange until reconciliation/shutdown joins retirement.
use crate::{
    RebornBuildError, bootstrap_reply_validation::invalid,
    installed_monty_catalogue::InstalledMontyCatalogue, review_work_confirmation::ExchangeScope,
};
use brassclaw_pg::PgPool;
use uuid::Uuid;

pub(super) struct MetadataExchange<'a> {
    owner: &'a InstalledMontyCatalogue,
    scope: ExchangeScope,
    timeout: std::time::Duration,
    stage: &'static str,
    id: Uuid,
}
impl<'a> MetadataExchange<'a> {
    pub(super) fn new(
        owner: &'a InstalledMontyCatalogue,
        pool: &PgPool,
        stage: &'static str,
        id: Uuid,
    ) -> Result<Self, RebornBuildError> {
        let policy = owner
            .resource_store_settings
            .snapshot()
            .and_then(|policy| policy.validate())
            .map_err(invalid)?;
        let scope = owner
            .confirmation_io
            .register(pool, policy)
            .map_err(invalid)?;
        Ok(Self {
            owner,
            scope,
            timeout: policy.timeout,
            stage,
            id,
        })
    }
    pub(super) fn timeout(&self) -> std::time::Duration {
        self.timeout
    }
    pub(super) async fn acquire(
        &self,
    ) -> Result<crate::pg_transaction_client::TransactionClient, RebornBuildError> {
        let client = self.scope.retirement.acquire().await.map_err(invalid)?;
        self.scope
            .retirement
            .capture_backend(&client)
            .await
            .map_err(invalid)?;
        Ok(client)
    }
    pub(super) async fn finish<T>(
        self,
        result: Result<Result<T, RebornBuildError>, tokio::time::error::Elapsed>,
    ) -> Result<Result<T, RebornBuildError>, RebornBuildError> {
        self.owner
            .confirmation_io
            .joined(&self.scope.retirement)
            .await
            .map_err(invalid)?;
        Ok(result.unwrap_or_else(|_| {
            Err(invalid(format!(
                "Catalogue phase metadata I/O deadline elapsed; outcome unresolved: {} {}",
                self.stage, self.id
            )))
        }))
    }
}
