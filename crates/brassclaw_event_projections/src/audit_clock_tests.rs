use super::*;
use brassclaw_events::InMemoryAuditSink;
use brassclaw_memory::{
    MemoryDocumentPath, MemorySignificantEventSource, PromptSafetyPolicyVersion, PromptWriteSource,
};

#[tokio::test]
async fn memory_audit_clock_failure_is_returned_without_appending_either_event_kind() {
    let audit = Arc::new(InMemoryAuditSink::new());
    let mut sink = DurableMemoryAuditSink::new(audit.clone());
    sink.clock = || None;
    let path = MemoryDocumentPath::new("clock-tenant", "clock-user", None, "SOUL.md").unwrap();
    let significant = MemorySignificantEvent::document_written(
        &path,
        MemorySignificantEventSource::RepositoryMemoryBackend,
        12,
    );
    let error = sink
        .record_memory_significant_event(significant)
        .await
        .unwrap_err();
    assert_eq!(error.reason(), "memory audit clock unavailable");
    let prompt = PromptWriteSafetyEvent {
        kind: PromptWriteSafetyEventKind::Checked,
        scope: path.scope().clone(),
        operation: PromptWriteOperation::Write,
        source: PromptWriteSource::MemoryBackend,
        policy_version: PromptSafetyPolicyVersion::new("clock-test-v1").unwrap(),
        protected_path_class: None,
        relative_path_hash: None,
        reason_code: None,
        severity: None,
        finding_count: 0,
        allowance: None,
        audit_context: None,
    };
    let error = sink
        .record_prompt_write_safety_event(prompt)
        .await
        .unwrap_err();
    assert_eq!(error.reason(), "memory audit clock unavailable");
    assert!(audit.records().is_empty());
}
