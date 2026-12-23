#![cfg(test)]

//! Actual managed Google account -> refresh journal -> installation fences.
//! Returned issuer material is controlled input; no external Google I/O claim.
use super::*;
use brassclaw_auth::{
    CredentialRefreshAction, CredentialRefreshAdmission, CredentialRefreshCompletion,
    CredentialRefreshOriginal, CredentialRefreshOutcome, CredentialRefreshPrepared,
    CredentialRefreshPublication, CredentialRefreshRequest, CredentialRefreshStopReason,
    OAuthProviderRefresh, OAuthProviderRefreshPreparation, OAuthRefreshSource,
};

impl Fixture {
    pub(super) async fn refreshable_owned() -> (Self, CredentialAccount) {
        let mut f = Self::new().await;
        let account = f
            .auth
            .create_account(NewCredentialAccount {
                scope: f.request.scope.clone(),
                provider: AuthProviderId::new("google").unwrap(),
                label: f.request.account_label.clone(),
                status: CredentialAccountStatus::Missing,
                ownership: CredentialOwnership::ExtensionOwned,
                owner_extension: Some(f.installation.extension_id().clone()),
                granted_extensions: vec![],
                access_secret: None,
                access_expires_at: None,
                refresh_secret: None,
                scopes: vec![],
            })
            .await
            .unwrap();
        f.request.update_binding = Some(
            brassclaw_auth::CredentialAccountUpdateBinding::from_projection(
                &account.projection().unwrap(),
            ),
        );
        f.request.update_account_snapshot = Some(account.clone());
        let setup = f.setup(f.request.clone()).await.unwrap();
        let OAuthCallbackAdmission::Dispatch(dispatched) = f
            .auth
            .claim_oauth_callback(&f.request.scope, Self::callback(&setup.original))
            .await
            .unwrap()
        else {
            panic!("first managed callback dispatch");
        };
        let mut returned = f.returned(&dispatched).await;
        f.auth
            .secret_store
            .put(
                account.scope.resource.clone(),
                dispatched.action.destinations.refresh_secret.clone(),
                "controlled-managed-refresh-input".into(),
            )
            .await
            .unwrap();
        let ProviderCallbackOutcome::Authorized { exchange } = &mut returned.outcome else {
            panic!("controlled issuer return");
        };
        exchange.refresh_secret = Some(dispatched.action.destinations.refresh_secret.clone());
        let published = f
            .auth
            .complete_oauth_callback(&f.request.scope, returned)
            .await
            .unwrap();
        assert_eq!(published.credential_account_id, Some(account.id));
        let account = f
            .auth
            .read_account(&f.request.scope, account.id)
            .await
            .unwrap()
            .unwrap()
            .0;
        assert!(account.refresh_secret.is_some());
        assert!(
            f.account_json(account.id)
                .await
                .get("auth_installation_origin")
                .is_some()
        );
        (f, account)
    }

    fn refresh_request(&self, account: &CredentialAccount) -> CredentialRefreshRequest {
        CredentialRefreshRequest::new(
            self.request.scope.clone(),
            account.provider.clone(),
            account.id,
        )
        .for_extension(self.installation.extension_id().clone())
    }

    async fn prepare_refresh(
        &self,
        account: &CredentialAccount,
        request: &CredentialRefreshRequest,
    ) -> CredentialRefreshPrepared {
        let handle = account.refresh_secret.as_ref().unwrap();
        CredentialRefreshPrepared {
            original: CredentialRefreshOriginal::from(request),
            expected_account: account.clone(),
            preparation: Some(OAuthProviderRefreshPreparation {
                destinations: OAuthTokenDestinations {
                    access_secret: SecretHandle::new(format!(
                        "managed-refresh-access-{}",
                        request.id
                    ))
                    .unwrap(),
                    refresh_secret: SecretHandle::new(format!(
                        "managed-refresh-next-{}",
                        request.id
                    ))
                    .unwrap(),
                },
                source: OAuthRefreshSource {
                    scope: account.scope.resource.clone(),
                    handle: handle.clone(),
                    record_reference: self
                        .auth
                        .secret_store
                        .record_reference(&account.scope.resource, handle)
                        .await
                        .unwrap()
                        .unwrap(),
                },
            }),
        }
    }

    async fn admit_refresh(&self, account: &CredentialAccount) -> CredentialRefreshAction {
        let request = self.refresh_request(account);
        let admission = self
            .auth
            .begin_refresh_action(self.prepare_refresh(account, &request).await)
            .await
            .unwrap();
        match admission {
            CredentialRefreshAdmission::Dispatch(action) => action,
            other => panic!("one original dispatch: {other:?}"),
        }
    }

    async fn returned_refresh(
        &self,
        action: &CredentialRefreshAction,
    ) -> CredentialRefreshCompletion {
        let access = action.destinations.as_ref().unwrap().access_secret.clone();
        self.auth
            .secret_store
            .put(
                action.original.scope.resource.clone(),
                access.clone(),
                "controlled-managed-refresh-return".into(),
            )
            .await
            .unwrap();
        CredentialRefreshCompletion {
            dispatched: action.clone(),
            outcome: CredentialRefreshOutcome::Returned(OAuthProviderRefresh {
                provider: action.original.provider.clone(),
                access_secret: access,
                access_expires_at: None,
                refresh_secret: None,
                scopes: action.expected_account.scopes.clone(),
            }),
        }
    }

    pub(super) async fn account_json(&self, id: CredentialAccountId) -> serde_json::Value {
        self.native
            .pool
            .get()
            .await
            .unwrap()
            .query_one(
                "SELECT data FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2",
                &[
                    &self.request.scope.resource.tenant_id.as_str(),
                    &id.to_string(),
                ],
            )
            .await
            .unwrap()
            .get(0)
    }

    async fn refresh_json(&self, action: &CredentialRefreshAction) -> serde_json::Value {
        self.native.pool.get().await.unwrap().query_one(
            "SELECT data FROM brassclaw_product_auth_refreshes WHERE tenant_id=$1 AND scope_ref=$2 AND id=$3",
            &[&action.original.scope.resource.tenant_id.as_str(), &action.original.scope_ref().unwrap(), &action.original.id.to_string()],
        ).await.unwrap().get(0)
    }

    fn removal_request(&self) -> ExtensionRemovalRequest {
        ExtensionRemovalRequest {
            scope: self.request.scope.resource.clone(),
            installation_id: self.installation.installation_id().clone(),
            generation: self.installation.generation().unwrap(),
        }
    }
}

#[tokio::test]
async fn managed_refresh_retains_late_return_and_supersedes_after_revocation_during_removal() {
    let (f, account) = Fixture::refreshable_owned().await;
    assert_managed_refresh_retains_late_return_and_supersedes_after_revocation_during_removal(
        f, account,
    )
    .await;
}

async fn assert_managed_refresh_retains_late_return_and_supersedes_after_revocation_during_removal(
    f: Fixture,
    account: CredentialAccount,
) {
    let original_account = f.account_json(account.id).await;
    let action = f.admit_refresh(&account).await;
    let request = action.original.request();
    let original_journal = f.refresh_json(&action).await;
    let origin = original_account["auth_installation_origin"].clone();
    assert_eq!(original_journal["auth_installation_origin"], origin);
    assert!(
        serde_json::to_value(&action)
            .unwrap()
            .get("auth_installation_origin")
            .is_none()
    );
    f.remove().await;
    let completion = f.returned_refresh(&action).await;
    let outcome = completion.outcome.clone();
    assert!(matches!(
        f.auth.complete_refresh_action(completion).await,
        Err(AuthProductError::BackendUnavailable)
    ));
    let retained = f.auth.read_refresh_action(&request).await.unwrap().unwrap();
    assert_eq!(retained.outcome, outcome);
    assert_eq!(retained.publication, CredentialRefreshPublication::Pending);
    assert!(retained.published_account.is_none());
    assert_eq!(f.account_json(account.id).await, original_account);
    assert_eq!(
        f.refresh_json(&action).await["auth_installation_origin"],
        origin
    );
    let repeated = f
        .auth
        .begin_refresh_action(f.prepare_refresh(&account, &request).await)
        .await
        .unwrap();
    assert!(matches!(repeated, CredentialRefreshAdmission::Original(a) if a==retained));
    let fresh = f.refresh_request(&account);
    assert!(matches!(
        f.auth
            .begin_refresh_action(f.prepare_refresh(&account, &fresh).await)
            .await,
        Err(AuthProductError::BackendUnavailable)
    ));
    let count: i64 = f
        .native
        .pool
        .get()
        .await
        .unwrap()
        .query_one(
            "SELECT count(*) FROM brassclaw_product_auth_refreshes WHERE tenant_id=$1",
            &[&request.scope.resource.tenant_id.as_str()],
        )
        .await
        .unwrap()
        .get(0);
    assert_eq!(count, 1);
    // Superseded metadata must remain settleable after revocation. This is not
    // a claim that the public uninstall has settled all private returned bytes.
    let revoked = f
        .auth
        .update_status(
            &f.request.scope,
            account.id,
            CredentialAccountStatus::Revoked,
        )
        .await
        .unwrap();
    let settled = f
        .auth
        .reconcile_refresh_action(&request)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        settled.publication,
        CredentialRefreshPublication::Superseded
    );
    assert_eq!(settled.outcome, outcome);
    assert!(settled.published_account.is_none());
    assert_eq!(
        f.auth
            .read_account(&f.request.scope, account.id)
            .await
            .unwrap()
            .unwrap()
            .0,
        revoked
    );
    assert_eq!(
        f.refresh_json(&action).await["auth_installation_origin"],
        origin
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn managed_refresh_publication_holds_installation_until_account_and_receipt_commit() {
    let (f, account) = Fixture::refreshable_owned().await;
    assert_managed_refresh_publication_holds_installation_until_account_and_receipt_commit(
        f, account,
    )
    .await;
}

async fn assert_managed_refresh_publication_holds_installation_until_account_and_receipt_commit(
    f: Fixture,
    account: CredentialAccount,
) {
    let origin = f.account_json(account.id).await["auth_installation_origin"].clone();
    let action = f.admit_refresh(&account).await;
    let completion = f.returned_refresh(&action).await;
    let mut result_client = f.native.pool.get().await.unwrap();
    let result_tx = result_client.transaction().await.unwrap();
    f.auth
        .record_refresh_result_in_transaction(&result_tx, completion)
        .await
        .unwrap();
    result_tx.commit().await.unwrap();
    drop(result_client);
    let mut client = f.native.pool.get().await.unwrap();
    let transaction = client.transaction().await.unwrap();
    let pid: i32 = transaction
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    let (published, changed) = f
        .auth
        .reconcile_refresh_action_in_transaction(&transaction, &action.original)
        .await
        .unwrap();
    assert!(changed);
    let published = published.unwrap();
    assert!(published.receipt().unwrap().confirmed_refresh());
    let store = f.installations.clone();
    let removal_request = f.removal_request();
    let removal = tokio::spawn(async move { store.claim_removal(removal_request).await });
    waiting_on(&f.native.pool, pid).await;
    assert!(!removal.is_finished());
    transaction.commit().await.unwrap();
    removal.await.unwrap().unwrap();
    let current = f.account_json(account.id).await;
    assert_eq!(current["auth_installation_origin"], origin);
    assert_eq!(
        f.refresh_json(&action).await["auth_installation_origin"],
        origin
    );
    assert_eq!(
        f.auth
            .reconcile_refresh_action(&action.original.request())
            .await
            .unwrap(),
        Some(published)
    );
    assert_eq!(f.account_json(account.id).await, current);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn managed_refresh_admission_commits_original_before_removal_can_claim() {
    let (f, account) = Fixture::refreshable_owned().await;
    assert_managed_refresh_admission_commits_original_before_removal_can_claim(f, account).await;
}

async fn assert_managed_refresh_admission_commits_original_before_removal_can_claim(
    f: Fixture,
    account: CredentialAccount,
) {
    let request = f.refresh_request(&account);
    let prepared = f.prepare_refresh(&account, &request).await;
    let observer = f.native.pool.get().await.unwrap();
    let pid: i32 = observer
        .query_one("SELECT pg_backend_pid()", &[])
        .await
        .unwrap()
        .get(0);
    observer.batch_execute("SELECT pg_advisory_lock(1295003); CREATE FUNCTION hold_installed_refresh_admission() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM pg_advisory_xact_lock(1295003); RETURN NEW; END $$; CREATE TRIGGER hold_installed_refresh_admission BEFORE INSERT ON brassclaw_product_auth_refreshes FOR EACH ROW EXECUTE FUNCTION hold_installed_refresh_admission();").await.unwrap();
    let auth = f.auth.clone();
    let admission = tokio::spawn(async move { auth.begin_refresh_action(prepared).await });
    let admission_pid = waiting_on(&f.native.pool, pid).await;
    let store = f.installations.clone();
    let removal_request = f.removal_request();
    let removal = tokio::spawn(async move { store.claim_removal(removal_request).await });
    waiting_on(&f.native.pool, admission_pid).await;
    assert!(!admission.is_finished() && !removal.is_finished());
    assert!(
        observer
            .query_one("SELECT pg_advisory_unlock(1295003)", &[])
            .await
            .unwrap()
            .get::<_, bool>(0)
    );
    let CredentialRefreshAdmission::Dispatch(action) = admission.await.unwrap().unwrap() else {
        panic!("the acknowledged winning original");
    };
    removal.await.unwrap().unwrap();
    let retained = f.auth.read_refresh_action(&request).await.unwrap().unwrap();
    assert_eq!(retained, action);
    assert_eq!(retained.outcome, CredentialRefreshOutcome::Submitted);
    assert_eq!(
        f.refresh_json(&action).await["auth_installation_origin"],
        f.account_json(account.id).await["auth_installation_origin"]
    );
    observer.batch_execute("DROP TRIGGER hold_installed_refresh_admission ON brassclaw_product_auth_refreshes; DROP FUNCTION hold_installed_refresh_admission();").await.unwrap();
}

#[tokio::test]
async fn managed_refresh_rejects_changed_private_origin_with_unchanged_public_account() {
    let (f, account) = Fixture::refreshable_owned().await;
    let action = f.admit_refresh(&account).await;
    let journal = f.refresh_json(&action).await;
    let mut changed = f.account_json(account.id).await;
    // Deliberate private metadata corruption, not a simulated reinstall claim.
    changed["auth_installation_origin"]["generation"] =
        serde_json::to_value(uuid::Uuid::new_v4()).unwrap();
    f.native.pool.get().await.unwrap().execute(
        "UPDATE brassclaw_product_auth_accounts SET data=$3,revision=revision+1 WHERE tenant_id=$1 AND id=$2",
        &[&account.scope.resource.tenant_id.as_str(), &account.id.to_string(), &changed],
    ).await.unwrap();
    assert_eq!(
        f.auth
            .read_account(&f.request.scope, account.id)
            .await
            .unwrap()
            .unwrap()
            .0,
        account
    );
    let completion = f.returned_refresh(&action).await;
    let outcome = completion.outcome.clone();
    assert!(matches!(
        f.auth.complete_refresh_action(completion).await,
        Err(AuthProductError::BackendConflict)
    ));
    let retained = f
        .auth
        .read_refresh_action(&action.original.request())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(retained.outcome, outcome);
    assert_eq!(retained.publication, CredentialRefreshPublication::Pending);
    assert_eq!(f.account_json(account.id).await, changed);
    assert_eq!(
        f.refresh_json(&action).await["auth_installation_origin"],
        journal["auth_installation_origin"]
    );
}

#[tokio::test]
async fn stale_refresh_preparation_does_not_backfill_current_account_origin() {
    let (f, account) = Fixture::refreshable_owned().await;
    let request = f.refresh_request(&account);
    let prepared = f.prepare_refresh(&account, &request).await;
    let current = f
        .auth
        .update_status(
            &f.request.scope,
            account.id,
            CredentialAccountStatus::Inactive,
        )
        .await
        .unwrap();
    assert_ne!(current, account);
    let CredentialRefreshAdmission::Original(original) =
        f.auth.begin_refresh_action(prepared).await.unwrap()
    else {
        panic!("stale preparation cannot dispatch");
    };
    assert_eq!(
        original.publication,
        CredentialRefreshPublication::Superseded
    );
    assert_eq!(
        original.outcome,
        CredentialRefreshOutcome::NotSubmitted(CredentialRefreshStopReason::SnapshotChanged)
    );
    assert!(
        f.refresh_json(&original)
            .await
            .get("auth_installation_origin")
            .is_none()
    );
    assert!(
        f.account_json(account.id)
            .await
            .get("auth_installation_origin")
            .is_some()
    );
    assert_eq!(
        f.auth
            .read_account(&f.request.scope, account.id)
            .await
            .unwrap()
            .unwrap()
            .0,
        current
    );
}

// Same real PostgreSQL/issuer-input fixtures and assertions as the selected
// origin cases. Only the private historical provenance is deliberately absent.
async fn unselected_refreshable_owned() -> (Fixture, CredentialAccount) {
    let (f, account) = Fixture::refreshable_owned().await;
    assert_eq!(f.native.pool.get().await.unwrap().execute(
        "UPDATE brassclaw_product_auth_accounts SET data=data-'auth_installation_origin',revision=revision+1 WHERE tenant_id=$1 AND id=$2",
        &[&account.scope.resource.tenant_id.as_str(), &account.id.to_string()],
    ).await.unwrap(), 1);
    assert!(
        f.account_json(account.id)
            .await
            .get("auth_installation_origin")
            .is_none()
    );
    (f, account)
}

#[tokio::test]
async fn unselected_refresh_retains_late_return_and_supersedes_after_revocation_during_removal() {
    let (f, account) = unselected_refreshable_owned().await;
    assert_managed_refresh_retains_late_return_and_supersedes_after_revocation_during_removal(
        f, account,
    )
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unselected_refresh_publication_holds_removal_boundary_until_account_and_receipt_commit() {
    let (f, account) = unselected_refreshable_owned().await;
    assert_managed_refresh_publication_holds_installation_until_account_and_receipt_commit(
        f, account,
    )
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn unselected_refresh_admission_commits_original_before_removal_can_claim() {
    let (f, account) = unselected_refreshable_owned().await;
    assert_managed_refresh_admission_commits_original_before_removal_can_claim(f, account).await;
}
