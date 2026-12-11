//! WebChat v2 HTTP handlers.
//!
//! Every handler:
//!
//! 1. Receives an authenticated caller as an `Extension<WebUiAuthenticatedCaller>`.
//!    Host composition is responsible for running the bearer-token middleware
//!    that builds that extension; the handler never sees a raw bearer token.
//! 2. Dispatches through [`RebornServicesApi`]. No direct access to the
//!    dispatcher, `HostRuntime`, run-state, DB stores, or any runtime lane.
//! 3. Maps every error through [`WebUiV2HttpError`] so the wire shape stays
//!    redacted and stable.
//!
//! [`RebornServicesApi`]: brassclaw_product_workflow::RebornServicesApi

use std::convert::Infallible;
use std::time::Duration;

use crate::prepared_json::PreparedJson;
use axum::Json;
use axum::extract::{Extension, Path, Query, State};
use axum::http::HeaderMap;
use axum::response::sse::{Event, KeepAlive, Sse};
use brassclaw_product_workflow::{
    CodexLoginStart, ComponentAuditStatus, DocusItem, DocusListResponse, InterceptorConfigSnapshot,
    LifecyclePackageKind, LifecyclePackageRef, LlmModelsResult, LlmProbeRequest, LlmProbeResult,
    McpServerActionResponse, McpServerSettingsResponse, McpServerStartRequest,
    McpServerStatusResponse, MontyVmRestartRequest, MontyVmRestartResponse,
    MontyVmSettingsResponse, MontyVmStatusResponse, NearAiLoginRequest, NearAiLoginStart,
    NearAiWalletLoginRequest, NearAiWalletLoginResult, OutcomeKind, PrefixRegenerateResponse,
    ProductWorkflowError, ProjectionCursor, RebornAutomationRunHistoryResponse,
    RebornCancelRunResponse, RebornConnectableChannelListResponse, RebornCreateAutomationResponse,
    RebornCreateThreadResponse, RebornDeleteAutomationResponse, RebornDeleteThreadRequest,
    RebornDeleteThreadResponse, RebornExtensionActionResponse, RebornExtensionListResponse,
    RebornExtensionRegistryResponse, RebornFireAutomationNowResponse, RebornGetAutomationResponse,
    RebornListAutomationsResponse, RebornListCapabilitiesResponse, RebornListThreadsResponse,
    RebornResolveGateResponse, RebornServicesApi, RebornServicesError, RebornServicesErrorCode,
    RebornServicesErrorKind, RebornSetupExtensionResponse, RebornStreamEventsRequest,
    RebornSubmitTurnResponse, RebornTimelineRequest, RebornTimelineResponse,
    RebornUpdateAutomationResponse, RebornUpdateCapabilityPermissionRequest,
    RebornUpdateCapabilityPermissionResponse, RecipeDetail, RecipeListResponse,
    RecordOutcomeRequest, RecordOutcomeResponse, SecurityModeConfig, SetActiveLlmRequest,
    SettingsListResponse, ToolSkillDetail, ToolSkillListResponse, UpdateChatPreferenceRequest,
    UpdateChatPreferenceResponse, UpdateDocusRequest, UpdateInterceptorConfigRequest,
    UpdateMcpServerSettingsRequest, UpdateMontyVmSettingsRequest, UpdateValidationStatusRequest,
    UpdateValidationStatusResponse, UpsertLlmProviderRequest, ValidationQueueCountResponse,
    ValidationQueueFilter, ValidationQueueListResponse, WebUiAuthenticatedCaller,
    WebUiCancelRunRequest, WebUiCreateAutomationRequest, WebUiCreateThreadRequest,
    WebUiInboundValidationCode, WebUiInboundValidationError, WebUiListAutomationsRequest,
    WebUiListThreadsRequest, WebUiResolveGateRequest, WebUiSendMessageRequest,
    WebUiSetAutomationStateRequest, WebUiSetupExtensionRequest, WebUiUpdateAutomationRequest,
};
use brassclaw_product_workflow::{NearAiWalletLoginStart, NearAiWalletLoginStartRequest};
use futures::SinkExt;
use futures::stream::Stream;
use serde::{Deserialize, Serialize};

use crate::error::WebUiV2HttpError;
use crate::router::WebUiV2State;
use crate::schema::WebChatV2EventFrame;
use crate::sse_capacity::{SSE_MAX_LIFETIME, SseSlot};

/// `POST /api/webchat/v2/threads`
///
/// Body shape: [`WebUiCreateThreadRequest`].
pub async fn create_thread(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(body): Json<WebUiCreateThreadRequest>,
) -> Result<Json<RebornCreateThreadResponse>, WebUiV2HttpError> {
    let response = state.services().create_thread(caller, body).await?;
    Ok(Json(response))
}

/// `DELETE /api/webchat/v2/threads/{thread_id}`
pub async fn delete_thread(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(thread_id): Path<String>,
) -> Result<Json<RebornDeleteThreadResponse>, WebUiV2HttpError> {
    let response = state
        .services()
        .delete_thread(caller, RebornDeleteThreadRequest { thread_id })
        .await?;
    Ok(Json(response))
}

/// `POST /api/webchat/v2/threads/{thread_id}/messages`
///
/// Body shape: [`WebUiSendMessageRequest`] (the path `thread_id` overrides
/// any value in the body).
pub async fn send_message(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(thread_id): Path<String>,
    Json(mut body): Json<WebUiSendMessageRequest>,
) -> Result<Json<RebornSubmitTurnResponse>, WebUiV2HttpError> {
    body.thread_id = Some(thread_id);
    let response = state.services().submit_turn(caller, body).await?;
    Ok(Json(response))
}

/// `GET /api/webchat/v2/threads/{thread_id}/timeline`
///
/// Optional query parameters:
/// - `limit`: maximum number of messages per response. The facade
///   clamps to a hard ceiling so an unbounded value cannot widen the
///   response.
/// - `cursor`: opaque cursor echoed from the previous response's
///   `next_cursor` to load the page preceding it.
pub async fn get_timeline(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(thread_id): Path<String>,
    Query(query): Query<TimelineQuery>,
) -> Result<Json<RebornTimelineResponse>, WebUiV2HttpError> {
    let request = RebornTimelineRequest {
        thread_id,
        limit: query.limit,
        cursor: query.cursor,
    };
    let response = state.services().get_timeline(caller, request).await?;
    Ok(Json(response))
}

/// Query parameters for `get_timeline`. Both fields are optional — a
/// caller with neither gets the most recent page (default size).
#[derive(Debug, Default, Deserialize)]
pub struct TimelineQuery {
    #[serde(default)]
    pub limit: Option<u32>,
    #[serde(default)]
    pub cursor: Option<String>,
}

/// SSE polling cadence for `stream_events`. The facade only exposes a
/// drain-style read; once the backlog is flushed the handler waits this
/// long before checking for newly arrived events.
const SSE_POLL_INTERVAL: Duration = Duration::from_secs(1);

/// SSE keep-alive cadence. axum emits an SSE comment line every interval
/// to keep proxies from closing the idle connection.
const SSE_KEEPALIVE_INTERVAL: Duration = Duration::from_secs(15);

/// HTTP header the browser's `EventSource` sends on auto-reconnect to
/// resume an SSE stream. The value is the `id:` of the last successfully
/// delivered event; for this surface the handler sets that to the JSON-
/// serialized projection cursor.
const LAST_EVENT_ID_HEADER: &str = "last-event-id";

/// `GET /api/webchat/v2/threads/{thread_id}/events`
///
/// Server-Sent Events stream. Each event carries one
/// [`WebChatV2EventFrame`] as JSON with the projection cursor as the
/// SSE `id` so the browser can resume from the last delivered event.
///
/// Resume cursor precedence: `Last-Event-ID` header (sent automatically
/// by the browser's `EventSource` on reconnect) wins over the
/// `?after_cursor=...` query parameter. Both are optional — first
/// connects pass neither and start from the projection origin.
///
/// The handler acquires a per-`(tenant, user)` concurrency slot before
/// returning the stream; callers at or above the configured cap receive
/// `429 Too Many Requests` with `retryable: true`. Each stream is also
/// closed after [`SSE_MAX_LIFETIME`] so the browser must reconnect with
/// `Last-Event-ID`, which bounds drift and recycles slots even under
/// long-running tab leaks.
///
/// Until the facade gains a true subscription API, the handler drains and
/// polls in a loop. Drain-only semantics are documented on
/// [`RebornServicesApi::stream_events`].
///
/// [`WebChatV2EventFrame`]: crate::schema::WebChatV2EventFrame
/// [`RebornServicesApi::stream_events`]: brassclaw_product_workflow::RebornServicesApi::stream_events
/// [`SSE_MAX_LIFETIME`]: crate::sse_capacity::SSE_MAX_LIFETIME
pub async fn stream_events(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(thread_id): Path<String>,
    headers: HeaderMap,
    Query(query): Query<StreamEventsQuery>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, WebUiV2HttpError> {
    let slot = state
        .sse_capacity()
        .try_acquire(&caller.tenant_id, &caller.user_id)
        .ok_or_else(sse_concurrency_exhausted)?;
    let services = state.services().clone();
    let initial_cursor = headers
        .get(LAST_EVENT_ID_HEADER)
        // silent-ok: non-visible-ASCII Last-Event-ID is treated as absent so the
        // handler falls back to the query param / origin, matching the standard
        // EventSource contract (server SHOULD ignore a malformed Last-Event-ID).
        .and_then(|value| value.to_str().ok())
        .map(str::to_string)
        .or(query.after_cursor);
    let stream = build_sse_stream(services, caller, thread_id, initial_cursor, slot);
    Ok(Sse::new(stream).keep_alive(KeepAlive::new().interval(SSE_KEEPALIVE_INTERVAL)))
}

/// Build the 429 response for SSE openings that exceed the per-caller
/// concurrency cap. `retryable: true` because the slot will free as soon
/// as one of the caller's existing streams closes.
fn sse_concurrency_exhausted() -> WebUiV2HttpError {
    WebUiV2HttpError::from(RebornServicesError {
        code: RebornServicesErrorCode::RateLimited,
        kind: RebornServicesErrorKind::Busy,
        status_code: 429,
        retryable: true,
        field: None,
        validation_code: None,
    })
}

/// Query parameters for `stream_events`. `after_cursor` is the opaque
/// projection cursor the browser saw last; on first connect it is omitted
/// so the handler drains from the origin.
#[derive(Debug, Default, Deserialize)]
pub struct StreamEventsQuery {
    #[serde(default)]
    pub after_cursor: Option<String>,
}

/// Redacted SSE error payload. Defined as a typed struct (not built with
/// `serde_json::json!`) so the `Serialize` derive is total — serialization
/// cannot fail on a tagged enum + bool, so there is no fallback branch.
#[derive(Debug, Clone, Serialize)]
struct SseErrorPayload {
    error: RebornServicesErrorCode,
    kind: RebornServicesErrorKind,
    retryable: bool,
}

fn build_sse_stream(
    services: std::sync::Arc<dyn RebornServicesApi>,
    caller: WebUiAuthenticatedCaller,
    thread_id: String,
    initial_cursor: Option<String>,
    slot: SseSlot,
) -> impl Stream<Item = Result<Event, Infallible>> {
    async_stream::stream! {
        // The slot guard moves into the generator and stays alive for
        // the lifetime of this stream. It drops automatically when the
        // generator is dropped (client disconnect, max-lifetime expiry,
        // or facade error), releasing the per-caller concurrency slot.
        let _slot_guard = slot;
        let started_at = tokio::time::Instant::now();
        let mut after_cursor = initial_cursor.and_then(parse_cursor_token);
        loop {
            // Force a clean close once the budget is exhausted so the
            // browser can reconnect with Last-Event-ID; this caps single-
            // stream lifetime regardless of client behavior and recycles
            // the slot. `remaining` also bounds the await below so a
            // stuck projection drain cannot pin the slot past the budget.
            let remaining = SSE_MAX_LIFETIME.saturating_sub(started_at.elapsed());
            if remaining.is_zero() {
                return;
            }
            let request = RebornStreamEventsRequest {
                thread_id: thread_id.clone(),
                after_cursor: after_cursor.clone(),
            };
            match tokio::time::timeout(
                remaining,
                services.stream_events(caller.clone(), request),
            )
            .await
            {
                Err(_elapsed) => {
                    // The facade drain was still pending when SSE_MAX_LIFETIME
                    // ran out. Returning here drops the generator (and the
                    // SseSlot it owns), so the per-caller concurrency budget
                    // recovers even under a stuck projection stream — without
                    // this bound, an unbounded `.await` on a non-resolving
                    // facade would pin the slot indefinitely.
                    tracing::debug!(
                        target = "brassclaw_webui_v2::sse",
                        "stream_events drain pending past SSE_MAX_LIFETIME; closing stream"
                    );
                    return;
                }
                Ok(Ok(response)) => {
                    if let Some(latest) = response.events.last() {
                        after_cursor = Some(latest.projection_cursor.clone());
                    }
                    for envelope in response.events {
                        let frame = WebChatV2EventFrame::from_outbound(envelope);
                        let id = cursor_token(frame.cursor());
                        match serde_json::to_string(&frame) {
                            Ok(payload) => {
                                let mut event = Event::default().event(frame.event_name()).data(payload);
                                if let Some(id) = id {
                                    event = event.id(id);
                                }
                                yield Ok(event);
                            }
                            Err(error) => {
                                // debug, not warn: this is an internal
                                // diagnostic, not user-facing status, and
                                // info!/warn! corrupts the REPL/TUI per
                                // CLAUDE.md.
                                tracing::debug!(
                                    target = "brassclaw_webui_v2::sse",
                                    error = %error,
                                    "failed to serialize WebChatV2EventFrame for SSE",
                                );
                            }
                        }
                    }
                    // Bound the poll sleep too so we never oversleep past the
                    // lifetime budget; the top-of-loop check then fires.
                    let sleep_for = SSE_POLL_INTERVAL
                        .min(SSE_MAX_LIFETIME.saturating_sub(started_at.elapsed()));
                    if sleep_for.is_zero() {
                        return;
                    }
                    tokio::time::sleep(sleep_for).await;
                }
                Ok(Err(error)) => {
                    // Surface a redacted error event and close the stream.
                    // Reconnect logic is the browser's responsibility.
                    tracing::debug!(
                        target = "brassclaw_webui_v2::sse",
                        error = ?error,
                        "facade rejected SSE drain; closing stream",
                    );
                    let payload = SseErrorPayload {
                        error: error.code,
                        kind: error.kind,
                        retryable: error.retryable,
                    };
                    yield Ok(Event::default()
                        .event("error")
                        .json_data(payload)
                        .expect("SseErrorPayload is a tagged enum + bool with derived Serialize; cannot fail")); // safety: typed struct with derived Serialize on serde-compatible fields only
                    return;
                }
            }
        }
    }
}

fn parse_cursor_token(token: String) -> Option<ProjectionCursor> {
    // The wire form is the JSON-serialized cursor; we accept it verbatim
    // so the browser can echo back the `id` of the last SSE event it saw
    // (which is exactly that JSON).
    serde_json::from_str(&token).ok()
}

fn cursor_token(cursor: &ProjectionCursor) -> Option<String> {
    serde_json::to_string(cursor).ok()
}

/// `POST /api/webchat/v2/threads/{thread_id}/runs/{run_id}/cancel`
///
/// Body shape: [`WebUiCancelRunRequest`] (path `thread_id` and `run_id`
/// override body values).
pub async fn cancel_run(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(CancelRunPath { thread_id, run_id }): Path<CancelRunPath>,
    Json(mut body): Json<WebUiCancelRunRequest>,
) -> Result<Json<RebornCancelRunResponse>, WebUiV2HttpError> {
    body.thread_id = Some(thread_id);
    body.run_id = Some(run_id);
    let response = state.services().cancel_run(caller, body).await?;
    Ok(Json(response))
}

#[derive(Debug, Deserialize)]
pub struct CancelRunPath {
    pub thread_id: String,
    pub run_id: String,
}

/// `POST /api/webchat/v2/threads/{thread_id}/runs/{run_id}/gates/{gate_ref}/resolve`
///
/// Body shape: [`WebUiResolveGateRequest`] (path overrides body for
/// `thread_id`, `run_id`, `gate_ref`).
pub async fn resolve_gate(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(ResolveGatePath {
        thread_id,
        run_id,
        gate_ref,
    }): Path<ResolveGatePath>,
    Json(mut body): Json<WebUiResolveGateRequest>,
) -> Result<Json<RebornResolveGateResponse>, WebUiV2HttpError> {
    body.thread_id = Some(thread_id);
    body.run_id = Some(run_id);
    body.gate_ref = Some(gate_ref);
    let response = state.services().resolve_gate(caller, body).await?;
    Ok(Json(response))
}

#[derive(Debug, Deserialize)]
pub struct ResolveGatePath {
    pub thread_id: String,
    pub run_id: String,
    pub gate_ref: String,
}

/// `GET /api/webchat/v2/threads`
///
/// Lists threads scoped to the authenticated caller. Pagination is
/// opaque: the response carries an optional `next_cursor` the browser
/// echoes back as `?cursor=...` on the next page request.
pub async fn list_threads(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Query(query): Query<ListThreadsQuery>,
) -> Result<Json<RebornListThreadsResponse>, WebUiV2HttpError> {
    let request = WebUiListThreadsRequest {
        limit: query.limit,
        cursor: query.cursor,
    };
    let response = state.services().list_threads(caller, request).await?;
    Ok(Json(response))
}

#[derive(Debug, Default, Deserialize)]
pub struct ListThreadsQuery {
    #[serde(default)]
    pub limit: Option<u32>,
    #[serde(default)]
    pub cursor: Option<String>,
}

/// `GET /api/webchat/v2/automations`
///
/// Lists the caller-scoped schedule automations visible to the browser. The
/// optional `?limit=N` query is capped by the product workflow facade; the
/// response is a single bounded page and does not include a cursor.
pub async fn list_automations(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Query(query): Query<ListAutomationsQuery>,
) -> Result<Json<RebornListAutomationsResponse>, WebUiV2HttpError> {
    let request = WebUiListAutomationsRequest { limit: query.limit };
    let response = state.services().list_automations(caller, request).await?;
    Ok(Json(response))
}

#[derive(Debug, Default, Deserialize)]
pub struct ListAutomationsQuery {
    /// Optional maximum number of schedule automations to return.
    #[serde(default)]
    pub limit: Option<u32>,
}

/// `POST /api/webchat/v2/automations`
pub async fn create_automation(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(body): Json<WebUiCreateAutomationRequest>,
) -> Result<(axum::http::StatusCode, Json<RebornCreateAutomationResponse>), WebUiV2HttpError> {
    let response = state.services().create_automation(caller, body).await?;
    Ok((axum::http::StatusCode::CREATED, Json(response)))
}

/// `GET /api/webchat/v2/automations/{automation_id}`
pub async fn get_automation(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(automation_id): Path<String>,
) -> Result<Json<RebornGetAutomationResponse>, WebUiV2HttpError> {
    let response = state
        .services()
        .get_automation(caller, automation_id)
        .await?;
    Ok(Json(response))
}

/// `PATCH /api/webchat/v2/automations/{automation_id}`
pub async fn update_automation(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(automation_id): Path<String>,
    Json(body): Json<WebUiUpdateAutomationRequest>,
) -> Result<Json<RebornUpdateAutomationResponse>, WebUiV2HttpError> {
    let response = state
        .services()
        .update_automation(caller, automation_id, body)
        .await?;
    Ok(Json(response))
}

/// `POST /api/webchat/v2/automations/{automation_id}/state`
pub async fn set_automation_state(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(automation_id): Path<String>,
    Json(body): Json<WebUiSetAutomationStateRequest>,
) -> Result<Json<RebornUpdateAutomationResponse>, WebUiV2HttpError> {
    let response = state
        .services()
        .set_automation_state(caller, automation_id, body)
        .await?;
    Ok(Json(response))
}

/// `DELETE /api/webchat/v2/automations/{automation_id}`
pub async fn delete_automation(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(automation_id): Path<String>,
) -> Result<Json<RebornDeleteAutomationResponse>, WebUiV2HttpError> {
    let response = state
        .services()
        .delete_automation(caller, automation_id)
        .await?;
    Ok(Json(response))
}

/// `POST /api/webchat/v2/automations/{automation_id}/fire`
pub async fn fire_automation_now(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(automation_id): Path<String>,
) -> Result<Json<RebornFireAutomationNowResponse>, WebUiV2HttpError> {
    let response = state
        .services()
        .fire_automation_now(caller, automation_id)
        .await?;
    Ok(Json(response))
}

/// `GET /api/webchat/v2/automations/{automation_id}/runs`
pub async fn get_automation_run_history(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(automation_id): Path<String>,
    Query(query): Query<AutomationRunsQuery>,
) -> Result<Json<RebornAutomationRunHistoryResponse>, WebUiV2HttpError> {
    let response = state
        .services()
        .get_automation_run_history(caller, automation_id, query.limit)
        .await?;
    Ok(Json(response))
}

#[derive(Debug, Default, Deserialize)]
pub struct AutomationRunsQuery {
    #[serde(default)]
    pub limit: Option<u32>,
}

/// `GET /api/webchat/v2/channels/connectable`
pub async fn list_connectable_channels(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<RebornConnectableChannelListResponse>, WebUiV2HttpError> {
    let response = state.services().list_connectable_channels(caller).await?;
    Ok(Json(response))
}

/// `GET /api/webchat/v2/extensions`
pub async fn list_extensions(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<RebornExtensionListResponse>, WebUiV2HttpError> {
    let response = state.services().list_extensions(caller).await?;
    Ok(Json(response))
}

/// `GET /api/webchat/v2/extensions/registry`
pub async fn list_extension_registry(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<RebornExtensionRegistryResponse>, WebUiV2HttpError> {
    let response = state.services().list_extension_registry(caller).await?;
    Ok(Json(response))
}

/// `POST /api/webchat/v2/extensions/install`
pub async fn install_extension(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(body): Json<InstallExtensionBody>,
) -> Result<Json<RebornExtensionActionResponse>, WebUiV2HttpError> {
    let package_ref = extension_package_ref_for_request(Ok(body.package_ref), "package_ref")?;
    let response = state
        .services()
        .install_extension(caller, package_ref)
        .await?;
    Ok(Json(response))
}

/// `POST /api/webchat/v2/extensions/{package_id}/activate`
pub async fn activate_extension(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(ExtensionPackagePath { package_id }): Path<ExtensionPackagePath>,
) -> Result<Json<RebornExtensionActionResponse>, WebUiV2HttpError> {
    let package_ref = extension_package_ref_for_request(
        LifecyclePackageRef::new(LifecyclePackageKind::Extension, package_id),
        "package_id",
    )?;
    let response = state
        .services()
        .activate_extension(caller, package_ref)
        .await?;
    Ok(Json(response))
}

/// `POST /api/webchat/v2/extensions/{package_id}/remove`
pub async fn remove_extension(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(ExtensionPackagePath { package_id }): Path<ExtensionPackagePath>,
) -> Result<Json<RebornExtensionActionResponse>, WebUiV2HttpError> {
    let package_ref = extension_package_ref_for_request(
        LifecyclePackageRef::new(LifecyclePackageKind::Extension, package_id),
        "package_id",
    )?;
    let response = state
        .services()
        .remove_extension(caller, package_ref)
        .await?;
    Ok(Json(response))
}

/// `GET /api/webchat/v2/extensions/{package_id}/setup`
pub async fn get_extension_setup(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(ExtensionPackagePath { package_id }): Path<ExtensionPackagePath>,
) -> Result<Json<RebornSetupExtensionResponse>, WebUiV2HttpError> {
    let package_ref = extension_package_ref_for_request(
        LifecyclePackageRef::new(LifecyclePackageKind::Extension, package_id),
        "package_id",
    )?;
    let response = state
        .services()
        .setup_extension(caller, package_ref, WebUiSetupExtensionRequest::default())
        .await?;
    Ok(Json(response))
}

/// `POST /api/webchat/v2/extensions/{package_id}/setup`
///
/// V2-native route that returns a product-safe lifecycle projection. The route
/// exists so the v2 entrypoint inventory is complete and so future onboarding
/// port work has a stable surface to fill in without coupling this crate to v1
/// onboarding controllers.
///
/// The path segment is lifted into a lifecycle package ref at the
/// handler/facade boundary; a malformed identifier returns `400
/// invalid_argument` before the facade is called.
pub async fn setup_extension(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(ExtensionPackagePath { package_id }): Path<ExtensionPackagePath>,
    payload: Result<Json<WebUiSetupExtensionRequest>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<RebornSetupExtensionResponse>, WebUiV2HttpError> {
    let Json(body) = payload?;
    let package_ref = extension_package_ref_for_request(
        LifecyclePackageRef::new(LifecyclePackageKind::Extension, package_id),
        "package_id",
    )?;
    let response = state
        .services()
        .setup_extension(caller, package_ref, body)
        .await?;
    Ok(Json(response))
}

/// Path param carrying the LLM provider id.
#[derive(Debug, Deserialize)]
pub struct LlmProviderPath {
    pub provider_id: String,
}

/// `GET /api/webchat/v2/llm/providers`
pub async fn get_llm_config(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<serde_json::Value>, WebUiV2HttpError> {
    let response = state.services().get_llm_config(caller).await?;
    Ok(Json(prefix_revision_wire::llm_snapshot(&response)?))
}

/// `POST /api/webchat/v2/llm/providers`
pub async fn upsert_llm_provider(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(body): Json<UpsertLlmProviderRequest>,
) -> Result<Json<serde_json::Value>, WebUiV2HttpError> {
    let response = state.services().upsert_llm_provider(caller, body).await?;
    Ok(Json(prefix_revision_wire::llm_snapshot(&response)?))
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LlmProviderRevisionRequest {
    pub expected_revision: u64,
    pub mutation_id: uuid::Uuid,
}

/// `POST /api/webchat/v2/llm/providers/{provider_id}/delete`
pub async fn delete_llm_provider(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(LlmProviderPath { provider_id }): Path<LlmProviderPath>,
    Json(body): Json<LlmProviderRevisionRequest>,
) -> Result<Json<serde_json::Value>, WebUiV2HttpError> {
    let response = state
        .services()
        .delete_llm_provider(
            caller,
            provider_id,
            body.expected_revision,
            body.mutation_id,
        )
        .await?;
    Ok(Json(prefix_revision_wire::llm_snapshot(&response)?))
}

pub async fn get_llm_provider_mutation(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(mutation_id): Path<uuid::Uuid>,
) -> Result<Json<serde_json::Value>, WebUiV2HttpError> {
    Ok(Json(prefix_revision_wire::provider_receipt(
        &state
            .services()
            .provider_mutation(caller, mutation_id)
            .await?,
    )?))
}

pub async fn reconcile_llm_provider_mutation(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(mutation_id): Path<uuid::Uuid>,
) -> Result<Json<serde_json::Value>, WebUiV2HttpError> {
    Ok(Json(prefix_revision_wire::llm_snapshot(
        &state
            .services()
            .reconcile_provider_mutation(caller, mutation_id)
            .await?,
    )?))
}

/// `POST /api/webchat/v2/llm/active`
pub async fn set_active_llm(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(body): Json<SetActiveLlmRequest>,
) -> Result<Json<serde_json::Value>, WebUiV2HttpError> {
    let response = state.services().set_active_llm(caller, body).await?;
    Ok(Json(prefix_revision_wire::llm_snapshot(&response)?))
}

/// `POST /api/webchat/v2/llm/test-connection`
pub async fn test_llm_connection(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(body): Json<LlmProbeRequest>,
) -> Result<Json<LlmProbeResult>, WebUiV2HttpError> {
    let response = state.services().test_llm_connection(caller, body).await?;
    Ok(Json(response))
}

/// `POST /api/webchat/v2/llm/list-models`
pub async fn list_llm_models(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(body): Json<LlmProbeRequest>,
) -> Result<Json<LlmModelsResult>, WebUiV2HttpError> {
    let response = state.services().list_llm_models(caller, body).await?;
    Ok(Json(response))
}

/// `POST /api/webchat/v2/llm/nearai/login`
pub async fn start_nearai_login(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(body): Json<NearAiLoginRequest>,
) -> Result<Json<NearAiLoginStart>, WebUiV2HttpError> {
    let response = state.services().start_nearai_login(caller, body).await?;
    Ok(Json(response))
}

/// Capture the original settings context and one-use signed wallet challenge.
pub async fn start_nearai_wallet_login(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(body): Json<NearAiWalletLoginStartRequest>,
) -> Result<Json<NearAiWalletLoginStart>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .start_nearai_wallet_login(caller, body)
            .await?,
    ))
}

/// `POST /api/webchat/v2/llm/nearai/wallet`
///
/// Completes a NEAR AI wallet (NEP-413) login from a browser-signed message:
/// consumes the original challenge before one exchange, then atomically publishes
/// the encrypted credential, primary selection and original receipt.
pub async fn complete_nearai_wallet_login(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(body): Json<NearAiWalletLoginRequest>,
) -> Result<Json<NearAiWalletLoginResult>, WebUiV2HttpError> {
    let response = state
        .services()
        .complete_nearai_wallet_login(caller, body)
        .await?;
    Ok(Json(response))
}

/// `POST /api/webchat/v2/llm/codex/login`
///
/// Starts or recovers the exact original SetActive intent. The native service
/// owns protocol validation, issuer work and atomic publication.
pub async fn start_codex_login(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(request): Json<SetActiveLlmRequest>,
) -> Result<Json<CodexLoginStart>, WebUiV2HttpError> {
    let response = state.services().start_codex_login(caller, request).await?;
    Ok(Json(response))
}

/// Pure original lookup; no start, refresh or publication is performed here.
pub async fn codex_login_status(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(id): Path<uuid::Uuid>,
) -> Result<Json<serde_json::Value>, WebUiV2HttpError> {
    let response = state.services().codex_login_status(caller, id).await?;
    Ok(Json(prefix_revision_wire::codex_login_status(&response)?))
}

#[derive(Debug, Deserialize)]
pub struct ExtensionPackagePath {
    pub package_id: String,
}

#[derive(Debug, Deserialize)]
pub struct InstallExtensionBody {
    pub package_ref: LifecyclePackageRef,
}

fn extension_package_ref_for_request(
    package_ref: Result<LifecyclePackageRef, ProductWorkflowError>,
    field: &'static str,
) -> Result<LifecyclePackageRef, RebornServicesError> {
    package_ref
        .and_then(LifecyclePackageRef::require_extension)
        .map_err(|_| {
            RebornServicesError::from(WebUiInboundValidationError::new(
                field,
                WebUiInboundValidationCode::InvalidId,
            ))
        })
}

/// `GET /api/webchat/v2/threads/{thread_id}/ws`
///
/// WebSocket transport variant of [`stream_events`]. The handler
/// accepts the WS upgrade, drains the same `RebornServicesApi::
/// stream_events` facade as the SSE handler, and writes each event as
/// a JSON text frame. Same lifetime + per-caller concurrency caps as
/// SSE.
///
/// Same-origin enforcement is the responsibility of host composition's
/// origin-check middleware — the descriptor declares
/// `WebSocketOriginPolicy::SameOriginRequired` so a future override
/// to a host-allowlist is one descriptor change away. This handler
/// trusts the composition layer to have already rejected
/// disallowed-origin upgrades.
pub async fn stream_events_ws(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(thread_id): Path<String>,
    headers: HeaderMap,
    Query(query): Query<StreamEventsQuery>,
    upgrade: axum::extract::ws::WebSocketUpgrade,
) -> Result<axum::response::Response, WebUiV2HttpError> {
    let slot = state
        .sse_capacity()
        .try_acquire(&caller.tenant_id, &caller.user_id)
        .ok_or_else(sse_concurrency_exhausted)?;
    let services = state.services().clone();
    let initial_cursor = headers
        .get(LAST_EVENT_ID_HEADER)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string)
        .or(query.after_cursor);
    Ok(upgrade.on_upgrade(move |socket| {
        ws_drain_loop(services, caller, thread_id, initial_cursor, slot, socket)
    }))
}

async fn ws_drain_loop(
    services: std::sync::Arc<dyn RebornServicesApi>,
    caller: WebUiAuthenticatedCaller,
    thread_id: String,
    initial_cursor: Option<String>,
    slot: SseSlot,
    mut socket: axum::extract::ws::WebSocket,
) {
    // Mirror the SSE generator: own the slot guard, bound stream
    // lifetime, drain stream_events on the same poll cadence, emit
    // each envelope as a JSON text frame.
    //
    // Two failure modes the loop must observe:
    //
    // 1. **Peer close / socket error.** The browser may close an
    //    idle tab without trading a close frame; the OS surfaces
    //    that as either a `Close` message or a socket-error on the
    //    next read. The loop watches `socket.recv()` on every
    //    `.await` so a dropped tab exits immediately instead of
    //    pinning the per-caller `SseSlot` for up to `SSE_MAX_LIFETIME`.
    // 2. **TCP backpressure on send.** A slow / hostile reader can
    //    leave bytes queued indefinitely. Each `socket.send().await`
    //    runs under `ws_send_with_timeout` so the per-caller slot
    //    is released within the lifetime budget regardless.
    let _slot_guard = slot;
    let started_at = tokio::time::Instant::now();
    let mut after_cursor = initial_cursor.and_then(parse_cursor_token);
    loop {
        let remaining = SSE_MAX_LIFETIME.saturating_sub(started_at.elapsed());
        if remaining.is_zero() {
            let _ =
                ws_send_with_timeout(&mut socket, None, std::time::Duration::from_millis(0)).await;
            return;
        }
        let request = RebornStreamEventsRequest {
            thread_id: thread_id.clone(),
            after_cursor: after_cursor.clone(),
        };
        let facade_call = services.stream_events(caller.clone(), request);
        let outcome = tokio::select! {
            biased;
            // Peer close / socket error wins over the facade poll —
            // if the browser already dropped the connection we want
            // to free the slot immediately, not wait for stream_events
            // to return.
            incoming = socket.recv() => {
                match incoming {
                    None | Some(Err(_)) => return,
                    Some(Ok(axum::extract::ws::Message::Close(_))) => return,
                    // Ignore other inbound frames (Ping/Pong are
                    // handled internally by axum; Text/Binary from
                    // the browser are not part of this contract).
                    Some(Ok(_)) => continue,
                }
            }
            facade = tokio::time::timeout(remaining, facade_call) => facade,
        };
        match outcome {
            Err(_elapsed) => {
                let _ = socket.close().await;
                return;
            }
            Ok(Ok(response)) => {
                if let Some(latest) = response.events.last() {
                    after_cursor = Some(latest.projection_cursor.clone());
                }
                for envelope in response.events {
                    match serde_json::to_string(&envelope) {
                        Ok(text) => {
                            let send_budget = SSE_MAX_LIFETIME.saturating_sub(started_at.elapsed());
                            if send_budget.is_zero() {
                                let _ = socket.close().await;
                                return;
                            }
                            if ws_send_with_timeout(
                                &mut socket,
                                Some(axum::extract::ws::Message::Text(text.into())),
                                send_budget,
                            )
                            .await
                            .is_err()
                            {
                                // Peer hung up, TCP backpressure
                                // exceeded budget, or socket otherwise
                                // unwritable. Drop the task and
                                // release the slot.
                                return;
                            }
                        }
                        Err(error) => {
                            tracing::debug!(
                                target = "brassclaw_webui_v2::ws",
                                error = %error,
                                "failed to serialize ProductOutboundEnvelope for WS",
                            );
                        }
                    }
                }
                let sleep_for =
                    SSE_POLL_INTERVAL.min(SSE_MAX_LIFETIME.saturating_sub(started_at.elapsed()));
                if sleep_for.is_zero() {
                    let _ = socket.close().await;
                    return;
                }
                // Race the poll-interval sleep against socket close
                // for the same reason as the facade call above: if
                // the peer drops during the idle window, free the
                // slot immediately.
                tokio::select! {
                    biased;
                    incoming = socket.recv() => match incoming {
                        None | Some(Err(_)) => return,
                        Some(Ok(axum::extract::ws::Message::Close(_))) => return,
                        Some(Ok(_)) => {}
                    },
                    _ = tokio::time::sleep(sleep_for) => {}
                }
            }
            Ok(Err(error)) => {
                tracing::debug!(
                    target = "brassclaw_webui_v2::ws",
                    error = ?error,
                    "facade rejected WS drain; closing stream",
                );
                let payload = SseErrorPayload {
                    error: error.code,
                    kind: error.kind,
                    retryable: error.retryable,
                };
                if let Ok(text) = serde_json::to_string(&payload) {
                    let send_budget = SSE_MAX_LIFETIME.saturating_sub(started_at.elapsed());
                    let _ = ws_send_with_timeout(
                        &mut socket,
                        Some(axum::extract::ws::Message::Text(text.into())),
                        send_budget,
                    )
                    .await;
                }
                let _ = socket.close().await;
                return;
            }
        }
    }
}

/// Send a WS frame (or close, when `frame` is `None`) bounded by
/// `budget`. Returns `Err(())` on timeout, peer hangup, or close
/// error so callers can release the per-caller `SseSlot` instead of
/// hanging indefinitely on a stalled socket.
async fn ws_send_with_timeout(
    socket: &mut axum::extract::ws::WebSocket,
    frame: Option<axum::extract::ws::Message>,
    budget: std::time::Duration,
) -> Result<(), ()> {
    if budget.is_zero() {
        let _ = socket.close().await;
        return Err(());
    }
    let send_future = async {
        match frame {
            Some(message) => socket.send(message).await.map_err(|_| ()),
            None => socket.close().await.map_err(|_| ()),
        }
    };
    match tokio::time::timeout(budget, send_future).await {
        Ok(result) => result,
        Err(_elapsed) => {
            tracing::debug!(
                target = "brassclaw_webui_v2::ws",
                budget_ms = budget.as_millis() as u64,
                "WS send exceeded lifetime budget; releasing slot",
            );
            Err(())
        }
    }
}
/// `GET /api/webchat/v2/tools`
///
/// List all registered capabilities with their current permission modes.
/// Returns capability metadata including ID, description, provider, effects,
/// and permission settings.
/// UUID-keyed global policy settings. Authentication stays at the existing
/// product boundary; no tenant/user/project role selects a permission record.
pub(crate) async fn list_instance_tool_settings(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<
    Json<Vec<brassclaw_product_workflow::instance_tools::InstanceToolSetting>>,
    WebUiV2HttpError,
> {
    Ok(Json(
        state.services().list_instance_tool_settings(caller).await?,
    ))
}
pub(crate) async fn update_instance_tool_setting(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(tool_id): Path<uuid::Uuid>,
    Json(request): Json<brassclaw_product_workflow::instance_tools::UpdateInstanceToolSetting>,
) -> Result<Json<brassclaw_product_workflow::instance_tools::InstanceToolSetting>, WebUiV2HttpError>
{
    Ok(Json(
        state
            .services()
            .update_instance_tool_setting(caller, tool_id, request)
            .await?,
    ))
}

pub(crate) async fn list_tools(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<RebornListCapabilitiesResponse>, WebUiV2HttpError> {
    let response = state.services().list_capabilities(caller).await?;
    Ok(Json(response))
}

/// `PUT /api/webchat/v2/tools/{capability_id}/permission`
///
/// Update the permission mode for a specific capability. The permission
/// override is scoped to the caller's tenant and persisted in the database.
///
/// Body shape: [`RebornUpdateCapabilityPermissionRequest`] (path `capability_id`
/// overrides body value).
pub(crate) async fn update_tool_permission(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(capability_id): Path<String>,
    Json(mut body): Json<RebornUpdateCapabilityPermissionRequest>,
) -> Result<Json<RebornUpdateCapabilityPermissionResponse>, WebUiV2HttpError> {
    body.capability_id = capability_id;
    let response = state
        .services()
        .update_capability_permission(caller, body)
        .await?;
    Ok(Json(response))
}

/// `GET /api/webchat/v2/recipes`
///
/// List the caller's Recipe library. The query parameter `project_id`
/// is required — Recipes are scoped per `(user_id, project_id)` in the
/// engine `Store`. Without a wired `RecipeStore` (e.g. the libsql
/// feature off), this handler returns 501.
pub(crate) async fn list_recipes(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Query(query): Query<RecipeListQuery>,
) -> Result<Json<RecipeListResponse>, WebUiV2HttpError> {
    let response = state
        .services()
        .list_recipes(caller, &query.project_id)
        .await?;
    Ok(Json(response))
}

/// `GET /api/webchat/v2/tool-skills`
///
/// List the caller's ToolSkill library.
pub(crate) async fn list_tool_skills(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Query(query): Query<RecipeListQuery>,
) -> Result<Json<ToolSkillListResponse>, WebUiV2HttpError> {
    let response = state
        .services()
        .list_tool_skills(caller, &query.project_id)
        .await?;
    Ok(Json(response))
}

/// `GET /api/webchat/v2/recipes/{recipe_id}`
///
/// Fetch one Recipe by id. Returns 404 when the id is unknown so the
/// WebUI's detail pane can show a friendly "no longer exists" banner.
pub(crate) async fn get_recipe(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path((project_id, recipe_id)): Path<(String, String)>,
) -> Result<Json<RecipeDetail>, WebUiV2HttpError> {
    let response = state
        .services()
        .get_recipe(caller, &project_id, &recipe_id)
        .await?;
    Ok(Json(response))
}

/// `GET /api/webchat/v2/tool-skills/{skill_id}`
///
/// Fetch one ToolSkill by id.
pub(crate) async fn get_tool_skill(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path((project_id, skill_id)): Path<(String, String)>,
) -> Result<Json<ToolSkillDetail>, WebUiV2HttpError> {
    let response = state
        .services()
        .get_tool_skill(caller, &project_id, &skill_id)
        .await?;
    Ok(Json(response))
}

/// `GET /api/webchat/v2/validation-queue?project_id=…&q=auto|manual|revision|rejection`
///
/// List validation-queue rows for the requested queue bucket.
/// Defaults to `manual` (Q2) when `?q=` is absent so existing callers
/// continue seeing the Q2 review tab items.
pub(crate) async fn list_validation_queue(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Query(query): Query<ValidationQueueQuery>,
) -> Result<Json<ValidationQueueListResponse>, WebUiV2HttpError> {
    let filter = query.q.unwrap_or_default();
    let response = state
        .services()
        .list_validation_queue(caller, &query.project_id, filter, query.after.as_deref())
        .await?;
    Ok(Json(response))
}

/// `GET /api/webchat/v2/validation-queue/count?status=...`
///
/// Count rows by validation status. Used for tab badges ("N items
/// pending review", "M rejected").
pub(crate) async fn count_validation_queue(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Query(query): Query<ValidationCountQuery>,
) -> Result<Json<ValidationQueueCountResponse>, WebUiV2HttpError> {
    let response = state
        .services()
        .count_validation_queue(caller, &query.project_id, &query.status)
        .await?;
    Ok(Json(response))
}

/// `POST /api/webchat/v2/recipes/{recipe_id}/outcomes`
///
/// Record a Recipe execution outcome (success/failure) — drives the
/// Wilson lower-bound + tier counters via the engine `MetricRecorder`.
pub(crate) async fn record_recipe_outcome(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path((project_id, recipe_id)): Path<(String, String)>,
    Json(body): Json<RecordOutcomeRequestBody>,
) -> Result<Json<RecordOutcomeResponse>, WebUiV2HttpError> {
    let request = RecordOutcomeRequest {
        id: recipe_id,
        kind: OutcomeKind::Recipe,
        success: body.success,
    };
    let response = state
        .services()
        .record_recipe_outcome(caller, &project_id, request)
        .await?;
    Ok(Json(response))
}

/// Query parameters for the list endpoints. `project_id` defaults to
/// `"default"` when omitted so settings-tab callers that operate in the
/// default scope don't have to pass it explicitly.
#[derive(Debug, Deserialize)]
pub(crate) struct RecipeListQuery {
    #[serde(default = "default_project_id")]
    pub project_id: String,
}

/// Query parameters for `GET /api/webchat/v2/validation-queue`.
/// `q` selects the queue bucket; omitting it defaults to `manual` (Q2).
#[derive(Debug, Deserialize)]
pub(crate) struct ValidationQueueQuery {
    #[serde(default = "default_project_id")]
    pub project_id: String,
    pub q: Option<ValidationQueueFilter>,
    pub after: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ValidationCountQuery {
    #[serde(default = "default_project_id")]
    pub project_id: String,
    pub status: String,
}

fn default_project_id() -> String {
    "default".to_string()
}

#[derive(Debug, Deserialize)]
pub(crate) struct RecordOutcomeRequestBody {
    pub success: bool,
}

/// Path + query params shared by generalized component routes.
#[derive(Debug, Deserialize)]
pub(crate) struct ComponentPath {
    pub class_code: u16,
    pub component_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PostTurnReviewsQuery {
    pub after: Option<String>,
}

pub(crate) async fn list_post_turn_reviews(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Query(query): Query<PostTurnReviewsQuery>,
) -> Result<Json<brassclaw_product_workflow::PostTurnReviewList>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .list_post_turn_reviews(caller, query.after.as_deref())
            .await?,
    ))
}
pub(crate) async fn inspect_post_turn_review(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(attempt): Path<String>,
) -> Result<Json<brassclaw_product_workflow::PostTurnReviewInspection>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .inspect_post_turn_review(caller, &attempt)
            .await?,
    ))
}
pub(crate) async fn reconcile_post_turn_review(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(attempt): Path<String>,
    Json(request): Json<brassclaw_product_workflow::ReviewReconciliationRequest>,
) -> Result<Json<brassclaw_product_workflow::ReviewReconciliationReceipt>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .reconcile_post_turn_review(caller, &attempt, request)
            .await?,
    ))
}

pub(crate) async fn record_review_disposition(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(attempt): Path<String>,
    Json(request): Json<brassclaw_product_workflow::ReviewDispositionRequest>,
) -> Result<Json<brassclaw_product_workflow::ReviewDispositionReceipt>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .record_review_disposition(caller, &attempt, request)
            .await?,
    ))
}

/// Retain a candidate as data; this neither reviews nor activates it.
pub(crate) async fn submit_component_review(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    preparation: Option<Extension<brassclaw_host_api::task_preparation::RetainedPreparation>>,
    PreparedJson(request): PreparedJson<brassclaw_product_workflow::SubmitComponentReviewRequest>,
) -> Result<Json<brassclaw_product_workflow::ComponentReviewSubmissionReceipt>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .submit_component_review(caller, request, preparation.map(|Extension(p)| p))
            .await?,
    ))
}

/// One explicit original case, under the existing instance-operator middleware.
/// The prepared extension is host-supplied provenance, never request JSON.
pub(crate) async fn submit_original_pure_case(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    preparation: Option<Extension<brassclaw_host_api::task_preparation::RetainedPreparation>>,
    PreparedJson(request): PreparedJson<brassclaw_product_workflow::SubmitOriginalPureCaseRequest>,
) -> Result<Json<brassclaw_product_workflow::OriginalPureCaseView>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .submit_original_pure_case(caller, request, preparation.map(|Extension(p)| p))
            .await?,
    ))
}
pub(crate) async fn get_original_pure_case(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(case_id): Path<String>,
) -> Result<Json<brassclaw_product_workflow::OriginalPureCaseView>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .get_original_pure_case(caller, &case_id)
            .await?,
    ))
}

pub(crate) async fn get_component_revision_head(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(component_id): Path<String>,
) -> Result<Json<brassclaw_product_workflow::ComponentRevisionHeadView>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .get_component_revision_head(caller, &component_id)
            .await?,
    ))
}

pub(crate) async fn get_component_review_submission(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(submission_id): Path<String>,
) -> Result<Json<brassclaw_product_workflow::ComponentReviewSubmissionView>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .get_component_review_submission(caller, &submission_id)
            .await?,
    ))
}

pub(crate) async fn decide_component_review(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(submission_id): Path<String>,
    preparation: Option<Extension<brassclaw_host_api::task_preparation::RetainedPreparation>>,
    PreparedJson(request): PreparedJson<brassclaw_product_workflow::ComponentReviewDecisionRequest>,
) -> Result<Json<brassclaw_product_workflow::ComponentReviewDecisionReceipt>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .decide_component_review(
                caller,
                &submission_id,
                request,
                preparation.map(|Extension(p)| p),
            )
            .await?,
    ))
}

pub(crate) async fn prepare_component_deployment(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    preparation: Option<Extension<brassclaw_host_api::task_preparation::RetainedPreparation>>,
    PreparedJson(request): PreparedJson<
        brassclaw_product_workflow::PrepareComponentDeploymentRequest,
    >,
) -> Result<Json<brassclaw_product_workflow::ComponentDeploymentPlan>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .prepare_component_deployment(caller, request, preparation.map(|Extension(p)| p))
            .await?,
    ))
}

pub(crate) async fn catalogue_sources(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(generation): Path<String>,
) -> Result<Json<brassclaw_product_workflow::CatalogueSourceExport>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .export_catalogue_sources(caller, &generation)
            .await?,
    ))
}

pub(crate) async fn catalogue_status(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<brassclaw_product_workflow::CatalogueActivationStatus>, WebUiV2HttpError> {
    Ok(Json(state.services().catalogue_status(caller).await?))
}
pub(crate) async fn reconcile_catalogue(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(activation_id): Path<String>,
) -> Result<Json<brassclaw_product_workflow::CatalogueActivationReceipt>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .reconcile_catalogue(caller, &activation_id)
            .await?,
    ))
}
pub(crate) async fn activate_catalogue(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    preparation: Option<Extension<brassclaw_host_api::task_preparation::RetainedPreparation>>,
    PreparedJson(request): PreparedJson<brassclaw_product_workflow::ActivateCatalogueRequest>,
) -> Result<Json<brassclaw_product_workflow::CatalogueActivationReceipt>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .activate_catalogue(caller, request, preparation.map(|Extension(p)| p))
            .await?,
    ))
}

/// Exact immutable usage view, mounted only for the instance operator.
pub(crate) async fn prepare_association_review(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(skill_id): Path<String>,
    Json(selection): Json<brassclaw_product_workflow::AssociationReviewSelection>,
) -> Result<Json<brassclaw_product_workflow::AssociationReviewView>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .prepare_association_review(caller, &skill_id, selection)
            .await?,
    ))
}

pub(crate) async fn approve_association(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(skill_id): Path<String>,
    Json(request): Json<brassclaw_product_workflow::ApproveAssociationRequest>,
) -> Result<Json<brassclaw_product_workflow::AssociationApprovalResponse>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .approve_association(caller, &skill_id, request)
            .await?,
    ))
}

/// `PUT /api/webchat/v2/components/{class_code}/{component_id}/validate`
///
/// Generalized validate — moves any component class from `auto_passed` to
/// `validated`. Pops `05:validator` consumer tag on success. For class
/// codes 10 (Orchestrator) and 50 (Scaffold) the handler checks the
/// LLM audit-clean flag first and returns `403` if the audit hasn't run
/// or flagged issues.
pub(crate) async fn validate_component(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(ComponentPath {
        class_code,
        component_id,
    }): Path<ComponentPath>,
    Query(query): Query<RecipeListQuery>,
    Json(body): Json<UpdateValidationStatusRequest>,
) -> Result<Json<UpdateValidationStatusResponse>, WebUiV2HttpError> {
    // For LLM-auditable classes the Q2 "Validate" button is disabled until the
    // LLM code-audit returns clean (spec §3.5 / §3.4). Both "pending" (audit not
    // yet run) and "flagged" (audit found issues) block the transition — only
    // "clean" allows it to proceed. "not_applicable" and "error" are pass-through:
    // "not_applicable" means the class doesn't need an audit; "error" means the
    // audit runner failed transiently and must not create a permanent deadlock.
    if matches!(class_code, 10 | 50) {
        let audit = state
            .services()
            .get_component_audit_status(
                caller.clone(),
                &query.project_id,
                class_code,
                &component_id,
            )
            .await?;
        match audit.status.as_str() {
            "clean" | "not_applicable" | "error" => {
                // clean → audit passed, proceed.
                // not_applicable → class doesn't require audit (shouldn't happen for 10/50 but safe).
                // error → audit runner failed transiently; operator can retry, not a permanent block.
            }
            _ => {
                // "pending": audit has not yet run — Q2 blocked until audit completes.
                // "flagged": audit found issues — Q2 blocked; component must go to Q3.
                // Any other unknown status is treated conservatively as blocked.
                return Err(WebUiV2HttpError::from(
                    brassclaw_product_workflow::RebornServicesError::from_status(
                        brassclaw_product_workflow::RebornServicesErrorCode::Forbidden,
                        403,
                        false,
                    ),
                ));
            }
        }
    }
    let response = state
        .services()
        .update_component_validation_status(
            caller,
            &query.project_id,
            class_code,
            &component_id,
            "validated",
            body.feedback,
        )
        .await?;
    Ok(Json(response))
}

/// `PUT /api/webchat/v2/components/{class_code}/{component_id}/reject`
///
/// Generalized reject — moves a component to `rejected` (Q3 if
/// `review_attempts < 3`, else Q4).
pub(crate) async fn reject_component(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(ComponentPath {
        class_code,
        component_id,
    }): Path<ComponentPath>,
    Query(query): Query<RecipeListQuery>,
    Json(body): Json<UpdateValidationStatusRequest>,
) -> Result<Json<UpdateValidationStatusResponse>, WebUiV2HttpError> {
    let response = state
        .services()
        .update_component_validation_status(
            caller,
            &query.project_id,
            class_code,
            &component_id,
            "rejected",
            body.feedback,
        )
        .await?;
    Ok(Json(response))
}

/// `PUT /api/webchat/v2/components/{class_code}/{component_id}/send-to-revision`
///
/// Send a component from Q2 to Q3 (revision queue). `feedback` body is
/// required — becomes the revision mission's context prompt.
pub(crate) async fn send_component_to_revision(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(ComponentPath {
        class_code,
        component_id,
    }): Path<ComponentPath>,
    Query(query): Query<RecipeListQuery>,
    Json(body): Json<UpdateValidationStatusRequest>,
) -> Result<Json<UpdateValidationStatusResponse>, WebUiV2HttpError> {
    if body.feedback.is_none() {
        return Err(WebUiV2HttpError::from(
            brassclaw_product_workflow::RebornServicesError::from_status(
                brassclaw_product_workflow::RebornServicesErrorCode::InvalidRequest,
                400,
                false,
            ),
        ));
    }
    let response = state
        .services()
        .update_component_validation_status(
            caller,
            &query.project_id,
            class_code,
            &component_id,
            "review_requested",
            body.feedback,
        )
        .await?;
    Ok(Json(response))
}

/// `PUT /api/webchat/v2/components/{class_code}/{component_id}/re-review`
///
/// Request manual re-review metadata through the existing store. The PostgreSQL
/// Recipe path requires a `rejected` row and atomically sets `pending` plus its
/// validator tag; this handler adds no Q4-only condition. This action does not
/// requeue a validator, establish Q1/Q2 approval or activate the component.
pub(crate) async fn re_review_component(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(ComponentPath {
        class_code,
        component_id,
    }): Path<ComponentPath>,
    Query(query): Query<RecipeListQuery>,
    Json(body): Json<UpdateValidationStatusRequest>,
) -> Result<Json<UpdateValidationStatusResponse>, WebUiV2HttpError> {
    let response = state
        .services()
        .re_review_component(
            caller,
            &query.project_id,
            class_code,
            &component_id,
            body.feedback,
        )
        .await?;
    Ok(Json(response))
}

/// `DELETE /api/webchat/v2/components/{class_code}/{component_id}`
///
/// Q4 wipe — zeroes creation-process provenance fields and marks the
/// component as `garbage`. Thread messages/steps/events are never wiped.
pub(crate) async fn delete_component(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(ComponentPath {
        class_code,
        component_id,
    }): Path<ComponentPath>,
    Query(query): Query<RecipeListQuery>,
) -> Result<axum::http::StatusCode, WebUiV2HttpError> {
    state
        .services()
        .delete_component(caller, &query.project_id, class_code, &component_id)
        .await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

/// `GET /api/webchat/v2/components/{class_code}/{component_id}/audit-status`
///
/// Returns the LLM code-audit status for Orchestrator (10) / Scaffold (50)
/// components. All other classes return `"not_applicable"`.
pub(crate) async fn get_component_audit_status(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(ComponentPath {
        class_code,
        component_id,
    }): Path<ComponentPath>,
    Query(query): Query<RecipeListQuery>,
) -> Result<Json<ComponentAuditStatus>, WebUiV2HttpError> {
    let result = state
        .services()
        .get_component_audit_status(caller, &query.project_id, class_code, &component_id)
        .await?;
    Ok(Json(result))
}

/// `GET /api/webchat/v2/interceptor/config`
///
/// Returns the current interceptor configuration snapshot (mode, base prompt
/// assembly info, persona, prewarm timestamp).
pub(crate) async fn get_interceptor_config(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<InterceptorConfigSnapshot>, WebUiV2HttpError> {
    let response = state.services().get_interceptor_config(caller).await?;
    Ok(Json(response))
}

/// `POST /api/webchat/v2/interceptor/config`
///
/// Update editable interceptor configuration fields (persona text).
pub(crate) async fn update_interceptor_config(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(body): Json<UpdateInterceptorConfigRequest>,
) -> Result<Json<InterceptorConfigSnapshot>, WebUiV2HttpError> {
    let response = state
        .services()
        .update_interceptor_config(caller, body)
        .await?;
    Ok(Json(response))
}

/// `GET /api/webchat/v2/prefixes`
///
/// List named prefix-cache entries for the caller's scope.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PrefixSourcesQuery {
    pub generation: Option<String>,
}
pub(crate) async fn list_prefix_sources(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(name): Path<String>,
    Query(query): Query<PrefixSourcesQuery>,
) -> Result<Json<brassclaw_product_workflow::PrefixSourceInventory>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .list_prefix_sources(caller, &name, query.generation.as_deref())
            .await?,
    ))
}
pub(crate) async fn register_prefix_source(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(name): Path<String>,
    Json(request): Json<brassclaw_product_workflow::RegisterPrefixSourceRequest>,
) -> Result<Json<brassclaw_product_workflow::PrefixSourceRegistration>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .register_prefix_source(caller, &name, request)
            .await?,
    ))
}

pub(crate) async fn prefix_model_designs(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<serde_json::Value>, WebUiV2HttpError> {
    Ok(Json(prefix_revision_wire::model_catalogue(
        &state
            .services()
            .prefix_model_design_catalogue(caller)
            .await?,
    )?))
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PrefixModelSetupDraftQuery {
    revision: Option<u64>,
}
pub(crate) async fn get_prefix_model_setup_draft(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(specification): Path<String>,
    Query(query): Query<PrefixModelSetupDraftQuery>,
) -> Result<Json<brassclaw_product_workflow::PrefixModelSetupDraft>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .prefix_model_setup_draft(caller, &specification, query.revision)
            .await?,
    ))
}
pub(crate) async fn update_prefix_model_setup_draft(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(specification): Path<String>,
    Json(request): Json<brassclaw_product_workflow::UpdatePrefixModelSetupDraftRequest>,
) -> Result<Json<brassclaw_product_workflow::PrefixModelSetupDraft>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .update_prefix_model_setup_draft(caller, &specification, request)
            .await?,
    ))
}
pub(crate) async fn capture_prefix_model(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(request): Json<brassclaw_product_workflow::CapturePrefixModelRequest>,
) -> Result<Json<serde_json::Value>, WebUiV2HttpError> {
    Ok(Json(prefix_revision_wire::model_specification(
        &state
            .services()
            .capture_prefix_model(caller, request)
            .await?,
    )?))
}
pub(crate) async fn get_prefix_model_artifacts(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path((specification, artifact_set)): Path<(String, String)>,
) -> Result<Json<brassclaw_product_workflow::PrefixModelArtifactDetail>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .get_prefix_model_artifacts(caller, &specification, &artifact_set)
            .await?,
    ))
}

pub(crate) async fn retain_prefix_model_artifacts(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(request): Json<brassclaw_product_workflow::RetainPrefixModelArtifactsRequest>,
) -> Result<Json<brassclaw_product_workflow::PrefixModelArtifactSet>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .retain_prefix_model_artifacts(caller, request)
            .await?,
    ))
}

pub(crate) async fn get_prefix_pair_cases(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path((specification, proposal)): Path<(String, String)>,
) -> Result<Json<brassclaw_product_workflow::PrefixPairCasePacket>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .get_prefix_pair_case_packet(caller, &specification, &proposal)
            .await?,
    ))
}

pub(crate) async fn check_prefix_pair_cases(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path((specification, proposal, job)): Path<(String, String, String)>,
) -> Result<Json<brassclaw_product_workflow::PrefixJobDetail>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .check_prefix_pair_cases(caller, &specification, &proposal, &job)
            .await?,
    ))
}

pub(crate) async fn get_prefix_model_setup_job(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path((specification, revision, job)): Path<(String, u64, String)>,
) -> Result<Json<serde_json::Value>, WebUiV2HttpError> {
    Ok(Json(prefix_revision_wire::job(
        &state
            .services()
            .get_prefix_model_setup_job(caller, &specification, revision, &job)
            .await?,
    )?))
}

pub(crate) async fn get_prefix_pair_job(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path((specification, proposal, job)): Path<(String, String, String)>,
) -> Result<Json<brassclaw_product_workflow::PrefixJobDetail>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .get_prefix_pair_job(caller, &specification, &proposal, &job)
            .await?,
    ))
}

pub(crate) async fn get_prefix_pair_acceptance(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path((specification, proposal)): Path<(String, String)>,
) -> Result<Json<Option<brassclaw_product_workflow::PrefixPairAcceptanceReceipt>>, WebUiV2HttpError>
{
    Ok(Json(
        state
            .services()
            .get_prefix_pair_acceptance(
                caller,
                brassclaw_product_workflow::PrefixPairAcceptanceReference {
                    specification,
                    pair_proposal: proposal,
                },
            )
            .await?,
    ))
}
pub(crate) async fn reconcile_prefix_pair_acceptance(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(request): Json<brassclaw_product_workflow::PrefixPairAcceptanceDecision>,
) -> Result<Json<Option<brassclaw_product_workflow::PrefixPairAcceptanceReceipt>>, WebUiV2HttpError>
{
    Ok(Json(
        state
            .services()
            .reconcile_prefix_pair_acceptance(caller, request)
            .await?,
    ))
}
pub(crate) async fn prepare_prefix_pair_acceptance(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(request): Json<brassclaw_product_workflow::PrefixPairAcceptanceSelection>,
) -> Result<Json<brassclaw_product_workflow::PrefixPairAcceptanceView>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .prepare_prefix_pair_acceptance(caller, request)
            .await?,
    ))
}

pub(crate) async fn prepare_prefix_acceptance(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(request): Json<brassclaw_product_workflow::PrefixAcceptanceSelection>,
) -> Result<Json<brassclaw_product_workflow::PrefixAcceptanceView>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .prepare_prefix_acceptance(caller, request)
            .await?,
    ))
}
pub(crate) async fn approve_prefix_acceptance(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(request): Json<brassclaw_product_workflow::PrefixAcceptanceDecision>,
) -> Result<Json<brassclaw_product_workflow::PrefixAcceptanceReceipt>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .approve_prefix_acceptance(caller, request)
            .await?,
    ))
}
pub(crate) async fn approve_prefix_pair_acceptance(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(request): Json<brassclaw_product_workflow::PrefixPairAcceptanceDecision>,
) -> Result<Json<brassclaw_product_workflow::PrefixPairAcceptanceReceipt>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .approve_prefix_pair_acceptance(caller, request)
            .await?,
    ))
}
pub(crate) async fn activate_prefix_acceptance(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(request): Json<brassclaw_product_workflow::ActivatePrefixAcceptanceRequest>,
) -> Result<Json<brassclaw_product_workflow::PrefixTargetBindingReceipt>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .activate_prefix_acceptance(caller, request)
            .await?,
    ))
}
pub(crate) async fn retain_prefix_pair_construction(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(request): Json<brassclaw_product_workflow::RetainPrefixDesignProposalRequest>,
) -> Result<Json<brassclaw_product_workflow::PrefixPairConstructionProposal>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .retain_prefix_pair_construction_proposal(caller, request)
            .await?,
    ))
}

pub(crate) async fn retain_prefix_design(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(name): Path<String>,
    Json(request): Json<brassclaw_product_workflow::RetainPrefixDesignProposalRequest>,
) -> Result<Json<brassclaw_product_workflow::PrefixDesignProposal>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .retain_prefix_design_proposal(caller, &name, request)
            .await?,
    ))
}

pub(crate) async fn list_prefix_generations(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(name): Path<String>,
) -> Result<Json<serde_json::Value>, WebUiV2HttpError> {
    Ok(Json(prefix_revision_wire::generation_list(
        &state
            .services()
            .list_prefix_generations(caller, &name)
            .await?,
    )?))
}
pub(crate) async fn get_prefix_job(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path((name, job)): Path<(String, String)>,
) -> Result<Json<serde_json::Value>, WebUiV2HttpError> {
    Ok(Json(prefix_revision_wire::job(
        &state.services().get_prefix_job(caller, &name, &job).await?,
    )?))
}
pub(crate) async fn measure_prefix(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path((name, job)): Path<(String, String)>,
    Json(request): Json<brassclaw_product_workflow::MeasurePrefixRequest>,
) -> Result<Json<serde_json::Value>, WebUiV2HttpError> {
    Ok(Json(prefix_revision_wire::job(
        &state
            .services()
            .measure_prefix(caller, &name, &job, request)
            .await?,
    )?))
}
pub(crate) async fn get_prefix_generation(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path((name, generation)): Path<(String, String)>,
) -> Result<Json<serde_json::Value>, WebUiV2HttpError> {
    Ok(Json(prefix_revision_wire::generation_detail(
        &state
            .services()
            .get_prefix_generation(caller, &name, &generation)
            .await?,
    )?))
}
pub(crate) async fn import_prefix_generation(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(name): Path<String>,
    Json(request): Json<brassclaw_product_workflow::ImportPrefixGenerationRequest>,
) -> Result<Json<serde_json::Value>, WebUiV2HttpError> {
    Ok(Json(prefix_revision_wire::generation_detail(
        &state
            .services()
            .import_prefix_generation(caller, &name, request)
            .await?,
    )?))
}

pub(crate) async fn list_prefixes(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<serde_json::Value>, WebUiV2HttpError> {
    let user_id = caller.user_id.to_string();
    let project_id = caller
        .project_id
        .as_ref()
        .map(|p| p.to_string())
        .unwrap_or_else(|| "default".to_string());
    let response = state
        .services()
        .list_interceptor_prefixes(caller, &user_id, &project_id)
        .await?;
    Ok(Json(prefix_revision_wire::prefix_list(&response)?))
}

/// `POST /api/webchat/v2/prefixes/{name}/regenerate`
///
/// Assemble the named prefix bundle, optionally pre-warm the Sempai gateway,
/// and record the result.  Rate-limited to 1/min per caller.
pub(crate) async fn regenerate_prefix(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(name): Path<String>,
) -> Result<Json<PrefixRegenerateResponse>, WebUiV2HttpError> {
    let user_id = caller.user_id.to_string();
    let project_id = caller
        .project_id
        .as_ref()
        .map(|p| p.to_string())
        .unwrap_or_else(|| "default".to_string());
    let response = state
        .services()
        .regenerate_interceptor_prefix(caller, &name, &user_id, &project_id)
        .await?;
    Ok(Json(response))
}

mod prefix_revision_wire;

pub(crate) mod reduction_rules;
pub(crate) mod safety;
pub(crate) mod tokens;

// ── Phase 6 — Settings UI handlers ───────────────────────────────────────────

/// `GET /api/settings/skills`
///
/// List skills for the Settings UI 10-tab editor.
pub(crate) async fn get_settings_skills(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<SettingsListResponse>, WebUiV2HttpError> {
    let response = state.services().list_settings_skills(caller).await?;
    Ok(Json(response))
}

/// `GET /api/settings/tools`
///
/// List tools for the Settings UI.
pub(crate) async fn get_settings_tools(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<SettingsListResponse>, WebUiV2HttpError> {
    let response = state.services().list_settings_tools(caller).await?;
    Ok(Json(response))
}

/// `GET /api/settings/extensions`
///
/// List extensions for the Settings UI.
pub(crate) async fn get_settings_extensions(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<SettingsListResponse>, WebUiV2HttpError> {
    let response = state.services().list_settings_extensions(caller).await?;
    Ok(Json(response))
}

/// `GET /api/settings/actions`
///
/// List actions for the Settings UI.
pub(crate) async fn get_settings_actions(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<SettingsListResponse>, WebUiV2HttpError> {
    let response = state.services().list_settings_actions(caller).await?;
    Ok(Json(response))
}

/// `GET /api/settings/orchestrators`
///
/// List orchestrators for the Settings UI.
pub(crate) async fn get_settings_orchestrators(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<SettingsListResponse>, WebUiV2HttpError> {
    let response = state.services().list_settings_orchestrators(caller).await?;
    Ok(Json(response))
}

/// `GET /api/settings/scaffolds`
///
/// List scaffolds for the Settings UI.
pub(crate) async fn get_settings_scaffolds(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<SettingsListResponse>, WebUiV2HttpError> {
    let response = state.services().list_settings_scaffolds(caller).await?;
    Ok(Json(response))
}

/// `GET /api/settings/recipes`
///
/// List recipes for the Settings UI.
pub async fn get_settings_recipes(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<SettingsListResponse>, WebUiV2HttpError> {
    let response = state.services().list_settings_recipes(caller).await?;
    Ok(Json(response))
}

/// `GET /api/settings/tool-skills`
///
/// List ToolSkills (class 13) for the Settings UI Catalog.
pub(crate) async fn get_settings_tool_skills(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<SettingsListResponse>, WebUiV2HttpError> {
    let response = state.services().list_settings_tool_skills(caller).await?;
    Ok(Json(response))
}

/// `GET /api/settings/python-code`
///
/// List PythonCode (class 22) for the Settings UI Catalog.
pub(crate) async fn get_settings_python_code(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<SettingsListResponse>, WebUiV2HttpError> {
    let response = state.services().list_settings_python_code(caller).await?;
    Ok(Json(response))
}

/// `GET /api/settings/extension-catalogues`
///
/// List ExtensionCatalogues (class 23) for the Settings UI Catalog.
pub(crate) async fn get_settings_extension_catalogues(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<SettingsListResponse>, WebUiV2HttpError> {
    let response = state
        .services()
        .list_settings_extension_catalogues(caller)
        .await?;
    Ok(Json(response))
}

/// `GET /api/settings/component-graph`
///
/// Read the catalog's cross-reference graph — every component as a node,
/// every `step_descriptions` include, ToolSkill tool binding and
/// `dependency_registry` entry as an edge.
pub(crate) async fn get_settings_component_graph(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<brassclaw_product_workflow::SettingsComponentGraph>, WebUiV2HttpError> {
    let response = state
        .services()
        .get_settings_component_graph(caller)
        .await?;
    Ok(Json(response))
}

/// `GET /api/settings/{component_type}/{id}`
///
/// Read one catalog component in full for the Settings UI detail pane.
pub(crate) async fn get_settings_component(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path((component_type, id)): Path<(String, String)>,
) -> Result<Json<brassclaw_product_workflow::SettingsComponentDetail>, WebUiV2HttpError> {
    let response = state
        .services()
        .get_settings_component(caller, component_type, id)
        .await?;
    Ok(Json(response))
}

/// `GET /api/settings/config`
///
/// Return all allowed config keys (agent.*, heartbeat.*, sandbox.*, routines.*,
/// safety.*, skills.*, search.*, channels.*, tunnel.*) for the Agent and
/// Networking settings tabs.
pub(crate) async fn get_settings_config(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<brassclaw_product_workflow::SettingsConfigResponse>, WebUiV2HttpError> {
    let response = state.services().get_settings_config(caller).await?;
    Ok(Json(response))
}

/// `PUT /api/settings/config/{key}`
///
/// Write (or delete when value is empty) a single allowed config key.
/// Returns 400 when the key prefix is not in the allowed list.
pub(crate) async fn put_settings_config_key(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    axum::extract::Path(key): axum::extract::Path<String>,
    Json(body): Json<brassclaw_product_workflow::UpdateSettingRequest>,
) -> Result<Json<brassclaw_product_workflow::UpdateSettingResponse>, WebUiV2HttpError> {
    let response = state.services().update_setting(caller, key, body).await?;
    Ok(Json(response))
}

/// `GET /api/settings/monty-vm`
///
/// Get the current Monty VM settings.
pub(crate) async fn get_settings_monty_vm(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<MontyVmSettingsResponse>, WebUiV2HttpError> {
    let response = state.services().get_monty_vm_settings(caller).await?;
    Ok(Json(response))
}

/// `PUT /api/settings/monty-vm`
///
/// Update Monty VM settings. Most fields are immediate-write;
/// `active_orchestrator_id` is gated to `Validated` orchestrators only.
pub(crate) async fn put_settings_monty_vm(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    body: Result<Json<UpdateMontyVmSettingsRequest>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<MontyVmSettingsResponse>, WebUiV2HttpError> {
    let Json(body) = body.map_err(WebUiV2HttpError::from)?;
    let response = state
        .services()
        .update_monty_vm_settings(caller, body)
        .await?;
    Ok(Json(response))
}

/// `GET /api/settings/security`
///
/// Get the operator-level security-settings config — the per-layer
/// `Auto`/`ForceOn`/`ForceOff` overrides backed by `reborn_security_settings`
/// (V068). Tenant-scoped (operator-level); the caller is auth-gated only.
pub(crate) async fn get_settings_security(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<SecurityModeConfig>, WebUiV2HttpError> {
    let response = state.services().get_security_settings(caller).await?;
    Ok(Json(response))
}

/// `PUT /api/settings/security`
///
/// Upsert the operator-level security-settings config (full replacement of the
/// six per-layer overrides). Tenant-scoped (operator-level); the caller is
/// auth-gated only.
pub(crate) async fn put_settings_security(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(body): Json<SecurityModeConfig>,
) -> Result<Json<SecurityModeConfig>, WebUiV2HttpError> {
    let response = state
        .services()
        .update_security_settings(caller, body)
        .await?;
    Ok(Json(response))
}

/// `POST /api/settings/monty-vm/restart`
///
/// Restart the Monty VM via the kernel-owned lifecycle manager.
/// Optional `force=true` body aborts in-flight turns before restarting.
pub(crate) async fn post_settings_monty_vm_restart(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    body: Option<Json<MontyVmRestartRequest>>,
) -> Result<Json<MontyVmRestartResponse>, WebUiV2HttpError> {
    let request = body.map(|b| b.0).unwrap_or_default();
    let response = state.services().restart_monty_vm(caller, request).await?;
    Ok(Json(response))
}

/// `GET /api/settings/monty-vm/status`
///
/// Get the live Monty VM state: running/draining/restarting/stopped/error,
/// the current orchestrator version, and the settings hash.
pub(crate) async fn get_settings_monty_vm_status(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<MontyVmStatusResponse>, WebUiV2HttpError> {
    let response = state.services().get_monty_vm_status(caller).await?;
    Ok(Json(response))
}

/// Path params for `PUT /api/chat/preferences/{key}`.
#[derive(Debug, Deserialize)]
pub(crate) struct ChatPreferencePath {
    pub key: String,
}

/// `PUT /api/chat/preferences/{key}`
///
/// Persist a per-user chat preference. The only key defined in Phase 6
/// is `ai_before_user` (boolean). Stored in `reborn_user_preferences`.
pub(crate) async fn put_chat_preference(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(ChatPreferencePath { key }): Path<ChatPreferencePath>,
    Json(body): Json<UpdateChatPreferenceRequest>,
) -> Result<Json<UpdateChatPreferenceResponse>, WebUiV2HttpError> {
    let response = state
        .services()
        .update_chat_preference(caller, key, body)
        .await?;
    Ok(Json(response))
}

// ── Intent inputs routes ──────────────────────────────────────────────────────

/// Query params for `GET /api/settings/intent-inputs`.
#[derive(Debug, Deserialize)]
pub(crate) struct IntentInputsQuery {
    pub project_id: String,
    /// Optional filter: only return inputs for this component UUID.
    pub component_id: Option<String>,
}

/// Path params for `DELETE /api/settings/intent-inputs/{class_code}/{component_id}`.
#[derive(Debug, Deserialize)]
pub(crate) struct IntentInputsDeletePath {
    pub class_code: u16,
    pub component_id: String,
}

/// Query params for DELETE (project_id required).
#[derive(Debug, Deserialize)]
pub(crate) struct IntentInputsDeleteQuery {
    pub project_id: String,
}

/// `GET /api/settings/intent-inputs`
///
/// List intent examples stored in `reborn_intent_inputs` for the caller's scope.
/// Optionally filter by `component_id` (UUID string).
pub(crate) async fn list_intent_inputs(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Query(query): Query<IntentInputsQuery>,
) -> Result<Json<brassclaw_product_workflow::IntentInputListResponse>, WebUiV2HttpError> {
    let response = state
        .services()
        .list_intent_inputs(caller, query.project_id, query.component_id)
        .await?;
    Ok(Json(response))
}

/// `PUT /api/settings/intent-inputs`
///
/// Upsert a single intent input row. Idempotent: re-seeding the same
/// (input_text, input_class, component_id) tuple updates `source` and resets
/// `needs_review`; score is not reset.
pub(crate) async fn upsert_intent_input(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(body): Json<brassclaw_product_workflow::UpsertIntentInputRequest>,
) -> Result<Json<brassclaw_product_workflow::IntentInputRow>, WebUiV2HttpError> {
    let row = state.services().upsert_intent_input(caller, body).await?;
    Ok(Json(row))
}

/// `DELETE /api/settings/intent-inputs/{class_code}/{component_id}`
///
/// Purge all intent inputs for a component (called on Q4 wipe).
/// Returns the count of deleted rows.
pub(crate) async fn delete_intent_inputs(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(IntentInputsDeletePath {
        class_code,
        component_id,
    }): Path<IntentInputsDeletePath>,
    Query(query): Query<IntentInputsDeleteQuery>,
) -> Result<Json<serde_json::Value>, WebUiV2HttpError> {
    let count = state
        .services()
        .delete_intent_inputs_for_component(caller, query.project_id, class_code, component_id)
        .await?;
    Ok(Json(serde_json::json!({ "deleted": count })))
}

// ── Phase P Step 10 — Docs settings tab ──────────────────────────────────────

/// Path params for `GET /api/webchat/v2/docus/:id` and `PUT /api/webchat/v2/docus/:id`.
#[derive(Debug, Deserialize)]
pub(crate) struct DocusIdPath {
    pub id: String,
}

/// `GET /api/webchat/v2/docus`
///
/// List all `reborn_docus` rows for the tenant. Used by the Docs settings tab.
pub(crate) async fn list_docus(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<DocusListResponse>, WebUiV2HttpError> {
    let response = state.services().list_docus(caller).await?;
    Ok(Json(response))
}

/// `GET /api/webchat/v2/docus/:id`
///
/// Fetch one `reborn_docus` row by UUID. Returns 404 when the id is unknown.
pub(crate) async fn get_docus(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(DocusIdPath { id }): Path<DocusIdPath>,
) -> Result<Json<DocusItem>, WebUiV2HttpError> {
    let parsed_id: uuid::Uuid = id.parse().map_err(|_| {
        WebUiV2HttpError::from(RebornServicesError::from(
            brassclaw_product_workflow::WebUiInboundValidationError::new(
                "id",
                brassclaw_product_workflow::WebUiInboundValidationCode::InvalidId,
            ),
        ))
    })?;
    let item = state
        .services()
        .get_docus(caller, parsed_id)
        .await?
        .ok_or_else(|| {
            WebUiV2HttpError::from(RebornServicesError::from_status(
                RebornServicesErrorCode::NotFound,
                404,
                false,
            ))
        })?;
    Ok(Json(item))
}

/// `PUT /api/webchat/v2/docus/:id`
///
/// Update the content of a `reborn_docus` row. Submits the updated row to
/// the validation queue (`validation_status = 'pending'`). Never writes
/// `'validated'` directly.
pub(crate) async fn update_docus(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(DocusIdPath { id }): Path<DocusIdPath>,
    Json(body): Json<UpdateDocusRequest>,
) -> Result<axum::http::StatusCode, WebUiV2HttpError> {
    let parsed_id: uuid::Uuid = id.parse().map_err(|_| {
        WebUiV2HttpError::from(RebornServicesError::from(
            brassclaw_product_workflow::WebUiInboundValidationError::new(
                "id",
                brassclaw_product_workflow::WebUiInboundValidationCode::InvalidId,
            ),
        ))
    })?;
    state
        .services()
        .update_docus(caller, parsed_id, body.content)
        .await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

/// Response type for `POST /api/webchat/v2/pure-component-approvals`.
#[derive(Debug, serde::Serialize)]
pub(crate) struct PureComponentApprovalResponse {
    /// Root of the exact retained decision; this response creates no approval.
    pub root_id: uuid::Uuid,
}

/// `POST /api/webchat/v2/pure-component-approvals`
///
/// Resolve an exact existing `pure-component-approval/1` decision.
/// The request body must be the raw JSON text of the declaration.
/// Returns its root UUID. Approval creation belongs to the trusted review owner;
/// this compatibility endpoint cannot create evidence or choose provenance.
pub(crate) async fn submit_pure_component_approval(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    body: String,
) -> Result<Json<PureComponentApprovalResponse>, WebUiV2HttpError> {
    let root_id = state
        .services()
        .submit_pure_component_approval(caller, body)
        .await?;
    Ok(Json(PureComponentApprovalResponse { root_id }))
}

// ── Phase V — Orchestrator MCP Server handlers ────────────────────────────────

/// `GET /api/settings/mcp-server`
///
/// Get current MCP server settings (port, auto_start).
pub(crate) async fn get_settings_mcp_server(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<McpServerSettingsResponse>, WebUiV2HttpError> {
    let response = state.services().get_mcp_server_settings(caller).await?;
    Ok(Json(response))
}

/// `PUT /api/settings/mcp-server`
///
/// Update MCP server settings (port, auto_start).
/// Port change requires a restart to take effect if the server is running.
pub(crate) async fn put_settings_mcp_server(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Json(body): Json<UpdateMcpServerSettingsRequest>,
) -> Result<Json<McpServerSettingsResponse>, WebUiV2HttpError> {
    let response = state
        .services()
        .update_mcp_server_settings(caller, body)
        .await?;
    Ok(Json(response))
}

/// `GET /api/settings/mcp-server/status`
///
/// Get the live status of the Orchestrator MCP Server
/// (running/stopped/error, port, endpoint URL).
pub(crate) async fn get_settings_mcp_server_status(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<McpServerStatusResponse>, WebUiV2HttpError> {
    let response = state.services().get_mcp_server_status(caller).await?;
    Ok(Json(response))
}

/// `POST /api/settings/mcp-server/start`
///
/// Start the Orchestrator MCP Server. No-op if already running.
/// Optional body: `{ "port": 9090 }` overrides port for this session only.
pub(crate) async fn post_settings_mcp_server_start(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    body: Option<Json<McpServerStartRequest>>,
) -> Result<Json<McpServerActionResponse>, WebUiV2HttpError> {
    let request = body.map(|b| b.0).unwrap_or_default();
    let response = state.services().start_mcp_server(caller, request).await?;
    Ok(Json(response))
}

/// `POST /api/settings/mcp-server/stop`
///
/// Stop the Orchestrator MCP Server. No-op if already stopped.
pub(crate) async fn post_settings_mcp_server_stop(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
) -> Result<Json<McpServerActionResponse>, WebUiV2HttpError> {
    let response = state.services().stop_mcp_server(caller).await?;
    Ok(Json(response))
}

pub(crate) async fn prepare_pure_behavior_plan(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(id): Path<String>,
) -> Result<Json<brassclaw_product_workflow::PureBehaviorSourceView>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .prepare_pure_behavior_plan(caller, &id)
            .await?,
    ))
}

pub(crate) async fn submit_pure_behavior_plan(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    preparation: Option<Extension<brassclaw_host_api::task_preparation::RetainedPreparation>>,
    PreparedJson(request): PreparedJson<brassclaw_product_workflow::SubmitPureBehaviorPlanRequest>,
) -> Result<Json<brassclaw_product_workflow::PureBehaviorPlanView>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .submit_pure_behavior_plan(caller, request, preparation.map(|Extension(p)| p))
            .await?,
    ))
}

pub(crate) async fn get_pure_behavior_plan(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(id): Path<String>,
) -> Result<Json<brassclaw_product_workflow::PureBehaviorPlanView>, WebUiV2HttpError> {
    Ok(Json(
        state.services().get_pure_behavior_plan(caller, &id).await?,
    ))
}

pub(crate) async fn admit_pure_behavior_plan_cases(
    State(state): State<WebUiV2State>,
    Extension(caller): Extension<WebUiAuthenticatedCaller>,
    Path(id): Path<String>,
) -> Result<Json<brassclaw_product_workflow::PureBehaviorPlanView>, WebUiV2HttpError> {
    Ok(Json(
        state
            .services()
            .admit_pure_behavior_plan_cases(caller, &id)
            .await?,
    ))
}
