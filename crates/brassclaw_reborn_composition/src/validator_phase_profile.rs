//! Closed Catalogue/Pure choice within the existing phase-preparation owner.
//! Class labels select a checked owner, never a caller-provided qualification.
use super::*;
use crate::bootstrap_validator_approval::{QualifiedCatalogueProfile, QualifiedPureProfile};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Catalogue,
    Pure,
}
impl Kind {
    pub(super) fn subject(subject: &RetainedValidatorSubject) -> Result<Self, RebornBuildError> {
        if subject.is_function_review() {
            return Err(invalid("single-root phase subject required"));
        }
        match subject.candidate().class_code {
            23 => Ok(Self::Catalogue),
            22 => Ok(Self::Pure),
            _ => Err(invalid("qualified class phase unavailable")),
        }
    }
    pub(super) fn binding_format(self) -> &'static str {
        match self {
            Self::Catalogue => "catalogue-q1-preparation-binding/1",
            Self::Pure => "pure-q1-preparation-binding/1",
        }
    }
}
#[derive(Clone, Copy)]
pub(super) enum Profile<'a> {
    Catalogue(&'a QualifiedCatalogueProfile),
    Pure(&'a QualifiedPureProfile),
}
impl<'a> Profile<'a> {
    pub(super) fn kind(self) -> Kind {
        match self {
            Self::Catalogue(_) => Kind::Catalogue,
            Self::Pure(_) => Kind::Pure,
        }
    }
    pub(super) fn descriptor(self) -> &'a str {
        match self {
            Self::Catalogue(p) => p.descriptor(),
            Self::Pure(p) => p.descriptor(),
        }
    }
    pub(super) fn reference(self) -> SourceProofReference {
        match self {
            Self::Catalogue(p) => p.reference(),
            Self::Pure(p) => p.reference(),
        }
    }
    pub(super) fn matches(
        self,
        bytes: &str,
        worker: &brassclaw_host_runtime::PackagedExecutableImage,
    ) -> Result<bool, RebornBuildError> {
        match self {
            Self::Catalogue(p) => p.matches(bytes, worker),
            Self::Pure(p) => p.matches(bytes, worker),
        }
    }
    pub(super) async fn verify(self, tx: &Transaction<'_>) -> Result<(), RebornBuildError> {
        match self {
            Self::Catalogue(p) => p.verify(tx).await,
            Self::Pure(p) => p.verify(tx).await,
        }
    }
}
pub(super) async fn current<'a>(
    owner: &'a crate::installed_monty_catalogue::InstalledMontyCatalogue,
    tx: &Transaction<'_>,
    kind: Kind,
    bytes: &str,
) -> Result<Option<Profile<'a>>, RebornBuildError> {
    Ok(match kind {
        Kind::Catalogue => owner
            .catalogue_checkers
            .qualified_profile(tx, &owner.worker_image, bytes)
            .await?
            .map(Profile::Catalogue),
        Kind::Pure => owner
            .behavior_checkers
            .qualified_profile(tx, &owner.worker_image, bytes)
            .await?
            .map(Profile::Pure),
    })
}
pub(super) fn program(
    owner: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
    kind: Kind,
) -> Option<Arc<brassclaw_engine::memory::retained_tools::RetainedToolProgram>> {
    match kind {
        Kind::Catalogue => Some(owner.catalogue_checkers.profile_program()),
        Kind::Pure => owner.behavior_checkers.profile_program(),
    }
}

/// Only complete_pure_inputs_in_transaction can supply the Pure variant.
pub(crate) enum PhaseInputs {
    Catalogue,
    Pure(Arc<crate::pure_behavior_review::OriginalInputs>),
}
impl PhaseInputs {
    pub(crate) fn binding_scope(&self) -> &'static str {
        match self {
            Self::Catalogue => "catalogue-q1-preparation-binding",
            Self::Pure(_) => "pure-q1-preparation-binding",
        }
    }
    pub(crate) fn pure(&self) -> Option<&crate::pure_behavior_review::OriginalInputs> {
        match self {
            Self::Catalogue => None,
            Self::Pure(inputs) => Some(inputs),
        }
    }
    pub(crate) fn references(&self) -> Option<serde_json::Value> {
        match self {
            Self::Catalogue => None,
            Self::Pure(inputs) => Some(inputs.qualification_reference()),
        }
    }
    pub(crate) fn capture_format(&self) -> &'static str {
        match self {
            Self::Catalogue => "validator-input-capture/2",
            Self::Pure(_) => "validator-input-capture/3",
        }
    }
    pub(crate) fn class_code(&self) -> i32 {
        match self {
            Self::Catalogue => 23,
            Self::Pure(_) => 22,
        }
    }
    pub(crate) fn confirmation_scope(&self) -> &'static str {
        match self {
            Self::Catalogue => "qualified-catalogue-q1",
            Self::Pure(_) => "qualified-pure-q1",
        }
    }
}
pub(super) async fn originals(
    tx: &Transaction<'_>,
    owner: &crate::installed_monty_catalogue::InstalledMontyCatalogue,
    subject: &RetainedValidatorSubject,
) -> Result<Option<PhaseInputs>, RebornBuildError> {
    Ok(match Kind::subject(subject)? {
        Kind::Catalogue => Some(PhaseInputs::Catalogue),
        Kind::Pure => owner
            .complete_pure_inputs_in_transaction(tx, subject.submission_id())
            .await?
            .map(PhaseInputs::Pure),
    })
}
