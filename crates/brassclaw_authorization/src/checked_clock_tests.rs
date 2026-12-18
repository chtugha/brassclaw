#![cfg(test)]

use super::*;
use brassclaw_host_api::{
    CapabilitySet, CorrelationId, ExtensionId, GrantConstraints, MountAlias, MountGrant,
    MountPermissions, MountView, PermissionMode, TrustClass, VirtualPath,
};
use brassclaw_trust::{EffectiveTrustClass, TrustProvenance};

fn unavailable() -> Option<Timestamp> {
    None
}
fn epoch() -> Option<Timestamp> {
    brassclaw_host_api::checked_timestamp_from_system_time(std::time::UNIX_EPOCH)
}

fn fixture() -> (
    ExecutionContext,
    CapabilityDescriptor,
    CapabilityLease,
    TrustDecision,
) {
    let resource_scope =
        ResourceScope::local_default(UserId::new("clock-owner").unwrap(), InvocationId::new())
            .unwrap();
    let context = ExecutionContext {
        invocation_id: resource_scope.invocation_id,
        correlation_id: CorrelationId::new(),
        process_id: None,
        parent_process_id: None,
        tenant_id: resource_scope.tenant_id.clone(),
        user_id: resource_scope.user_id.clone(),
        agent_id: resource_scope.agent_id.clone(),
        project_id: resource_scope.project_id.clone(),
        thread_id: resource_scope.thread_id.clone(),
        extension_id: ExtensionId::new("clock-caller").unwrap(),
        runtime: RuntimeKind::FirstParty,
        trust: TrustClass::Sandbox,
        grants: CapabilitySet::default(),
        mounts: MountView::default(),
        resource_scope,
    };
    let descriptor = CapabilityDescriptor {
        id: brassclaw_host_api::CapabilityId::new("clock.echo").unwrap(),
        provider: ExtensionId::new("clock").unwrap(),
        runtime: RuntimeKind::FirstParty,
        trust_ceiling: TrustClass::Sandbox,
        description: "clock boundary".into(),
        parameters_schema: serde_json::json!({"type":"object"}),
        effects: vec![EffectKind::DispatchCapability],
        default_permission: PermissionMode::Deny,
        runtime_credentials: Vec::new(),
        resource_profile: None,
    };
    let lease = CapabilityLease::new(
        context.resource_scope.clone(),
        CapabilityGrant {
            id: CapabilityGrantId::new(),
            capability: descriptor.id.clone(),
            grantee: Principal::Extension(context.extension_id.clone()),
            issued_by: Principal::HostRuntime,
            constraints: GrantConstraints {
                allowed_effects: descriptor.effects.clone(),
                mounts: MountView::default(),
                network: NetworkPolicy::default(),
                secrets: Vec::new(),
                resource_ceiling: None,
                expires_at: Some("2100-01-01T00:00:00Z".parse().unwrap()),
                max_invocations: Some(2),
            },
        },
    );
    let trust = TrustDecision {
        effective_trust: EffectiveTrustClass::sandbox(),
        authority_ceiling: AuthorityCeiling {
            allowed_effects: descriptor.effects.clone(),
            max_resource_ceiling: None,
        },
        provenance: TrustProvenance::Default,
        evaluated_at: epoch().unwrap(),
    };
    (context, descriptor, lease, trust)
}

struct Recovery {
    context: ExecutionContext,
    descriptor: CapabilityDescriptor,
    ambient: CapabilityLease,
    resume: CapabilityLease,
    fingerprint: InvocationFingerprint,
    trust: TrustDecision,
}

async fn refuses_without_mutation(store: &dyn CapabilityLeaseStore) -> Recovery {
    let (context, descriptor, ambient, trust) = fixture();
    let fingerprint = InvocationFingerprint::for_dispatch(
        &context.resource_scope,
        &descriptor.id,
        &ResourceEstimate::default(),
        &serde_json::json!({}),
    )
    .unwrap();
    let mut resume = ambient.clone();
    resume.grant.id = CapabilityGrantId::new();
    resume.invocation_fingerprint = Some(fingerprint.clone());
    store.issue(ambient.clone()).await.unwrap();
    store.issue(resume.clone()).await.unwrap();
    assert_eq!(
        store
            .claim(&context.resource_scope, resume.grant.id, &fingerprint)
            .await,
        Err(CapabilityLeaseError::ClockUnavailable)
    );
    assert_eq!(
        store
            .consume(&context.resource_scope, ambient.grant.id)
            .await,
        Err(CapabilityLeaseError::ClockUnavailable)
    );
    assert_eq!(
        store.get(&context.resource_scope, ambient.grant.id).await,
        Some(ambient.clone())
    );
    assert_eq!(
        store.get(&context.resource_scope, resume.grant.id).await,
        Some(resume.clone())
    );
    assert_eq!(
        store.try_active_grants_for_context(&context).await,
        Err(CapabilityLeaseError::ClockUnavailable)
    );
    assert!(store.active_leases_for_context(&context).await.is_empty());
    let authorizer = LeaseBackedAuthorizer::new(store);
    let denied = Decision::Deny {
        reason: DenyReason::InternalInvariantViolation,
    };
    assert_eq!(
        authorizer
            .authorize_dispatch_with_trust(
                &context,
                &descriptor,
                &ResourceEstimate::default(),
                &trust
            )
            .await,
        denied
    );
    assert_eq!(
        authorizer
            .authorize_spawn_with_trust(&context, &descriptor, &ResourceEstimate::default(), &trust)
            .await,
        denied
    );
    Recovery {
        context,
        descriptor,
        ambient,
        resume,
        fingerprint,
        trust,
    }
}

async fn recovers_originals(store: &dyn CapabilityLeaseStore, case: Recovery) {
    let Recovery {
        context,
        descriptor,
        ambient,
        resume,
        fingerprint,
        trust,
    } = case;
    assert_eq!(
        store.try_active_grants_for_context(&context).await.unwrap(),
        vec![ambient.grant.clone()]
    );
    assert!(matches!(
        LeaseBackedAuthorizer::new(store)
            .authorize_dispatch_with_trust(
                &context,
                &descriptor,
                &ResourceEstimate::default(),
                &trust
            )
            .await,
        Decision::Allow { .. }
    ));
    store
        .claim(&context.resource_scope, resume.grant.id, &fingerprint)
        .await
        .unwrap();
    let consumed = store
        .consume(&context.resource_scope, resume.grant.id)
        .await
        .unwrap();
    assert_eq!(consumed.status, CapabilityLeaseStatus::Consumed);
    assert_eq!(consumed.grant.constraints.max_invocations, Some(0));
    let decremented = store
        .consume(&context.resource_scope, ambient.grant.id)
        .await
        .unwrap();
    assert_eq!(decremented.grant.constraints.max_invocations, Some(1));
}

#[tokio::test]
async fn memory_clock_failure_preserves_lease_and_denies_authorization_until_recovery() {
    let mut store = InMemoryCapabilityLeaseStore {
        clock: unavailable,
        ..Default::default()
    };
    let case = refuses_without_mutation(&store).await;
    store.clock = epoch;
    recovers_originals(&store, case).await;
}

#[tokio::test]
async fn filesystem_clock_failure_preserves_lease_and_denies_authorization_until_recovery() {
    let (context, _, _, _) = fixture();
    let mounts = MountView::new(vec![MountGrant::new(
        MountAlias::new("/authorization").unwrap(),
        VirtualPath::new(format!(
            "/tenants/{}/users/{}/authorization",
            context.tenant_id.as_str(),
            context.user_id.as_str()
        ))
        .unwrap(),
        MountPermissions::read_write_list_delete(),
    )])
    .unwrap();
    let fs = Arc::new(ScopedFilesystem::with_fixed_view(
        Arc::new(brassclaw_filesystem::InMemoryBackend::new()),
        mounts,
    ));
    let mut store = FilesystemCapabilityLeaseStore::new(fs);
    store.clock = unavailable;
    let case = refuses_without_mutation(&store).await;
    store.clock = epoch;
    recovers_originals(&store, case).await;
}

#[test]
fn expiring_grant_clock_failure_is_technical_and_nonexpiring_grant_needs_no_clock() {
    let (context, descriptor, mut lease, _) = fixture();
    let decide = |grant: &CapabilityGrant| {
        authorize_from_grants_with_authority_ceiling_and_clock(
            &context,
            &descriptor,
            &ResourceEstimate::default(),
            std::iter::once(grant),
            None,
            unavailable,
        )
    };
    assert_eq!(
        decide(&lease.grant),
        Decision::Deny {
            reason: DenyReason::InternalInvariantViolation
        }
    );
    lease.grant.constraints.expires_at = None;
    assert!(matches!(decide(&lease.grant), Decision::Allow { .. }));
}

#[test]
fn one_checked_observation_is_retained_across_candidate_grants() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static OBSERVATIONS: AtomicUsize = AtomicUsize::new(0);
    fn once() -> Option<Timestamp> {
        (OBSERVATIONS.fetch_add(1, Ordering::SeqCst) == 0)
            .then(epoch)
            .flatten()
    }
    let (context, descriptor, lease, _) = fixture();
    let mut insufficient = lease.grant.clone();
    insufficient.constraints.allowed_effects = vec![EffectKind::Network];
    OBSERVATIONS.store(0, Ordering::SeqCst);
    let grants = [insufficient, lease.grant];
    let decision = authorize_from_grants_with_authority_ceiling_and_clock(
        &context,
        &descriptor,
        &ResourceEstimate::default(),
        grants.iter(),
        None,
        once,
    );
    assert!(matches!(decision, Decision::Allow { .. }));
    assert_eq!(OBSERVATIONS.load(Ordering::SeqCst), 1);
}

struct RestrictingLegacyStore(InMemoryCapabilityLeaseStore);

#[async_trait]
impl CapabilityLeaseStore for RestrictingLegacyStore {
    async fn issue(&self, lease: CapabilityLease) -> Result<CapabilityLease, CapabilityLeaseError> {
        self.0.issue(lease).await
    }
    async fn revoke(
        &self,
        scope: &ResourceScope,
        id: CapabilityGrantId,
    ) -> Result<CapabilityLease, CapabilityLeaseError> {
        self.0.revoke(scope, id).await
    }
    async fn get(&self, scope: &ResourceScope, id: CapabilityGrantId) -> Option<CapabilityLease> {
        self.0.get(scope, id).await
    }
    async fn claim(
        &self,
        scope: &ResourceScope,
        id: CapabilityGrantId,
        fingerprint: &InvocationFingerprint,
    ) -> Result<CapabilityLease, CapabilityLeaseError> {
        self.0.claim(scope, id, fingerprint).await
    }
    async fn consume(
        &self,
        scope: &ResourceScope,
        id: CapabilityGrantId,
    ) -> Result<CapabilityLease, CapabilityLeaseError> {
        self.0.consume(scope, id).await
    }
    async fn leases_for_scope(&self, scope: &ResourceScope) -> Vec<CapabilityLease> {
        self.0.leases_for_scope(scope).await
    }
    async fn active_leases_for_context(&self, context: &ExecutionContext) -> Vec<CapabilityLease> {
        self.0.active_leases_for_context(context).await
    }
    async fn active_grants_for_context(&self, _: &ExecutionContext) -> Vec<CapabilityGrant> {
        Vec::new()
    }
}

#[tokio::test]
async fn checked_lookup_keeps_stricter_legacy_grant_override() {
    let store = RestrictingLegacyStore(InMemoryCapabilityLeaseStore::new());
    let (context, descriptor, lease, trust) = fixture();
    store.issue(lease).await.unwrap();
    assert_eq!(store.active_leases_for_context(&context).await.len(), 1);
    assert!(
        store
            .try_active_grants_for_context(&context)
            .await
            .unwrap()
            .is_empty()
    );
    let decision = LeaseBackedAuthorizer::new(&store)
        .authorize_dispatch_with_trust(&context, &descriptor, &ResourceEstimate::default(), &trust)
        .await;
    assert_eq!(
        decision,
        Decision::Deny {
            reason: DenyReason::MissingGrant
        }
    );
}
