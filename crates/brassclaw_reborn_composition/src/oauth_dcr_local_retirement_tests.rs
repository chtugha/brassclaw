//! Actual native local-only retirement after an interrupted issuer cleanup.
#![cfg(test)]

use super::*;
use brassclaw_auth::{DcrArtifactSlot, DcrRegistrationOriginal};
use brassclaw_secrets::{SecretCustodyMetadata, SecretStore};

#[path = "oauth_dcr_local_retirement_page_tests.rs"]
mod pages;

struct NoContinuation;
#[async_trait::async_trait]
impl crate::RebornAuthContinuationDispatcher for NoContinuation {
    async fn dispatch_auth_continuation(
        &self,
        _: brassclaw_auth::AuthContinuationEvent,
    ) -> Result<(), AuthProductError> {
        panic!("local retirement must not dispatch a continuation")
    }
}

fn facade(owner: Arc<PgAuthProductServices>) -> crate::RebornProductAuthServices {
    crate::RebornProductAuthServicePorts::from_shared_with_provider(
        owner.clone(),
        Arc::new(crate::product_auth_durable::UnavailableAuthProviderClient),
    )
    .into_services(Arc::new(NoContinuation))
    .with_native_auth_owner(owner)
    .unwrap()
}

async fn observations(c: &Completed) -> Vec<Option<SecretCustodyMetadata>> {
    let original = &c.state.action.original;
    let mut result = Vec::new();
    for slot in DcrArtifactSlot::ALL {
        result.push(
            c.fixture
                .secrets
                .custody(
                    &original.scope.resource,
                    &original.artifact_handle(slot).unwrap(),
                )
                .await
                .unwrap(),
        );
    }
    result
}

async fn interrupted() -> (Completed, brassclaw_extensions::ExtensionRemoval) {
    let c = Completed::new(true, false).await;
    let f = &c.fixture;
    let removal = c.cleanup_accounts().await;
    let selected = f
        .auth
        .require_dcr_uninstall_cleanup(&c.state.action.original, removal.removal_id())
        .await
        .unwrap();
    let sql = f.native.pool.get().await.unwrap();
    sql.batch_execute("CREATE FUNCTION reject_local_dcr_plan() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.data #> '{auth_custody,dcr_registration,retirement}' IS NOT NULL THEN RAISE EXCEPTION 'controlled interruption before local retirement'; END IF; RETURN NEW; END $$;
        CREATE TRIGGER reject_local_dcr_plan BEFORE UPDATE ON brassclaw_product_auth_flows FOR EACH ROW EXECUTE FUNCTION reject_local_dcr_plan();").await.unwrap();
    let manager: Arc<dyn AuthFlowManager> = f.auth.clone();
    assert!(
        f.provider
            .cleanup_original_registration(&manager, selected)
            .await
            .is_err()
    );
    sql.batch_execute("DROP TRIGGER reject_local_dcr_plan ON brassclaw_product_auth_flows")
        .await
        .unwrap();
    drop(sql);
    let state = f
        .auth
        .read_dcr_registration(&f.request.scope, c.state.flow.id)
        .await
        .unwrap()
        .unwrap();
    assert!(state.action.cleanup.remote_confirmed());
    assert!(state.action.retirement.is_none());
    assert_eq!(state.flow, c.state.flow);
    assert_eq!(c.egress.effect_counts(), (0, 1));
    (c, removal)
}

async fn assert_closed(c: &Completed) {
    let state = c
        .reopened()
        .read_dcr_registration(&c.fixture.request.scope, c.state.flow.id)
        .await
        .unwrap()
        .unwrap();
    let plan = state.action.retirement.as_ref().unwrap();
    assert!(plan.confirmed());
    assert_eq!(plan.entries.len(), DcrArtifactSlot::ALL.len());
    for entry in &plan.entries {
        let actual = c
            .fixture
            .secrets
            .custody(
                &state.action.original.scope.resource,
                &entry.selection.handle,
            )
            .await
            .unwrap()
            .unwrap();
        assert!(
            crate::auth_dcr_retirement::closure(&state.action, &entry.selection)
                .accepts(&state.action.original.scope.resource, &actual)
        );
        assert!(matches!(&entry.outcome,
            brassclaw_auth::DcrRetirementOutcome::Confirmed { closed_reference }
            if closed_reference == &actual.reference));
    }
    assert_eq!(state.flow, c.state.flow);
    assert_eq!(c.egress.effect_counts(), (0, 1));
    assert!(!c.claim().await.auth_originals_complete());
}

#[tokio::test]
async fn native_dcr_local_retirement_reopens_without_provider_and_preserves_historical_closure() {
    let (c, removal) = interrupted().await;
    let f = &c.fixture;
    f.native.pool.resize(1);
    let service = facade(c.reopened());
    let original = &c.state.action.original;
    tokio::time::timeout(
        std::time::Duration::from_secs(10),
        service.retire_completed_dcr_original_for_uninstall(&removal, original),
    )
    .await
    .unwrap()
    .unwrap();
    assert_closed(&c).await;
    let closed = observations(&c).await;
    let sql = f.native.pool.get().await.unwrap();
    // Historical exact closure does not depend on a mutable newer account.
    sql.execute("UPDATE brassclaw_product_auth_accounts SET data=jsonb_set(data,'{status}','\"missing\"'),revision=revision+1 WHERE id=$1",
        &[&c.state.flow.credential_account_id.unwrap().to_string()]).await.unwrap();
    drop(sql);
    service
        .retire_completed_dcr_original_for_uninstall(&removal, original)
        .await
        .unwrap();
    assert_eq!(observations(&c).await, closed);
    assert_closed(&c).await;
    // A later retained settlement fence permits historical readback only.
    let sql = f.native.pool.get().await.unwrap();
    sql.execute("UPDATE brassclaw_extension_removals SET auth_originals_complete=true,revision=revision+1 WHERE removal_id=$1",
        &[&removal.removal_id()]).await.unwrap();
    drop(sql);
    service
        .retire_completed_dcr_original_for_uninstall(&removal, original)
        .await
        .unwrap();
    assert_eq!(observations(&c).await, closed);
}

#[tokio::test]
async fn native_dcr_local_retirement_final_flow_suppression_rolls_back_all_secret_closures() {
    let (c, removal) = interrupted().await;
    let f = &c.fixture;
    let before = observations(&c).await;
    let flow = f
        .auth
        .read_dcr_registration(&f.request.scope, c.state.flow.id)
        .await
        .unwrap();
    let sql = f.native.pool.get().await.unwrap();
    sql.batch_execute("CREATE FUNCTION suppress_local_dcr_confirmed() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF EXISTS(SELECT 1 FROM jsonb_array_elements(COALESCE(NEW.data #> '{auth_custody,dcr_registration,retirement,entries}','[]')) e WHERE e #>> '{outcome,kind}'='confirmed') THEN RETURN NULL; END IF; RETURN NEW; END $$;
        CREATE TRIGGER suppress_local_dcr_confirmed BEFORE UPDATE ON brassclaw_product_auth_flows FOR EACH ROW EXECUTE FUNCTION suppress_local_dcr_confirmed();").await.unwrap();
    assert!(
        facade(c.reopened())
            .retire_completed_dcr_original_for_uninstall(&removal, &c.state.action.original)
            .await
            .is_err()
    );
    assert_eq!(observations(&c).await, before);
    assert_eq!(
        f.auth
            .read_dcr_registration(&f.request.scope, c.state.flow.id)
            .await
            .unwrap(),
        flow
    );
    sql.batch_execute("DROP TRIGGER suppress_local_dcr_confirmed ON brassclaw_product_auth_flows")
        .await
        .unwrap();
    drop(sql);
    facade(c.reopened())
        .retire_completed_dcr_original_for_uninstall(&removal, &c.state.action.original)
        .await
        .unwrap();
    assert_closed(&c).await;
}

#[tokio::test]
async fn native_dcr_local_retirement_lost_commit_reply_reads_exact_original_without_reclosing() {
    use brassclaw_pg::test_support::{AckCutRule, AckCutTransport};
    let (c, removal) = interrupted().await;
    let transport = AckCutTransport::start(
        c.fixture.native.url.expose_secret(),
        vec![AckCutRule::next_commit(1)],
    )
    .await
    .unwrap();
    transport.pool.resize(1);
    let writer = Arc::new(PgAuthProductServices::new(
        transport.pool.clone(),
        c.fixture.secrets.clone(),
    ));
    transport.arm(1).unwrap();
    assert!(
        facade(writer)
            .retire_completed_dcr_original_for_uninstall(&removal, &c.state.action.original)
            .await
            .is_err()
    );
    assert_eq!(transport.cut_count(), 1);
    assert_closed(&c).await;
    let committed = observations(&c).await;
    facade(c.reopened())
        .retire_completed_dcr_original_for_uninstall(&removal, &c.state.action.original)
        .await
        .unwrap();
    assert_eq!(observations(&c).await, committed);
    assert_closed(&c).await;
    transport.shutdown().await.unwrap();
}

#[tokio::test]
async fn native_dcr_local_retirement_refuses_foreign_original_and_current_account_change() {
    let (c, removal) = interrupted().await;
    let original = &c.state.action.original;
    let before = observations(&c).await;
    let mut foreign: DcrRegistrationOriginal = original.clone();
    foreign.flow_id = brassclaw_auth::AuthFlowId::new();
    let service = facade(c.reopened());
    assert!(
        service
            .retire_completed_dcr_original_for_uninstall(&removal, &foreign)
            .await
            .is_err()
    );
    foreign = original.clone();
    foreign.scope.resource.tenant_id =
        brassclaw_host_api::TenantId::new("foreign-dcr-tenant").unwrap();
    assert!(
        service
            .retire_completed_dcr_original_for_uninstall(&removal, &foreign)
            .await
            .is_err()
    );
    let sql = c.fixture.native.pool.get().await.unwrap();
    sql.execute("UPDATE brassclaw_product_auth_accounts SET data=jsonb_set(data,'{status}','\"missing\"'),revision=revision+1 WHERE id=$1",
        &[&c.state.flow.credential_account_id.unwrap().to_string()]).await.unwrap();
    drop(sql);
    assert!(
        service
            .retire_completed_dcr_original_for_uninstall(&removal, original)
            .await
            .is_err()
    );
    assert_eq!(observations(&c).await, before);
    assert_eq!(c.egress.effect_counts(), (0, 1));
    assert!(!c.claim().await.auth_originals_complete());
}

#[tokio::test]
async fn native_dcr_local_retirement_requires_current_unsettled_removal_before_fresh_closure() {
    let (c, removal) = interrupted().await;
    let before = observations(&c).await;
    let sql = c.fixture.native.pool.get().await.unwrap();
    // Deliberately advance only the test's retained fence; this is not evidence
    // that general Auth inventory has actually settled.
    sql.execute("UPDATE brassclaw_extension_removals SET auth_originals_complete=true,revision=revision+1 WHERE removal_id=$1",
        &[&removal.removal_id()]).await.unwrap();
    drop(sql);
    assert!(
        facade(c.reopened())
            .retire_completed_dcr_original_for_uninstall(&removal, &c.state.action.original)
            .await
            .is_err()
    );
    assert_eq!(observations(&c).await, before);
    assert!(
        c.reopened()
            .read_dcr_registration(&c.fixture.request.scope, c.state.flow.id)
            .await
            .unwrap()
            .unwrap()
            .action
            .retirement
            .is_none()
    );
    assert_eq!(c.egress.effect_counts(), (0, 1));
}

#[tokio::test]
async fn native_dcr_local_retirement_preserves_shared_reusable_and_system_material() {
    for ownership in [
        CredentialOwnership::SharedAdminManaged,
        CredentialOwnership::UserReusable,
    ] {
        let c = Completed::with_ownership(Some(ownership), false).await;
        let removal = c.cleanup_accounts().await;
        let before = observations(&c).await;
        assert!(
            facade(c.reopened())
                .retire_completed_dcr_original_for_uninstall(&removal, &c.state.action.original)
                .await
                .is_err()
        );
        assert_eq!(observations(&c).await, before);
        assert_eq!(c.egress.effect_counts(), (0, 0));
    }

    // System accounts do not admit a completed DCR callback. Preserve that
    // real refusal instead of manufacturing a completed System registration.
    let mut f = Fixture::new().await;
    let handle = brassclaw_host_api::SecretHandle::new("controlled-system-dcr-original").unwrap();
    f.secrets
        .put(
            f.request.scope.resource.clone(),
            handle.clone(),
            brassclaw_secrets::SecretMaterial::from("controlled System material to preserve"),
        )
        .await
        .unwrap();
    let system = f
        .auth
        .create_account(NewCredentialAccount {
            scope: f.request.scope.clone(),
            provider: AuthProviderId::new(f.provider.spec.provider_id).unwrap(),
            label: f.request.account_label.clone(),
            status: CredentialAccountStatus::Configured,
            ownership: CredentialOwnership::System,
            owner_extension: None,
            granted_extensions: vec![f.installation.extension_id().clone()],
            access_secret: Some(handle.clone()),
            access_expires_at: None,
            refresh_secret: None,
            scopes: vec![],
        })
        .await
        .unwrap();
    let secret_before = f
        .secrets
        .record_reference(&f.request.scope.resource, &handle)
        .await
        .unwrap()
        .unwrap();
    f.request.update_binding = Some(
        brassclaw_auth::CredentialAccountUpdateBinding::from_projection(
            &system.projection().unwrap(),
        ),
    );
    let state = f.returned(f.prepare(&f.request).await.unwrap()).await;
    f.finish(state.clone()).await.unwrap();
    let original = state.action.original;
    let brassclaw_auth::OAuthCallbackAdmission::Dispatch(dispatched) = f
        .auth
        .claim_oauth_callback(&f.request.scope, callback(&original))
        .await
        .unwrap()
    else {
        panic!("actual first System callback claim")
    };
    assert!(matches!(
        f.auth
            .complete_oauth_callback(&f.request.scope, callback_returned(&f, &dispatched).await)
            .await,
        Err(AuthProductError::CrossScopeDenied)
    ));
    let actual = f
        .auth
        .read_dcr_registration(&f.request.scope, original.flow_id)
        .await
        .unwrap()
        .unwrap();
    assert_ne!(actual.flow.status, AuthFlowStatus::Completed);
    assert_eq!(
        brassclaw_auth::CredentialAccountRecordSource::account_record(
            f.auth.as_ref(),
            &f.request.scope,
            system.id
        )
        .await
        .unwrap(),
        Some(system.clone())
    );
    let mut before = Vec::new();
    for slot in DcrArtifactSlot::ALL {
        let handle = original.artifact_handle(slot).unwrap();
        before.push((
            handle.clone(),
            f.secrets
                .custody(&original.scope.resource, &handle)
                .await
                .unwrap(),
        ));
    }
    let removal = f
        .installations
        .claim_removal(ExtensionRemovalRequest {
            scope: f.request.scope.resource.clone(),
            installation_id: f.installation.installation_id().clone(),
            generation: f.installation.generation().unwrap(),
        })
        .await
        .unwrap();
    let page = f
        .auth
        .cleanup_tenant_uninstall_page(TenantSecretCleanupPageRequest {
            tenant_id: f.request.scope.resource.tenant_id.clone(),
            extension_id: f.installation.extension_id().clone(),
            after_account: None,
        })
        .await
        .unwrap();
    assert!(page.report.quarantined_accounts.is_empty());
    assert!(page.next_account.is_none());
    assert!(page.report.removed_grants.contains(&system.id));
    assert!(page.report.retained_accounts.contains(&system.id));
    let removal = f
        .installations
        .advance_removal(
            f.request.scope.resource.clone(),
            removal.removal_id(),
            removal.revision(),
            ExtensionRemovalProgress::Accounts { next_account: None },
        )
        .await
        .unwrap();
    assert!(
        facade(f.auth.clone())
            .retire_completed_dcr_original_for_uninstall(&removal, &original)
            .await
            .is_err()
    );
    for (handle, metadata) in before {
        assert_eq!(
            f.secrets
                .custody(&original.scope.resource, &handle)
                .await
                .unwrap(),
            metadata
        );
    }
    // Uninstall detaches only this extension's grant from the System account.
    // Its ownership, status and actual encrypted material remain unchanged.
    let actual = brassclaw_auth::CredentialAccountRecordSource::account_record(
        f.auth.as_ref(),
        &f.request.scope,
        system.id,
    )
    .await
    .unwrap()
    .unwrap();
    let mut system = system;
    system.granted_extensions.clear();
    system.updated_at = actual.updated_at;
    assert_eq!(actual, system);
    assert_eq!(
        f.secrets
            .record_reference(&f.request.scope.resource, &handle)
            .await
            .unwrap(),
        Some(secret_before)
    );
    assert!(!removal.auth_originals_complete());
}
