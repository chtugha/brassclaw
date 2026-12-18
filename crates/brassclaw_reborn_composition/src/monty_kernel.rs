//! Task-bound registrations through the real captured kernel/substrate.
use std::sync::Arc;

use async_trait::async_trait;
use brassclaw_authorization::{
    InstanceToolAuthorizer, InstanceToolPolicyError, InstanceToolPolicySource, InstanceToolRule,
    ToolExecutionRules,
};
use brassclaw_extensions::{
    CapabilityManifest, CapabilityVisibility, ExtensionManifest, ExtensionPackage,
    ExtensionRuntime, MANIFEST_SCHEMA_VERSION, ManifestSource,
};
use brassclaw_filesystem::RootFilesystem;
use brassclaw_host_api::{
    CapabilityDescriptor, CapabilityId, CapabilityProfileSchemaRef, EffectKind, ExtensionId,
    MountView, PackageId, PermissionMode, RequestedTrustClass, TrustClass, VirtualPath,
};
use brassclaw_host_runtime::{
    FirstPartyCapabilitySnapshot, HostRuntimeServices, NativeImplementationRef,
    RetainedCapabilityError, RetainedFirstPartyCapability,
};
use brassclaw_pg::PgPool;
use brassclaw_processes::{ProcessResultStore, ProcessStore};
use brassclaw_reborn::{
    monty_model_capability::{
        KOHAI_COMPLETE_CAPABILITY_ID, RecipeModelPrefix, RecipeModelResponseStore,
    },
    monty_task_host::MontyTaskHost,
};
use brassclaw_resources::ResourceGovernor;
use brassclaw_trust::{AdminConfig, AdminEntry, HostTrustAssignment, HostTrustPolicy};
use uuid::Uuid;

use crate::RebornBuildError;

type InventoryFixtureFuture<'a> = std::pin::Pin<
    Box<
        dyn std::future::Future<
                Output = Result<
                    brassclaw_host_runtime::RetainedSourceInspectionFixture,
                    RetainedCapabilityError,
                >,
            > + Send
            + 'a,
    >,
>;
type InventoryPreparationFuture<'a> = std::pin::Pin<
    Box<
        dyn std::future::Future<
                Output = Result<
                    brassclaw_host_runtime::SourceInspectionPreparationFacts,
                    RetainedCapabilityError,
                >,
            > + Send
            + 'a,
    >,
>;

pub(crate) trait MontyKernelSnapshot: Send + Sync {
    fn native_descriptor(
        &self,
        id: &CapabilityId,
        expected: NativeImplementationRef,
    ) -> Result<CapabilityDescriptor, RetainedCapabilityError>;
    fn builtin_with_credential_sources(
        &self,
        id: &CapabilityId,
        expected: NativeImplementationRef,
        policy: Arc<dyn InstanceToolPolicySource>,
        services: crate::task_tool_credentials::BoundCredentialServices,
    ) -> Result<RetainedFirstPartyCapability, RetainedCapabilityError>;
    fn bind_task_budget_settings(
        &self,
        settings: brassclaw_resources::LiveMontyTaskSettings,
    ) -> Result<(), RebornBuildError>;
    fn builtin(
        &self,
        id: &CapabilityId,
        expected: Option<NativeImplementationRef>,
    ) -> Result<RetainedFirstPartyCapability, RetainedCapabilityError>;
    fn builtin_with_policy(
        &self,
        id: &CapabilityId,
        expected: NativeImplementationRef,
        policy: Arc<dyn InstanceToolPolicySource>,
    ) -> Result<RetainedFirstPartyCapability, RetainedCapabilityError>;
    fn inventory_capacity_fixture(
        &self,
        expected: NativeImplementationRef,
        scope: brassclaw_host_api::ResourceScope,
        sink: Arc<dyn brassclaw_host_runtime::SourceInspectionObservationSink>,
        policy: Arc<dyn InstanceToolPolicySource>,
    ) -> InventoryFixtureFuture<'_>;
    fn inventory_fixture_preparation(
        &self,
        expected: NativeImplementationRef,
    ) -> InventoryPreparationFuture<'_>;
    fn source_inspection_observed(
        &self,
        expected: NativeImplementationRef,
        scope: brassclaw_host_api::ResourceScope,
        arguments: serde_json::Value,
        sink: Arc<dyn brassclaw_host_runtime::SourceInspectionObservationSink>,
        policy: Arc<dyn InstanceToolPolicySource>,
    ) -> Result<RetainedFirstPartyCapability, RetainedCapabilityError>;
    fn pure_case_with_policy(
        &self,
        expected: NativeImplementationRef,
        scope: &brassclaw_host_api::ResourceScope,
        operation: Arc<dyn brassclaw_host_runtime::RuntimePureCasePort>,
        policy: Arc<dyn InstanceToolPolicySource>,
    ) -> Result<RetainedFirstPartyCapability, RetainedCapabilityError>;
    fn child_with_policy(
        &self,
        expected: NativeImplementationRef,
        child: Arc<dyn brassclaw_host_runtime::RuntimeChildTaskPort>,
        policy: Arc<dyn InstanceToolPolicySource>,
    ) -> Result<RetainedFirstPartyCapability, RetainedCapabilityError>;
    #[cfg(feature = "root-llm-provider")]
    fn review(
        &self,
        handler: Arc<crate::completed_turn_review::backend::ReviewPrimitive>,
        capability: &CapabilityId,
        policy: Arc<dyn InstanceToolPolicySource>,
    ) -> Result<RetainedFirstPartyCapability, RebornBuildError>;
    fn model(
        &self,
        host: Arc<MontyTaskHost>,
        prefix: RecipeModelPrefix,
        responses: Arc<dyn RecipeModelResponseStore>,
        policy: Arc<dyn InstanceToolPolicySource>,
    ) -> Result<RetainedFirstPartyCapability, RebornBuildError>;
    fn reply(
        &self,
        host: Arc<MontyTaskHost>,
        policy: Arc<dyn InstanceToolPolicySource>,
    ) -> Result<RetainedFirstPartyCapability, RebornBuildError>;
}

pub(crate) fn capture<F, G, S, R>(
    services: &HostRuntimeServices<F, G, S, R>,
) -> Result<Arc<dyn MontyKernelSnapshot>, RebornBuildError>
where
    F: RootFilesystem + 'static,
    G: ResourceGovernor + 'static,
    S: ProcessStore + 'static,
    R: ProcessResultStore + 'static,
{
    Ok(Arc::new(
        services
            .capture_first_party_capabilities()
            .map_err(|error| invalid(error.to_string()))?,
    ))
}

fn invalid(reason: impl Into<String>) -> RebornBuildError {
    RebornBuildError::InvalidConfig {
        reason: reason.into(),
    }
}

pub(crate) fn reply_package() -> Result<ExtensionPackage, RebornBuildError> {
    let capability = CapabilityId::new("host.post_reply")?;
    ExtensionPackage::from_manifest(
        ExtensionManifest {
            schema_version: MANIFEST_SCHEMA_VERSION.into(),
            id: ExtensionId::new("host")?,
            name: "Admitted transcript host".into(),
            version: "0.1.0".into(),
            description: "Task-bound transcript reply primitive".into(),
            source: ManifestSource::HostBundled,
            requested_trust: RequestedTrustClass::FirstPartyRequested,
            descriptor_trust_default: TrustClass::Sandbox,
            runtime: ExtensionRuntime::FirstParty {
                service: "host".into(),
            },
            host_apis: vec![],
            hooks: vec![],
            capabilities: vec![CapabilityManifest {
                id: capability,
                implements: vec![],
                description: "Publish an answer to this admitted task".into(),
                effects: vec![EffectKind::ExternalWrite],
                default_permission: PermissionMode::Allow,
                visibility: CapabilityVisibility::HostInternal,
                input_schema_ref: CapabilityProfileSchemaRef::new(
                    "schemas/post-reply.input.v1.json",
                )?,
                output_schema_ref: CapabilityProfileSchemaRef::new(
                    "schemas/post-reply.output.v1.json",
                )?,
                prompt_doc_ref: None,
                required_host_ports: vec![],
                runtime_credentials: vec![],
                resource_profile: None,
            }],
        },
        VirtualPath::new("/system/extensions/host")?,
    )
    .map_err(|error| invalid(error.to_string()))
}

pub(crate) fn model_package() -> Result<ExtensionPackage, RebornBuildError> {
    let mut manifest = reply_package()?.manifest;
    manifest.description = "Task-bound single model operation".into();
    let capability = &mut manifest.capabilities[0];
    capability.id = CapabilityId::new(KOHAI_COMPLETE_CAPABILITY_ID)?;
    capability.description =
        "Call the selected model with its original retained input and complete typed prompt".into();
    capability.input_schema_ref =
        CapabilityProfileSchemaRef::new("schemas/kohai-complete.input.v3.json")?;
    capability.output_schema_ref =
        CapabilityProfileSchemaRef::new("schemas/kohai-complete.output.v2.json")?;
    ExtensionPackage::from_manifest(manifest, VirtualPath::new("/system/extensions/host")?)
        .map_err(|error| invalid(error.to_string()))
}

impl<F: RootFilesystem + 'static, G: ResourceGovernor + 'static> MontyKernelSnapshot
    for FirstPartyCapabilitySnapshot<F, G>
{
    fn native_descriptor(
        &self,
        id: &CapabilityId,
        expected: NativeImplementationRef,
    ) -> Result<CapabilityDescriptor, RetainedCapabilityError> {
        FirstPartyCapabilitySnapshot::native_descriptor(self, id, expected)
    }

    fn builtin_with_credential_sources(
        &self,
        id: &CapabilityId,
        expected: NativeImplementationRef,
        policy: Arc<dyn InstanceToolPolicySource>,
        services: crate::task_tool_credentials::BoundCredentialServices,
    ) -> Result<RetainedFirstPartyCapability, RetainedCapabilityError> {
        self.with_bound_credential_services(services.secrets, services.accounts, services.guard)
            .with_bound_raw_secret_source(services.raw)
            .retain_native_with_authorizer(
                id,
                expected,
                Arc::new(InstanceToolAuthorizer::new(policy)),
            )
    }
    fn bind_task_budget_settings(
        &self,
        settings: brassclaw_resources::LiveMontyTaskSettings,
    ) -> Result<(), RebornBuildError> {
        FirstPartyCapabilitySnapshot::bind_task_budget_settings(self, settings)
            .map_err(|error| invalid(error.to_string()))
    }

    fn builtin_with_policy(
        &self,
        id: &CapabilityId,
        expected: NativeImplementationRef,
        policy: Arc<dyn InstanceToolPolicySource>,
    ) -> Result<RetainedFirstPartyCapability, RetainedCapabilityError> {
        self.retain_native_with_authorizer(
            id,
            expected,
            Arc::new(InstanceToolAuthorizer::new(policy)),
        )
    }
    fn inventory_capacity_fixture(
        &self,
        expected: NativeImplementationRef,
        scope: brassclaw_host_api::ResourceScope,
        sink: Arc<dyn brassclaw_host_runtime::SourceInspectionObservationSink>,
        policy: Arc<dyn InstanceToolPolicySource>,
    ) -> InventoryFixtureFuture<'_> {
        Box::pin(async move {
            self.retain_native_inventory_capacity_fixture(
                expected,
                &scope,
                sink,
                Arc::new(InstanceToolAuthorizer::new(policy)),
            )
            .await
        })
    }
    fn inventory_fixture_preparation(
        &self,
        expected: NativeImplementationRef,
    ) -> InventoryPreparationFuture<'_> {
        Box::pin(async move {
            self.capture_native_inventory_fixture_preparation(expected)
                .await
        })
    }
    fn source_inspection_observed(
        &self,
        expected: NativeImplementationRef,
        scope: brassclaw_host_api::ResourceScope,
        arguments: serde_json::Value,
        sink: Arc<dyn brassclaw_host_runtime::SourceInspectionObservationSink>,
        policy: Arc<dyn InstanceToolPolicySource>,
    ) -> Result<RetainedFirstPartyCapability, RetainedCapabilityError> {
        self.retain_native_source_inspection_observed(
            expected,
            &scope,
            arguments,
            sink,
            Arc::new(InstanceToolAuthorizer::new(policy)),
        )
    }
    fn pure_case_with_policy(
        &self,
        expected: NativeImplementationRef,
        scope: &brassclaw_host_api::ResourceScope,
        operation: Arc<dyn brassclaw_host_runtime::RuntimePureCasePort>,
        policy: Arc<dyn InstanceToolPolicySource>,
    ) -> Result<RetainedFirstPartyCapability, RetainedCapabilityError> {
        self.retain_native_with_pure_case(
            expected,
            scope,
            operation,
            Arc::new(InstanceToolAuthorizer::new(policy)),
        )
    }
    fn child_with_policy(
        &self,
        expected: NativeImplementationRef,
        child: Arc<dyn brassclaw_host_runtime::RuntimeChildTaskPort>,
        policy: Arc<dyn InstanceToolPolicySource>,
    ) -> Result<RetainedFirstPartyCapability, RetainedCapabilityError> {
        self.retain_native_with_child_tasks(
            expected,
            child,
            Arc::new(InstanceToolAuthorizer::new(policy)),
        )
    }
    fn builtin(
        &self,
        id: &CapabilityId,
        expected: Option<NativeImplementationRef>,
    ) -> Result<RetainedFirstPartyCapability, RetainedCapabilityError> {
        match expected {
            Some(expected) => self.retain_native(id, expected),
            None => self.retain(id),
        }
    }
    #[cfg(feature = "root-llm-provider")]
    fn review(
        &self,
        handler: Arc<crate::completed_turn_review::backend::ReviewPrimitive>,
        capability: &CapabilityId,
        policy: Arc<dyn InstanceToolPolicySource>,
    ) -> Result<RetainedFirstPartyCapability, RebornBuildError> {
        let mut package = reply_package()?;
        // Rebuild the manifest with only the declared primitive. Binding cannot
        // expose the reply capability or grant unrelated dispatch authority.
        let mut manifest = package.manifest.clone();
        manifest.capabilities[0].id = capability.clone();
        manifest.capabilities[0].description = "One retained internal review operation".into();
        manifest.capabilities[0].input_schema_ref =
            CapabilityProfileSchemaRef::new("schemas/completed-turn-review.input.v1.json")?;
        manifest.capabilities[0].output_schema_ref =
            CapabilityProfileSchemaRef::new("schemas/completed-turn-review.output.v1.json")?;
        package =
            ExtensionPackage::from_manifest(manifest, VirtualPath::new("/system/extensions/host")?)
                .map_err(|e| invalid(e.to_string()))?;
        let trust = HostTrustPolicy::new(vec![Box::new(AdminConfig::with_entries(vec![
            AdminEntry::for_local_manifest(
                PackageId::new("host")?,
                "/system/extensions/host/manifest.toml".into(),
                None,
                HostTrustAssignment::first_party(),
                vec![EffectKind::ExternalWrite],
                None,
            ),
        ]))])
        .map_err(|e| invalid(e.to_string()))?;
        self.retain_bound_handler(
            package,
            capability,
            handler,
            Arc::new(InstanceToolAuthorizer::new(policy)),
            Arc::new(trust),
        )
        .map_err(|e| invalid(e.to_string()))
    }
    fn model(
        &self,
        host: Arc<MontyTaskHost>,
        prefix: RecipeModelPrefix,
        responses: Arc<dyn RecipeModelResponseStore>,
        policy: Arc<dyn InstanceToolPolicySource>,
    ) -> Result<RetainedFirstPartyCapability, RebornBuildError> {
        let trust = HostTrustPolicy::new(vec![Box::new(AdminConfig::with_entries(vec![
            AdminEntry::for_local_manifest(
                PackageId::new("host")?,
                "/system/extensions/host/manifest.toml".into(),
                None,
                HostTrustAssignment::first_party(),
                vec![EffectKind::ExternalWrite],
                None,
            ),
        ]))])
        .map_err(|error| invalid(error.to_string()))?;
        self.retain_bound_handler(
            model_package()?,
            &CapabilityId::new(KOHAI_COMPLETE_CAPABILITY_ID)?,
            host.model_capability(prefix, responses),
            Arc::new(InstanceToolAuthorizer::new(policy)),
            Arc::new(trust),
        )
        .map_err(|error| invalid(error.to_string()))
    }
    fn reply(
        &self,
        host: Arc<MontyTaskHost>,
        policy: Arc<dyn InstanceToolPolicySource>,
    ) -> Result<RetainedFirstPartyCapability, RebornBuildError> {
        let package = reply_package()?;
        let trust = HostTrustPolicy::new(vec![Box::new(AdminConfig::with_entries(vec![
            AdminEntry::for_local_manifest(
                PackageId::new("host")?,
                "/system/extensions/host/manifest.toml".into(),
                None,
                HostTrustAssignment::first_party(),
                vec![EffectKind::ExternalWrite],
                None,
            ),
        ]))])
        .map_err(|error| invalid(error.to_string()))?;
        self.retain_bound_handler(
            package,
            &CapabilityId::new("host.post_reply")?,
            host.reply_capability(),
            Arc::new(InstanceToolAuthorizer::new(policy)),
            Arc::new(trust),
        )
        .map_err(|error| invalid(error.to_string()))
    }
}

/// Only the exact selected Tool UUID/capability is resolved. Scope identifiers
/// address task data and never become permission keys. The kernel rechecks this
/// current row after obligation preparation before each actual invocation.
pub(crate) struct PgSelectedToolPolicy {
    pub(crate) host: Arc<MontyTaskHost>,
    pub(crate) pool: Arc<PgPool>,
    pub(crate) tool: Uuid,
    pub(crate) capability: CapabilityId,
    pub(crate) effects: Vec<EffectKind>,
    pub(crate) mounts: MountView,
}
#[async_trait]
impl InstanceToolPolicySource for PgSelectedToolPolicy {
    async fn current_rule(
        &self,
        descriptor: &CapabilityDescriptor,
    ) -> Result<Option<InstanceToolRule>, InstanceToolPolicyError> {
        self.host
            .check_dispatch_open()
            .map_err(|_| InstanceToolPolicyError::Unavailable)?;
        if descriptor.id != self.capability || descriptor.effects != self.effects {
            return Ok(None);
        }
        let client = self
            .pool
            .get()
            .await
            .map_err(|_| InstanceToolPolicyError::Unavailable)?;
        let row = client
            .query_opt(
                "SELECT enabled,revision,max_output_bytes::text FROM brassclaw_instance_tool_settings WHERE tool_id=$1",
                &[&self.tool],
            )
            .await
            .map_err(|_| InstanceToolPolicyError::Unavailable)?;
        self.host
            .check_dispatch_open()
            .map_err(|_| InstanceToolPolicyError::Unavailable)?;
        row.map(|row| {
            let revision = u64::try_from(row.get::<_, i64>(1))
                .map_err(|_| InstanceToolPolicyError::Invalid)?;
            let output_limit = crate::instance_tool_settings::decode_output_limit(row.get(2))
                .map_err(|_| InstanceToolPolicyError::Invalid)?;
            Ok(InstanceToolRule {
                enabled: row.get(0),
                revision,
                execution: ToolExecutionRules {
                    allowed_effects: self.effects.clone(),
                    mounts: self.mounts.clone(),
                    // Preserve the registered GSuite primitive's existing
                    // bounded host policy on the retained dispatch path too.
                    // An empty policy is a refusal at obligation preparation.
                    network: brassclaw_first_party_extensions::gsuite_network_policy_for(
                        &descriptor.provider,
                    )
                    .unwrap_or_default(),
                    secrets: vec![],
                    resource_ceiling: output_limit.map(|bytes| {
                        brassclaw_host_api::ResourceCeiling {
                            max_usd: None,
                            max_input_tokens: None,
                            max_output_tokens: None,
                            max_wall_clock_ms: None,
                            max_output_bytes: Some(bytes),
                            sandbox: None,
                        }
                    }),
                },
            })
        })
        .transpose()
    }
}
