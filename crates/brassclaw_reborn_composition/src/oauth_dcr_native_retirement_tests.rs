//! Actual native DCR copies, exact token cleanup and durable private disposition.
#![cfg(test)]
use super::*;
use brassclaw_auth::{
    CredentialOwnership, CredentialRefreshOriginal, SecretCleanupService,
    TenantSecretCleanupPageRequest,
};
use brassclaw_extensions::{ExtensionRemoval, ExtensionRemovalProgress};
use brassclaw_secrets::{SecretCustodyMetadata, SecretCustodyState};

struct Subject {
    f: DcrRefreshFixture,
    is_refresh: bool,
}
impl Subject {
    async fn new(is_refresh: bool, ownership: CredentialOwnership) -> Self {
        let f = DcrRefreshFixture::with_ownership(Some(ownership)).await;
        if is_refresh {
            assert!(f.refresh().await.unwrap().refreshed);
        }
        Self { f, is_refresh }
    }
    fn prefix(&self) -> String {
        if self.is_refresh {
            format!("native-oauth-refresh-{}", self.f.request.id)
        } else {
            format!(
                "native-oauth-callback-{}",
                self.f.callback.f.request.flow_id
            )
        }
    }
    fn scope(&self) -> &ResourceScope {
        if self.is_refresh {
            &self.f.request.scope.resource
        } else {
            &self.f.callback.f.request.scope.resource
        }
    }
    fn marker(&self) -> SecretHandle {
        SecretHandle::new(format!("{}-client-retirement", self.prefix())).unwrap()
    }
    fn owner(&self) -> PgAuthProductServices {
        PgAuthProductServices::new(
            self.f.callback.f.native.pool.clone(),
            self.f.callback.f.secrets.clone(),
        )
    }
    async fn document(&self) -> serde_json::Value {
        let db = self.f.callback.f.native.pool.get().await.unwrap();
        if self.is_refresh {
            let original = CredentialRefreshOriginal::from(&self.f.request);
            db.query_one("SELECT data FROM brassclaw_product_auth_refreshes WHERE tenant_id=$1 AND scope_ref=$2 AND id=$3",
                &[&self.scope().tenant_id.as_str(), &original.scope_ref().unwrap(), &original.id.to_string()]).await.unwrap().get(0)
        } else {
            db.query_one(
                "SELECT data FROM brassclaw_product_auth_flows WHERE tenant_id=$1 AND id=$2",
                &[
                    &self.scope().tenant_id.as_str(),
                    &self.f.callback.f.request.flow_id.to_string(),
                ],
            )
            .await
            .unwrap()
            .get(0)
        }
    }
    fn native_key(&self) -> &'static str {
        if self.is_refresh {
            "native_refresh"
        } else {
            "native_callback"
        }
    }
    async fn set_document(&self, value: &serde_json::Value) {
        let db = self.f.callback.f.native.pool.get().await.unwrap();
        let count = if self.is_refresh {
            let original = CredentialRefreshOriginal::from(&self.f.request);
            db.execute("UPDATE brassclaw_product_auth_refreshes SET data=$4 WHERE tenant_id=$1 AND scope_ref=$2 AND id=$3",
                &[&self.scope().tenant_id.as_str(), &original.scope_ref().unwrap(), &original.id.to_string(), value]).await.unwrap()
        } else {
            db.execute(
                "UPDATE brassclaw_product_auth_flows SET data=$3 WHERE tenant_id=$1 AND id=$2",
                &[
                    &self.scope().tenant_id.as_str(),
                    &self.f.callback.f.request.flow_id.to_string(),
                    value,
                ],
            )
            .await
            .unwrap()
        };
        assert_eq!(count, 1);
    }
    async fn client(&self) -> SecretCustodySource {
        serde_json::from_value(
            self.document().await[self.native_key()]["projection"]["outputs"]["refresh_client"]
                .clone(),
        )
        .unwrap()
    }
    async fn account(&self) -> serde_json::Value {
        self.f
            .callback
            .f
            .native
            .pool
            .get()
            .await
            .unwrap()
            .query_one(
                "SELECT data FROM brassclaw_product_auth_accounts WHERE tenant_id=$1 AND id=$2",
                &[
                    &self.scope().tenant_id.as_str(),
                    &self.f.request.account_id.to_string(),
                ],
            )
            .await
            .unwrap()
            .get(0)
    }
    async fn set_account(&self, value: &serde_json::Value) {
        assert_eq!(self.f.callback.f.native.pool.get().await.unwrap().execute(
            "UPDATE brassclaw_product_auth_accounts SET data=$3 WHERE tenant_id=$1 AND id=$2",
            &[&self.scope().tenant_id.as_str(), &self.f.request.account_id.to_string(), value],
        ).await.unwrap(), 1);
    }
    async fn cleanup(&self) -> ExtensionRemoval {
        let f = &self.f.callback.f;
        let mut scope = f.request.scope.resource.clone();
        scope.user_id = UserId::new("another-authenticated-dcr-tenant-operator").unwrap();
        let removal = f
            .installations
            .claim_removal(ExtensionRemovalRequest {
                scope,
                installation_id: f.installation.installation_id().clone(),
                generation: f.installation.generation().unwrap(),
            })
            .await
            .unwrap();
        let page = f
            .auth
            .cleanup_tenant_uninstall_page(TenantSecretCleanupPageRequest {
                tenant_id: self.scope().tenant_id.clone(),
                extension_id: f.installation.extension_id().clone(),
                after_account: None,
            })
            .await
            .unwrap();
        assert!(page.next_account.is_none());
        assert!(page.report.quarantined_accounts.is_empty());
        f.installations
            .advance_removal(
                removal.initiated_by().clone(),
                removal.removal_id(),
                removal.revision(),
                ExtensionRemovalProgress::Accounts { next_account: None },
            )
            .await
            .unwrap()
    }
    async fn retire_with(
        &self,
        owner: &PgAuthProductServices,
        removal: &ExtensionRemoval,
    ) -> Result<(), AuthProductError> {
        if self.is_refresh {
            owner
                .retire_native_refresh_for_uninstall(
                    removal,
                    &CredentialRefreshOriginal::from(&self.f.request),
                )
                .await
        } else {
            let doc: crate::auth_flow_custody::StoredAuthFlow =
                serde_json::from_value(self.document().await).unwrap();
            let original = doc.native_callback.unwrap().dispatched.original;
            owner
                .retire_native_callback_for_uninstall(
                    removal,
                    &original.scope,
                    &original.reference(),
                )
                .await
        }
    }
    async fn retire(&self, removal: &ExtensionRemoval) -> Result<(), AuthProductError> {
        self.retire_with(&self.owner(), removal).await
    }
    async fn slots(&self) -> Vec<SecretCustodyMetadata> {
        let mut result = Vec::new();
        for slot in [
            "input",
            "preparation",
            "request",
            "response",
            "publication",
            "input-read",
            "preparation-read",
            "response-read",
        ] {
            let handle = SecretHandle::new(format!("{}-{slot}", self.prefix())).unwrap();
            if let Some(value) = self
                .f
                .callback
                .f
                .secrets
                .custody(self.scope(), &handle)
                .await
                .unwrap()
            {
                result.push(value);
            }
        }
        assert_eq!(result.len(), if self.is_refresh { 8 } else { 7 });
        result
    }
    async fn marker_metadata(&self) -> Option<SecretCustodyMetadata> {
        self.f
            .callback
            .f
            .secrets
            .custody(self.scope(), &self.marker())
            .await
            .unwrap()
    }
    async fn parent(&self) -> String {
        if self.is_refresh {
            let s = &self.f.client_source;
            self.f
                .callback
                .f
                .secrets
                .record_reference(&s.scope, &s.handle)
                .await
                .unwrap()
                .unwrap()
        } else {
            let action = self
                .f
                .callback
                .f
                .auth
                .read_dcr_registration(
                    &self.f.callback.f.request.scope,
                    self.f.callback.f.request.flow_id,
                )
                .await
                .unwrap()
                .unwrap()
                .action;
            let brassclaw_auth::DcrChallengePublication::Ready(challenge) = action.publication
            else {
                panic!("actual ready registration")
            };
            self.f
                .callback
                .f
                .secrets
                .record_reference(
                    &self.f.callback.f.request.scope.resource,
                    &challenge.client.handle,
                )
                .await
                .unwrap()
                .unwrap()
        }
    }
    async fn assert_counts(&self) {
        assert_eq!(self.f.callback.count.load(Ordering::SeqCst), 1);
        assert_eq!(
            self.f.calls.load(Ordering::SeqCst),
            usize::from(self.is_refresh)
        );
    }
    async fn assert_closed(&self, before: &[SecretCustodyMetadata], source: &SecretCustodySource) {
        let after = self.slots().await;
        for (old, new) in before.iter().zip(&after) {
            assert_eq!(old.scope, new.scope);
            assert_eq!(old.handle, new.handle);
            match (&old.state, &new.state) {
                (
                    SecretCustodyState::Original { context },
                    SecretCustodyState::RetiredOriginal {
                        original_reference,
                        context: kept,
                    },
                ) => {
                    assert_eq!(&old.reference, original_reference);
                    assert_eq!(context, kept);
                }
                (
                    SecretCustodyState::Retained { source },
                    SecretCustodyState::RetiredRetained {
                        retained_reference,
                        source: kept,
                    },
                ) => {
                    assert_eq!(&old.reference, retained_reference);
                    assert_eq!(source, kept);
                }
                _ => panic!("exact private generation did not close"),
            }
            assert!(
                self.f
                    .callback
                    .f
                    .secrets
                    .lease_once(&new.scope, &new.handle)
                    .await
                    .is_err()
            );
        }
        let actual = self
            .f
            .callback
            .f
            .secrets
            .custody(&source.scope, &source.handle)
            .await
            .unwrap()
            .unwrap();
        assert!(
            matches!(actual.state, SecretCustodyState::RetiredOrdinary { ref original_reference, .. } if original_reference == &source.reference)
        );
        assert!(
            self.f
                .callback
                .f
                .secrets
                .lease_once(&source.scope, &source.handle)
                .await
                .is_err()
        );
        let marker = self.marker_metadata().await.unwrap();
        assert!(
            matches!(marker.state, SecretCustodyState::RetiredOriginal { ref context, .. }
            if context["closed_client_reference"].as_str() == Some(actual.reference.as_str())
                && context["client_closure"]["client"] == serde_json::to_value(source).unwrap())
        );
    }
    async fn replace_client(&self, source: &SecretCustodySource) -> String {
        let store = &self.f.callback.f.secrets;
        let material: secrecy::SecretString = r#"{"client_id":"independent-successor-client","client_secret":null,"redirect_uri":"https://successor.example/callback","token_endpoint":"https://successor.example/token"}"#.into();
        if let Some(closed) = store.custody(&source.scope, &source.handle).await.unwrap() {
            assert!(
                matches!(&closed.state, SecretCustodyState::RetiredOrdinary { original_reference, .. }
                if original_reference == &source.reference)
            );
            // Ordinary writers must never revive a closed identity. Prove that
            // protection before the explicitly administrative fixture below.
            assert!(
                store
                    .put(
                        source.scope.clone(),
                        source.handle.clone(),
                        material.clone()
                    )
                    .await
                    .is_err()
            );
            assert_eq!(
                store
                    .record_reference(&source.scope, &source.handle)
                    .await
                    .unwrap()
                    .as_ref(),
                Some(&closed.reference)
            );
            // Controlled storage replacement tests historical reconstruction,
            // not a public reinstall/reauthorization operation. Work only in
            // this fixture's dedicated database, under the actual target lock.
            let mut db = self.f.callback.f.native.pool.get().await.unwrap();
            let tx = db.transaction().await.unwrap();
            assert_eq!(
                store
                    .lock_record_reference_in_transaction(&tx, &source.scope, &source.handle)
                    .await
                    .unwrap()
                    .as_ref(),
                Some(&closed.reference)
            );
            assert_eq!(
                store
                    .custody_in_transaction(&tx, &source.scope, &source.handle)
                    .await
                    .unwrap(),
                Some(closed)
            );
            let rows = tx.query("SELECT tenant_id,scope,ciphertext,key_version FROM brassclaw_secrets WHERE name=$1", &[&source.handle.as_str()]).await.unwrap();
            assert_eq!(
                rows.len(),
                1,
                "fixture identity must have exactly one actual physical record"
            );
            let row = &rows[0];
            let tenant: String = row.get("tenant_id");
            let scope: String = row.get("scope");
            let ciphertext: String = row.get("ciphertext");
            let version: i32 = row.get("key_version");
            assert_eq!(tx.execute("DELETE FROM brassclaw_secrets WHERE tenant_id=$1 AND scope=$2 AND name=$3 AND ciphertext=$4 AND key_version=$5",
                &[&tenant, &scope, &source.handle.as_str(), &ciphertext, &version]).await.unwrap(), 1);
            store
                .put_in_transaction(&tx, source.scope.clone(), source.handle.clone(), material)
                .await
                .unwrap();
            assert!(
                store
                    .inspect_runtime_metadata_in_transaction(&tx, &source.scope, &source.handle)
                    .await
                    .unwrap()
                    .unwrap()
                    .runtime_eligible
            );
            tx.commit().await.unwrap();
        } else {
            store
                .put(source.scope.clone(), source.handle.clone(), material)
                .await
                .unwrap();
        }
        store
            .record_reference(&source.scope, &source.handle)
            .await
            .unwrap()
            .unwrap()
    }
    async fn finish(self) {
        self.assert_counts().await;
        self.f.finish().await;
    }
}

#[tokio::test]
async fn owned_dcr_callback_and_rotated_refresh_retire_only_their_actual_private_copy() {
    for refresh in [false, true] {
        let s = Subject::new(refresh, CredentialOwnership::ExtensionOwned).await;
        let source = s.client().await;
        let parent = s.parent().await;
        let removal = s.cleanup().await;
        let before = s.slots().await;
        // Ordinary client copies are deliberately absent from the old generic
        // token cleanup receipt; their own sealed publication is the provenance.
        assert!(
            !s.account().await["auth_lifecycle_cleanup"][0]["targets"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["handle"] == serde_json::to_value(&source.handle).unwrap())
        );
        s.retire(&removal).await.unwrap();
        s.assert_closed(&before, &source).await;
        assert_eq!(s.parent().await, parent);
        let after = s.slots().await;
        let marker = s.marker_metadata().await;
        s.retire(&removal).await.unwrap();
        assert_eq!(s.slots().await, after);
        assert_eq!(s.marker_metadata().await, marker);
        s.finish().await;
    }
}

#[tokio::test]
async fn dcr_private_copy_retirement_preserves_reusable_account_material() {
    for refresh in [false, true] {
        let s = Subject::new(refresh, CredentialOwnership::UserReusable).await;
        let source = s.client().await;
        let removal = s.cleanup().await;
        let before = s.slots().await;
        assert!(s.retire(&removal).await.is_err());
        assert_eq!(s.slots().await, before);
        assert!(s.marker_metadata().await.is_none());
        assert_eq!(
            s.f.callback
                .f
                .secrets
                .record_reference(&source.scope, &source.handle)
                .await
                .unwrap(),
            Some(source.reference)
        );
        s.finish().await;
    }
}

#[tokio::test]
async fn dcr_private_copy_retirement_rejects_replaced_generation_and_forged_publication() {
    for refresh in [false, true] {
        let s = Subject::new(refresh, CredentialOwnership::ExtensionOwned).await;
        let source = s.client().await;
        let removal = s.cleanup().await;
        let before = s.slots().await;
        let original = s.document().await;
        let mut forged = original.clone();
        forged[s.native_key()]["projection"]["outputs"]["refresh_client"]["reference"] =
            serde_json::json!("unpublished-generation");
        s.set_document(&forged).await;
        assert!(s.retire(&removal).await.is_err());
        assert_eq!(s.slots().await, before);
        s.set_document(&original).await;
        let replacement = s.replace_client(&source).await;
        assert!(s.retire(&removal).await.is_err());
        assert_eq!(s.slots().await, before);
        assert!(s.marker_metadata().await.is_none());
        assert_eq!(
            s.f.callback
                .f
                .secrets
                .record_reference(&source.scope, &source.handle)
                .await
                .unwrap(),
            Some(replacement)
        );
        s.finish().await;
    }
}

#[tokio::test]
async fn dcr_private_copy_retirement_rolls_back_later_disposition_failure() {
    for refresh in [false, true] {
        let s = Subject::new(refresh, CredentialOwnership::ExtensionOwned).await;
        let source = s.client().await;
        let removal = s.cleanup().await;
        let before = s.slots().await;
        let db = s.f.callback.f.native.pool.get().await.unwrap();
        db.batch_execute("CREATE FUNCTION suppress_native_client_disposition() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.name LIKE '%-client-retirement' THEN RETURN NULL; END IF; RETURN NEW; END $$; CREATE TRIGGER suppress_native_client_disposition BEFORE UPDATE ON brassclaw_secrets FOR EACH ROW EXECUTE FUNCTION suppress_native_client_disposition();").await.unwrap();
        assert!(s.retire(&removal).await.is_err());
        assert_eq!(s.slots().await, before);
        assert!(s.marker_metadata().await.is_none());
        assert_eq!(
            s.f.callback
                .f
                .secrets
                .record_reference(&source.scope, &source.handle)
                .await
                .unwrap()
                .as_ref(),
            Some(&source.reference)
        );
        db.batch_execute("DROP TRIGGER suppress_native_client_disposition ON brassclaw_secrets")
            .await
            .unwrap();
        drop(db);
        s.retire(&removal).await.unwrap();
        s.assert_closed(&before, &source).await;
        s.finish().await;
    }
}

#[tokio::test]
async fn dcr_private_copy_retirement_rejects_preoccupied_disposition_and_partial_cleanup() {
    for refresh in [false, true] {
        let s = Subject::new(refresh, CredentialOwnership::ExtensionOwned).await;
        let removal = s.cleanup().await;
        let first = s.slots().await.remove(0);
        let SecretCustodyState::Original { context } = first.state else {
            panic!("actual private input")
        };
        s.f.callback
            .f
            .secrets
            .close_identity(
                first.scope,
                first.handle,
                brassclaw_secrets::SecretIdentityClosure::Original {
                    reference: first.reference,
                    context,
                },
            )
            .await
            .unwrap()
            .unwrap();
        let before = s.slots().await;
        let saved = s.account().await;
        let mut bad = saved.clone();
        bad.as_object_mut()
            .unwrap()
            .remove("auth_lifecycle_cleanup");
        s.set_account(&bad).await;
        assert!(s.retire(&removal).await.is_err());
        assert_eq!(s.slots().await, before);
        s.set_account(&saved).await;
        s.f.callback
            .f
            .secrets
            .put(
                s.scope().clone(),
                s.marker(),
                "foreign-marker-occupant".into(),
            )
            .await
            .unwrap();
        let occupied =
            s.f.callback
                .f
                .secrets
                .record_reference(s.scope(), &s.marker())
                .await
                .unwrap()
                .unwrap();
        assert!(s.retire(&removal).await.is_err());
        assert_eq!(s.slots().await, before);
        assert_eq!(
            s.f.callback
                .f
                .secrets
                .record_reference(s.scope(), &s.marker())
                .await
                .unwrap(),
            Some(occupied)
        );
        s.finish().await;
    }
}

#[tokio::test]
async fn dcr_private_copy_lost_ack_reconstructs_before_current_client_and_account() {
    use brassclaw_pg::test_support::{AckCutRule, AckCutTransport};
    use secrecy::ExposeSecret;
    for refresh in [false, true] {
        let s = Subject::new(refresh, CredentialOwnership::ExtensionOwned).await;
        let source = s.client().await;
        let removal = s.cleanup().await;
        let before = s.slots().await;
        let transport = AckCutTransport::start(
            s.f.callback.f.native.url.expose_secret(),
            vec![AckCutRule::next_commit(1)],
        )
        .await
        .unwrap();
        transport.pool.resize(1);
        let owner =
            PgAuthProductServices::new(transport.pool.clone(), s.f.callback.f.secrets.clone());
        transport.arm(1).unwrap();
        assert!(s.retire_with(&owner, &removal).await.is_err());
        assert_eq!(transport.cut_count(), 1);
        s.assert_closed(&before, &source).await;
        let after = s.slots().await;
        let marker = s.marker_metadata().await;
        let successor = s.replace_client(&source).await;
        let access = SecretHandle::new(format!(
            "dcr-retirement-successor-access-{}",
            s.f.request.id
        ))
        .unwrap();
        s.f.callback
            .f
            .secrets
            .put(
                source.scope.clone(),
                access.clone(),
                "independent-successor-access".into(),
            )
            .await
            .unwrap();
        let access_reference =
            s.f.callback
                .f
                .secrets
                .record_reference(&source.scope, &access)
                .await
                .unwrap()
                .unwrap();
        let mut account = s.account().await;
        account["status"] = serde_json::json!(brassclaw_auth::CredentialAccountStatus::Configured);
        account["access_secret"] = serde_json::json!(access);
        account["refresh_secret"] = serde_json::Value::Null;
        account["access_expires_at"] = serde_json::Value::Null;
        account
            .as_object_mut()
            .unwrap()
            .remove("auth_lifecycle_cleanup");
        s.set_account(&account).await;
        s.retire(&removal).await.unwrap();
        assert_eq!(s.account().await, account);
        assert_eq!(s.slots().await, after);
        assert_eq!(s.marker_metadata().await, marker);
        assert_eq!(
            s.f.callback
                .f
                .secrets
                .record_reference(&source.scope, &source.handle)
                .await
                .unwrap(),
            Some(successor)
        );
        assert_eq!(
            s.f.callback
                .f
                .secrets
                .record_reference(&source.scope, &access)
                .await
                .unwrap(),
            Some(access_reference)
        );
        transport.shutdown().await.unwrap();
        s.finish().await;
    }
}

#[tokio::test]
async fn dcr_private_copy_retirement_rejects_authenticated_but_foreign_disposition() {
    for refresh in [false, true] {
        let s = Subject::new(refresh, CredentialOwnership::ExtensionOwned).await;
        let source = s.client().await;
        let removal = s.cleanup().await;
        let before = s.slots().await;
        let context = serde_json::json!({"format":"native-auth-client-copy-retirement/1",
            "client_closure":{"format":"native-auth-client-copy-close/1","client":source,
                "publication":"different-canonical-publication","refresh":"different-token-generation"},
            "closed_client_reference":"not-the-actual-closure"});
        let written =
            s.f.callback
                .f
                .secrets
                .put_original(
                    s.scope().clone(),
                    s.marker(),
                    "native-auth-client-copy-retirement/1".into(),
                    context.clone(),
                )
                .await
                .unwrap()
                .unwrap();
        s.f.callback
            .f
            .secrets
            .close_identity(
                s.scope().clone(),
                s.marker(),
                brassclaw_secrets::SecretIdentityClosure::Original {
                    reference: written.reference,
                    context,
                },
            )
            .await
            .unwrap()
            .unwrap();
        let marker = s.marker_metadata().await;
        assert!(s.retire(&removal).await.is_err());
        assert_eq!(s.slots().await, before);
        assert_eq!(s.marker_metadata().await, marker);
        assert_eq!(
            s.f.callback
                .f
                .secrets
                .record_reference(&source.scope, &source.handle)
                .await
                .unwrap(),
            Some(source.reference)
        );
        s.finish().await;
    }
}

#[tokio::test]
async fn known_native_pages_retire_exact_dcr_copies_and_preserve_reusable_material() {
    for ownership in [
        CredentialOwnership::ExtensionOwned,
        CredentialOwnership::UserReusable,
    ] {
        for refresh in [false, true] {
            let s = Subject::new(refresh, ownership).await;
            let source = s.client().await;
            let before = s.slots().await;
            let removal = s.cleanup().await;
            let callbacks =
                s.f.facade
                    .retire_known_native_originals_page(&removal)
                    .await
                    .unwrap();
            let checkpoint = callbacks.auth_checkpoint().unwrap();
            let cursor: serde_json::Value =
                serde_json::from_str(checkpoint.cursor().unwrap()).unwrap();
            assert_eq!(cursor["phase"], "callbacks");
            if refresh && ownership == CredentialOwnership::ExtensionOwned {
                s.assert_closed(&before, &source).await;
            }
            let pending =
                s.f.facade
                    .retire_known_native_originals_page(&callbacks)
                    .await
                    .unwrap();
            assert!(!pending.auth_originals_complete());
            assert!(pending.auth_checkpoint().unwrap().has_unsettled_inventory());
            if ownership == CredentialOwnership::ExtensionOwned {
                s.assert_closed(&before, &source).await;
                if refresh {
                    // The older callback has superseded token outputs. It must
                    // retain quarantine, not borrow today's cleanup receipt.
                    assert_eq!(pending.auth_checkpoint().unwrap().quarantine().len(), 1);
                }
            } else {
                assert_eq!(s.slots().await, before);
                assert!(s.marker_metadata().await.is_none());
                assert_eq!(
                    s.f.callback
                        .f
                        .secrets
                        .record_reference(&source.scope, &source.handle)
                        .await
                        .unwrap(),
                    Some(source.reference)
                );
            }
            s.finish().await;
        }
    }
}
