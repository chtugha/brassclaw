//! Postgres-backed [`DurableEventLog`] and [`DurableAuditLog`] implementations.
//!
//! Writes directly to `brassclaw_events` and `brassclaw_audit_log` (V013) using
//! the shared `PgPool` from composition. This replaces the previous VFS-fabric
//! path which opened its own pool.

use std::sync::Arc;

use async_trait::async_trait;
use brassclaw_events::{
    DurableAuditLog, DurableEventLog, EventCursor, EventError, EventLogEntry, EventReplay,
    EventStreamKey, ReadScope, RuntimeEvent,
};
use brassclaw_host_api::AuditEnvelope;
use brassclaw_pg::PgPool;
use serde_json::Value;

fn map_pool(e: deadpool_postgres::PoolError) -> EventError {
    EventError::DurableLog {
        reason: e.to_string(),
    }
}

fn map_pg(e: tokio_postgres::Error) -> EventError {
    EventError::DurableLog {
        reason: e.to_string(),
    }
}

fn map_json(e: serde_json::Error) -> EventError {
    EventError::Serialize {
        reason: e.to_string(),
    }
}

// ---------------------------------------------------------------------------
// PgDurableEventLog
// ---------------------------------------------------------------------------

/// Postgres-backed [`DurableEventLog`].
pub struct PgDurableEventLog {
    pool: Arc<PgPool>,
    tenant_id: String,
}

impl PgDurableEventLog {
    pub fn new(pool: Arc<PgPool>, tenant_id: impl Into<String>) -> Self {
        Self {
            pool,
            tenant_id: tenant_id.into(),
        }
    }
}

#[async_trait]
impl DurableEventLog for PgDurableEventLog {
    async fn append(&self, event: RuntimeEvent) -> Result<EventLogEntry<RuntimeEvent>, EventError> {
        let payload = serde_json::to_value(&event).map_err(map_json)?;
        let kind = format!("{:?}", event.kind);
        let run_id = event.scope.invocation_id.to_string();
        let client = self.pool.get().await.map_err(map_pool)?;
        let row = client
            .query_one(
                "INSERT INTO brassclaw_events (tenant_id, run_id, kind, payload) \
                 VALUES ($1, $2, $3, $4) \
                 RETURNING seq",
                &[&self.tenant_id, &run_id, &kind, &payload],
            )
            .await
            .map_err(map_pg)?;
        let seq: i64 = row.get(0);
        Ok(EventLogEntry {
            cursor: EventCursor::new(seq as u64),
            record: event,
        })
    }

    async fn read_after_cursor(
        &self,
        stream: &EventStreamKey,
        filter: &ReadScope,
        after: Option<EventCursor>,
        limit: usize,
    ) -> Result<EventReplay<RuntimeEvent>, EventError> {
        let (rows, next_cursor) = read_page(
            &self.pool,
            &self.tenant_id,
            stream,
            filter,
            after,
            limit,
            LogKind::Runtime,
        )
        .await?;
        let entries = rows
            .into_iter()
            .map(|row| {
                let payload: Value = row.get("payload");
                Ok(EventLogEntry {
                    cursor: EventCursor::new(row.get::<_, i64>("seq") as u64),
                    record: serde_json::from_value(payload).map_err(map_json)?,
                })
            })
            .collect::<Result<Vec<_>, EventError>>()?;
        Ok(EventReplay {
            entries,
            next_cursor,
        })
    }

    async fn head_cursor(
        &self,
        stream: &EventStreamKey,
        after: EventCursor,
    ) -> Result<EventCursor, EventError> {
        validate_stream_tenant(&self.tenant_id, stream)?;
        let client = self.pool.get().await.map_err(map_pool)?;
        stream_head(&client, &self.tenant_id, stream, after, LogKind::Runtime).await
    }
}

// ---------------------------------------------------------------------------
// PgDurableAuditLog
// ---------------------------------------------------------------------------

/// Postgres-backed [`DurableAuditLog`].
pub struct PgDurableAuditLog {
    pool: Arc<PgPool>,
    tenant_id: String,
}

impl PgDurableAuditLog {
    pub fn new(pool: Arc<PgPool>, tenant_id: impl Into<String>) -> Self {
        Self {
            pool,
            tenant_id: tenant_id.into(),
        }
    }
}

#[async_trait]
impl DurableAuditLog for PgDurableAuditLog {
    async fn append(
        &self,
        record: AuditEnvelope,
    ) -> Result<EventLogEntry<AuditEnvelope>, EventError> {
        let payload = serde_json::to_value(&record).map_err(map_json)?;
        let actor_id = record.user_id.to_string();
        let action = record.action.kind.clone();
        let client = self.pool.get().await.map_err(map_pool)?;
        let row = client
            .query_one(
                "INSERT INTO brassclaw_audit_log \
                 (tenant_id, actor_id, action, payload) \
                 VALUES ($1, $2, $3, $4) \
                 RETURNING seq",
                &[&self.tenant_id, &actor_id, &action, &payload],
            )
            .await
            .map_err(map_pg)?;
        let seq: i64 = row.get(0);
        Ok(EventLogEntry {
            cursor: EventCursor::new(seq as u64),
            record,
        })
    }

    async fn read_after_cursor(
        &self,
        stream: &EventStreamKey,
        filter: &ReadScope,
        after: Option<EventCursor>,
        limit: usize,
    ) -> Result<EventReplay<AuditEnvelope>, EventError> {
        let (rows, next_cursor) = read_page(
            &self.pool,
            &self.tenant_id,
            stream,
            filter,
            after,
            limit,
            LogKind::Audit,
        )
        .await?;
        let entries = rows
            .into_iter()
            .map(|row| {
                let payload: Value = row.get("payload");
                Ok(EventLogEntry {
                    cursor: EventCursor::new(row.get::<_, i64>("seq") as u64),
                    record: serde_json::from_value(payload).map_err(map_json)?,
                })
            })
            .collect::<Result<Vec<_>, EventError>>()?;
        Ok(EventReplay {
            entries,
            next_cursor,
        })
    }
}

#[derive(Clone, Copy)]
enum LogKind {
    Runtime,
    Audit,
}

impl LogKind {
    // These are fixed backend expressions, never caller-provided SQL.
    fn relation(self) -> &'static str {
        match self {
            Self::Runtime => {
                "SELECT seq, tenant_id, payload, payload->'scope' AS scope, payload->>'process_id' AS process_id FROM brassclaw_events"
            }
            Self::Audit => {
                "SELECT seq, tenant_id, payload, payload AS scope, payload->>'process_id' AS process_id FROM brassclaw_audit_log"
            }
        }
    }
}

const STREAM_FILTER: &str = "tenant_id = $1 AND scope->>'tenant_id' = $1 AND scope->>'user_id' = $2 AND scope->>'agent_id' IS NOT DISTINCT FROM $3::text";

fn validate_stream_tenant(tenant: &str, stream: &EventStreamKey) -> Result<(), EventError> {
    if stream.tenant_id.as_str() != tenant {
        return Err(EventError::InvalidReplayRequest {
            reason: "stream tenant does not match store tenant".into(),
        });
    }
    Ok(())
}

async fn stream_head(
    client: &brassclaw_pg::PgClient,
    tenant: &str,
    stream: &EventStreamKey,
    after: EventCursor,
    kind: LogKind,
) -> Result<EventCursor, EventError> {
    let sql = format!(
        "SELECT COALESCE(MAX(seq), 0)::bigint FROM ({}) AS event WHERE {STREAM_FILTER}",
        kind.relation()
    );
    let agent = stream.agent_id.as_ref().map(|id| id.as_str());
    let row = client
        .query_one(&sql, &[&tenant, &stream.user_id.as_str(), &agent])
        .await
        .map_err(map_pg)?;
    let head = EventCursor::new(row.get::<_, i64>(0) as u64);
    if after > head {
        return Err(EventError::ReplayGap {
            requested: after,
            earliest: head,
        });
    }
    Ok(head)
}

async fn read_page(
    pool: &PgPool,
    tenant: &str,
    stream: &EventStreamKey,
    filter: &ReadScope,
    after: Option<EventCursor>,
    limit: usize,
    kind: LogKind,
) -> Result<(Vec<brassclaw_pg::PgRow>, EventCursor), EventError> {
    validate_stream_tenant(tenant, stream)?;
    let sql_limit = i64::try_from(limit)
        .ok()
        .filter(|value| *value > 0)
        .ok_or_else(|| EventError::InvalidReplayRequest {
            reason: "limit must be a positive PostgreSQL bigint".into(),
        })?;
    let after = after.unwrap_or_default();
    let client = pool.get().await.map_err(map_pool)?;
    // Observe the whole stream head once, before the filtered page. Cap the
    // page there so concurrent appends cannot move its replay/live boundary.
    let head = stream_head(&client, tenant, stream, after, kind).await?;
    let after_seq = after.as_u64() as i64; // bounded by the PostgreSQL stream head
    let head_seq = head.as_u64() as i64;
    let agent = stream.agent_id.as_ref().map(|id| id.as_str());
    let project = filter.project_id.as_ref().map(|id| id.as_str());
    let thread = filter.thread_id.as_ref().map(|id| id.as_str());
    let process = filter.process_id.as_ref().map(|id| id.to_string());
    // Apply every authority filter BEFORE LIMIT. Filtering one tenant page in
    // Rust can return an empty page while later authorized records still exist.
    let sql = format!(
        "SELECT seq, payload FROM ({}) AS event WHERE {STREAM_FILTER} AND seq > $4 AND seq <= $5 AND ($6::text IS NULL OR scope->>'project_id' = $6) AND ($7::text IS NULL OR scope->>'thread_id' = $7) AND ($8::text IS NULL OR process_id = $8) ORDER BY seq ASC LIMIT $9",
        kind.relation()
    );
    let rows = client
        .query(
            &sql,
            &[
                &tenant,
                &stream.user_id.as_str(),
                &agent,
                &after_seq,
                &head_seq,
                &project,
                &thread,
                &process,
                &sql_limit,
            ],
        )
        .await
        .map_err(map_pg)?;
    let next = if rows.len() < limit {
        // All matching records through this head were returned. Advance past
        // filtered trailing rows, including a completely filtered tail.
        head
    } else {
        rows.last()
            .map(|row| EventCursor::new(row.get::<_, i64>("seq") as u64))
            .unwrap_or(after)
    };
    Ok((rows, next))
}
