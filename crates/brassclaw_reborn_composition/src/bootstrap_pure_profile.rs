//! Closed full checking contract for standalone public-export Pure subjects.
//! This qualifies the checker, never a candidate verdict, phase or human Q2.
use super::super::catalogue_workflow::profile as retention;
use super::*;

const CONTRACT: &str = include_str!("pure_q1_checking_contract_v1.json");

/// No deserializer or external constructor can turn a passive descriptor into
/// this authority. Only the authenticated literal AND original workflows do so.
pub(crate) struct Original {
    retained: retention::Original,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Descriptor {
    format: String,
    contract_bytes: String,
    contract_checksum: String,
    rules: Vec<Value>,
    validator_selection_checksum: String,
    worker_checksum: String,
    application_checksum: String,
    support: BTreeMap<String, String>,
    checking_functions: Vec<RecordRef>,
    literal_workflow: Vec<RecordRef>,
    original_workflow: Vec<RecordRef>,
    literal_origin: ProofOrigin,
    original_origin: ProofOrigin,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum ProofOrigin {
    NativeDevelopment,
    Provisioning,
}
fn origin(transferred: bool) -> ProofOrigin {
    if transferred {
        ProofOrigin::Provisioning
    } else {
        ProofOrigin::NativeDevelopment
    }
}
fn rules() -> Vec<Value> {
    [("python_pure_behavior_plan", "plan", "check_review_pure_plan"),
     ("python_pure_behavior_comparison", "guarded-comparison", "compare_review_pure_behavior_after_plan")]
    .map(|(rule_id, component, export)| json!({"rule_id":rule_id,
        "component":packaged_component_id(&format!("validator:pure-behavior-{component}")),"export":export}))
    .to_vec()
}
fn support() -> BTreeMap<String, String> {
    [
        (
            "complete-profile",
            include_str!("bootstrap_pure_profile.rs"),
        ),
        (
            "literal-workflow",
            include_str!("bootstrap_pure_behavior_workflow.rs"),
        ),
        (
            "original-workflow",
            include_str!("bootstrap_pure_original_workflow.rs"),
        ),
        ("original-inputs", include_str!("pure_behavior_case_set.rs")),
        ("original-plan", include_str!("pure_behavior_plan.rs")),
        (
            "native-observer",
            include_str!("bootstrap_validator_approval.rs"),
        ),
        (
            "retained-observer",
            include_str!("../../brassclaw_engine/src/executor/retained_source.rs"),
        ),
        (
            "profile-retention",
            include_str!("bootstrap_catalogue_profile.rs"),
        ),
    ]
    .into_iter()
    .map(|(key, source)| (key.into(), evidence::checksum(source)))
    .collect()
}
fn digest_valid(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}
fn check(value: &Descriptor, bytes: &str) -> Result<BTreeMap<Uuid, String>, RebornBuildError> {
    if value.format != "pure-q1-checking-profile/1"
        || value.contract_bytes != CONTRACT
        || value.contract_checksum != evidence::checksum(CONTRACT)
        || value.rules != rules()
        || value.support.keys().ne(support().keys())
        || value.support.values().any(|v| !digest_valid(v))
        || [
            &value.validator_selection_checksum,
            &value.worker_checksum,
            &value.application_checksum,
        ]
        .into_iter()
        .any(|v| !digest_valid(v))
        || value.checking_functions.is_empty()
        || value.literal_workflow.is_empty()
        || value.original_workflow.is_empty()
        || serde_json::to_string(&serde_json::to_value(value).map_err(invalid)?).map_err(invalid)?
            != bytes
    {
        return Err(invalid("Pure checking profile contract differs"));
    }
    let mut pins = BTreeMap::new();
    for proof in value
        .checking_functions
        .iter()
        .chain(&value.literal_workflow)
        .chain(&value.original_workflow)
    {
        if proof.id.is_nil()
            || !digest_valid(&proof.checksum)
            || pins
                .insert(proof.id, proof.checksum.clone())
                .is_some_and(|old| old != proof.checksum)
        {
            return Err(invalid(
                "Pure checking profile prerequisite identity conflicts",
            ));
        }
    }
    Ok(pins)
}

/// Passive historical decoding only, with the original caller's captured bounds.
/// Exact references still require authentication; this constructs no Original.
pub(crate) fn require_descriptor(
    bytes: &str,
    limits: ContractLimits,
) -> Result<BTreeMap<Uuid, String>, RebornBuildError> {
    let value: Descriptor =
        serde_json::from_value(strict_json(bytes, limits).map_err(invalid)?).map_err(invalid)?;
    check(&value, bytes)
}

pub(in super::super) async fn prepare(
    base: &SessionInput,
    pure: &CheckedPureCheckerClosure,
    checked: &CheckedCheckerExtension,
    literal: &CheckedWorkflow,
    original: &originals::CheckedOriginalWorkflow,
) -> Result<Original, RebornBuildError> {
    require_program(&literal.program)?;
    require_checkers(&literal.program, checked, pure)?;
    let selection = literal
        .program
        .inputs()
        .instruction()
        .retained_selection()
        .map_err(invalid)?;
    if original
        .program
        .inputs()
        .instruction()
        .retained_selection()
        .map_err(invalid)?
        .exact_bytes()
        != selection.exact_bytes()
    {
        return Err(invalid("Pure complete profile workflow selections differ"));
    }
    let worker = hex::encode(base.worker.checksum());
    for context in literal
        .contexts
        .iter()
        .chain(&original.contexts)
        .chain(&checked.contexts)
        .chain(&pure.contexts)
        .chain(&pure.structural.contexts)
    {
        if context.claim.worker_checksum != worker
            || context.claim.application_checksum != base.application_checksum
        {
            return Err(invalid(
                "Pure complete profile native worker/application differs",
            ));
        }
    }
    let mut client = io::bounded_for(
        base.storage.as_ref(),
        "pure_profile_acquire",
        root_id(),
        io::acquire(&base.pool),
    )
    .await?;
    let tx = io::bounded_for(
        base.storage.as_ref(),
        "pure_profile_begin",
        root_id(),
        async {
            client
                .build_transaction()
                .isolation_level(IsolationLevel::RepeatableRead)
                .read_only(true)
                .start()
                .await
                .map_err(invalid)
        },
    )
    .await?;
    let functions = checked.proof_references(&tx, pure).await?;
    let literal_proofs = literal
        .proof_references(&tx, pure, checked, &functions)
        .await?;
    let original_proofs = original
        .proof_references(&tx, checked, pure, &functions)
        .await?;
    let descriptor = Descriptor {
        format: "pure-q1-checking-profile/1".into(),
        contract_bytes: CONTRACT.into(),
        contract_checksum: evidence::checksum(CONTRACT),
        rules: rules(),
        validator_selection_checksum: evidence::checksum(selection.exact_bytes()),
        worker_checksum: worker,
        application_checksum: base.application_checksum.clone(),
        support: support(),
        checking_functions: functions
            .into_iter()
            .map(serde_json::from_value)
            .collect::<Result<Vec<_>, _>>()
            .map_err(invalid)?,
        literal_workflow: literal_proofs,
        original_workflow: original_proofs,
        literal_origin: origin(literal.deployment.is_some()),
        original_origin: origin(original.deployment.is_some()),
    };
    let bytes = serde_json::to_value(&descriptor)
        .map_err(invalid)?
        .to_string();
    let pins = check(&descriptor, &bytes)?;
    io::bounded_for(
        base.storage.as_ref(),
        "pure_profile_commit",
        root_id(),
        async { tx.commit().await.map_err(invalid) },
    )
    .await?;
    client.recycle_after_commit();
    drop(client);
    let retained = retention::retain(
        base,
        literal.program.clone(),
        bytes,
        pins,
        base.worker.checksum(),
        original.deployment.is_some() && literal.deployment.is_some(),
        retention::ProfileKind::Pure,
    )
    .await?;
    Ok(Original { retained })
}
impl Original {
    pub(crate) fn descriptor(&self) -> &str {
        self.retained.descriptor()
    }
    pub(crate) fn reference(
        &self,
    ) -> brassclaw_skills::review_submission_store::selection::SourceProofReference {
        self.retained.reference()
    }
    pub(crate) fn program(&self) -> Arc<RetainedToolProgram> {
        self.retained.program()
    }
    pub(crate) fn matches(
        &self,
        validator_bytes: &str,
        worker: &PackagedExecutableImage,
    ) -> Result<bool, RebornBuildError> {
        self.retained.matches(validator_bytes, worker)
    }
    pub(crate) async fn verify(
        &self,
        tx: &Transaction<'_>,
    ) -> Result<(), RebornBuildError> {
        self.retained.verify(tx).await
    }
    #[cfg(test)]
    pub(crate) fn retained(&self) -> &retention::Original {
        &self.retained
    }
}
