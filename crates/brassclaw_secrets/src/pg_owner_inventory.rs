//! Existing PgSecretStore metadata only; this is never a runtime listing Tool.
use super::*;

const INDEX_DOMAIN: &[u8] = b"reborn/private-secret-owner-index/1";
const PAGE_BOUND: i64 = 100;
const MAX_IDENTITY_BYTES: i32 = 8_192;
const MAX_CIPHERTEXT_BYTES: i32 = 262_144;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SecretCandidateCursor {
    key: String,
    name: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SecretCandidateQuarantine {
    MissingOwnerIndex,
    UnauthenticatedOwnerOrGeneration,
}

pub enum SecretCandidate {
    Authenticated(Box<SecretCustodyMetadata>),
    /// Authenticated stable owner/reference, no Auth-domain or original
    /// invocation proof. Unknown ordinary bytes cannot be counted as settled.
    Ordinary {
        indexed_scope_hint: ResourceScope,
        handle: SecretHandle,
        encrypted_reference: String,
    },
    Unclassified {
        opaque_reference: String,
        /// Exact encrypted-generation correlation, computed before owner/target
        /// authentication. It proves no scope, Auth provenance, closure or
        /// eligibility. A missing/invalid physical handle has no such hint.
        encrypted_reference_hint: Option<String>,
        reason: SecretCandidateQuarantine,
    },
}

/// A bounded storage snapshot, never proof of lifecycle settlement or authority.
pub struct SecretCandidatePage {
    pub candidates: Vec<SecretCandidate>,
    pub next: Option<SecretCandidateCursor>,
    pub examined: usize,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct OwnerIndex {
    #[serde(deserialize_with = "crate::stored_scope::deserialize_stored_scope")]
    scope: ResourceScope,
    target_key: String,
    target_name: String,
    encrypted_reference: String,
}

fn owner_index_key(key: &str, name: &str) -> String {
    let input = crate::crypto::build_aad(INDEX_DOMAIN, &[key.as_bytes(), name.as_bytes()]);
    format!("secret-owner-index-v1:{:x}", Sha256::digest(input))
}

fn unavailable() -> SecretStoreError {
    SecretStoreError::StoreUnavailable {
        reason: "secret owner inventory is unavailable".into(),
    }
}

impl PgSecretStore {
    /// Call only after this owner writes or authenticates the exact target in
    /// this transaction under its actual secret lock. Never trusts a label.
    pub(super) async fn record_owner_index_in_transaction(
        &self,
        tx: &tokio_postgres::Transaction<'_>,
        scope: &ResourceScope,
        handle: &SecretHandle,
        key: &str,
        ciphertext: &str,
        version: i32,
    ) -> Result<(), SecretStoreError> {
        let payload = OwnerIndex {
            scope: scope.clone(),
            target_key: key.to_owned(),
            target_name: handle.as_str().to_owned(),
            encrypted_reference: self.encrypted_record_reference(key, handle, ciphertext, version),
        };
        let key = owner_index_key(key, handle.as_str());
        let aad = pg_record_aad(&self.tenant_id, &key, "payload", INDEX_DOMAIN);
        let bytes = serde_json::to_vec(&payload).map_err(|_| unavailable())?;
        let (ciphertext, salt) = self
            .crypto
            .encrypt(&bytes, &aad)
            .map_err(|_| unavailable())?;
        let encoded = encode_ciphertext(&salt, &ciphertext);
        let affected = tx
            .execute(
                "INSERT INTO brassclaw_secrets (tenant_id,scope,name,ciphertext,key_version)
             VALUES($1,$2,'payload',$3,1)
             ON CONFLICT(tenant_id,scope,name) DO UPDATE
             SET ciphertext=excluded.ciphertext,key_version=1,updated_at=now()",
                &[&self.tenant_id, &key, &encoded],
            )
            .await
            .map_err(map_pg_error)?;
        if affected != 1 {
            return Err(unavailable());
        }
        Ok(())
    }

    /// Capture metadata only after the known owner authenticates the exact
    /// generation. This does not migrate/re-encrypt the target, establish Auth
    /// provenance or create a lease. An unknown COMMIT acknowledgement is error.
    pub async fn capture_secret_owner_index_for_host_setup(
        &self,
        scope: &ResourceScope,
        handle: &SecretHandle,
        expected_reference: &str,
    ) -> Result<bool, SecretStoreError> {
        let mut client = self.pool.get().await.map_err(map_pg_pool_error)?;
        let tx = client.transaction().await.map_err(map_pg_error)?;
        self.lock_secret_records(&tx, &[(scope, handle)]).await?;
        let record = self
            .inspect_secret_in_transaction(&tx, scope, handle)
            .await?;
        let Some(record) = record else {
            tx.commit().await.map_err(map_pg_error)?;
            return Ok(false);
        };
        let reference = self.encrypted_record_reference(
            &record.key,
            handle,
            &record.ciphertext,
            record.version,
        );
        if reference != expected_reference {
            tx.commit().await.map_err(map_pg_error)?;
            return Ok(false);
        }
        let owner_scope = record
            .value
            .custody()
            .map(|body| body.scope())
            .unwrap_or(scope);
        self.record_owner_index_in_transaction(
            &tx,
            owner_scope,
            handle,
            &record.key,
            &record.ciphertext,
            record.version,
        )
        .await?;
        tx.commit().await.map_err(map_pg_error)?;
        Ok(true)
    }

    /// Trusted owner-side candidate inventory. It neither consumes a lease nor
    /// changes the selected material. No caller-supplied scope can bypass target
    /// AAD verification. Unproven records remain opaque, including old orphans.
    /// SQL bounds transported identities and ciphertext before Rust decoding.
    /// An oversized field fails the whole page without returning a continuation
    /// or treating the row as absent. This does not bound PostgreSQL evaluation
    /// memory, freeze later pages or establish lifecycle settlement.
    pub async fn inventory_secret_candidates_for_host_setup(
        &self,
        logical_tenant: &brassclaw_host_api::TenantId,
        after: Option<SecretCandidateCursor>,
    ) -> Result<SecretCandidatePage, SecretStoreError> {
        let mut client = self.pool.get().await.map_err(map_pg_pool_error)?;
        let tx = client
            .build_transaction()
            .isolation_level(tokio_postgres::IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(map_pg_error)?;
        let after_key = after.as_ref().map(|c| c.key.as_str());
        let after_name = after.as_ref().map(|c| c.name.as_str());
        let rows = tx
            .query(
                "SELECT CASE WHEN octet_length(scope)<=$5 THEN scope ELSE NULL END,
                        CASE WHEN octet_length(name)<=$5 THEN name ELSE NULL END,
                        CASE WHEN octet_length(ciphertext)<=$6 THEN ciphertext ELSE NULL END,
                        key_version FROM brassclaw_secrets
             WHERE tenant_id=$1 AND (scope LIKE 'secret:%' OR scope LIKE 'secret-v2:%')
             AND ($2::text IS NULL OR (scope COLLATE \"C\",name COLLATE \"C\")
                  > ($2 COLLATE \"C\",$3 COLLATE \"C\"))
             ORDER BY scope COLLATE \"C\",name COLLATE \"C\" LIMIT $4",
                &[
                    &self.tenant_id,
                    &after_key,
                    &after_name,
                    &PAGE_BOUND,
                    &MAX_IDENTITY_BYTES,
                    &MAX_CIPHERTEXT_BYTES,
                ],
            )
            .await
            .map_err(map_pg_error)?;
        let examined = rows.len();
        let full_page = examined == usize::try_from(PAGE_BOUND).map_err(|_| unavailable())?;
        let mut next = None;
        let mut candidates = Vec::new();
        for row in rows {
            let key = row.get::<_, Option<String>>(0).ok_or_else(unavailable)?;
            let name = row.get::<_, Option<String>>(1).ok_or_else(unavailable)?;
            let ciphertext = row.get::<_, Option<String>>(2).ok_or_else(unavailable)?;
            if full_page {
                next = Some(SecretCandidateCursor {
                    key: key.clone(),
                    name: name.clone(),
                });
            }
            let version: i32 = row.get(3);
            let handle = SecretHandle::new(name.clone());
            let index_key = owner_index_key(&key, &name);
            let index = tx
                .query_opt(
                    "SELECT CASE WHEN octet_length(ciphertext)<=$3 THEN ciphertext ELSE NULL END,
                            key_version FROM brassclaw_secrets
                 WHERE tenant_id=$1 AND scope=$2 AND name='payload'",
                    &[&self.tenant_id, &index_key, &MAX_CIPHERTEXT_BYTES],
                )
                .await
                .map_err(map_pg_error)?;
            // A present oversized index is a capacity failure, not a missing or
            // unauthenticated index candidate and not permission to skip it.
            if index
                .as_ref()
                .is_some_and(|row| row.get::<_, Option<&str>>(0).is_none())
            {
                return Err(unavailable());
            }
            let reason = if index.is_none() {
                SecretCandidateQuarantine::MissingOwnerIndex
            } else {
                SecretCandidateQuarantine::UnauthenticatedOwnerOrGeneration
            };
            let authenticated = (|| -> Result<Option<SecretCandidate>, SecretStoreError> {
                let index = index.as_ref().ok_or_else(unavailable)?;
                if index.get::<_, i32>(1) != 1 {
                    return Err(unavailable());
                }
                let stored = index.get::<_, Option<String>>(0).ok_or_else(unavailable)?;
                let (salt, body) = decode_ciphertext(&stored)?;
                let aad = pg_record_aad(&self.tenant_id, &index_key, "payload", INDEX_DOMAIN);
                let plaintext = self
                    .crypto
                    .decrypt(&body, &salt, &aad)
                    .map_err(|_| unavailable())?;
                let saved: OwnerIndex =
                    serde_json::from_str(plaintext.expose()).map_err(|_| unavailable())?;
                let handle = handle.as_ref().map_err(|_| unavailable())?;
                if saved.target_key != key
                    || saved.target_name != name
                    || saved.encrypted_reference
                        != self.encrypted_record_reference(&key, handle, &ciphertext, version)
                {
                    return Err(unavailable());
                }
                // Ordinary legacy decryption relies on the scoped caller's
                // row-selection precondition. A broad candidate scan must
                // explicitly preserve that precondition before authenticating.
                if key != secret_scope_str(&saved.scope, handle)
                    && key != legacy_secret_scope_str(&saved.scope, handle)
                {
                    return Err(unavailable());
                }
                let value = self.authenticate_secret_record(
                    &saved.scope,
                    handle,
                    &key,
                    &ciphertext,
                    version,
                )?;
                // A valid encrypted hint alone is insufficient: authenticate the
                // actual target BEFORE filtering another logical tenant.
                if saved.scope.tenant_id != *logical_tenant {
                    return Ok(None);
                }
                let record = AuthenticatedSecretRecord {
                    key: key.clone(),
                    ciphertext: ciphertext.clone(),
                    version,
                    value,
                };
                Ok(Some(match self.custody_metadata_for(&record, handle) {
                    Some(metadata) => SecretCandidate::Authenticated(Box::new(metadata)),
                    None => SecretCandidate::Ordinary {
                        indexed_scope_hint: saved.scope,
                        handle: handle.clone(),
                        encrypted_reference: saved.encrypted_reference,
                    },
                }))
            })();
            match authenticated {
                Ok(Some(candidate)) => candidates.push(candidate),
                Ok(None) => {} // Authenticated other logical tenant only.
                Err(_) => {
                    let input = crate::crypto::build_aad(
                        b"reborn/private-secret-quarantine/1",
                        &[
                            self.tenant_id.as_bytes(),
                            key.as_bytes(),
                            name.as_bytes(),
                            ciphertext.as_bytes(),
                            &version.to_be_bytes(),
                        ],
                    );
                    candidates.push(SecretCandidate::Unclassified {
                        opaque_reference: format!("{:x}", Sha256::digest(input)),
                        encrypted_reference_hint: handle.as_ref().ok().map(|handle| {
                            self.encrypted_record_reference(&key, handle, &ciphertext, version)
                        }),
                        reason,
                    });
                }
            }
        }
        tx.commit().await.map_err(map_pg_error)?;
        Ok(SecretCandidatePage {
            candidates,
            next,
            examined,
        })
    }
}
