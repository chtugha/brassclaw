//! Actual SharedPool event-store authority and pagination, used by ordinary serve.
#![cfg(all(test, feature = "skills-db"))]

use std::sync::Arc;

use brassclaw_events::{EventCursor, EventError, EventStreamKey, ReadScope, RuntimeEvent};
use brassclaw_host_api::{
    ActionSummary, AgentId, AuditEnvelope, AuditEventId, AuditStage, CapabilityId, CorrelationId,
    DecisionSummary, InvocationId, ProcessId, ProjectId, ResourceScope, TenantId, ThreadId, UserId,
};
use brassclaw_reborn_event_store::{
    RebornEventStoreConfig, RebornProfile, build_reborn_event_stores,
};

fn scope() -> ResourceScope {
    ResourceScope {
        tenant_id: TenantId::new("event-native-tenant").unwrap(),
        user_id: UserId::new("event-native-owner").unwrap(),
        agent_id: Some(AgentId::new("event-native-agent").unwrap()),
        project_id: Some(ProjectId::new("event-native-project").unwrap()),
        thread_id: Some(ThreadId::new("event-native-thread").unwrap()),
        invocation_id: InvocationId::new(),
    }
}

fn audit(scope: &ResourceScope, process: ProcessId) -> AuditEnvelope {
    AuditEnvelope {
        event_id: AuditEventId::new(),
        correlation_id: CorrelationId::new(),
        stage: AuditStage::After,
        timestamp: crate::clock::observe().unwrap(),
        tenant_id: scope.tenant_id.clone(),
        user_id: scope.user_id.clone(),
        agent_id: scope.agent_id.clone(),
        project_id: scope.project_id.clone(),
        thread_id: scope.thread_id.clone(),
        invocation_id: scope.invocation_id,
        process_id: Some(process),
        approval_request_id: None,
        extension_id: None,
        action: ActionSummary {
            kind: "scoped-test".into(),
            target: None,
            effects: vec![],
        },
        decision: DecisionSummary {
            kind: "allow".into(),
            reason: None,
            actor: None,
        },
        result: None,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_shared_pool_replay_filters_authority_before_pagination() {
    let rig = crate::runtime::test_pg::native_pg::NativePostgres::start().await;
    let original = scope();
    let process = ProcessId::new();
    let stores = build_reborn_event_stores(
        RebornProfile::Production,
        RebornEventStoreConfig::SharedPool {
            pool: Arc::clone(&rig.pool),
            tenant_id: original.tenant_id.to_string(),
        },
    )
    .await
    .unwrap();
    let stream = EventStreamKey::from_scope(&original);
    let filter = ReadScope {
        project_id: original.project_id.clone(),
        thread_id: original.thread_id.clone(),
        process_id: Some(process),
    };
    let mut variations = vec![];
    let mut other = original.clone();
    other.user_id = UserId::new("other-user").unwrap();
    variations.push(other);
    let mut other = original.clone();
    other.agent_id = Some(AgentId::new("other-agent").unwrap());
    variations.push(other);
    let mut other = original.clone();
    other.agent_id = None;
    variations.push(other);
    let mut other = original.clone();
    other.thread_id = Some(ThreadId::new("other-thread").unwrap());
    variations.push(other);
    let mut other = original.clone();
    other.thread_id = None;
    variations.push(other);
    let mut other = original.clone();
    other.project_id = Some(ProjectId::new("other-project").unwrap());
    variations.push(other);
    let mut other = original.clone();
    other.project_id = None;
    variations.push(other);

    let capability = CapabilityId::new("loop.model").unwrap();
    let mut append_scopes = variations.clone();
    append_scopes.push(original.clone());
    append_scopes.extend(variations);
    append_scopes.push(original.clone());
    let mut expected = vec![];
    let mut expected_audit = vec![];
    for candidate in &append_scopes {
        let mut event = RuntimeEvent::model_started(candidate.clone(), capability.clone()).unwrap();
        event.process_id = Some(process);
        let entry = stores.events.append(event).await.unwrap();
        let audit_entry = stores
            .audit
            .append(audit(candidate, process))
            .await
            .unwrap();
        if candidate == &original {
            expected.push(entry.cursor);
            expected_audit.push(audit_entry.cursor);
        }
    }
    // Same stream, filtered tail: both missing and different process values.
    for different in [None, Some(ProcessId::new())] {
        let mut event = RuntimeEvent::model_started(original.clone(), capability.clone()).unwrap();
        event.process_id = different;
        stores.events.append(event).await.unwrap();
        let mut record = audit(&original, process);
        record.process_id = different;
        stores.audit.append(record).await.unwrap();
    }
    let head = stores
        .events
        .head_cursor(&stream, EventCursor::origin())
        .await
        .unwrap();
    let first = stores
        .events
        .read_after_cursor(&stream, &filter, None, 1)
        .await
        .unwrap();
    assert_eq!(first.entries.len(), 1);
    assert_eq!(first.entries[0].cursor, expected[0]);
    let rest = stores
        .events
        .read_after_cursor(&stream, &filter, Some(first.next_cursor), 2)
        .await
        .unwrap();
    assert_eq!(rest.entries.len(), 1);
    assert_eq!(rest.entries[0].cursor, expected[1]);
    assert_eq!(
        rest.next_cursor, head,
        "advance beyond all filtered trailing records"
    );
    assert!(
        stores
            .events
            .read_after_cursor(&stream, &filter, Some(head), 1)
            .await
            .unwrap()
            .entries
            .is_empty()
    );
    let first = stores
        .audit
        .read_after_cursor(&stream, &filter, None, 1)
        .await
        .unwrap();
    assert_eq!(first.entries.len(), 1);
    assert_eq!(first.entries[0].cursor, expected_audit[0]);
    let rest = stores
        .audit
        .read_after_cursor(&stream, &filter, Some(first.next_cursor), 2)
        .await
        .unwrap();
    assert_eq!(rest.entries.len(), 1);
    assert_eq!(rest.entries[0].cursor, expected_audit[1]);
    assert!(rest.next_cursor > expected_audit[1]);

    for log_limit in [0, usize::MAX] {
        assert!(
            stores
                .events
                .read_after_cursor(&stream, &filter, None, log_limit)
                .await
                .is_err()
        );
        assert!(
            stores
                .audit
                .read_after_cursor(&stream, &filter, None, log_limit)
                .await
                .is_err()
        );
    }
    let absent = EventStreamKey {
        user_id: UserId::new("absent-user").unwrap(),
        ..stream.clone()
    };
    assert_eq!(
        stores
            .events
            .head_cursor(&absent, EventCursor::origin())
            .await
            .unwrap(),
        EventCursor::origin()
    );
    assert!(
        stores
            .events
            .read_after_cursor(&absent, &ReadScope::any(), None, 1)
            .await
            .unwrap()
            .entries
            .is_empty()
    );
    assert!(
        stores
            .audit
            .read_after_cursor(&absent, &ReadScope::any(), None, 1)
            .await
            .unwrap()
            .entries
            .is_empty()
    );
    assert!(matches!(
        stores
            .events
            .read_after_cursor(&stream, &filter, Some(EventCursor::new(u64::MAX)), 1)
            .await,
        Err(EventError::ReplayGap { .. })
    ));
    assert!(matches!(
        stores
            .audit
            .read_after_cursor(&stream, &filter, Some(EventCursor::new(u64::MAX)), 1)
            .await,
        Err(EventError::ReplayGap { .. })
    ));
    let foreign = EventStreamKey {
        tenant_id: TenantId::new("foreign-tenant").unwrap(),
        ..stream
    };
    assert!(
        stores
            .events
            .read_after_cursor(&foreign, &filter, None, 1)
            .await
            .is_err()
    );
    assert!(
        stores
            .audit
            .read_after_cursor(&foreign, &filter, None, 1)
            .await
            .is_err()
    );
}
