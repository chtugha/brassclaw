//! Immutable authoring subjects. Retention supplies neither review evidence nor
//! activation: a validator Recipe must inspect this exact graph separately.

use std::sync::Arc;

use brassclaw_pg::{PgError, PgPool};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio_postgres::{IsolationLevel, Transaction};
use uuid::Uuid;

#[path = "review_installation_subject.rs"]
pub mod installation;
#[path = "review_selection_store.rs"]
pub mod selection;

#[path = "review_queue_binding.rs"]
pub mod queue;

#[path = "review_function_subject.rs"]
mod function;
use function::FunctionPartner;
pub use function::FunctionReviewPartnerDraft;

use crate::{
    association_contract::ComponentRevisionRef,
    component_revision::{
        ComponentRevisionDraft, RetainedComponentRevision, RetainedComponentSnapshot,
    },
    revision_store::{PgComponentRevisionStore, RevisionStoreError},
    value_contract::{ContractLimits, strict_json, validate_data_bounds},
};

const MAX_SUBJECT_BYTES: usize = 16_777_216;
use crate::revision_store::SnapshotReadLimits;
use brassclaw_host_api::task_preparation::RetainedPreparation;

#[derive(thiserror::Error)]
pub enum SubmissionStoreError {
    #[error("review submission database operation requires exact retry")]
    Database(#[source] PgError),
    #[error("review submission identity or base revision conflict")]
    Conflict,
    #[error("invalid immutable review subject")]
    Invalid,
    #[error("new class-50 review submissions are not supported; use a normal Recipe")]
    RetiredScaffold,
    #[error("review subject exceeds technical transport capacity")]
    Capacity,
    #[error(transparent)]
    Revisions(#[from] RevisionStoreError),
}
impl std::fmt::Debug for SubmissionStoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_string())
    }
}
fn database(error: impl Into<PgError>) -> SubmissionStoreError {
    SubmissionStoreError::Database(error.into())
}
fn hex(checksum: [u8; 32]) -> String {
    checksum.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    uuid: Uuid,
    class_code: i32,
    version: u64,
    checksum: String,
}
impl From<ComponentRevisionRef> for Reference {
    fn from(value: ComponentRevisionRef) -> Self {
        Self {
            uuid: value.uuid,
            class_code: value.class_code,
            version: value.version,
            checksum: hex(value.checksum),
        }
    }
}
impl Reference {
    fn parsed(&self) -> Result<ComponentRevisionRef, SubmissionStoreError> {
        if self.uuid.is_nil()
            || self.version == 0
            || self.version > i64::MAX as u64
            || !matches!(self.class_code, 0..=10 | 12..=23 | 50)
            || self.checksum.len() != 64
            || !self
                .checksum
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        {
            return Err(SubmissionStoreError::Invalid);
        }
        let mut checksum = [0; 32];
        for (slot, pair) in checksum
            .iter_mut()
            .zip(self.checksum.as_bytes().as_chunks::<2>().0.iter())
        {
            let digit = |c: u8| if c <= b'9' { c - b'0' } else { c - b'a' + 10 };
            *slot = digit(pair[0]) * 16 + digit(pair[1]);
        }
        Ok(ComponentRevisionRef {
            uuid: self.uuid,
            class_code: self.class_code,
            version: self.version,
            checksum,
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Subject {
    format: String,
    submission_id: Uuid,
    actor: String,
    candidate: Reference,
    candidate_bytes: String,
    base: Option<Reference>,
    dependencies: Vec<Reference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    expected_previous_version: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    function_partner: Option<FunctionPartner>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    preparation_bytes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    preparation_checksum: Option<String>,
}

/// Validated proposal, with all transitive dependency revisions selected by the
/// author. The graph may contain drafts; this says nothing about their approval.
/// No Debug implementation exposes candidate content or actor data.
pub struct ReviewSubmissionDraft {
    id: Uuid,
    actor: String,
    candidate: ComponentRevisionDraft,
    reference: ComponentRevisionRef,
    base: Option<ComponentRevisionRef>,
    dependencies: Vec<ComponentRevisionRef>,
    bytes: String,
    checksum: String,
    expected_previous_version: u64,
    function_partner: Option<FunctionPartner>,
    preparation: Option<RetainedPreparation>,
}
/// Complete accepted input for one new original subject. This data carries no
/// acknowledgement authority; Composition supplies its verified owner capture.
pub struct PreparedReviewContext {
    pub expected_previous_version: u64,
    pub partner: Option<FunctionReviewPartnerDraft>,
    pub preparation: RetainedPreparation,
}
struct DraftContext {
    observed_head: Option<u64>,
    function_partner: Option<FunctionPartner>,
    preparation: Option<RetainedPreparation>,
}
impl ReviewSubmissionDraft {
    /// Compare the complete immutable original after an uncertain commit. This
    /// does not retain a revision, fill missing records or choose new inputs.
    pub fn require_original(
        &self,
        original: &RetainedReviewSubmission,
    ) -> Result<(), SubmissionStoreError> {
        if original.subject_bytes != self.bytes || original.checksum != self.checksum {
            return Err(SubmissionStoreError::Conflict);
        }
        Ok(())
    }
    pub fn is_function_review(&self) -> bool {
        self.function_partner.is_some()
    }
    pub fn submission_id(&self) -> Uuid {
        self.id
    }
    pub fn candidate(&self) -> ComponentRevisionRef {
        self.reference
    }
    /// Exact author-selected lineage base, not approval or a current live head.
    pub fn base(&self) -> Option<ComponentRevisionRef> {
        self.base
    }
    pub fn candidate_document(&self) -> &serde_json::Value {
        self.candidate.document()
    }
    pub fn changed_roots(&self) -> Result<Vec<ComponentRevisionRef>, SubmissionStoreError> {
        let mut roots = vec![self.reference];
        if let Some(partner) = &self.function_partner
            && partner.is_changed()
        {
            roots.push(partner.reference()?);
        }
        roots.sort_by_key(|r| r.uuid);
        Ok(roots)
    }

    /// Original documents for changed roots only. Unchanged partners remain
    /// exact context, never additional queued/approval candidates.
    pub fn changed_root_documents(
        &self,
    ) -> Result<Vec<(ComponentRevisionRef, serde_json::Value)>, SubmissionStoreError> {
        let mut documents = vec![(self.reference, self.candidate.document().clone())];
        if let Some(partner) = &self.function_partner
            && let FunctionReviewPartnerDraft::Changed { candidate, .. } = partner.to_draft()?
        {
            documents.push((partner.reference()?, candidate.document().clone()));
        }
        documents.sort_by_key(|(reference, _)| reference.uuid);
        Ok(documents)
    }

    pub fn new(
        id: Uuid,
        actor: &str,
        candidate: ComponentRevisionDraft,
        base: Option<ComponentRevisionRef>,
        dependencies: Vec<ComponentRevisionRef>,
    ) -> Result<Self, SubmissionStoreError> {
        Self::build(
            id,
            actor,
            candidate,
            base,
            dependencies,
            DraftContext {
                observed_head: None,
                function_partner: None,
                preparation: None,
            },
        )
    }

    /// The review base is lineage, not the allocation counter. A package draft
    /// or another unactivated proposal may have allocated intervening versions.
    /// Callers must observe the head and retain it exactly for uncertain retries.
    pub fn new_after_head(
        id: Uuid,
        actor: &str,
        candidate: ComponentRevisionDraft,
        base: Option<ComponentRevisionRef>,
        dependencies: Vec<ComponentRevisionRef>,
        expected_previous_version: u64,
    ) -> Result<Self, SubmissionStoreError> {
        Self::build(
            id,
            actor,
            candidate,
            base,
            dependencies,
            DraftContext {
                observed_head: Some(expected_previous_version),
                function_partner: None,
                preparation: None,
            },
        )
    }

    /// One function review, with either two changed roots or one changed root
    /// and an exact unchanged partner. The latter is context, not reapproval.
    /// No candidate partner must already be approved merely to retain a draft.
    pub fn new_function(
        id: Uuid,
        actor: &str,
        candidate: ComponentRevisionDraft,
        base: Option<ComponentRevisionRef>,
        dependencies: Vec<ComponentRevisionRef>,
        expected_previous_version: u64,
        partner: FunctionReviewPartnerDraft,
    ) -> Result<Self, SubmissionStoreError> {
        let partner = FunctionPartner::from_draft(partner)?;
        Self::build(
            id,
            actor,
            candidate,
            base,
            dependencies,
            DraftContext {
                observed_head: Some(expected_previous_version),
                function_partner: Some(partner),
                preparation: None,
            },
        )
    }

    /// New original subject with one complete, owner-acknowledged preparation.
    /// This encodes data only; the application owner supplies acknowledgement.
    pub fn new_prepared(
        id: Uuid,
        actor: &str,
        candidate: ComponentRevisionDraft,
        base: Option<ComponentRevisionRef>,
        dependencies: Vec<ComponentRevisionRef>,
        context: PreparedReviewContext,
    ) -> Result<Self, SubmissionStoreError> {
        let PreparedReviewContext {
            expected_previous_version,
            partner,
            preparation,
        } = context;
        Self::build(
            id,
            actor,
            candidate,
            base,
            dependencies,
            DraftContext {
                observed_head: Some(expected_previous_version),
                function_partner: partner.map(FunctionPartner::from_draft).transpose()?,
                preparation: Some(preparation),
            },
        )
    }
    pub fn preparation(&self) -> Option<&RetainedPreparation> {
        self.preparation.as_ref()
    }
    fn graph_limits(&self) -> Result<SnapshotReadLimits, SubmissionStoreError> {
        self.preparation
            .as_ref()
            .map(SnapshotReadLimits::captured)
            .transpose()
            .map(|p| p.unwrap_or_else(SnapshotReadLimits::legacy_graph))
            .map_err(Into::into)
    }

    fn build(
        id: Uuid,
        actor: &str,
        candidate: ComponentRevisionDraft,
        base: Option<ComponentRevisionRef>,
        mut dependencies: Vec<ComponentRevisionRef>,
        context: DraftContext,
    ) -> Result<Self, SubmissionStoreError> {
        let DraftContext {
            observed_head,
            function_partner,
            preparation,
        } = context;
        if id.is_nil() || actor.trim().is_empty() || actor.len() > 2048 {
            return Err(SubmissionStoreError::Invalid);
        }
        if let Some(original) = &preparation {
            original
                .require_canonical()
                .map_err(|_| SubmissionStoreError::Invalid)?;
        }
        let graph_limits = preparation
            .as_ref()
            .map(SnapshotReadLimits::captured)
            .transpose()?
            .unwrap_or_else(SnapshotReadLimits::legacy_graph);
        if dependencies
            .len()
            .checked_add(1 + usize::from(function_partner.is_some()))
            .is_none_or(|count| count > graph_limits.max_revisions())
        {
            return Err(SubmissionStoreError::Capacity);
        }
        let expected_previous_version =
            observed_head.unwrap_or_else(|| base.map_or(0, |base| base.version));
        let reference = candidate_reference(&candidate, base, expected_previous_version)?;
        let partner_ref = function_partner
            .as_ref()
            .map(FunctionPartner::reference)
            .transpose()?;
        if let Some(partner) = partner_ref
            && (observed_head.is_none()
                || partner.uuid == reference.uuid
                || !matches!(
                    (reference.class_code, partner.class_code),
                    (1..=3, 22) | (22, 1..=3)
                ))
        {
            return Err(SubmissionStoreError::Invalid);
        }
        dependencies.sort();
        if dependencies
            .windows(2)
            .any(|pair| pair[0].uuid == pair[1].uuid)
        {
            return Err(SubmissionStoreError::Invalid);
        }
        for dependency in &dependencies {
            Reference::from(*dependency).parsed()?;
            if dependency.uuid == reference.uuid
                || partner_ref.is_some_and(|partner| partner.uuid == dependency.uuid)
            {
                return Err(SubmissionStoreError::Invalid);
            }
        }
        dependencies.sort();
        let subject = Subject {
            format: if preparation.is_some() {
                "component-review-submission/4"
            } else if function_partner.is_some() {
                "component-review-submission/3"
            } else if observed_head.is_some() {
                "component-review-submission/2"
            } else {
                "component-review-submission/1"
            }
            .into(),
            submission_id: id,
            actor: actor.into(),
            candidate: reference.into(),
            candidate_bytes: candidate.exact_bytes().into(),
            base: base.map(Into::into),
            dependencies: dependencies.iter().copied().map(Into::into).collect(),
            expected_previous_version: observed_head,
            function_partner: function_partner.clone(),
            preparation_bytes: preparation.as_ref().map(|p| p.bytes().to_owned()),
            preparation_checksum: preparation.as_ref().map(|p| p.checksum().to_owned()),
        };
        let bytes = serde_json::to_string(&subject).map_err(|_| SubmissionStoreError::Invalid)?;
        if let Some(original) = &preparation {
            strict_json(&bytes, preparation_value_limits(original)?)
                .map_err(|_| SubmissionStoreError::Capacity)?;
        } else if bytes.len() > MAX_SUBJECT_BYTES {
            return Err(SubmissionStoreError::Capacity);
        }
        let checksum = hex(Sha256::digest(bytes.as_bytes()).into());
        Ok(Self {
            id,
            actor: actor.into(),
            candidate,
            reference,
            base,
            dependencies,
            bytes,
            checksum,
            expected_previous_version,
            function_partner,
            preparation,
        })
    }
}

fn candidate_reference(
    candidate: &ComponentRevisionDraft,
    base: Option<ComponentRevisionRef>,
    expected_previous_version: u64,
) -> Result<ComponentRevisionRef, SubmissionStoreError> {
    if let Some(base) = base {
        Reference::from(base).parsed()?;
        if base.uuid != candidate.uuid() || base.class_code != candidate.class_code() {
            return Err(SubmissionStoreError::Invalid);
        }
    }
    if base.is_none() && expected_previous_version != 0
        || base.is_some_and(|base| base.version > expected_previous_version)
    {
        return Err(SubmissionStoreError::Invalid);
    }
    let version = expected_previous_version
        .checked_add(1)
        .filter(|version| *version <= i64::MAX as u64)
        .ok_or(SubmissionStoreError::Invalid)?;
    Ok(ComponentRevisionRef {
        uuid: candidate.uuid(),
        class_code: candidate.class_code(),
        version,
        checksum: candidate.checksum(),
    })
}

/// Retained role and exact identity. Context does not assert prior approval.
#[derive(Clone, Copy)]
pub struct RetainedFunctionPartner {
    pub reference: ComponentRevisionRef,
    pub changed: bool,
    pub base: Option<ComponentRevisionRef>,
}

pub struct RetainedReviewSubmission {
    pub id: Uuid,
    pub actor: String,
    pub candidate: ComponentRevisionRef,
    pub function_partner: Option<RetainedFunctionPartner>,
    pub base: Option<ComponentRevisionRef>,
    pub dependencies: Vec<ComponentRevisionRef>,
    pub subject_bytes: String,
    pub checksum: String,
    pub snapshot: RetainedComponentSnapshot,
    pub preparation: Option<RetainedPreparation>,
}

/// Integrity-checked original owned by exactly one still-open transaction.
/// No caller constructor, mutation or serialization; this carries no approval
/// and cannot certify COMMIT. Historical readers keep their complete checks.
pub struct CheckedReviewSubmission<'checked, 'connection> {
    tx: &'checked Transaction<'connection>,
    subject: RetainedReviewSubmission,
}
impl CheckedReviewSubmission<'_, '_> {
    pub fn subject(&self) -> &RetainedReviewSubmission {
        &self.subject
    }
    pub fn into_subject(self) -> RetainedReviewSubmission {
        self.subject
    }
    pub fn require_transaction(&self, tx: &Transaction<'_>) -> Result<(), SubmissionStoreError> {
        if !std::ptr::eq(self.tx, tx) {
            return Err(SubmissionStoreError::Invalid);
        }
        Ok(())
    }
    /// Compare a retry with this owner's fully checked immutable original.
    /// Captured preparation policies remain part of the comparison even when
    /// their values do not appear in the historical subject envelope.
    pub fn require_proposal(
        &self,
        draft: &ReviewSubmissionDraft,
    ) -> Result<(), SubmissionStoreError> {
        require_original_proposal(&self.subject, draft)
    }
}

fn require_original_proposal(
    existing: &RetainedReviewSubmission,
    draft: &ReviewSubmissionDraft,
) -> Result<(), SubmissionStoreError> {
    if existing.subject_bytes != draft.bytes
        || existing.checksum != draft.checksum
        || !existing
            .snapshot
            .revisions()
            .get(&draft.reference.uuid)
            .ok_or(SubmissionStoreError::Conflict)?
            .draft()
            .same_preparation(&draft.candidate)
    {
        return Err(SubmissionStoreError::Conflict);
    }
    if let Some(partner) = &draft.function_partner
        && let FunctionReviewPartnerDraft::Changed { candidate, .. } = partner.to_draft()?
        && !existing
            .snapshot
            .revisions()
            .get(&candidate.uuid())
            .ok_or(SubmissionStoreError::Conflict)?
            .draft()
            .same_preparation(&candidate)
    {
        return Err(SubmissionStoreError::Conflict);
    }
    Ok(())
}

/// Durable review intent read from the submission's exact immutable link. It
/// contains no selected validator, claim, attempt, verdict or approval grant.
pub struct RetainedReviewRequest {
    submission_id: Uuid,
    subject_checksum: String,
}
impl RetainedReviewRequest {
    pub fn submission_id(&self) -> Uuid {
        self.submission_id
    }
    pub fn subject_checksum(&self) -> &str {
        &self.subject_checksum
    }
}

/// Complete typed input read from immutable storage, never a validator verdict.
/// Private construction prevents caller-supplied success JSON from masquerading
/// as a trusted subject. Source text remains data inside exact revision bytes.
pub struct RetainedValidatorSubject {
    value: serde_json::Value,
    candidate: ComponentRevisionRef,
    submission_id: Uuid,
    subject_checksum: String,
    function_review: bool,
}
impl RetainedValidatorSubject {
    pub fn value(&self) -> &serde_json::Value {
        &self.value
    }
    pub fn candidate(&self) -> ComponentRevisionRef {
        self.candidate
    }
    /// Single-class coverage cannot establish complete joint function review.
    pub fn is_function_review(&self) -> bool {
        self.function_review
    }
    /// Original immutable submission identity, not a review or task approval.
    pub fn submission_id(&self) -> Uuid {
        self.submission_id
    }
    /// Covers the original candidate, lineage base and exact dependency choice.
    /// It is distinct from the validator program's own selection checksum.
    pub fn subject_checksum(&self) -> &str {
        &self.subject_checksum
    }
}

fn revision_input(
    revision: &RetainedComponentRevision,
    limits: ContractLimits,
) -> Result<serde_json::Value, SubmissionStoreError> {
    // The entire envelope is typed data, including declared dependencies and
    // exact association bytes. Projecting just `document` loses those fields.
    let envelope = strict_json(revision.draft().exact_bytes(), limits)
        .map_err(|_| SubmissionStoreError::Capacity)?;
    Ok(serde_json::json!({
        "reference": Reference::from(revision.reference()),
        "revision_bytes": revision.draft().exact_bytes(),
        "revision": envelope,
    }))
}

#[derive(Clone)]
pub struct PgReviewSubmissionStore {
    pool: Arc<PgPool>,
}

enum CandidateRetention {
    Stage,
    Existing,
}

impl PgReviewSubmissionStore {
    pub fn new(pool: Arc<PgPool>) -> Self {
        Self { pool }
    }

    /// A stable ID plus identical subject recovers an unknown commit before
    /// attempting a new version allocation. Changed bytes/actor/base conflict.
    pub async fn submit(
        &self,
        draft: &ReviewSubmissionDraft,
    ) -> Result<RetainedReviewSubmission, SubmissionStoreError> {
        let mut client = brassclaw_pg::transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(database)?,
        );
        let tx = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .start()
            .await
            .map_err(database)?;
        let retained = Self::submit_in_transaction(&tx, draft).await?;
        tx.commit().await.map_err(database)?;
        client.recycle_after_commit();
        Ok(retained)
    }

    /// Attach a review to an already retained exact draft, without allocating
    /// another revision or moving its head. The subject still validates its
    /// base, complete selected graph and exact stored bytes. Identical retry
    /// recovers a committed submission; a conflicting/concurrent write errors
    /// and must be retried with the same subject, never a changed candidate.
    pub async fn submit_retained(
        &self,
        draft: &ReviewSubmissionDraft,
    ) -> Result<RetainedReviewSubmission, SubmissionStoreError> {
        let mut client = brassclaw_pg::transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(database)?,
        );
        let tx = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .start()
            .await
            .map_err(database)?;
        let retained = Self::retain_subject(&tx, draft, CandidateRetention::Existing).await?;
        tx.commit().await.map_err(database)?;
        client.recycle_after_commit();
        Ok(retained)
    }

    /// Join an author-owned repeatable-read transaction. The owner must roll
    /// back on error and acknowledge success only after the actual commit.
    pub async fn submit_in_transaction(
        tx: &Transaction<'_>,
        draft: &ReviewSubmissionDraft,
    ) -> Result<RetainedReviewSubmission, SubmissionStoreError> {
        Self::retain_subject(tx, draft, CandidateRetention::Stage).await
    }

    /// Reuse an original checked by this owner only in the same transaction.
    /// Existing subjects still pass the full immutable reader and exact retry
    /// comparison; new subjects retain all revision, graph, CAS and request checks.
    pub async fn submit_checked_in_transaction<'checked, 'connection>(
        tx: &'checked Transaction<'connection>,
        draft: &ReviewSubmissionDraft,
    ) -> Result<CheckedReviewSubmission<'checked, 'connection>, SubmissionStoreError> {
        let subject = Self::retain_subject(tx, draft, CandidateRetention::Stage).await?;
        Ok(CheckedReviewSubmission { tx, subject })
    }

    /// Full historical read, sealed to this exact caller transaction for
    /// selection/validator-input reuse. This does not certify COMMIT or review.
    pub async fn read_checked_in_transaction<'checked, 'connection>(
        tx: &'checked Transaction<'connection>,
        id: Uuid,
    ) -> Result<Option<CheckedReviewSubmission<'checked, 'connection>>, SubmissionStoreError> {
        Ok(Self::read_in_transaction(tx, id)
            .await?
            .map(|subject| CheckedReviewSubmission { tx, subject }))
    }

    async fn retain_subject(
        tx: &Transaction<'_>,
        draft: &ReviewSubmissionDraft,
        retention: CandidateRetention,
    ) -> Result<RetainedReviewSubmission, SubmissionStoreError> {
        require_snapshot(tx).await?;
        if let Some(existing) = read(tx, draft.id).await? {
            require_original_proposal(&existing, draft)?;
            return Ok(existing);
        }
        // Historical bytes and identical original retries stay readable above.
        // Only a fresh primary review is rejected, before either retention mode
        // can allocate a revision/head or create a V149 review request. Keep
        // class-10 root review and exact historical dependency/base refs intact.
        if draft.candidate.class_code() == 50 {
            return Err(SubmissionStoreError::RetiredScaffold);
        }
        const INSERT: &str = "INSERT INTO reborn_component_review_submissions (submission_id,actor,component_id,candidate_version,base_version,subject_bytes,checksum) VALUES ($1,$2,$3,$4,$5,$6,$7)";
        let request_bytes = brassclaw_pg::wire_capacity::unnamed_typed_request_bytes(
            INSERT.len(),
            &[
                16,
                draft.actor.len(),
                16,
                8,
                if draft.base.is_some() { 8 } else { 0 },
                draft.bytes.len(),
                draft.checksum.len(),
            ],
        )
        .ok_or(SubmissionStoreError::Capacity)?;
        if draft
            .preparation
            .as_ref()
            .is_some_and(|p| request_bytes as u64 > p.policy().max_ipc_frame_bytes)
        {
            return Err(SubmissionStoreError::Capacity);
        }
        let mut changes = vec![(
            &draft.candidate,
            draft.base,
            draft.expected_previous_version,
            draft.reference,
        )];
        let partner_draft = draft
            .function_partner
            .as_ref()
            .map(FunctionPartner::to_draft)
            .transpose()?;
        if let Some(FunctionReviewPartnerDraft::Changed {
            candidate,
            base,
            expected_previous_version,
        }) = &partner_draft
        {
            changes.push((
                candidate,
                *base,
                *expected_previous_version,
                draft
                    .function_partner
                    .as_ref()
                    .ok_or(SubmissionStoreError::Invalid)?
                    .reference()?,
            ));
        }
        // Consistent lock order for opposite primary/partner orderings. A failure
        // rolls back both allocations; never acknowledge the first staged root.
        changes.sort_by_key(|(candidate, _, _, _)| candidate.uuid());
        for (candidate, base, head, expected) in changes {
            if let Some(base) = base {
                PgComponentRevisionStore::read_revision_in_transaction(tx, base)
                    .await
                    .map_err(|error| match error {
                        // The operator's exact lineage selection conflicts with
                        // retained identity/bytes. Preserve the original 409
                        // contract for either changed root, before allocation.
                        RevisionStoreError::Integrity => SubmissionStoreError::Conflict,
                        other => SubmissionStoreError::Revisions(other),
                    })?;
            }
            let actual = match retention {
                CandidateRetention::Stage => {
                    PgComponentRevisionStore::stage_in_transaction(tx, candidate, head).await?
                }
                CandidateRetention::Existing => {
                    let original =
                        PgComponentRevisionStore::read_revision_in_transaction(tx, expected)
                            .await?;
                    if !original.draft().same_preparation(candidate) {
                        return Err(SubmissionStoreError::Conflict);
                    }
                    expected
                }
            };
            if actual != expected {
                return Err(SubmissionStoreError::Invalid);
            }
        }
        let staged = draft.reference;
        let (roots, references) = subject_references(draft)?;
        let snapshot = PgComponentRevisionStore::read_exact_in_transaction(
            tx,
            &roots,
            &references,
            draft.graph_limits()?,
        )
        .await?;
        let function_partner = retained_partner(draft, &snapshot)?;
        let version = staged.version as i64;
        let base_version = draft.base.map(|base| base.version as i64);
        use futures_util::{TryStreamExt, pin_mut};
        use tokio_postgres::types::{ToSql, Type};
        let params: [(&(dyn ToSql + Sync), Type); 7] = [
            (&draft.id, Type::UUID),
            (&draft.actor, Type::TEXT),
            (&staged.uuid, Type::UUID),
            (&version, Type::INT8),
            (&base_version, Type::INT8),
            (&draft.bytes, Type::TEXT),
            (&draft.checksum, Type::TEXT),
        ];
        let rows = tx.query_typed_raw(INSERT, params).await.map_err(database)?;
        pin_mut!(rows);
        while rows.try_next().await.map_err(database)?.is_some() {}
        verify_request(tx, draft.id, &draft.checksum).await?;
        Ok(RetainedReviewSubmission {
            id: draft.id,
            actor: draft.actor.clone(),
            candidate: staged,
            function_partner,
            base: draft.base,
            dependencies: draft.dependencies.clone(),
            subject_bytes: draft.bytes.clone(),
            checksum: draft.checksum.clone(),
            snapshot,
            preparation: draft.preparation.clone(),
        })
    }

    /// Exact immutable subject read in the caller's coherent catalogue snapshot.
    /// This verifies retention/integrity, never grants component approval.
    pub async fn read_in_transaction(
        tx: &Transaction<'_>,
        id: Uuid,
    ) -> Result<Option<RetainedReviewSubmission>, SubmissionStoreError> {
        if id.is_nil() {
            return Err(SubmissionStoreError::Invalid);
        }
        require_snapshot(tx).await?;
        read(tx, id).await
    }

    /// Resolve one work reference in the same snapshot as the complete subject
    /// and validator selection. This never claims work or invokes a scheduler.
    pub async fn read_review_request_in_transaction(
        tx: &Transaction<'_>,
        id: Uuid,
    ) -> Result<Option<RetainedReviewRequest>, SubmissionStoreError> {
        if id.is_nil() {
            return Err(SubmissionStoreError::Invalid);
        }
        require_snapshot(tx).await?;
        let Some(row) = tx.query_opt(
            "SELECT s.checksum,r.subject_checksum,s.checksum=encode(sha256(convert_to(s.subject_bytes,'UTF8')),'hex')
             FROM reborn_component_review_submissions s
             LEFT JOIN reborn_component_review_requests r USING(submission_id)
             WHERE s.submission_id=$1", &[&id],
        ).await.map_err(database)? else {
            return Ok(None);
        };
        let checksum: String = row.get(0);
        if row.get::<_, Option<String>>(1).as_deref() != Some(checksum.as_str())
            || !row.get::<_, bool>(2)
        {
            return Err(SubmissionStoreError::Invalid);
        }
        Ok(Some(RetainedReviewRequest {
            submission_id: id,
            subject_checksum: checksum,
        }))
    }

    /// Prepare the full proposed graph for a privately selected validator Recipe
    /// in the same snapshot as its selection. Limits come from the acknowledged
    /// preparation policy; exceeding them rejects the whole input, never trims it.
    /// The base is comparison-only: submissions retain its exact root reference,
    /// not its historical dependency-version graph or an approval receipt.
    pub async fn read_validator_subject_in_transaction(
        tx: &Transaction<'_>,
        id: Uuid,
        limits: ContractLimits,
    ) -> Result<Option<RetainedValidatorSubject>, SubmissionStoreError> {
        validate_data_bounds(&serde_json::Value::Null, limits)
            .map_err(|_| SubmissionStoreError::Capacity)?;
        let Some(subject) = Self::read_in_transaction(tx, id).await? else {
            return Ok(None);
        };
        Self::validator_subject(tx, &subject, limits)
            .await
            .map(Some)
    }

    /// Build the same complete bounded input without restoring a graph already
    /// checked by this owner in this exact transaction. Never accepts raw data.
    pub async fn validator_subject_from_checked_in_transaction(
        tx: &Transaction<'_>,
        checked: &CheckedReviewSubmission<'_, '_>,
        limits: ContractLimits,
    ) -> Result<RetainedValidatorSubject, SubmissionStoreError> {
        checked.require_transaction(tx)?;
        validate_data_bounds(&serde_json::Value::Null, limits)
            .map_err(|_| SubmissionStoreError::Capacity)?;
        Self::validator_subject(tx, checked.subject(), limits).await
    }

    async fn validator_subject(
        tx: &Transaction<'_>,
        subject: &RetainedReviewSubmission,
        limits: ContractLimits,
    ) -> Result<RetainedValidatorSubject, SubmissionStoreError> {
        let limits = subject
            .preparation
            .as_ref()
            .map(preparation_value_limits)
            .transpose()?
            .unwrap_or(limits);
        let candidate = subject
            .snapshot
            .revisions()
            .get(&subject.candidate.uuid)
            .ok_or(SubmissionStoreError::Invalid)?;
        let base = match subject.base {
            Some(reference) => {
                Some(PgComponentRevisionStore::read_revision_in_transaction(tx, reference).await?)
            }
            None => None,
        };
        let partner_base = match subject.function_partner.and_then(|partner| partner.base) {
            Some(reference) => {
                Some(PgComponentRevisionStore::read_revision_in_transaction(tx, reference).await?)
            }
            None => None,
        };
        // Exact text is necessarily present in the eventual envelope. Reject
        // this lower bound before cloning/parsing all revisions for transport.
        subject
            .snapshot
            .revisions()
            .values()
            .chain(base.iter())
            .chain(partner_base.iter())
            .try_fold(subject.subject_bytes.len(), |bytes, revision| {
                bytes.checked_add(revision.draft().exact_bytes().len())
            })
            .filter(|bytes| *bytes <= limits.max_bytes)
            .ok_or(SubmissionStoreError::Capacity)?;
        // Check borrowed documents before duplicating them into transport data.
        for revision in subject
            .snapshot
            .revisions()
            .values()
            .chain(base.iter())
            .chain(partner_base.iter())
        {
            validate_data_bounds(revision.draft().document(), limits)
                .map_err(|_| SubmissionStoreError::Capacity)?;
        }
        let dependencies = subject
            .snapshot
            .revisions()
            .values()
            .filter(|revision| {
                revision.reference().uuid != subject.candidate.uuid
                    && subject
                        .function_partner
                        .is_none_or(|partner| partner.reference.uuid != revision.reference().uuid)
            })
            .map(|revision| revision_input(revision, limits))
            .collect::<Result<Vec<_>, _>>()?;
        let submission_id = subject.id;
        let subject_checksum = subject.checksum.clone();
        let mut value = serde_json::json!({
            "format": if subject.function_partner.is_some() { "component-validator-subject/2" } else { "component-validator-subject/1" },
            "submission_id": subject.id,
            "actor": subject.actor,
            "subject_bytes": subject.subject_bytes,
            "subject_checksum": subject.checksum,
            "candidate": revision_input(candidate, limits)?,
            "dependencies": dependencies,
            "base_comparison": base.as_ref().map(|revision| revision_input(revision, limits)).transpose()?,
        });
        if let Some(partner) = subject.function_partner {
            let revision = subject
                .snapshot
                .revisions()
                .get(&partner.reference.uuid)
                .ok_or(SubmissionStoreError::Invalid)?;
            value["function_partner"] = serde_json::json!({
                "role": if partner.changed { "changed" } else { "context" },
                "component": revision_input(revision, limits)?,
                "base_comparison": partner_base.as_ref().map(|revision| revision_input(revision, limits)).transpose()?,
            });
        }
        validate_data_bounds(&value, limits).map_err(|_| SubmissionStoreError::Capacity)?;
        Ok(RetainedValidatorSubject {
            value,
            candidate: subject.candidate,
            submission_id,
            subject_checksum,
            function_review: subject.function_partner.is_some(),
        })
    }

    pub async fn read(
        &self,
        id: Uuid,
    ) -> Result<Option<RetainedReviewSubmission>, SubmissionStoreError> {
        if id.is_nil() {
            return Err(SubmissionStoreError::Invalid);
        }
        let mut client = brassclaw_pg::transaction_client::TransactionClient::from_client(
            self.pool.get().await.map_err(database)?,
        );
        let tx = client
            .build_transaction()
            .isolation_level(IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()
            .await
            .map_err(database)?;
        let retained = read(&tx, id).await?;
        tx.commit().await.map_err(database)?;
        client.recycle_after_commit();
        Ok(retained)
    }
}

async fn require_snapshot(tx: &Transaction<'_>) -> Result<(), SubmissionStoreError> {
    let coherent: bool = tx
        .query_one(
            "SELECT current_setting('transaction_isolation') IN ('repeatable read','serializable')",
            &[],
        )
        .await
        .map_err(database)?
        .get(0);
    if !coherent {
        return Err(RevisionStoreError::SnapshotIsolation.into());
    }
    Ok(())
}
async fn read(
    tx: &Transaction<'_>,
    id: Uuid,
) -> Result<Option<RetainedReviewSubmission>, SubmissionStoreError> {
    let preparation = read_original_preparation(tx, id).await?;
    let limits = preparation
        .as_ref()
        .map(preparation_value_limits)
        .transpose()?
        .unwrap_or(ContractLimits {
            max_depth: 64,
            max_nodes: 262144,
            max_bytes: MAX_SUBJECT_BYTES,
        });
    let metadata = tx.query_opt("SELECT octet_length(subject_bytes),octet_length(actor),base_version IS NOT NULL FROM reborn_component_review_submissions WHERE submission_id=$1", &[&id]).await.map_err(database)?;
    if let Some(row) = metadata {
        let length =
            usize::try_from(row.get::<_, i32>(0)).map_err(|_| SubmissionStoreError::Invalid)?;
        let actor_length =
            usize::try_from(row.get::<_, i32>(1)).map_err(|_| SubmissionStoreError::Invalid)?;
        let row_bytes = brassclaw_pg::wire_capacity::binary_data_row_bytes(&[
            Some(actor_length),
            Some(16),
            Some(8),
            if row.get::<_, bool>(2) { Some(8) } else { None },
            Some(length),
            Some(64),
        ])
        .ok_or(SubmissionStoreError::Capacity)?;
        if length > limits.max_bytes
            || preparation
                .as_ref()
                .is_some_and(|p| row_bytes as u64 > p.policy().max_ipc_frame_bytes)
        {
            return Err(SubmissionStoreError::Capacity);
        }
    } else {
        return Ok(None);
    }
    let Some(row) = tx.query_opt("SELECT actor,component_id,candidate_version,base_version,subject_bytes,checksum FROM reborn_component_review_submissions WHERE submission_id=$1", &[&id]).await.map_err(database)? else { return Ok(None); };
    let bytes: String = row.get(4);
    let value = strict_json(&bytes, limits).map_err(|_| SubmissionStoreError::Invalid)?;
    let mut subject: Subject =
        serde_json::from_value(value).map_err(|_| SubmissionStoreError::Invalid)?;
    if !matches!(
        subject.format.as_str(),
        "component-review-submission/1"
            | "component-review-submission/2"
            | "component-review-submission/3"
            | "component-review-submission/4"
    ) || subject.submission_id != id
    {
        return Err(SubmissionStoreError::Invalid);
    }
    if (subject.format == "component-review-submission/4") != preparation.is_some()
        || subject.preparation_bytes.as_deref() != preparation.as_ref().map(|p| p.bytes())
        || subject.preparation_checksum.as_deref() != preparation.as_ref().map(|p| p.checksum())
    {
        return Err(SubmissionStoreError::Invalid);
    }
    let retained_candidate =
        PgComponentRevisionStore::read_revision_in_transaction(tx, subject.candidate.parsed()?)
            .await?;
    if retained_candidate.draft().exact_bytes() != subject.candidate_bytes {
        return Err(SubmissionStoreError::Invalid);
    }
    let candidate = retained_candidate.draft().clone();
    if let Some(partner) = &mut subject.function_partner {
        partner.restore_original_policy(tx).await?;
    }
    let base = subject.base.as_ref().map(Reference::parsed).transpose()?;
    let dependencies = subject
        .dependencies
        .iter()
        .map(Reference::parsed)
        .collect::<Result<Vec<_>, _>>()?;
    let draft = match (
        subject.format.as_str(),
        subject.expected_previous_version,
        &subject.function_partner,
    ) {
        ("component-review-submission/1", None, None) => {
            ReviewSubmissionDraft::new(id, &subject.actor, candidate, base, dependencies)?
        }
        ("component-review-submission/2", Some(head), None) => {
            ReviewSubmissionDraft::new_after_head(
                id,
                &subject.actor,
                candidate,
                base,
                dependencies,
                head,
            )?
        }
        ("component-review-submission/3", Some(head), Some(partner)) => {
            ReviewSubmissionDraft::new_function(
                id,
                &subject.actor,
                candidate,
                base,
                dependencies,
                head,
                partner.to_draft()?,
            )?
        }
        ("component-review-submission/4", Some(head), partner) => {
            ReviewSubmissionDraft::new_prepared(
                id,
                &subject.actor,
                candidate,
                base,
                dependencies,
                crate::review_submission_store::PreparedReviewContext {
                    expected_previous_version: head,
                    partner: partner
                        .as_ref()
                        .map(FunctionPartner::to_draft)
                        .transpose()?,
                    preparation: preparation.clone().ok_or(SubmissionStoreError::Invalid)?,
                },
            )?
        }
        _ => return Err(SubmissionStoreError::Invalid),
    };
    let actual = subject.candidate.parsed()?;
    if draft.reference != actual
        || draft.bytes != bytes
        || draft.checksum != row.get::<_, String>(5)
        || draft.actor != row.get::<_, String>(0)
        || actual.uuid != row.get::<_, Uuid>(1)
        || actual.version as i64 != row.get::<_, i64>(2)
        || draft.base.map(|base| base.version as i64) != row.get::<_, Option<i64>>(3)
    {
        return Err(SubmissionStoreError::Invalid);
    }
    verify_request(tx, id, &draft.checksum).await?;
    if draft.function_partner.is_some() {
        if let Some(base) = draft.base {
            PgComponentRevisionStore::read_revision_in_transaction(tx, base).await?;
        }
        if let Some(FunctionPartner::Changed {
            base: Some(base), ..
        }) = &draft.function_partner
        {
            PgComponentRevisionStore::read_revision_in_transaction(tx, base.parsed()?).await?;
        }
    }
    let (roots, references) = subject_references(&draft)?;
    let snapshot = PgComponentRevisionStore::read_exact_in_transaction(
        tx,
        &roots,
        &references,
        draft.graph_limits()?,
    )
    .await?;
    let function_partner = retained_partner(&draft, &snapshot)?;
    Ok(Some(RetainedReviewSubmission {
        id,
        actor: draft.actor,
        candidate: actual,
        function_partner,
        base: draft.base,
        dependencies: draft.dependencies,
        subject_bytes: bytes,
        checksum: draft.checksum,
        snapshot,
        preparation,
    }))
}

fn subject_references(
    draft: &ReviewSubmissionDraft,
) -> Result<(Vec<Uuid>, Vec<ComponentRevisionRef>), SubmissionStoreError> {
    let mut roots = vec![draft.reference.uuid];
    let mut references = draft.dependencies.clone();
    references.push(draft.reference);
    if let Some(partner) = &draft.function_partner {
        let reference = partner.reference()?;
        roots.push(reference.uuid);
        references.push(reference);
    }
    Ok((roots, references))
}

fn retained_partner(
    draft: &ReviewSubmissionDraft,
    snapshot: &RetainedComponentSnapshot,
) -> Result<Option<RetainedFunctionPartner>, SubmissionStoreError> {
    let Some(partner) = &draft.function_partner else {
        return Ok(None);
    };
    partner.require_pair(draft.reference, snapshot)?;
    let base = match partner {
        FunctionPartner::Changed { base, .. } => {
            base.as_ref().map(Reference::parsed).transpose()?
        }
        FunctionPartner::Context { .. } => None,
    };
    Ok(Some(RetainedFunctionPartner {
        reference: partner.reference()?,
        changed: partner.is_changed(),
        base,
    }))
}

async fn verify_request(
    tx: &Transaction<'_>,
    id: Uuid,
    checksum: &str,
) -> Result<(), SubmissionStoreError> {
    let request = tx
        .query_opt(
            "SELECT subject_checksum FROM reborn_component_review_requests WHERE submission_id=$1",
            &[&id],
        )
        .await
        .map_err(database)?
        .ok_or(SubmissionStoreError::Invalid)?;
    if request.get::<_, String>(0) != checksum {
        return Err(SubmissionStoreError::Invalid);
    }
    Ok(())
}

/// Original whole-value policy for a newly captured subject; old callers keep
/// their existing typed-envelope contract, independently of legacy SQL framing.
pub fn preparation_value_limits(
    original: &RetainedPreparation,
) -> Result<ContractLimits, SubmissionStoreError> {
    let p = original.policy();
    Ok(ContractLimits {
        max_depth: usize::try_from(p.max_value_depth)
            .map_err(|_| SubmissionStoreError::Capacity)?,
        max_nodes: usize::try_from(p.max_value_nodes)
            .map_err(|_| SubmissionStoreError::Capacity)?,
        max_bytes: usize::try_from(p.max_value_bytes)
            .map_err(|_| SubmissionStoreError::Capacity)?,
    })
}
/// Read only an original's small policy carrier in the SAME caller snapshot.
/// The complete reader subsequently verifies strict bytes, hash and identity.
pub async fn read_original_preparation(
    tx: &Transaction<'_>,
    id: Uuid,
) -> Result<Option<RetainedPreparation>, SubmissionStoreError> {
    let carrier = i32::try_from(
        RetainedPreparation::maximum_canonical_bytes()
            .map_err(|_| SubmissionStoreError::Invalid)?,
    )
    .map_err(|_| SubmissionStoreError::Capacity)?;
    let row = tx.query_opt("WITH original AS MATERIALIZED (SELECT subject_bytes::jsonb AS subject FROM reborn_component_review_submissions WHERE submission_id=$1) SELECT subject->>'format', CASE WHEN subject->>'format'='component-review-submission/4' AND octet_length(subject->>'preparation_bytes')<=$2 THEN subject->>'preparation_bytes' END, CASE WHEN subject->>'format'='component-review-submission/4' AND octet_length(subject->>'preparation_checksum')=64 THEN subject->>'preparation_checksum' END, subject ?| ARRAY['preparation_bytes','preparation_checksum'] FROM original", &[&id,&carrier]).await.map_err(database)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let format: &str = row.get(0);
    let bytes: Option<&str> = row.get(1);
    let checksum: Option<&str> = row.get(2);
    if format == "component-review-submission/4" {
        let original = RetainedPreparation::restore_original(
            bytes.ok_or(SubmissionStoreError::Invalid)?,
            checksum.ok_or(SubmissionStoreError::Invalid)?,
        )
        .map_err(|_| SubmissionStoreError::Invalid)?;
        original
            .require_canonical()
            .map_err(|_| SubmissionStoreError::Invalid)?;
        Ok(Some(original))
    } else if !row.get::<_, bool>(3)
        && matches!(
            format,
            "component-review-submission/1"
                | "component-review-submission/2"
                | "component-review-submission/3"
        )
        && bytes.is_none()
        && checksum.is_none()
    {
        Ok(None)
    } else {
        Err(SubmissionStoreError::Invalid)
    }
}
