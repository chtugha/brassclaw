//! Native DCR page continuation through the existing Auth/Secret owners.
#![cfg(test)]

use super::*;
use brassclaw_extensions::{
    ExtensionRemoval, ExtensionRemovalAuthCheckpoint, ExtensionRemovalAuthProblem,
    ExtensionRemovalAuthQuarantine,
};

#[tokio::test]
async fn native_dcr_local_retirement_reconciles_an_existing_partial_plan_without_reclosing() {
    let (c, removal) = interrupted().await;
    let state = c
        .reopened()
        .read_dcr_registration(&c.fixture.request.scope, c.state.flow.id)
        .await
        .unwrap()
        .unwrap();
    let original = &state.action.original;
    let mut selections = Vec::new();
    for slot in brassclaw_auth::DcrArtifactSlot::ALL {
        selections.push(
            crate::auth_dcr_retirement::select(c.fixture.secrets.as_ref(), &state.action, slot)
                .await
                .unwrap(),
        );
    }
    c.fixture
        .auth
        .update_dcr_retirement(
            original,
            brassclaw_auth::DcrRetirementUpdate::Plan(selections.clone()),
        )
        .await
        .unwrap();
    for (i, selected) in selections.iter().take(2).enumerate() {
        let closed = c
            .fixture
            .secrets
            .close_identity(
                original.scope.resource.clone(),
                selected.handle.clone(),
                crate::auth_dcr_retirement::closure(&state.action, selected),
            )
            .await
            .unwrap()
            .unwrap();
        if i == 0 {
            c.fixture
                .auth
                .update_dcr_retirement(
                    original,
                    brassclaw_auth::DcrRetirementUpdate::Record {
                        selected: selected.clone(),
                        outcome: brassclaw_auth::DcrRetirementOutcome::Confirmed {
                            closed_reference: closed.reference,
                        },
                    },
                )
                .await
                .unwrap();
        }
        // The second actual Secret closure deliberately has no flow outcome,
        // preserving the same observable state as a lost closure reply.
    }
    let partial = observations(&c).await;
    let stored = c
        .reopened()
        .read_dcr_registration(&c.fixture.request.scope, c.state.flow.id)
        .await
        .unwrap()
        .unwrap();
    let entries = &stored.action.retirement.as_ref().unwrap().entries;
    assert!(matches!(
        &entries[0].outcome,
        brassclaw_auth::DcrRetirementOutcome::Confirmed { .. }
    ));
    assert!(matches!(
        &entries[1].outcome,
        brassclaw_auth::DcrRetirementOutcome::Pending
    ));
    facade(c.reopened())
        .retire_completed_dcr_original_for_uninstall(&removal, original)
        .await
        .unwrap();
    assert_eq!(observations(&c).await[..2], partial[..2]);
    assert_closed(&c).await;
}

fn cursor(removal: &ExtensionRemoval) -> serde_json::Value {
    serde_json::from_str(removal.auth_checkpoint().unwrap().cursor().unwrap()).unwrap()
}
async fn dcrs(c: &Completed, mut removal: ExtensionRemoval) -> ExtensionRemoval {
    for _ in 0..8 {
        removal = facade(c.reopened())
            .retire_known_private_originals_page(&removal)
            .await
            .unwrap();
        if cursor(&removal)["phase"] == "dcrs" {
            assert_eq!(
                cursor(&removal)["format"],
                "known-private-auth-retirement-page/2"
            );
            return removal;
        }
    }
    panic!("bounded native fixture must reach DCR phase");
}
async fn replace_checkpoint(
    c: &Completed,
    removal: &ExtensionRemoval,
    value: serde_json::Value,
    blocked: bool,
) -> ExtensionRemoval {
    c.fixture
        .installations
        .checkpoint_removal_auth(
            removal.initiated_by().clone(),
            removal.removal_id(),
            removal.revision(),
            ExtensionRemovalAuthCheckpoint::new(
                Some(serde_json::to_string(&value).unwrap()),
                if blocked {
                    vec![
                        ExtensionRemovalAuthQuarantine::new(
                            "a".repeat(64),
                            ExtensionRemovalAuthProblem::IdentityConflict,
                        )
                        .unwrap(),
                    ]
                } else {
                    vec![]
                },
            )
            .unwrap(),
        )
        .await
        .unwrap()
}

#[tokio::test]
async fn known_private_dcr_page_reopens_local_cleanup_and_retains_inventory_required() {
    let (c, removal) = interrupted().await;
    c.fixture.native.pool.resize(1);
    let before = observations(&c).await;
    let pending = dcrs(&c, removal).await;
    assert_eq!(observations(&c).await, before);
    let done = facade(c.reopened())
        .retire_known_private_originals_page(&pending)
        .await
        .unwrap();
    assert_eq!(cursor(&done)["phase"], "inventory_required");
    assert!(done.auth_checkpoint().unwrap().quarantine().is_empty());
    assert!(done.auth_checkpoint().unwrap().has_unsettled_inventory());
    assert_closed(&c).await;
    assert!(
        c.fixture
            .installations
            .advance_removal(
                done.initiated_by().clone(),
                done.removal_id(),
                done.revision(),
                ExtensionRemovalProgress::AuthOriginalsSettled
            )
            .await
            .is_err()
    );
    for ownership in [
        CredentialOwnership::SharedAdminManaged,
        CredentialOwnership::UserReusable,
    ] {
        let c = Completed::with_ownership(Some(ownership), false).await;
        let removal = c.cleanup_accounts().await;
        let before = observations(&c).await;
        let pending = dcrs(&c, removal).await;
        let done = facade(c.reopened())
            .retire_known_private_originals_page(&pending)
            .await
            .unwrap();
        assert_eq!(cursor(&done)["phase"], "inventory_required");
        assert!(done.auth_checkpoint().unwrap().quarantine().is_empty());
        assert!(!done.auth_originals_complete());
        assert_eq!(observations(&c).await, before);
        assert_eq!(c.egress.effect_counts(), (0, 0));
    }
}

#[tokio::test]
async fn known_private_dcr_page_quarantines_unknown_issuer_without_replaying_delete() {
    let c = Completed::new(true, true).await;
    let removal = c.cleanup_accounts().await;
    let original = &c.state.action.original;
    let selected = c
        .fixture
        .auth
        .require_dcr_uninstall_cleanup(original, removal.removal_id())
        .await
        .unwrap();
    let manager: Arc<dyn AuthFlowManager> = c.fixture.auth.clone();
    let _ = c
        .fixture
        .provider
        .cleanup_original_registration(&manager, selected)
        .await;
    let state = c
        .reopened()
        .read_dcr_registration(&c.fixture.request.scope, c.state.flow.id)
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        state.action.cleanup,
        DcrCleanupState::Unknown { .. }
    ));
    let before = observations(&c).await;
    let pending = dcrs(&c, removal).await;
    let blocked = facade(c.reopened())
        .retire_known_private_originals_page(&pending)
        .await
        .unwrap();
    assert_eq!(cursor(&blocked)["phase"], "dcrs");
    assert_eq!(blocked.auth_checkpoint().unwrap().quarantine().len(), 1);
    assert_eq!(
        blocked.auth_checkpoint().unwrap().quarantine()[0].problem(),
        ExtensionRemovalAuthProblem::UnresolvedEffect
    );
    let retried = facade(c.reopened())
        .retire_known_private_originals_page(&blocked)
        .await
        .unwrap();
    assert_eq!(retried.auth_checkpoint(), blocked.auth_checkpoint());
    assert_eq!(observations(&c).await, before);
    assert_eq!(c.egress.effect_counts(), (0, 1));
    assert!(!retried.auth_originals_complete());
}

#[tokio::test]
async fn known_private_dcr_page_retains_failed_checkpoint_then_reads_exact_closed_original() {
    let (c, removal) = interrupted().await;
    let pending = dcrs(&c, removal).await;
    let sql = c.fixture.native.pool.get().await.unwrap();
    sql.batch_execute("CREATE FUNCTION suppress_dcr_page_checkpoint() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF ((NEW.auth_checkpoint->>'cursor')::jsonb->>'phase')='inventory_required' THEN RETURN NULL; END IF; RETURN NEW; END $$;
        CREATE TRIGGER suppress_dcr_page_checkpoint BEFORE UPDATE ON brassclaw_extension_removals FOR EACH ROW EXECUTE FUNCTION suppress_dcr_page_checkpoint();").await.unwrap();
    assert!(
        facade(c.reopened())
            .retire_known_private_originals_page(&pending)
            .await
            .is_err()
    );
    assert_closed(&c).await;
    let closed = observations(&c).await;
    assert_eq!(
        c.fixture
            .installations
            .removal_for_installation(&c.fixture.installation)
            .await
            .unwrap()
            .unwrap(),
        pending
    );
    sql.batch_execute("DROP TRIGGER suppress_dcr_page_checkpoint ON brassclaw_extension_removals")
        .await
        .unwrap();
    drop(sql);
    let done = facade(c.reopened())
        .retire_known_private_originals_page(&pending)
        .await
        .unwrap();
    assert_eq!(cursor(&done)["phase"], "inventory_required");
    assert_eq!(observations(&c).await, closed);
    assert_eq!(c.egress.effect_counts(), (0, 1));
}

#[tokio::test]
async fn known_private_dcr_page_resumes_legacy_private_phases_before_terminal_adoption() {
    let (c, removal) = interrupted().await;
    let pending = dcrs(&c, removal).await;
    let before = observations(&c).await;
    let mut value = cursor(&pending);
    value["format"] = "known-private-auth-retirement-page/1".into();
    value["phase"] = "manuals".into();
    let pending = replace_checkpoint(&c, &pending, value, false).await;
    let legacy_done = facade(c.reopened())
        .retire_known_private_originals_page(&pending)
        .await
        .unwrap();
    assert_eq!(
        cursor(&legacy_done)["format"],
        "known-private-auth-retirement-page/1"
    );
    assert_eq!(cursor(&legacy_done)["phase"], "inventory_required");
    assert_eq!(observations(&c).await, before);
    let value = cursor(&legacy_done);
    let blocked = replace_checkpoint(&c, &legacy_done, value.clone(), true).await;
    assert!(
        facade(c.reopened())
            .retire_known_private_originals_page(&blocked)
            .await
            .is_err()
    );
    assert_eq!(
        c.fixture
            .installations
            .removal_for_installation(&c.fixture.installation)
            .await
            .unwrap()
            .unwrap(),
        blocked
    );
    assert_eq!(observations(&c).await, before);
    // Controlled fixture removes only its own deliberately injected blocker;
    // production must never erase quarantine as part of cursor adoption.
    let pending = replace_checkpoint(&c, &blocked, value, false).await;
    let done = facade(c.reopened())
        .retire_known_private_originals_page(&pending)
        .await
        .unwrap();
    assert_eq!(
        cursor(&done)["format"],
        "known-private-auth-retirement-page/2"
    );
    assert_eq!(cursor(&done)["phase"], "inventory_required");
    assert_closed(&c).await;
}

#[tokio::test]
async fn known_private_dcr_page_rechecks_current_account_before_clearing_quarantine() {
    let (c, removal) = interrupted().await;
    let pending = dcrs(&c, removal).await;
    let before = observations(&c).await;
    let sql = c.fixture.native.pool.get().await.unwrap();
    let id = c.state.flow.credential_account_id.unwrap().to_string();
    sql.execute("UPDATE brassclaw_product_auth_accounts SET data=jsonb_set(data,'{status}','\"missing\"'),revision=revision+1 WHERE id=$1", &[&id]).await.unwrap();
    let blocked = facade(c.reopened())
        .retire_known_private_originals_page(&pending)
        .await
        .unwrap();
    assert_eq!(blocked.auth_checkpoint().unwrap().quarantine().len(), 1);
    assert_eq!(cursor(&blocked)["phase"], "dcrs");
    assert_eq!(observations(&c).await, before);
    sql.execute("UPDATE brassclaw_product_auth_accounts SET data=jsonb_set(data,'{status}','\"revoked\"'),revision=revision+1 WHERE id=$1", &[&id]).await.unwrap();
    drop(sql);
    let done = facade(c.reopened())
        .retire_known_private_originals_page(&blocked)
        .await
        .unwrap();
    assert!(done.auth_checkpoint().unwrap().quarantine().is_empty());
    assert_eq!(cursor(&done)["phase"], "inventory_required");
    assert_closed(&c).await;
}
