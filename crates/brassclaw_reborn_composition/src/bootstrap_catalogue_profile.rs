//! Closed qualification original for the complete metadata checking contract.
//! This qualifies the checking programme, never an unexecuted candidate, a
//! referenced component, a phase Work or human semantic agreement.
use super::*;

/// No deserializer or caller constructor. Only this contained owner, after
/// authenticating the actual complete checking set, can issue this original.
pub(crate) struct Original {
    descriptor: String,
    proof: RecordRef,
    origin: Origin,
    pins: BTreeMap<Uuid, String>,
    program: Arc<RetainedToolProgram>,
    worker_checksum: [u8; 32],
}
enum Origin {
    Native {
        policy: Box<shipped_policy::OriginalPolicy>,
        bytes: String,
    },
    Provisioning(crate::shipped_validation::Transfer),
}

// One closed semantic mapping. SQL binds these exact bytes by digest; it does
// not keep a second independently editable condition matrix. Required callable
// inventory still comes from structural_validator_rules and require_program.
// V1 is immutable. A semantic successor needs its own versioned bytes and
// reader/migration branch; editing this file must never reinterpret originals.
const CONTRACT_BYTES: &str = include_str!("catalogue_q1_checking_contract_v1.json");

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Descriptor {
    format: String,
    contract_bytes: String,
    contract_checksum: String,
    rules: Vec<Rule>,
    validator_selection_checksum: String,
    worker_checksum: String,
    application_checksum: String,
    support: BTreeMap<String, String>,
    checking_functions:
        Vec<brassclaw_skills::review_submission_store::selection::SourceProofReference>,
    checking_workflows:
        Vec<brassclaw_skills::review_submission_store::selection::SourceProofReference>,
    workflow_origin: ProfileOrigin,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    rule_id: String,
    component: Uuid,
    export: String,
}
#[derive(Serialize, Deserialize)]
enum ProfileOrigin {
    #[serde(rename = "native-development")]
    NativeDevelopment,
    #[serde(rename = "provisioning")]
    Provisioning,
}
fn digest_valid(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

/// Strict passive decoding only. This never reconstructs an authoritative
/// Original from caller bytes. Unknown support/worker identities can remain
/// stored and unsupported; the checked owner must separately authenticate them.
pub(crate) fn require_descriptor(
    bytes: &str,
    limits: ContractLimits,
) -> Result<BTreeMap<Uuid, String>, RebornBuildError> {
    let value: Descriptor =
        serde_json::from_value(strict_json(bytes, limits).map_err(invalid)?).map_err(invalid)?;
    check_descriptor(&value, bytes)
}
fn check_descriptor(
    value: &Descriptor,
    bytes: &str,
) -> Result<BTreeMap<Uuid, String>, RebornBuildError> {
    let rules =
        brassclaw_skills::validator_components::structural_validator_rules(23).map_err(invalid)?;
    if value.format != "catalogue-q1-checking-profile/1"
        || value.contract_bytes != CONTRACT_BYTES
        || value.contract_checksum != evidence::checksum(CONTRACT_BYTES)
        || !digest_valid(&value.validator_selection_checksum)
        || !digest_valid(&value.worker_checksum)
        || !digest_valid(&value.application_checksum)
        || value.rules.len() != rules.len()
        || value.rules.iter().zip(&rules).any(|(actual, required)| {
            actual.rule_id != required.rule_id()
                || actual.component != required.component()
                || actual.export != required.export()
        })
        || value.support.keys().ne(support().keys())
        || value.support.values().any(|v| !digest_valid(v))
        || value.checking_functions.is_empty()
        || value.checking_workflows.is_empty()
        || value
            .checking_functions
            .iter()
            .chain(&value.checking_workflows)
            .any(|p| p.id.is_nil() || !digest_valid(&p.checksum))
        || serde_json::to_string(&serde_json::to_value(value).map_err(invalid)?).map_err(invalid)?
            != bytes
    {
        return Err(invalid("Catalogue passive profile contract differs"));
    }
    let mut pins = BTreeMap::new();
    for proof in value
        .checking_functions
        .iter()
        .chain(&value.checking_workflows)
    {
        if pins
            .insert(proof.id, proof.checksum.clone())
            .is_some_and(|old| old != proof.checksum)
        {
            return Err(invalid("Catalogue passive prerequisite identity conflicts"));
        }
    }
    Ok(pins)
}

fn descriptor(
    checked: &QualifiedCatalogueCheckSet,
    application_checksum: &str,
) -> Result<String, RebornBuildError> {
    let program = checked.program();
    require_program(&program)?;
    let selection = program
        .inputs()
        .instruction()
        .retained_selection()
        .map_err(invalid)?;
    let rules =
        brassclaw_skills::validator_components::structural_validator_rules(23).map_err(invalid)?;
    let inventory = rules
        .iter()
        .map(|rule| {
            json!({
                "rule_id":rule.rule_id(),"component":rule.component(),"export":rule.export()
            })
        })
        .collect::<Vec<_>>();
    let bytes=json!({"format":"catalogue-q1-checking-profile/1",
        "contract_bytes":CONTRACT_BYTES,"contract_checksum":evidence::checksum(CONTRACT_BYTES),
        "rules":inventory,"validator_selection_checksum":evidence::checksum(selection.exact_bytes()),
        "worker_checksum":hex::encode(checked.worker_checksum()),
        "application_checksum":application_checksum,
        "support":support(),
        "checking_functions":checked.checker_proofs(),
        "checking_workflows":checked.workflow_proofs(),
        "workflow_origin":if checked.transferred_workflow() { "provisioning" } else { "native-development" }
    }).to_string();
    // This is closed host-generated data, independent of today's operator cap
    // for NEW inputs. Native retention still uses its actual original policy.
    // Installation of an unchanged shipped contract must not requalify it or
    // fail merely because a later admission cap was lowered.
    let value: Descriptor = serde_json::from_str(&bytes).map_err(invalid)?;
    check_descriptor(&value, &bytes)?;
    Ok(bytes)
}

fn support() -> BTreeMap<String, String> {
    let mut support = originals::support();
    for (name, source) in [
        (
            "complete-profile-contract",
            include_str!("bootstrap_catalogue_profile.rs"),
        ),
        (
            "native-original-custody",
            include_str!("bootstrap_validator_approval.rs"),
        ),
        (
            "retained-coverage",
            include_str!("../../brassclaw_engine/src/memory/retained_validator.rs"),
        ),
        (
            "retained-native-observer",
            include_str!("../../brassclaw_engine/src/executor/retained_source.rs"),
        ),
        (
            "prefix-public-consumer",
            include_str!("pg_prefix_bundle_backends.rs"),
        ),
    ] {
        support.insert(name.into(), evidence::checksum(source));
    }
    support
}

fn proof_pins(
    checked: &QualifiedCatalogueCheckSet,
) -> Result<BTreeMap<Uuid, String>, RebornBuildError> {
    let mut pins = BTreeMap::new();
    for proof in checked
        .checker_proofs()
        .iter()
        .chain(checked.workflow_proofs())
    {
        if proof.id.is_nil()
            || !digest_valid(&proof.checksum)
            || pins
                .insert(proof.id, proof.checksum.clone())
                .is_some_and(|old| old != proof.checksum)
        {
            return Err(invalid("Catalogue profile prerequisite identity conflicts"));
        }
    }
    if checked.checker_proofs().is_empty() || checked.workflow_proofs().is_empty() {
        return Err(invalid(
            "Catalogue profile requires complete function and workflow originals",
        ));
    }
    Ok(pins)
}

pub(in super::super) async fn prepare(
    base: &SessionInput,
    checked: &QualifiedCatalogueCheckSet,
) -> Result<Original, RebornBuildError> {
    let descriptor = descriptor(checked, &base.application_checksum)?;
    let pins = proof_pins(checked)?;
    retain(
        base,
        checked.program(),
        descriptor,
        pins,
        checked.worker_checksum(),
        checked.transferred_workflow(),
        ProfileKind::Catalogue,
    )
    .await
}

/// Shared immutable persistence for the two actual checking-profile consumers.
/// Each domain owner authenticates its opaque complete set before calling this.
#[derive(Clone, Copy)]
pub(in super::super) enum ProfileKind {
    Catalogue,
    Pure,
}
impl ProfileKind {
    fn transfer_key(self) -> &'static str {
        match self {
            Self::Catalogue => "catalogue_q1_checking_profile_bytes",
            Self::Pure => "pure_q1_checking_profile_bytes",
        }
    }
    fn original_format(self) -> &'static str {
        match self {
            Self::Catalogue => "catalogue-q1-checking-profile-original/1",
            Self::Pure => "pure-q1-checking-profile-original/1",
        }
    }
}
pub(in super::super) async fn retain(
    base: &SessionInput,
    program: Arc<RetainedToolProgram>,
    descriptor: String,
    pins: BTreeMap<Uuid, String>,
    worker_checksum: [u8; 32],
    transferred: bool,
    kind: ProfileKind,
) -> Result<Original, RebornBuildError> {
    if transferred {
        // This distinct canonical transfer binds the complete checking contract,
        // host support and worker. The narrower component transfer alone is not
        // silently promoted. Its private installer enforces provisioning scope.
        let transfer = crate::shipped_validation::Transfer::new(json!({
            (kind.transfer_key()):descriptor
        }));
        transfer.install(&base.pool).await?;
        let proof = serde_json::from_value(transfer.reference()).map_err(invalid)?;
        return Ok(Original {
            descriptor,
            proof,
            origin: Origin::Provisioning(transfer),
            pins,
            program,
            worker_checksum,
        });
    }
    let digest = evidence::checksum(&descriptor);
    let id = Uuid::new_v5(
        &program.inputs().instruction().recipe().uuid,
        descriptor.as_bytes(),
    );
    let components = program
        .inputs()
        .instruction()
        .snapshot()
        .revisions()
        .values()
        .map(|r| serde_json::to_value(Reference::from(r.reference())).map_err(invalid))
        .collect::<Result<Vec<_>, _>>()?;
    let read = || {
        io::bounded_for(
            base.storage.as_ref(),
            "checking_profile_original",
            id,
            async {
                let mut client = io::acquire(&base.pool).await?;
                let tx = client
                    .build_transaction()
                    .isolation_level(IsolationLevel::RepeatableRead)
                    .read_only(true)
                    .start()
                    .await
                    .map_err(invalid)?;
                let original = shipped_policy::bootstrap(&tx, id, &digest, &components).await?;
                tx.commit().await.map_err(invalid)?;
                client.recycle_after_commit();
                Ok(original)
            },
        )
    };
    let mut recovered_write = None;
    let (bytes, policy) = match read().await? {
        Some(original) => original,
        None => {
            let policy = shipped_policy::OriginalPolicy::new(base.preparation.original())?;
            let bytes = policy.encode(
                id,
                "behavior",
                true,
                &digest,
                &components,
                json!({"format":kind.original_format(),"profile_bytes":descriptor}),
            )?;
            let write = policy
                .retain(&base.pool, base.storage.as_ref(), id, &bytes, false)
                .await;
            match read().await? {
                Some(original) => {
                    if let Err(error) = write {
                        recovered_write = Some(error);
                    }
                    original
                }
                None => {
                    write?;
                    return Err(invalid("checking profile original commit unresolved"));
                }
            }
        }
    };
    let expected = policy.encode(
        id,
        "behavior",
        true,
        &digest,
        &components,
        json!({"format":kind.original_format(),"profile_bytes":descriptor}),
    )?;
    if bytes != expected {
        return Err(invalid("complete checking profile original differs"));
    }
    if let Some(error) = recovered_write {
        tracing::debug!(%error, %id, "checking profile write resolved through its exact original");
    }
    Ok(Original {
        descriptor,
        proof: reference(id, &bytes),
        origin: Origin::Native {
            policy: Box::new(policy),
            bytes,
        },
        pins,
        program,
        worker_checksum,
    })
}

impl Original {
    pub(crate) fn descriptor(&self) -> &str {
        &self.descriptor
    }
    pub(crate) fn program(&self) -> Arc<RetainedToolProgram> {
        self.program.clone()
    }
    pub(crate) fn matches(
        &self,
        validator_bytes: &str,
        worker: &PackagedExecutableImage,
    ) -> Result<bool, RebornBuildError> {
        Ok(self.worker_checksum == worker.checksum()
            && self
                .program
                .inputs()
                .instruction()
                .retained_selection()
                .map_err(invalid)?
                .exact_bytes()
                == validator_bytes)
    }
    pub(crate) fn reference(
        &self,
    ) -> brassclaw_skills::review_submission_store::selection::SourceProofReference {
        brassclaw_skills::review_submission_store::selection::SourceProofReference {
            id: self.proof.id,
            checksum: self.proof.checksum.clone(),
        }
    }

    pub(crate) async fn verify(&self, tx: &Transaction<'_>) -> Result<(), RebornBuildError> {
        verify_pin_rows(tx, &self.pins).await?;
        match &self.origin {
            Origin::Native { policy, bytes } => {
                if policy.read(tx, self.proof.id).await?.as_deref() != Some(bytes.as_str())
                    || reference(self.proof.id, bytes) != self.proof
                {
                    return Err(invalid("Catalogue profile original missing or changed"));
                }
            }
            Origin::Provisioning(transfer) => transfer.require(tx).await?,
        }
        Ok(())
    }
}

/// Authenticate exact immutable references for both a checked current profile
/// and a stored, potentially unsupported historical descriptor. Membership
/// proves no qualification by itself and never constructs a checked Original.
pub(crate) async fn verify_pin_rows(
    tx: &Transaction<'_>,
    pins: &BTreeMap<Uuid, String>,
) -> Result<(), RebornBuildError> {
    evidence::require_coherent(tx).await?;
    if pins.is_empty() {
        return Err(invalid("Catalogue prerequisite original set is empty"));
    }
    // These are already independently authenticated immutable originals, not
    // a new traversal/qualification of every native task on each submission.
    // Both existing kinds are needed for mixed native/provisioned graphs.
    let ids = pins.keys().copied().collect::<Vec<_>>();
    let checksums = pins.values().cloned().collect::<Vec<_>>();
    let count: i64 = tx
        .query_one(
            "SELECT count(*) FROM unnest($1::uuid[],$2::text[]) p(id,checksum)
            WHERE EXISTS(SELECT 1 FROM reborn_component_review_evidence e
                WHERE e.evidence_id=p.id AND e.checksum=p.checksum)
            OR EXISTS(SELECT 1 FROM reborn_pure_component_approvals a
                WHERE a.approval_id=p.id AND a.checksum=p.checksum)",
            &[&ids, &checksums],
        )
        .await
        .map_err(invalid)?
        .get(0);
    if usize::try_from(count).ok() != Some(pins.len()) {
        return Err(invalid(
            "Catalogue profile prerequisite original missing or changed",
        ));
    }
    Ok(())
}
