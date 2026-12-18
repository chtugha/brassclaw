//! Linked Gmail primitives: exact canonical declarations and one staged dispatch.
use std::sync::Arc;

use async_trait::async_trait;
use brassclaw_extensions::{ExtensionError, ExtensionManifest, ExtensionPackage, ManifestSource};
use brassclaw_first_party_extensions::{
    GMAIL_MANIFEST, GsuiteDispatchRequest, dispatch_staged_gmail, find_gsuite_capability,
    gmail_input_schema,
};
use brassclaw_host_api::{
    CapabilityDescriptor, CapabilityId, NetworkScheme, NetworkTargetPattern,
    RuntimeCredentialAccountSetup, RuntimeCredentialRequirementSource, RuntimeCredentialTarget,
    RuntimeDispatchErrorKind, RuntimeKind, VirtualPath,
};
use serde_json::{Value, json};

use crate::{
    FirstPartyCapabilityError, FirstPartyCapabilityHandler, FirstPartyCapabilityRegistry,
    FirstPartyCapabilityRequest, FirstPartyCapabilityResult, NativeExecutableImage,
    NativeRegistrationError, NativeVerificationLimits,
};

/// Same linked package used by the installation owner and native registration.
/// This constructs declarations only; it neither installs nor activates them.
pub fn linked_gmail_extension_package() -> Result<ExtensionPackage, ExtensionError> {
    let ports = crate::default_host_port_catalog()?;
    let contracts = crate::default_host_api_contract_registry()?;
    let manifest = ExtensionManifest::parse_with_optional_host_api_contracts(
        GMAIL_MANIFEST,
        ManifestSource::HostBundled,
        &ports,
        &contracts,
    )?;
    ExtensionPackage::from_manifest_toml(
        manifest,
        VirtualPath::new("/system/extensions/gmail")?,
        GMAIL_MANIFEST,
    )
}

pub(crate) fn linked_contract(
    id: &CapabilityId,
) -> Result<(CapabilityDescriptor, Value), NativeRegistrationError> {
    let package =
        linked_gmail_extension_package().map_err(|_| NativeRegistrationError::Declaration)?;
    let descriptor = package
        .capabilities
        .into_iter()
        .find(|c| &c.id == id)
        .ok_or(NativeRegistrationError::Declaration)?;
    let (implementation, usage) = find_gsuite_capability(id.as_str())
        .filter(|(package, _)| package.extension_id == "gmail")
        .ok_or(NativeRegistrationError::Declaration)?;
    let [credential] = descriptor.runtime_credentials.as_slice() else {
        return Err(NativeRegistrationError::Declaration);
    };
    let scopes: Vec<_> = usage
        .required_scopes
        .iter()
        .map(|s| s.to_string())
        .collect();
    if descriptor.runtime != RuntimeKind::FirstParty
        || descriptor.provider.as_str() != "gmail"
        || descriptor.parameters_schema
            != json!({"$ref":format!("schemas/gmail/{}.input.v1.json",usage.short_name)})
        || credential.handle.as_str() != implementation.credential_handle
        || !credential.required
        || credential.provider_scopes != scopes
        || !matches!(&credential.source,
            RuntimeCredentialRequirementSource::ProductAuthAccount {provider,setup}
            if provider.as_str()=="google"
                && matches!(setup, RuntimeCredentialAccountSetup::OAuth {scopes: setup_scopes} if setup_scopes==&scopes))
        || credential.audience
            != (NetworkTargetPattern {
                scheme: Some(NetworkScheme::Https),
                host_pattern: implementation.credential_host_pattern.into(),
                port: None,
            })
        || credential.target
            != (RuntimeCredentialTarget::Header {
                name: "authorization".into(),
                prefix: Some("Bearer ".into()),
            })
    {
        return Err(NativeRegistrationError::Declaration);
    }
    let schema = serde_json::from_str(
        gmail_input_schema(id.as_str()).ok_or(NativeRegistrationError::Declaration)?,
    )
    .map_err(|_| NativeRegistrationError::Declaration)?;
    Ok((descriptor, schema))
}

/// Register only the six concrete Gmail primitives from this executable.
/// Kernel policy, retained task credentials and lifecycle activation still apply.
pub async fn register_native_gmail_first_party_handlers(
    registry: &mut FirstPartyCapabilityRegistry,
    max_artifact_bytes: u64,
    verification: NativeVerificationLimits,
) -> Result<(), NativeRegistrationError> {
    let image =
        NativeExecutableImage::capture_with_verification(max_artifact_bytes, verification).await?;
    let package =
        linked_gmail_extension_package().map_err(|_| NativeRegistrationError::Declaration)?;
    let entries = package
        .capabilities
        .iter()
        .map(|descriptor| {
            crate::native_registration::NativeBuiltinRegistration::for_gmail(
                image.clone(),
                &descriptor.id,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    // Prepare everything before replacing any entries. insert_handler clears an
    // old proof; only this named constructor records the newly verified binding.
    for entry in entries {
        registry.insert_handler(entry.descriptor().id.clone(), Arc::new(StagedGmailHandler));
        registry.record_native(entry)?;
    }
    Ok(())
}

struct StagedGmailHandler;

#[async_trait]
impl FirstPartyCapabilityHandler for StagedGmailHandler {
    async fn dispatch(
        &self,
        request: FirstPartyCapabilityRequest,
    ) -> Result<FirstPartyCapabilityResult, FirstPartyCapabilityError> {
        let egress = request
            .services
            .runtime_http_egress
            .clone()
            .ok_or_else(|| {
                FirstPartyCapabilityError::new(RuntimeDispatchErrorKind::NetworkDenied)
            })?;
        let result = dispatch_staged_gmail(GsuiteDispatchRequest {
            capability_id: &request.capability_id,
            scope: &request.scope,
            input: &request.input,
            runtime_http_egress: egress,
        })
        .await
        .map_err(|error| {
            let failure = FirstPartyCapabilityError::new(error.kind());
            match error.usage() {
                Some(usage) => failure.with_usage(usage.clone()),
                None => failure,
            }
        })?;
        Ok(FirstPartyCapabilityResult::new(result.output, result.usage))
    }
}
