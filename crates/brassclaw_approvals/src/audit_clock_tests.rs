use super::*;
use brassclaw_authorization::InMemoryCapabilityLeaseStore;
use brassclaw_events::InMemoryAuditSink;
use brassclaw_host_api::{
    ApprovalRequest, CorrelationId, ExtensionId, InvocationId, ResourceEstimate, TenantId, UserId,
};
use brassclaw_run_state::InMemoryApprovalRequestStore;

#[tokio::test]
async fn unavailable_audit_clock_preserves_real_approval_and_denial_outcomes() {
    for approve in [true, false] {
        let approvals = InMemoryApprovalRequestStore::new();
        let leases = InMemoryCapabilityLeaseStore::new();
        let audit = InMemoryAuditSink::new();
        let mut resolver = ApprovalResolver::new(&approvals, &leases).with_audit_sink(&audit);
        resolver.audit_clock = || None;
        let scope = ResourceScope {
            tenant_id: TenantId::new("clock-tenant").unwrap(),
            user_id: UserId::new("clock-user").unwrap(),
            agent_id: None,
            project_id: None,
            thread_id: None,
            invocation_id: InvocationId::new(),
        };
        let capability = CapabilityId::new("echo.say").unwrap();
        let request = ApprovalRequest {
            id: ApprovalRequestId::new(),
            correlation_id: CorrelationId::new(),
            requested_by: Principal::Extension(ExtensionId::new("caller").unwrap()),
            action: Box::new(Action::Dispatch {
                capability: capability.clone(),
                estimated_resources: ResourceEstimate::default(),
            }),
            reason: "clock audit regression".into(),
            reusable_scope: None,
            invocation_fingerprint: Some(
                InvocationFingerprint::for_dispatch(
                    &scope,
                    &capability,
                    &ResourceEstimate::default(),
                    &serde_json::json!({}),
                )
                .unwrap(),
            ),
        };
        let id = request.id;
        approvals
            .save_pending(scope.clone(), request)
            .await
            .unwrap();
        if approve {
            let lease = resolver
                .approve_dispatch(
                    &scope,
                    id,
                    LeaseApproval {
                        issued_by: Principal::User(scope.user_id.clone()),
                        allowed_effects: vec![EffectKind::DispatchCapability],
                        mounts: Default::default(),
                        network: Default::default(),
                        secrets: vec![],
                        resource_ceiling: None,
                        expires_at: None,
                        max_invocations: Some(1),
                    },
                )
                .await
                .unwrap();
            assert_eq!(leases.get(&scope, lease.grant.id).await, Some(lease));
        } else {
            resolver
                .deny(
                    &scope,
                    id,
                    DenyApproval {
                        denied_by: Principal::User(scope.user_id.clone()),
                    },
                )
                .await
                .unwrap();
            assert!(leases.leases_for_scope(&scope).await.is_empty());
        }
        assert_eq!(
            approvals.get(&scope, id).await.unwrap().unwrap().status,
            if approve {
                ApprovalStatus::Approved
            } else {
                ApprovalStatus::Denied
            }
        );
        assert!(
            audit.records().is_empty(),
            "clock failure emits no fabricated audit timestamp"
        );
    }
}
