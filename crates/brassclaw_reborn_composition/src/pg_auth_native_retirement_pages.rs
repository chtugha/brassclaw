//! Bounded known-original retirement through existing native Auth owners.
//! This sweep always leaves general Auth inventory pending; it never confirms
//! AuthOriginalsSettled, classifies unknown effects or performs issuer I/O.
use super::*;
use crate::auth_flow_custody::StoredAuthFlow;
use brassclaw_extensions::{
    ExtensionInstallationStore, ExtensionRemoval, ExtensionRemovalAuthCheckpoint,
    ExtensionRemovalAuthProblem, ExtensionRemovalAuthQuarantine, ExtensionRemovalPhase,
    PgExtensionInstallationStore,
};
use brassclaw_host_api::ExtensionId;
use std::collections::BTreeMap;

const FORMAT: &str = "native-auth-retirement-page/1";
const LEGACY_PRIVATE_FORMAT: &str = "known-private-auth-retirement-page/1";
const PRIVATE_FORMAT: &str = "known-private-auth-retirement-page/2";
const PAGE: usize = 20;
const MAX_DOCUMENT_BYTES: i32 = 262_144;

#[derive(Clone, Copy, PartialEq, Eq)]
enum PageKind {
    Native,
    Private,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Phase {
    Refreshes,
    Callbacks,
    Manuals,
    Dcrs,
    InventoryRequired,
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    tenant: String,
    removal: uuid::Uuid,
    installation: String,
    generation: uuid::Uuid,
    extension: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Position {
    scope_ref: String,
    id: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Cursor {
    format: String,
    binding: Binding,
    phase: Phase,
    after: Option<Position>,
}
impl Binding {
    fn new(removal: &ExtensionRemoval) -> Result<Self, AuthProductError> {
        Ok(Self {
            tenant: removal.tenant_id().as_str().into(),
            removal: removal.removal_id(),
            installation: removal.installation().installation_id().as_str().into(),
            generation: removal
                .installation()
                .generation()
                .ok_or(AuthProductError::BackendConflict)?
                .as_uuid(),
            extension: removal.installation().extension_id().as_str().into(),
        })
    }
}
impl Cursor {
    fn read(removal: &ExtensionRemoval, kind: PageKind) -> Result<Self, AuthProductError> {
        let binding = Binding::new(removal)?;
        let Some(checkpoint) = removal.auth_checkpoint() else {
            return Ok(Self {
                format: match kind {
                    PageKind::Native => FORMAT,
                    PageKind::Private => PRIVATE_FORMAT,
                }
                .into(),
                binding,
                phase: Phase::Refreshes,
                after: None,
            });
        };
        // Missing/foreign checkpoint semantics cannot be adopted or erased.
        let text = checkpoint
            .cursor()
            .ok_or(AuthProductError::BackendConflict)?;
        let mut cursor: Self =
            serde_json::from_str(text).map_err(|_| AuthProductError::BackendConflict)?;
        if cursor.binding != binding {
            return Err(AuthProductError::BackendConflict);
        }
        // A completed native-only sweep never covered Manual originals. Adopt
        // only its explicit, unblocked terminal marker, not a partial cursor or
        // a quarantined row whose reference seed belongs to the old format.
        if kind == PageKind::Private
            && cursor.format == FORMAT
            && cursor.phase == Phase::InventoryRequired
            && cursor.after.is_none()
            && checkpoint.quarantine().is_empty()
        {
            cursor.format = PRIVATE_FORMAT.into();
            cursor.phase = Phase::Manuals;
        }
        // A terminal /1 private sweep covered Manuals, never DCR originals.
        // Resume its partial phases with the old format/reference seed and old
        // terminal transition. Only an unblocked terminal can enter /2 DCR work.
        if kind == PageKind::Private
            && cursor.format == LEGACY_PRIVATE_FORMAT
            && cursor.phase == Phase::InventoryRequired
            && cursor.after.is_none()
            && checkpoint.quarantine().is_empty()
        {
            cursor.format = PRIVATE_FORMAT.into();
            cursor.phase = Phase::Dcrs;
        }
        let expected = match kind {
            PageKind::Native => FORMAT,
            PageKind::Private => PRIVATE_FORMAT,
        };
        let legacy_private = kind == PageKind::Private
            && cursor.format == LEGACY_PRIVATE_FORMAT
            && cursor.phase != Phase::Dcrs;
        if (cursor.format != expected && !legacy_private)
            || (kind == PageKind::Native && matches!(cursor.phase, Phase::Manuals | Phase::Dcrs))
        {
            return Err(AuthProductError::BackendConflict);
        }
        if let Some(after) = &cursor.after {
            let id =
                uuid::Uuid::parse_str(&after.id).map_err(|_| AuthProductError::BackendConflict)?;
            if id.is_nil()
                || id.to_string() != after.id
                || match cursor.phase {
                    Phase::Refreshes => {
                        after.scope_ref.len() != 64
                            || !after
                                .scope_ref
                                .bytes()
                                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                    }
                    Phase::Callbacks | Phase::Manuals | Phase::Dcrs => !after.scope_ref.is_empty(),
                    Phase::InventoryRequired => true,
                }
            {
                return Err(AuthProductError::BackendConflict);
            }
        }
        Ok(cursor)
    }
    fn reference_seed(&self) -> Result<String, AuthProductError> {
        let bytes = serde_json::to_vec(&(&self.format, &self.binding, self.phase))
            .map_err(|_| AuthProductError::BackendUnavailable)?;
        Ok(brassclaw_common::hashing::sha256_hex(&bytes))
    }
}

enum Selected {
    Refresh(brassclaw_auth::CredentialRefreshOriginal),
    Callback(
        AuthProductScope,
        Box<brassclaw_auth::OAuthCallbackReference>,
    ),
    Manual(AuthProductScope, ManualTokenSetupIdentity),
    Dcr(Box<brassclaw_auth::DcrRegistrationOriginal>),
    UnresolvedDcrEffect,
}
fn callback_candidate(
    data: serde_json::Value,
    tenant: &str,
    user: &str,
    id: &str,
    extension: &ExtensionId,
) -> Result<Option<Selected>, AuthProductError> {
    let document: StoredAuthFlow =
        serde_json::from_value(data).map_err(|_| AuthProductError::BackendConflict)?;
    if document.flow.id.to_string() != id
        || document.flow.scope.resource.tenant_id.as_str() != tenant
        || document.flow.scope.resource.user_id.as_str() != user
    {
        return Err(AuthProductError::BackendConflict);
    }
    let Some(native) = &document.native_callback else {
        return Ok(None);
    };
    let reference = native.dispatched.original.reference();
    let action = document
        .auth_custody
        .original_state(&document.flow, &reference)?
        .ok_or(AuthProductError::BackendConflict)?
        .action;
    if !action.published_account.as_ref().is_some_and(|account| {
        account.ownership == CredentialOwnership::ExtensionOwned
            && account.owner_extension.as_ref() == Some(extension)
    }) {
        return Ok(None);
    }
    // These are selectors only. The existing retirement owner authenticates
    // the canonical encrypted publication and every closure before any effect.
    Ok(Some(Selected::Callback(
        native.dispatched.original.scope.clone(),
        Box::new(reference),
    )))
}

fn retirement_problem(error: AuthProductError) -> ExtensionRemovalAuthProblem {
    match error {
        AuthProductError::BackendUnavailable => ExtensionRemovalAuthProblem::BackendUnavailable,
        _ => ExtensionRemovalAuthProblem::IdentityConflict,
    }
}
impl Selected {
    async fn retire(
        self,
        owner: &PgAuthProductServices,
        removal: &ExtensionRemoval,
    ) -> Result<bool, ExtensionRemovalAuthProblem> {
        let result = match self {
            Self::Refresh(original) => {
                owner
                    .retire_native_refresh_for_uninstall(removal, &original)
                    .await
            }
            Self::Callback(scope, reference) => {
                owner
                    .retire_native_callback_for_uninstall(removal, &scope, &reference)
                    .await
            }
            Self::Manual(scope, identity) => {
                Box::pin(owner.retire_manual_original_for_uninstall(removal, &scope, identity))
                    .await
            }
            Self::Dcr(original) => {
                owner
                    .retire_completed_dcr_original_for_uninstall(removal, &original)
                    .await
            }
            Self::UnresolvedDcrEffect => return Err(ExtensionRemovalAuthProblem::UnresolvedEffect),
        };
        result.map(|()| true).map_err(retirement_problem)
    }
}

fn dcr_candidate(
    data: serde_json::Value,
    tenant: &str,
    user: &str,
    id: &str,
    extension: &ExtensionId,
) -> Result<Option<Selected>, AuthProductError> {
    let document: StoredAuthFlow =
        serde_json::from_value(data).map_err(|_| AuthProductError::BackendConflict)?;
    if document.flow.id.to_string() != id
        || document.flow.scope.resource.tenant_id.as_str() != tenant
        || document.flow.scope.resource.user_id.as_str() != user
    {
        return Err(AuthProductError::BackendConflict);
    }
    let Some(action) = &document.auth_custody.dcr_registration else {
        return Ok(None);
    };
    if document.flow.status != brassclaw_auth::AuthFlowStatus::Completed {
        return Ok(None);
    }
    document
        .auth_custody
        .dcr_original_state(&document.flow, &action.original)?
        .ok_or(AuthProductError::BackendConflict)?;
    let callback = document
        .auth_custody
        .oauth_callback
        .as_ref()
        .ok_or(AuthProductError::BackendConflict)?;
    let selected = document
        .auth_custody
        .original_state(&document.flow, &callback.original.reference())?
        .ok_or(AuthProductError::BackendConflict)?;
    let account = selected
        .action
        .published_account
        .as_ref()
        .ok_or(AuthProductError::BackendConflict)?;
    let owned = account.ownership == CredentialOwnership::ExtensionOwned
        && account.owner_extension.as_ref() == Some(extension);
    selected.completed_flow()?;
    if !owned {
        return Ok(None);
    }
    // Selection only. The local owner authenticates every exact encrypted
    // original and current removal/account fence; this scan grants no authority.
    if !action.cleanup.remote_confirmed() {
        return Ok(Some(Selected::UnresolvedDcrEffect));
    }
    Ok(Some(Selected::Dcr(Box::new(action.original.clone()))))
}

impl PgAuthProductServices {
    /// Retire one bounded page of known published native refresh/callback
    /// originals after retained tenant account cleanup. Unselected/legacy/unknown
    /// material remains for general inventory; page exhaustion is not settlement.
    pub(crate) async fn retire_known_native_originals_page(
        &self,
        removal: &ExtensionRemoval,
    ) -> Result<ExtensionRemoval, AuthProductError> {
        self.retire_originals_page(removal, PageKind::Native).await
    }

    /// Include completed Manual and known DCR originals in the same bounded
    /// owner. Partial private /1 pages retain their original phases and seeds;
    /// only their unblocked terminal enters /2 DCR work. Unknown and unpublished
    /// material still requires general inventory and reconciliation.
    pub(crate) async fn retire_known_private_originals_page(
        &self,
        removal: &ExtensionRemoval,
    ) -> Result<ExtensionRemoval, AuthProductError> {
        self.retire_originals_page(removal, PageKind::Private).await
    }

    async fn retire_originals_page(
        &self,
        removal: &ExtensionRemoval,
        kind: PageKind,
    ) -> Result<ExtensionRemoval, AuthProductError> {
        let store =
            PgExtensionInstallationStore::new(self.pool.clone(), removal.tenant_id().as_str());
        let actual = store
            .removal_for_installation(removal.installation())
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)?
            .ok_or(AuthProductError::BackendConflict)?;
        if &actual != removal
            || removal.phase() != ExtensionRemovalPhase::Removing
            || !removal.accounts_complete()
            || removal.auth_originals_complete()
        {
            return Err(AuthProductError::BackendConflict);
        }
        let mut cursor = Cursor::read(removal, kind)?;
        if cursor.phase == Phase::InventoryRequired {
            return Err(AuthProductError::BackendConflict);
        }
        let after_scope = cursor.after.as_ref().map(|p| p.scope_ref.as_str());
        let after_id = cursor.after.as_ref().map(|p| p.id.as_str());
        let limit = i64::try_from(PAGE + 1).map_err(|_| AuthProductError::BackendUnavailable)?;
        let reference_seed = cursor.reference_seed()?;
        // Release this checkout before per-original retirement/checkpoint writes.
        // No enumeration transaction or second checkout spans another owner.
        let rows = {
            let client = self.pool.get().await.map_err(pool_err)?;
            match cursor.phase {
                Phase::Refreshes => client.query(
                    "SELECT CASE WHEN octet_length(data::text)<=$5 THEN data ELSE NULL END AS data,
                     CASE WHEN octet_length(scope_ref)<=64 THEN scope_ref ELSE NULL END AS scope_ref,
                     CASE WHEN octet_length(id)<=36 THEN id ELSE NULL END AS id,
                     CASE WHEN octet_length(account_id)<=36 THEN account_id ELSE NULL END AS account_id,
                     encode(sha256(convert_to(jsonb_build_array($6::text,scope_ref,id)::text,'UTF8')),'hex') AS row_reference
                     FROM brassclaw_product_auth_refreshes
                     WHERE tenant_id=$1 AND ($2::text IS NULL OR (scope_ref,id)>($2,$3))
                     ORDER BY scope_ref,id LIMIT $4",
                    &[&removal.tenant_id().as_str(), &after_scope, &after_id, &limit, &MAX_DOCUMENT_BYTES, &reference_seed],
                ).await.map_err(db_err)?,
                Phase::Callbacks | Phase::Manuals | Phase::Dcrs => client.query(
                    "SELECT CASE WHEN octet_length(data::text)<=$4 THEN data ELSE NULL END AS data,
                     CASE WHEN octet_length(user_id)<=$4 THEN user_id ELSE NULL END AS user_id,
                     CASE WHEN octet_length(id)<=36 THEN id ELSE NULL END AS id,
                     encode(sha256(convert_to(jsonb_build_array($5::text,'',id)::text,'UTF8')),'hex') AS row_reference
                     FROM brassclaw_product_auth_flows
                     WHERE tenant_id=$1 AND ($2::text IS NULL OR id>$2)
                     ORDER BY id LIMIT $3",
                    &[&removal.tenant_id().as_str(), &after_id, &limit, &MAX_DOCUMENT_BYTES, &reference_seed],
                ).await.map_err(db_err)?,
                Phase::InventoryRequired => return Err(AuthProductError::BackendConflict),
            }
        };
        let mut quarantine: BTreeMap<String, ExtensionRemovalAuthProblem> = removal
            .auth_checkpoint()
            .into_iter()
            .flat_map(|p| p.quarantine())
            .map(|p| (p.opaque_reference().into(), p.problem()))
            .collect();
        let mut last = None;
        for row in rows.iter().take(PAGE) {
            let reference: String = row.try_get("row_reference").map_err(db_err)?;
            let id: Option<String> = row.try_get("id").map_err(db_err)?;
            let scope_ref: Option<String> = if cursor.phase == Phase::Refreshes {
                row.try_get("scope_ref").map_err(db_err)?
            } else {
                Some(String::new())
            };
            // Oversized/invalid physical identities return an opaque hash,
            // never an unbounded identifier or permission to skip that row.
            let selected = match (
                &id,
                &scope_ref,
                row.try_get::<_, Option<serde_json::Value>>("data"),
            ) {
                (Some(id), Some(scope_ref), Ok(Some(data))) => match cursor.phase {
                    Phase::Refreshes => match row
                        .try_get::<_, Option<&str>>("account_id")
                        .map_err(db_err)?
                    {
                        Some(account) => super::refresh::known_native_uninstall_candidate(
                            data,
                            removal.tenant_id().as_str(),
                            scope_ref,
                            id,
                            account,
                            removal.installation().extension_id(),
                        )
                        .map(|p| p.map(Selected::Refresh)),
                        None => Err(AuthProductError::BackendConflict),
                    },
                    Phase::Callbacks => {
                        match row.try_get::<_, Option<&str>>("user_id").map_err(db_err)? {
                            Some(user) => callback_candidate(
                                data,
                                removal.tenant_id().as_str(),
                                user,
                                id,
                                removal.installation().extension_id(),
                            ),
                            None => Err(AuthProductError::BackendConflict),
                        }
                    }
                    Phase::Manuals => {
                        match row.try_get::<_, Option<&str>>("user_id").map_err(db_err)? {
                            Some(user) => Box::pin(
                                super::manual::known_manual_uninstall_candidate(
                                    &self.secret_store,
                                    data,
                                    removal.tenant_id().as_str(),
                                    user,
                                    id,
                                    removal.installation().extension_id(),
                                ),
                            )
                            .await
                            .map(|p| p.map(|(scope, identity)| Selected::Manual(scope, identity))),
                            None => Err(AuthProductError::BackendConflict),
                        }
                    }
                    Phase::Dcrs => {
                        match row.try_get::<_, Option<&str>>("user_id").map_err(db_err)? {
                            Some(user) => dcr_candidate(
                                data,
                                removal.tenant_id().as_str(),
                                user,
                                id,
                                removal.installation().extension_id(),
                            ),
                            None => Err(AuthProductError::BackendConflict),
                        }
                    }
                    Phase::InventoryRequired => return Err(AuthProductError::BackendConflict),
                },
                _ => Err(AuthProductError::BackendConflict),
            };
            let result = match selected {
                Ok(Some(selected)) => selected.retire(self, removal).await,
                Ok(None) => Ok(false),
                Err(error) => Err(retirement_problem(error)),
            };
            match result {
                Ok(true) => {
                    quarantine.remove(&reference);
                }
                // A previously quarantined row cannot disappear merely because
                // mutable metadata now makes it ineligible for this sweep.
                Ok(false) => {}
                Err(problem) => {
                    quarantine.insert(reference, problem);
                }
            }
            if let (Some(scope_ref), Some(id)) = (scope_ref, id) {
                last = Some(Position { scope_ref, id });
            }
        }
        if quarantine.is_empty() {
            if rows.len() > PAGE {
                cursor.after = last;
            } else {
                cursor.phase = match cursor.phase {
                    Phase::Refreshes => Phase::Callbacks,
                    Phase::Callbacks if kind == PageKind::Private => Phase::Manuals,
                    Phase::Manuals
                        if kind == PageKind::Private && cursor.format == PRIVATE_FORMAT =>
                    {
                        Phase::Dcrs
                    }
                    Phase::Callbacks | Phase::Manuals | Phase::Dcrs | Phase::InventoryRequired => {
                        Phase::InventoryRequired
                    }
                };
                cursor.after = None;
            }
        }
        let quarantines = quarantine
            .into_iter()
            .map(|(reference, problem)| {
                ExtensionRemovalAuthQuarantine::new(reference, problem)
                    .map_err(|_| AuthProductError::BackendConflict)
            })
            .collect::<Result<Vec<_>, _>>()?;
        // Even a completely successful known-original sweep retains a nonempty
        // InventoryRequired cursor. No source/row count can confirm all Auth.
        let checkpoint = ExtensionRemovalAuthCheckpoint::new(
            Some(serde_json::to_string(&cursor).map_err(|_| AuthProductError::BackendUnavailable)?),
            quarantines,
        )
        .map_err(|_| AuthProductError::BackendConflict)?;
        store
            .checkpoint_removal_auth(
                removal.initiated_by().clone(),
                removal.removal_id(),
                removal.revision(),
                checkpoint,
            )
            .await
            .map_err(|_| AuthProductError::BackendUnavailable)
    }
}
