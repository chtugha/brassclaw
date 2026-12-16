//! Native builtin registration binds real handlers to their loaded image and
//! exact input/adapter declaration. It supplies no component approval or grant.
use std::sync::Arc;

use brassclaw_host_api::{CapabilityDescriptor, RuntimeKind};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::NativeExecutableImage;

/// Expected selection data. Deserializing this reference does not create a
/// registration; retain_native compares it with the actual private registration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeImplementationRef {
    artifact_checksum: [u8; 32],
    contract_checksum: [u8; 32],
}
impl NativeImplementationRef {
    pub fn artifact_checksum(&self) -> [u8; 32] {
        self.artifact_checksum
    }
    pub fn contract_checksum(&self) -> [u8; 32] {
        self.contract_checksum
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NativeRegistrationError {
    #[error(transparent)]
    Image(#[from] crate::NativeImageError),
    #[error("native linked registration or declaration is incomplete")]
    Declaration,
}

/// Only concrete linked constructors issue these registrations. Arbitrary
/// with_handler/insert_handler calls cannot inherit their artifact provenance.
pub(crate) struct NativeBuiltinRegistration {
    image: Arc<NativeExecutableImage>,
    descriptor: CapabilityDescriptor,
    input_schema: Value,
    reference: NativeImplementationRef,
    source_inspection: Option<Arc<dyn crate::SourceInspectionBackend>>,
}
impl NativeBuiltinRegistration {
    pub(crate) fn new(
        image: Arc<NativeExecutableImage>,
        descriptor: CapabilityDescriptor,
        input_schema: Value,
    ) -> Result<Self, NativeRegistrationError> {
        if descriptor.runtime != RuntimeKind::FirstParty
            || descriptor.provider.as_str() != "builtin"
            || !descriptor.id.as_str().starts_with("builtin.")
        {
            return Err(NativeRegistrationError::Declaration);
        }
        Self::from_linked_contract(image, descriptor, input_schema)
    }

    pub(crate) fn for_gmail(
        image: Arc<NativeExecutableImage>,
        capability: &brassclaw_host_api::CapabilityId,
    ) -> Result<Self, NativeRegistrationError> {
        // Derive the declaration/schema from the linked canonical package;
        // a caller-supplied descriptor or reference cannot mint provenance.
        let (descriptor, schema) = crate::native_gmail::linked_contract(capability)?;
        Self::from_linked_contract(image, descriptor, schema)
    }

    fn from_linked_contract(
        image: Arc<NativeExecutableImage>,
        descriptor: CapabilityDescriptor,
        input_schema: Value,
    ) -> Result<Self, NativeRegistrationError> {
        if !input_schema.is_object() || jsonschema::validator_for(&input_schema).is_err() {
            return Err(NativeRegistrationError::Declaration);
        }
        // This Rust trait is an in-process interface in the verified linked
        // executable. No vtable may be restored/loaded across another binary.
        // The checksum also pins the actual registered declaration and resolved
        // schema rather than trusting a mutable reference filename.
        let bytes = serde_json::to_vec(&json!({
            "format":"native-first-party-contract/1",
            "adapter":"FirstPartyCapabilityHandler/1",
            "target_os":std::env::consts::OS,"target_arch":std::env::consts::ARCH,
            "declaration":descriptor,"input_schema":input_schema,
        }))
        .map_err(|_| NativeRegistrationError::Declaration)?;
        let reference = NativeImplementationRef {
            artifact_checksum: image.checksum(),
            contract_checksum: Sha256::digest(bytes).into(),
        };
        Ok(Self {
            image,
            descriptor,
            input_schema,
            reference,
            source_inspection: None,
        })
    }
    pub(crate) fn with_source_inspection_preparation(
        mut self,
        backend: Arc<dyn crate::SourceInspectionBackend>,
    ) -> Result<Self, NativeRegistrationError> {
        if self.descriptor.id.as_str() != crate::SOURCE_INSPECTION_CAPABILITY_ID
            || self.source_inspection.is_some()
        {
            return Err(NativeRegistrationError::Declaration);
        }
        self.source_inspection = Some(backend);
        Ok(self)
    }
    pub(crate) fn source_inspection_preparation(
        &self,
    ) -> Option<Arc<dyn crate::SourceInspectionBackend>> {
        self.source_inspection.clone()
    }
    pub(crate) fn reference(&self) -> NativeImplementationRef {
        self.reference
    }
    pub(crate) fn descriptor(&self) -> &CapabilityDescriptor {
        &self.descriptor
    }
    pub(crate) fn input_schema(&self) -> &Value {
        &self.input_schema
    }
    pub(crate) fn image(&self) -> &Arc<NativeExecutableImage> {
        &self.image
    }
}
