//! PostgreSQL-backed [`InterceptorStore`].
//!
//! Persists `ForensicPacket`s to `brassclaw_forensic_packets` (V026).
//!
//! # Storage contract
//!
//! - `save` is an upsert keyed on `packet.id`.
//! - `get` returns `None` for unknown ids.
//! - `list_recent` returns at most `limit` packets ordered by `captured_at DESC`.
//! - `link_chat_record` retroactively writes `chat_record_id` for the first
//!   chat-memory record produced by a given `(run_id, iteration)`.

use std::sync::Arc;

use async_trait::async_trait;
use brassclaw_pg::{PgPool, timestamp::PgTimestamp};

use crate::error::InterceptorError;
use crate::packet::{
    CapturedPrompt, ForensicPacket, KohaiUsage, PacketId, PacketStatus, SempaiReviewOutcome,
};
use crate::store::InterceptorStore;

fn map_pool(error: deadpool_postgres::PoolError) -> InterceptorError {
    InterceptorError::StoreUnavailable {
        reason: error.to_string(),
    }
}

fn map_pg(error: tokio_postgres::Error) -> InterceptorError {
    InterceptorError::Internal {
        reason: error.to_string(),
    }
}

fn map_json(error: serde_json::Error) -> InterceptorError {
    InterceptorError::Internal {
        reason: format!("json: {error}"),
    }
}

/// PostgreSQL-backed persistence for [`ForensicPacket`]s.
///
/// Wired by `brassclaw_reborn_composition::factory` in the production path.
/// Replaces `NoopInterceptorStore`.
pub struct PgInterceptorStore {
    pool: Arc<PgPool>,
    tenant_id: String,
}

impl PgInterceptorStore {
    pub fn new(pool: Arc<PgPool>, tenant_id: impl Into<String>) -> Self {
        Self {
            pool,
            tenant_id: tenant_id.into(),
        }
    }

    /// Retroactively associate a `chat_record_id` with the first memory record
    /// produced by `(run_id, iteration)`.  Called by `PgChatMemoryRecordStore`
    /// after Path A write so the forensic packet can join to chat-memory rows.
    pub async fn link_chat_record(
        &self,
        run_id: &str,
        iteration: u32,
        chat_record_id: &str,
    ) -> Result<(), InterceptorError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        client
            .execute(
                "UPDATE brassclaw_forensic_packets \
                 SET chat_record_id = $3 \
                 WHERE tenant_id = $1 \
                 AND run_id = $2 \
                 AND iteration = $4 \
                 AND chat_record_id IS NULL",
                &[
                    &self.tenant_id,
                    &run_id,
                    &chat_record_id,
                    &(iteration as i32),
                ],
            )
            .await
            .map_err(map_pg)?;
        Ok(())
    }
}

#[async_trait]
impl InterceptorStore for PgInterceptorStore {
    async fn save(&self, packet: &ForensicPacket) -> Result<(), InterceptorError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let status = packet_status_str(packet.status);
        let prompt_json = serde_json::to_value(&packet.prompt).map_err(map_json)?;
        let model_exchange_json = packet
            .model_exchange
            .as_ref()
            .map(serde_json::to_value)
            .transpose()
            .map_err(map_json)?;
        let sempai_review_json = packet
            .sempai_review
            .as_ref()
            .map(serde_json::to_value)
            .transpose()
            .map_err(map_json)?;
        let (input_tokens, output_tokens, cache_read, cache_create) =
            unpack_usage(packet.kohai_usage);
        client
            .execute(
                "INSERT INTO brassclaw_forensic_packets \
                 (id, tenant_id, run_id, iteration, status, captured_at, completed_at, \
                  prompt, kohai_response, \
                  kohai_input_tokens, kohai_output_tokens, \
                  kohai_cache_read_input_tokens, kohai_cache_creation_input_tokens, \
                  sempai_review, model_exchange) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15) \
                 ON CONFLICT (id) DO UPDATE SET \
                  status = excluded.status, \
                  completed_at = excluded.completed_at, \
                  kohai_response = excluded.kohai_response, \
                  kohai_input_tokens = excluded.kohai_input_tokens, \
                  kohai_output_tokens = excluded.kohai_output_tokens, \
                  kohai_cache_read_input_tokens = excluded.kohai_cache_read_input_tokens, \
                  kohai_cache_creation_input_tokens = excluded.kohai_cache_creation_input_tokens, \
                  sempai_review = excluded.sempai_review, \
                  model_exchange = excluded.model_exchange, \
                  updated_at = now()",
                &[
                    &packet.id.as_str(),
                    &self.tenant_id,
                    &packet.run_id,
                    &(packet.iteration as i32),
                    &status,
                    &PgTimestamp(packet.captured_at),
                    &packet.completed_at.map(PgTimestamp),
                    &prompt_json,
                    &packet.kohai_response,
                    &input_tokens,
                    &output_tokens,
                    &cache_read,
                    &cache_create,
                    &sempai_review_json,
                    &model_exchange_json,
                ],
            )
            .await
            .map_err(map_pg)?;
        Ok(())
    }

    async fn get(&self, packet_id: &PacketId) -> Result<Option<ForensicPacket>, InterceptorError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let rows = client
            .query(
                "SELECT id, run_id, iteration, status, captured_at, completed_at, \
                        prompt, kohai_response, \
                        kohai_input_tokens, kohai_output_tokens, \
                        kohai_cache_read_input_tokens, kohai_cache_creation_input_tokens, \
                        sempai_review, model_exchange \
                 FROM brassclaw_forensic_packets \
                 WHERE id = $1 AND tenant_id = $2",
                &[&packet_id.as_str(), &self.tenant_id],
            )
            .await
            .map_err(map_pg)?;
        rows.first().map(row_to_packet).transpose()
    }

    async fn list_recent(&self, limit: usize) -> Result<Vec<ForensicPacket>, InterceptorError> {
        let client = self.pool.get().await.map_err(map_pool)?;
        let rows = client
            .query(
                "SELECT id, run_id, iteration, status, captured_at, completed_at, \
                        prompt, kohai_response, \
                        kohai_input_tokens, kohai_output_tokens, \
                        kohai_cache_read_input_tokens, kohai_cache_creation_input_tokens, \
                        sempai_review, model_exchange \
                 FROM brassclaw_forensic_packets \
                 WHERE tenant_id = $1 \
                 ORDER BY captured_at DESC \
                 LIMIT $2",
                &[&self.tenant_id, &(limit as i64)],
            )
            .await
            .map_err(map_pg)?;
        rows.iter().map(row_to_packet).collect()
    }
}

fn packet_status_str(status: PacketStatus) -> &'static str {
    match status {
        PacketStatus::AwaitingKohai => "awaiting_kohai",
        PacketStatus::Complete => "complete",
        PacketStatus::SempaiReviewed => "sempai_reviewed",
    }
}

fn parse_packet_status(s: &str) -> Result<PacketStatus, InterceptorError> {
    match s {
        "awaiting_kohai" => Ok(PacketStatus::AwaitingKohai),
        "complete" => Ok(PacketStatus::Complete),
        "sempai_reviewed" => Ok(PacketStatus::SempaiReviewed),
        other => Err(InterceptorError::Internal {
            reason: format!("unknown packet status: {other}"),
        }),
    }
}

fn unpack_usage(usage: Option<KohaiUsage>) -> (Option<i32>, Option<i32>, Option<i32>, Option<i32>) {
    match usage {
        Some(u) => (
            Some(u.input_tokens as i32),
            Some(u.output_tokens as i32),
            Some(u.cache_read_input_tokens as i32),
            Some(u.cache_creation_input_tokens as i32),
        ),
        None => (None, None, None, None),
    }
}

fn row_to_packet(row: &tokio_postgres::Row) -> Result<ForensicPacket, InterceptorError> {
    let map_col = |e: tokio_postgres::Error| InterceptorError::Internal {
        reason: e.to_string(),
    };

    let status_str: String = row.try_get("status").map_err(map_col)?;
    let status = parse_packet_status(&status_str)?;
    let prompt_json: serde_json::Value = row.try_get("prompt").map_err(map_col)?;
    let prompt: CapturedPrompt = serde_json::from_value(prompt_json).map_err(map_json)?;
    let sempai_review_json: Option<serde_json::Value> =
        row.try_get("sempai_review").map_err(map_col)?;
    let sempai_review: Option<SempaiReviewOutcome> = sempai_review_json
        .map(serde_json::from_value)
        .transpose()
        .map_err(map_json)?;
    let input_tokens: Option<i32> = row.try_get("kohai_input_tokens").map_err(map_col)?;
    let output_tokens: Option<i32> = row.try_get("kohai_output_tokens").map_err(map_col)?;
    let cache_read: Option<i32> = row
        .try_get("kohai_cache_read_input_tokens")
        .map_err(map_col)?;
    let cache_create: Option<i32> = row
        .try_get("kohai_cache_creation_input_tokens")
        .map_err(map_col)?;
    let kohai_usage = match (input_tokens, output_tokens, cache_read, cache_create) {
        (Some(i), Some(o), Some(cr), Some(cc)) => Some(KohaiUsage {
            input_tokens: i as u32,
            output_tokens: o as u32,
            cache_read_input_tokens: cr as u32,
            cache_creation_input_tokens: cc as u32,
        }),
        _ => None,
    };
    let iteration: i32 = row.try_get("iteration").map_err(map_col)?;
    Ok(ForensicPacket {
        id: PacketId(row.try_get("id").map_err(map_col)?),
        status,
        run_id: row.try_get("run_id").map_err(map_col)?,
        iteration: iteration as u32,
        captured_at: row
            .try_get::<_, PgTimestamp>("captured_at")
            .map_err(map_col)?
            .0,
        completed_at: row
            .try_get::<_, Option<PgTimestamp>>("completed_at")
            .map_err(map_col)?
            .map(|value| value.0),
        prompt,
        model_exchange: row
            .try_get::<_, Option<serde_json::Value>>("model_exchange")
            .map_err(map_col)?
            .map(serde_json::from_value)
            .transpose()
            .map_err(map_json)?,
        kohai_response: row.try_get("kohai_response").map_err(map_col)?,
        kohai_usage,
        sempai_review,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ModelExchangeEvidence, TokenAccountingSnapshot};
    use serde_json::json;

    #[tokio::test]
    async fn actual_packet_store_preserves_timestamp_wire_and_refuses_invalid_sql_dates() {
        let pg = crate::native_pg::NativePostgres::start().await;
        let store = PgInterceptorStore::new(pg.pool.clone(), "temporal-test");
        let mut originals = Vec::new();
        for (input, expected) in [
            (
                "1969-12-31T23:59:59.123456789Z",
                "1969-12-31T23:59:59.123457Z",
            ),
            (
                "2000-01-01T05:45:00.654321+05:45",
                "2000-01-01T00:00:00.654321Z",
            ),
            (
                "+12000-01-02T03:04:05.123456789+02:00",
                "+12000-01-02T01:04:05.123456Z",
            ),
        ] {
            let prompt = CapturedPrompt {
                messages: vec![("user".into(), "original request".into())],
                segments: vec![],
                token_accounting: TokenAccountingSnapshot {
                    context_window_limit: 100,
                    max_output_tokens: 10,
                    total_input_estimated: 4,
                    message_count: 1,
                    kv_cache_optimised: false,
                },
                capability_surface_version: "original".into(),
                visible_capability_count: 0,
            };
            let mut packet = ForensicPacket::new("temporal-run", 2, prompt).unwrap();
            packet.captured_at = input.parse().unwrap();
            packet.model_exchange = Some(ModelExchangeEvidence {
                format: "original-model-exchange".into(),
                original_request_bytes: "original request bytes".into(),
                effective_request_bytes: None,
                response_bytes: None,
                failure: None,
            });
            store.save(&packet).await.unwrap();
            let pending = store.get(&packet.id).await.unwrap().unwrap();
            assert_eq!(
                serde_json::to_value(pending.captured_at).unwrap(),
                json!(expected)
            );
            assert!(pending.completed_at.is_none());
            let mut closed = packet.with_kohai_response(
                "received response",
                Some(KohaiUsage {
                    input_tokens: 11,
                    output_tokens: 7,
                    cache_read_input_tokens: 2,
                    cache_creation_input_tokens: 3,
                }),
            );
            closed.completed_at = None;
            store.save(&closed).await.unwrap();
            let without_time = store.get(&closed.id).await.unwrap().unwrap();
            assert_eq!(without_time.status, PacketStatus::Complete);
            assert_eq!(
                without_time.kohai_response.as_deref(),
                Some("received response")
            );
            assert_eq!(without_time.kohai_usage.unwrap().output_tokens, 7);
            assert!(without_time.completed_at.is_none());
            closed.completed_at = Some(input.parse().unwrap());
            store.save(&closed).await.unwrap();
            let loaded = store.get(&closed.id).await.unwrap().unwrap();
            let mut expected_packet = serde_json::to_value(&closed).unwrap();
            expected_packet["captured_at"] = json!(expected);
            expected_packet["completed_at"] = json!(expected);
            assert_eq!(serde_json::to_value(&loaded).unwrap(), expected_packet);
            originals.push(loaded);
        }
        let recent = store.list_recent(2).await.unwrap();
        assert_eq!(recent.len(), 2);
        assert_eq!(recent[0].id, originals[2].id);
        assert_eq!(recent[1].id, originals[1].id);
        assert!(
            PgInterceptorStore::new(pg.pool.clone(), "another-tenant")
                .get(&originals[0].id)
                .await
                .unwrap()
                .is_none()
        );
        let client = pg.pool.get().await.unwrap();
        let id = originals[0].id.as_str();
        let original: serde_json::Value = client
            .query_one(
                "SELECT to_jsonb(t) FROM brassclaw_forensic_packets t WHERE id=$1",
                &[&id],
            )
            .await
            .unwrap()
            .get(0);
        // Decode real typed PostgreSQL rows without changing stored originals
        // or disabling the production table's update trigger.
        let select = "SELECT (jsonb_populate_record(NULL::brassclaw_forensic_packets, to_jsonb(t) || $2::jsonb)).* FROM brassclaw_forensic_packets t WHERE id=$1";
        for field in ["captured_at", "completed_at"] {
            for invalid in ["infinity", "-infinity", "294000-01-01 00:00:00+00"] {
                let mut patch = serde_json::Map::new();
                patch.insert(field.into(), json!(invalid));
                let row = client
                    .query_one(select, &[&id, &serde_json::Value::Object(patch)])
                    .await
                    .unwrap();
                assert!(matches!(
                    row_to_packet(&row),
                    Err(InterceptorError::Internal { .. })
                ));
            }
        }
        let unchanged: serde_json::Value = client
            .query_one(
                "SELECT to_jsonb(t) FROM brassclaw_forensic_packets t WHERE id=$1",
                &[&id],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(unchanged, original);
    }
}
