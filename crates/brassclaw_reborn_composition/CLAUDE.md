> **Current scope / source correction — 2026-11-26 (F126):** Manual-token submit failures/timeouts retain the original interaction/flow/invocation identity and pending/completed publication state. Use submit_original_manual_token for the supplied original; continue_original_manual_token accepts no raw value and requires confirmed complete publication. Do not abandon a flow or create a fresh identity merely because submission failed. The earlier compensating-abandon advice below is superseded.

# brassclaw_reborn_composition guardrails

> **Current status — 2026-10-22:** use [the combined implementation and ownership
> index](../../docs/implementation-status.md) for implemented boundaries, applicable validation and remaining
> work. Earlier dated source observations below are historical where superseded;
> binding contracts remain in force. Implement each shared responsibility in its
> named owning plan, then reuse it here. A source-only/closed check is not public
> activation, deployed support or full-v3 completion.


## Binding preloadable Skill interface (v3)

A Skill is one Tool-usage pattern with prose and explicitly associated PythonCode
exposing a preloadable function interface. Declare public names/signatures,
private helpers/constants and dependencies. Resolve one approved catalogue
snapshot; pin exact interface/code/association/artifact revisions and export
resolution. Load definitions in deterministic dependency-first order, rejecting
cycles/conflicts and effectful initializers. Invoke the pinned export on demand
with typed data; loading is not an invocation or a new Recipe effect step.

Preloaded code does not automatically enable a Tool. Its matching ToolSkill
binding and current kernel checks still apply before every actual dispatch.
Reusable code and immutable constants may be shared; mutable arrays, defaults,
closures, inputs and results remain isolated per task/attempt/invocation. Running
and resumed tasks keep their selected exports when new revisions activate.
A Skill needs no dedicated Recipe or matching command to exist or be complete.
Many Recipes may reuse the same approved usage. MCP exposure requires a separately
qualified MCP-call Recipe/variant; reference/test workflows do not imply ownership.
MCP tools/list derives from available approved mcp-call-skill-recipes, not raw
Skill rows. Keep the server always running; Kohai connects/advertises to the
provider after final prefix addition just before sending a prompt, then
disconnects that request on the complete answer. Refresh discovery at
startup/restart and qualified Skill/Recipe catalogue changes. Existing calls
keep their advertised contract and normal chat task snapshot.
MCP tools/list gives its exact sentence, variable positions/types, escaping and
valid examples; the model sends the completed command for intent matching.
MCP accepts the completed listed command, opens a new ordinary chat, sends it
as a user message, forwards the correlated chat result and closes the chat.
It accepts no executable Python payload. Declared source-text strings are typed data only under the exact qualified command grammar; this creates no source-inspection Skill or universal escaping rule. It has no direct Monty/IBS/Rust Tool execution connection;
the existing chat ingress, matcher and Recipe runner remain unchanged. No component or
per-call Q1/Q2 is created; only eligible usages are exposed. See [the complete interface contract](../../skills.md#preloadable-function-interface-binding-v3-target).
Selected retained loader/store/runner support is implemented; this contract
does not certify every workflow or the complete migration. See
[the current implementation status](../../docs/implementation-status.md).
Current-source observations and historical step-body examples below must be
migrated to this interface before being accepted as updated v3 implementations.


## Recipe architecture routing

Follow [the binding Recipe authoring contract](../../recipe.md) and root AGENTS.md for
v3 component work. Recipes instruct the orchestrator using reusable Tools,
ToolSkills, Skills and small PythonCode components. One referenced component
per Recipe step; internal PythonCode composition is allowed. IBS pins approved
immutable versions in BuildInstruction at task start, including nested includes;
Recipes reference stable UUIDs without versions. Preserve typed inputs/results
and task state across steps and waits. Replacement versions do not alter active
tasks; current global Tool policy still applies at every dispatch. Older scoped,
source-substitution or fresh-step descriptions below are implementation/legacy
notes, not permission to extend those paths as the v3 target. These requirements
remain subject to the documented runtime implementation gaps. For new conversions,
use the [open contract successor](../../docs/plans/monty.composition.md#open-contract-and-reference-successors-from-k4)
and [complete retained parser reference](../../docs/reborn/source-inspection.md#complete-retained-draft-reference),
not historical blanket result-assignment or illustrative empty-binding examples.

- Own only top-level Reborn composition for production/app startup.
- Expose facade-shaped handles only: `HostRuntime`, `TurnCoordinator`, product-auth `RebornProductAuthServices`, WebUI `RebornServicesApi`, readiness.
- Keep lower substrate handles private to factories and owning crates.
- Substrate handles MAY be exposed via `#[cfg(any(test, feature = "test-support"))]` pub accessors on `RebornRuntime` when downstream integration tests need to drive production-shape state the facade doesn't yet surface (e.g. seeding `TriggerRecord` rows, `pair_external_actor` calls). These seams ship zero bytes in production binaries. New test-support accessors must carry a doc-comment naming the production call site they mirror and an explicit note that the handle is for tests only.
- Do not depend on the root `brassclaw` crate or `src/` modules.
- Do not add legacy bridge modes here until an accepted migration contract exists.
- Do not route live v1/product traffic here; callers must opt in through explicit Reborn adapters.
- Production and migration-dry-run profiles must fail closed on local-only or missing required handles.
- Product auth composition must use `brassclaw_auth` trait-shaped ports. Do not
  wire product auth through V1 OAuth routes, V1 pending maps, V1
  `ExtensionManager`, V1 secret stores, or route-local raw HTTP clients.
- Product auth refresh and lifecycle cleanup callers should use
  `RebornProductAuthServices::refresh_credential_account` and
  `cleanup_credentials_for_lifecycle`. Do not reconstruct credential stores,
  provider clients, V1 extension cleanup, or route-local secret authority at
  the call site.
- OAuth callback routes should only parse/validate HTTP input and call
  `RebornProductAuthServices` for flow preflight/callback handling; the
  handler must claim the scoped flow/state/provider through `AuthFlowManager`
  before exchanging provider material through `AuthProviderClient`, then
  complete the flow and emit typed continuations. The native PostgreSQL factory
  binds its actual provider registry to the same host's private original-HTTP
  port. That path retains the first callback input, prepared client/request,
  admitted transport and full issuer reply under encrypted original references.
  Token generations, client binding, account/requirement publication and its
  authenticated receipt commit together. Recovery reads those originals without
  another issuer request or adopting current client configuration; unconfirmed
  transport stays unconfirmed. Already admitted late replies remain attributable
  after cancellation or removal, while removal fences new output publication.
  Legacy/custom/filesystem paths keep their distinct contracts. This source
  wiring alone does not establish callback acceptance, complete
  private Auth settlement or a public uninstall hook.
- The exported shared `CredentialAccountService`, including GSuite's factory
  consumer, binds the same native PostgreSQL owner and coherent provider view for
  refresh originals. Admission, prepared request, final host request and full
  issuer return precede joint token/client/account/action publication. Recovery
  reads the sealed original before current provider configuration. Google keeps
  its authenticated client lineage; DCR ordinary client copies require an exact
  authenticated callback/refresh publication, not a derived handle alone.
  Unknown returns remain unconfirmed; removal fences new outputs while retaining
  attributable late replies. This does not close private Auth settlement.
  Large native callback/recovery futures are boxed at their owning boundaries so
  denied HTTP callbacks do not embed the entire authorized persistence pipeline
  in the default Tokio worker stack. Do not mask growth with larger stacks.
- New Google OAuth setup uses the existing host-owned encrypted original for
  the complete first client configuration plus PKCE, with original flow/invocation
  IDs, immutable account/usage metadata, native absent-flow recovery and exact
  callback/refresh client lineage. The dedicated Google callback does not use the
  route's process-local verifier cache. The generic raw non-Google compatibility
  route still has that bounded expiring cache; it is not restart qualification.
  Older Google records without original private client bytes cannot borrow current
  configuration. Keep their metadata and require explicit fresh authorization.
  Use the implementation index for scoped acceptance and remaining caller,
  raw-generation, recovery/upgrade and platform gates; do not generalize owner
  recreation tests into complete deployed support.
- Manual-token routes call the original setup/raw/reference operations on
  `RebornProductAuthServices`, preserving the caller-retained independent
  interaction/flow pair and invocation before the first request. Every supplied
  raw value goes through `submit_original_manual_token`; explicit
  `continue_original_manual_token` accepts no token and requires confirmed whole
  publication. Keep the dedicated raw body and non-serializable
  `RebornManualTokenSubmitRequest`. Build authority from authenticated host caller
  context, and attach `CredentialAccountUpdateBinding` only after pre-authorizing
  the exact existing scoped account before setup. Retain first expiry and actual
  terminal/unknown disposition; never compensate unknown success or create new
  setup IDs for retry. No raw tokens in chat, model inputs, generic serializable
  DTOs, projections, browser storage or route-local pending maps. Extension setup
  still needs its connected original per-requirement migration; the legacy lower
  operation does not establish this contract automatically.
- Native Manual source retirement is a separate trusted lifecycle prerequisite:
  authenticate the retained removal, completed publication and exact confirmed
  child/source closure before retiring an Owned original. Metadata-only original
  readback remains available; raw resubmission cannot revive retired material.
  This internal facade port neither wires public uninstall nor settles all Auth.
- `RebornProductAuthServices::flow_record_source` is an optional WebUI/local-dev
  read-projection port, not a required product-auth capability. Filesystem-backed
  local-dev composition wires the durable product-auth service itself as this
  source so pending auth gates can be rendered from blocked turn state plus
  auth-flow records. If a supplied product-auth bundle
  omits it, runtime composition must expose the WebUI auth interaction surface
  as explicitly unavailable; do not fabricate a route-local or unscoped pending
  auth read model.
- Blocked run-state approval/auth gate rendering and resume belongs to #3094;
  keep this crate's #3811 auth seam reusable by that layer without implementing
  a second gate-resolution path.

## WebUI v2 native surface (`webui-v2-beta` feature)

The Reborn-side host composition for the WebChat v2 HTTP gateway lives
in this crate. Implements Path A of
`docs/reborn/how-to-port-channel-to-reborn.md` (native host-owned
surface entering `ProductWorkflow` directly) without sharing any
middleware with v1's `src/channels/web/`.

### Surface

| Symbol | Role |
|---|---|
| `RebornWebuiBundle` (in [`src/webui.rs`](src/webui.rs)) | `{ api: Arc<dyn RebornServicesApi>, product_auth: Option<Arc<RebornProductAuthServices>>, readiness }` — the v2 facade, optional product-auth route service, plus readiness snapshot |
| `build_webui_services(runtime, event_stream)` | Compose a `RebornWebuiBundle` from an already-built `RebornRuntime`; reuses the runtime's thread service / turn coordinator, product-auth services, and runtime-owned `EventStreamManager` projection stream unless a caller supplies a custom stream |
| `RebornProjectionServices` (in `src/projection.rs`) | Runtime-owned projection/event-stream composition; owns the single local-dev `EventStreamManager` and creates product-specific `ProjectionStream` adapters over it |
| `WebuiAuthenticator` trait | Host-supplied bearer-token verifier; returns `Option<UserId>` |
| `WebuiServeConfig { tenant_id, authenticator, max_body_bytes, allowed_origins, csp_header }` | Required config for `webui_v2_app`; no defaults that silently disable security |
| `webui_v2_app(bundle, config) -> Router` | Build the fully-composed axum `Router`. This is the seam between this product/API crate and host-owned HTTP ingress: tests drive it via `tower::ServiceExt::oneshot`; the `brassclaw serve` subcommand (follow-up PR) hands it to `axum::serve` from a host-owned listener |

### Middleware stack composed by `webui_v2_app`

Inbound order (outer → inner → handler):

1. `SetResponseHeaderLayer` — static security headers
   (`X-Content-Type-Options: nosniff`, `X-Frame-Options: DENY`, CSP).
2. `CorsLayer` — allow-origin from `config.allowed_origins`; empty list
   means fail-closed (no echoing attacker-supplied origin).
3. `CatchPanicLayer` — panic boundary, logs truncated detail.
4. **Outer `RequestBodyLimitLayer`** — `config.max_body_bytes` (64 MiB
   default). Defense in depth for paths that don't match any v2
   descriptor (e.g. axum's 404 fallback). v2 routes are additionally
   capped independently by the per-route limit below; ordinary chat and settings
   routes retain their smaller caps. Explicit smaller outer ceilings still apply.
5. **Descriptor-driven per-route body limit**
   (`webui_body_limit::enforce_body_limit`) — reads each route's
   `BodyLimitPolicy` from `brassclaw_webui_v2::webui_v2_routes()` and,
   when present, product-auth route descriptors at composition time and
   enforces it before auth runs (so an oversized payload never spends a
   bearer-validation step). Today: `create_thread`, product-auth OAuth
   start, manual-token setup/secret-submit, accounts list/select/recovery/
   refresh, and lifecycle cleanup — all 16 KiB; `send_message` 1 MiB;
   `cancel_run` and `resolve_gate` 4 KiB; `get_timeline`,
   `stream_events`, and product-auth OAuth callback `NoBody`.
   `BodyLimitPolicy` is an exhaustive `match`, so a new variant added
   upstream fails the build rather than silently disabling
   enforcement.
6. **WS same-origin enforcement** (`webui_ws_origin::enforce_websocket_origin`)
   — runs only on descriptors that declare a non-`NotApplicable`
   `WebSocketOriginPolicy`. The browser does not pre-flight WebSocket
   upgrades, so origin enforcement happens inline; absence or mismatch
   yields a `403` before the v2 handler executes the WS upgrade.
   `SameOriginRequired` (today's `stream_events_ws` descriptor)
   matches `Origin` against `Host`; `HostConfiguredAllowlist` /
   `LocalhostAllowed` are additional shapes future descriptors can
   opt into.
7. **Bearer auth + `?token=` shim** (`webui_serve::authenticate_request`)
   — `Authorization: Bearer <token>` for every route; `?token=` is
   honored ONLY on `GET /api/webchat/v2/threads/{id}/events` because
   the browser's `EventSource` cannot set headers. Mutations and
   timeline reads stay bearer-only. On success the middleware inserts
   a `WebUiAuthenticatedCaller` extension built from
   `config.tenant_id` plus the authenticator's `UserId`.
8. **Descriptor-driven per-route rate limit**
   (`webui_rate_limit::enforce_rate_limit`) — reads
   `brassclaw_webui_v2::webui_v2_routes()` plus mounted product-auth
   descriptors at composition time and enforces the declared
   `RateLimitPolicy` with a sliding window. Authenticated WebUI/product
   auth start routes use `RateLimitScope::PerCaller`; the public OAuth
   callback uses `RateLimitScope::PerIp` backed by host-injected
   `ConnectInfo<SocketAddr>`, never `X-Forwarded-For` / `X-Real-IP`.
   Composition fails closed if a future descriptor declares an unsupported
   scope.
9. `webui_v2_router(WebUiV2State::new(bundle.api))` — the v2
   handlers from `brassclaw_webui_v2` (create-thread, list-threads, delete-thread,
   send-message, get-timeline, stream-events SSE, stream-events WS,
   cancel-run, resolve-gate, setup-extension, list-automations).

### Product-auth routes

When `bundle.product_auth` is present, `webui_v2_app` also mounts the
Reborn-native product-auth surface:

- `POST /api/reborn/product-auth/oauth/start` is inside the existing
  bearer-auth layer. It derives `AuthProductScope` from the
  `WebUiAuthenticatedCaller` inserted by host composition, hashes raw
  state/PKCE once, rejects caller-supplied expiry beyond the route TTL,
  and creates an `AuthFlowRecord` through `AuthFlowManager::create_flow`.
  The response authorization URL is composed after flow creation so it can
  carry flow/callback metadata without serializing raw state or PKCE material.
  The route has a 16 KiB JSON body cap and per-caller rate limit in addition
  to the gateway-wide fallback cap. The browser cannot choose `AuthFlowKind` or
  `AuthContinuationRef`; this first route creates integration-credential
  setup flows with `AuthContinuationRef::SetupOnly`.
- `GET /api/reborn/product-auth/oauth/callback/{flow_id}` is a hosted
  callback route and is intentionally not behind WebUI bearer auth. It
  bounds the raw query string, reconstructs the scoped callback owner from
  host/callback metadata, hashes raw state/code/PKCE verifier material, and calls
  `RebornProductAuthServices` for flow preflight/callback handling. The route never
  exchanges provider tokens, activates extensions, resumes turns, or
  writes secrets directly. Its descriptor declares `NoBody` and a
  transport-peer-IP public callback rate limit.
- `POST /api/reborn/product-auth/manual-token/submit` is inside the
  same bearer-auth layer as OAuth start. It derives `AuthProductScope`
  from `WebUiAuthenticatedCaller`, validates the provider/account/token
  fields, creates a short-lived manual-token interaction with a
  `TurnGateResume` continuation, submits the raw token only to
  `RebornProductAuthServices`, and returns the resulting
  `credential_ref`. The browser must then call v2 `resolve_gate` with
  that `credential_ref`; raw token values never go through gate resolution.
  Setup, submit, and cleanup calls are timeout-bounded. On submit failure or timeout,
  preserve the original scoped interaction/flow/invocation and publication state;
  reconcile through the original manual-token path before continuing.
- Raw `state`, OAuth authorization codes, PKCE verifiers, provider
  token handles, provider bodies, and host paths must not be logged or
  serialized by the route. Responses use the sanitized product-auth
  success/error DTOs only.

`webui_route_match` is the shared matcher both the body-limit and
rate-limit middlewares consume so the two enforcers cannot drift on
which request belongs to which descriptor.

### Extension pairing routes

When Slack host-beta personal binding is configured, `webui_v2_app`
mounts `POST /api/webchat/v2/extensions/pairing/redeem` inside the same
bearer-auth layer as the native WebUI v2 extension routes. The request
body carries `{ channel, code }`; the route validates the channel server-side
and currently resolves the supported Slack channel aliases to the Slack
personal-binding pairing service. The browser must not call provider-specific
pairing paths directly.

When Slack host-beta channel routing is configured, `webui_v2_app` also mounts
`GET|PUT|DELETE /api/webchat/v2/channels/slack/routes` and
`GET|PUT /api/webchat/v2/channels/slack/allowed` inside the same bearer auth
layer. The low-level `routes` API accepts `channel_id` plus `subject_user_id`;
the WebUI v2 channel picker uses the admin-managed `allowed` API and supplies
only `channel_ids`; the host deterministically assigns each selected channel
its own tenant-scoped Slack channel subject before writing routes. Tenant,
adapter installation, and Slack team always come from host configuration. These
routes write to Slack host state so runtime assignments are durable and are
resolved before static TOML `channel_routes` fallback. In
admin-managed host-beta mode, new shared Slack conversations without a dynamic
or static channel route fail closed instead of falling back to the installation
default subject.

### Host-supplied public route mount (#4116 — SSO login surface)

`WebuiServeConfig::with_public_route_mount(PublicRouteMount)`
attaches a host-supplied `{ router, descriptors }` pair that is
merged into the composed app OUTSIDE the bearer-auth layer but
INSIDE the outer security-header / CORS / global-body-limit
stack. The seam exists for the WebChat v2 SSO login surface
shipped by
`brassclaw_reborn_webui_ingress::webui_v2_auth_router`, which
mounts `/auth/providers`, `/auth/login/{provider}`,
`/auth/callback/{provider}`, and `/auth/logout`. The browser must
reach those routes without a session (the whole point of login),
so they cannot live behind the bearer middleware; they still
inherit the same defense-in-depth headers and CORS allow-list as
every other response.

The mount's `descriptors` are folded into the SAME descriptor
list the v2 facade and the product-auth callback already use, so
the descriptor-driven per-route rate-limit and body-limit
middlewares apply to the host-supplied surface exactly like they
do to every other route — no side door. Today the SSO mount
declares its five routes as `LocalGateway`/`OAuthCallback` +
`IngressAuthPolicy::Public` + `RateLimitScope::PerIp` (60–120
req/min/IP, 60s window) + tight body limits, so a sustained
`/auth/login/*` flood is bounded by the same per-IP counter the
public OAuth callback uses.

This seam must NOT be used to re-introduce v1 `/auth/*` handlers
into the v2 listener; the only intended consumer is the
Reborn-native auth router. v1 gateway code remains untouched —
`src/channels/web/` keeps its own bearer/OAuth stack.

### Session transport decision (#4116)

The OAuth callback returns a short-lived, one-time login ticket to
the SPA via the URL query (`/v2?login_ticket=<ticket>`), not the
session bearer itself and not an `HttpOnly` cookie. The SPA
immediately POSTs that ticket to `/auth/session/exchange` and stores
the returned bearer in `sessionStorage`.
Rationale:

- **Matches the existing v2 SPA auth model.** `app/auth.js`
  already stores the bearer in `sessionStorage` and sends it as
  `Authorization: Bearer` on every API call; SSE / WS use the
  `?token=` query-string shim that the composition layer's bearer
  middleware accepts only on `GET /api/webchat/v2/threads/{id}/events`.
  Cookies would require a new auth path through the same middleware.
- **The bearer never appears in a redirect `Location` header.** A
  logged callback redirect can expose only the one-time ticket, not
  the long-lived bearer. Tickets are short-lived and consumed
  atomically by the exchange route. Composition also emits
  `Referrer-Policy: no-referrer` as defense in depth.
- **Logout actually revokes.** `POST /auth/logout` calls
  `SessionStore::revoke`; the regression in
  `crates/brassclaw_reborn_webui_ingress/tests/session_round_trip.rs`
  locks that a post-revoke bearer fails on `/api/webchat/v2/threads`.

This is a deliberate divergence from the v1 gateway, which sets a
`Set-Cookie: brassclaw_session=...; HttpOnly` on its OAuth
callback. v1 cookie code is NOT shared with the v2 listener.

### Entrypoint inventory (#3580)

Mapping of every v1 gateway entrypoint to its Reborn native-surface
counterpart. "v1-only" means the v2 facade does not yet expose this
shape and a future native-surface ticket owns the migration — these
rows are inventoried here, not implemented in the current PR.

| Concern | v1 entrypoint (under `src/channels/web/`) | v2 native counterpart | Status |
|---|---|---|---|
| Send message | `POST /api/chat/send` | `POST /api/webchat/v2/threads/{thread_id}/messages` | Mapped |
| Create thread | `POST /api/chat/thread/new` | `POST /api/webchat/v2/threads` | Mapped |
| List threads | `GET /api/chat/threads` | `GET /api/webchat/v2/threads` | Mapped |
| Delete thread | (none) | `DELETE /api/webchat/v2/threads/{thread_id}` | Mapped |
| Read history / timeline | `GET /api/chat/history` | `GET /api/webchat/v2/threads/{thread_id}/timeline` | Mapped |
| SSE stream | `GET /api/chat/events` | `GET /api/webchat/v2/threads/{thread_id}/events` | Mapped (incl. `?token=` shim) |
| WebSocket stream | `GET /api/chat/ws` | `GET /api/webchat/v2/threads/{tid}/ws` | Mapped |
| Cancel run | (engine v1 surface) | `POST /api/webchat/v2/threads/{tid}/runs/{run_id}/cancel` | Mapped |
| Resolve gate | `POST /api/chat/gate/resolve` | `POST /api/webchat/v2/threads/{tid}/runs/{run_id}/gates/{gate_ref}/resolve` | Mapped |
| Approval shim | `POST /api/chat/approval` | (Subsumed by `resolve_gate`) | Mapped |
| Auth-token / auth-cancel | `POST /api/chat/auth-{token,cancel}` | (Engine v1 compatibility shim; delete with v1) | v1-only (legacy) |
| Extensions registry/list/install/activate/remove/setup | `GET\|POST /api/extensions/*` | `GET /api/webchat/v2/extensions`, `GET /api/webchat/v2/extensions/registry`, `POST /api/webchat/v2/extensions/install`, `POST /api/webchat/v2/extensions/{package_id}/{activate,remove,setup}` | Mapped to lifecycle package refs and registry projections; setup projects credential requirements and product-auth OAuth start is mounted under the extension setup surface |
| LLM provider config | v1 settings/provider config surface | `GET /api/webchat/v2/llm/providers`, `POST /api/webchat/v2/llm/providers`, `POST /api/webchat/v2/llm/providers/{provider_id}/delete`, `POST /api/webchat/v2/llm/active`, `POST /api/webchat/v2/llm/{test-connection,list-models}` | Mapped for trusted operator-token deployments; left unmounted for multi-user authenticators until an admin role boundary exists |
| SSO login (Google) | `GET /auth/providers`, `GET /auth/login/{p}`, `GET /auth/callback/{p}`, `POST /auth/logout` | Same paths on the v2 listener via `brassclaw_reborn_webui_ingress::webui_v2_auth_router`, merged into `webui_v2_app` through [`WebuiServeConfig::with_public_route_mount`] (typed `{ router, descriptors }` so the per-route body-limit / rate-limit middleware applies) | Mapped (Google); GitHub + NEAR follow under #4116 |

### Security invariants on every "Mapped" row

- **Bearer / OIDC / cookie auth** — none of these are shared with v1's
  `auth_middleware`. The Reborn binary owns its own
  `WebuiAuthenticator` impl (env tokens, DB-backed sessions, OIDC,
  whatever the host wires) and supplies it via `WebuiServeConfig`.
- **Operator WebUI config** — the `/api/webchat/v2/llm/*` routes and
  Slack channel-route admin mutate operator-wide provider settings,
  secrets, or channel ownership. `webui_v2_app` only mounts them when
  the host authenticator opts into `allows_operator_webui_config`. Exact
  association-review/Q2 routes use the same operator surface. Every request,
  including HEAD served by a GET handler, calls `authenticate_operator` on its
  presented bearer. Composite authenticators delegate only to operator-capable
  branches; an ordinary SSO session never inherits the env-token authority.
- **`?token=` exception** — only `GET /api/webchat/v2/threads/{id}/events`;
  any other v2 route receiving a `?token=` query parameter ignores it
  and falls through to bearer-header check (so a stale referer link
  cannot authenticate a state change).
- **CORS** — `CorsLayer` allow-origin = `config.allowed_origins`. The
  Reborn `serve` subcommand should set this to the bound listener's
  same-origin URL set; an empty allowlist rejects every cross-origin
  preflight.
- **Body limit** — descriptor-driven per-route via
  `webui_body_limit::enforce_body_limit`. Caps come from
  `brassclaw_webui_v2::webui_v2_routes()`: `create_thread` 16 KiB,
  `send_message` 1 MiB, `cancel_run` / `resolve_gate` 4 KiB,
  `get_timeline` / `stream_events` `NoBody`. The outer
  `RequestBodyLimitLayer` at `config.max_body_bytes` (64 MiB default)
  is kept as defense in depth for paths that don't match any v2
  descriptor.
- **Rate limit** — descriptor-driven; the v2 crate declares mutation
  60/60, read 120/60, stream 30/60 per `(tenant, user)`. Reading and
  enforcing happens in `webui_rate_limit::build_rate_limit_state`.
- **Static security headers** — `nosniff`, `DENY`, CSP applied via
  outer `SetResponseHeaderLayer`s; default CSP is
  `default-src 'self'; object-src 'none'; frame-ancestors 'none';
  base-uri 'self'`.
- **Connection limit (SSE)** — bounded by `brassclaw_webui_v2`'s own
  `SseCapacity` (3 streams per `(tenant, user)`, 5-minute max stream
  lifetime). No WS surface to bound.
- **Caller construction** — `WebUiAuthenticatedCaller` is built from
  `config.tenant_id` (trusted host installation) plus the
  authenticator's verified `UserId`. The browser body cannot influence
  either field; matches the rule in
  `crates/brassclaw_product_workflow/CLAUDE.md`.

### What this composition deliberately does NOT do

Per Path A in `docs/reborn/how-to-port-channel-to-reborn.md`:

- No `ProductAdapter` wrapper around browser sessions.
- No fake `ExternalActorRef` / `ProtocolAuthEvidence` /
  `OutboundDeliverySink` / declared egress.
- No shared middleware with v1's `src/channels/web/` —
  `feat/webui-v2-gateway-composition-3580` deliberately keeps the v1
  binary untouched.

### How the standalone `brassclaw serve` consumes this

The `serve` subcommand builds a full local-dev `RebornRuntime`, wraps it in an
`Arc`, asks `build_webui_services(Arc::clone(&runtime), None)` for the WebUI bundle, and hands
the resulting router to the host-owned `brassclaw_reborn_webui_ingress`
listener lifecycle. The bundle's default projection stream is backed by
the runtime-owned durable event log plus `EventStreamManager`, so
`/events` and `/ws` no longer advertise routes that only return
`Unavailable`. In local-dev builds with `libsql` enabled, the log and
runtime state stores sit behind the composed local-dev root filesystem
(`reborn-local-dev.db` for durable records, `/projects` for workspace
files). Production durable retention/live fanout still belongs in the
host runtime/event-store follow-up rather than this composition facade.

```rust
// Inside a host-owned ingress crate / binary (NOT in this crate —
// `reborn_product_api_crates_do_not_bind_http_ingress` forbids
// product/API crates from owning server lifecycle).
let runtime = Arc::new(build_reborn_runtime(input).await?);
let bundle = build_webui_services(Arc::clone(&runtime), None).await?;
let config = WebuiServeConfig::new(
    TenantId::new(host_installation_tenant)?,
    Arc::new(MyHostAuthenticator::new(...)),
    same_origin_allowlist(bound_addr),
);
let app = webui_v2_app(bundle, config)?;
let listener = tokio::net::TcpListener::bind(addr).await?;
axum::serve(listener, app).with_graceful_shutdown(shutdown).await?;
```

### Tests

- `src/runtime.rs::tests::local_dev_runtime_webui_bundle_reuses_thread_and_turn_facades`
  — regression guard that the WebUI bundle reuses the runtime turn/thread
  facades.
- `src/projection.rs::tests::webui_event_stream_drains_run_status_projection_from_event_stream_manager`
  — regression guard that the WebUI projection stream drains the current
  run-status projection slice from a real `EventStreamManager` snapshot
  into product outbound envelopes.
- `src/projection.rs::tests::webui_event_stream_uses_request_actor_for_projection_scope`
  — regression guard that the WebUI projection adapter uses the facade
  request actor when selecting the runtime event stream, rather than a
  hidden runtime owner actor.
- `tests/webui_v2_serve.rs` — caller-level tests driving the composed
  `Router` through `tower::ServiceExt::oneshot`: bearer happy path,
  missing/invalid bearer 401, SSE `?token=`, timeline rejects `?token=`,
  security headers, CORS allow + reject, malformed-id rejection,
  rate-limit 429 after descriptor budget exhausted, per-caller
  rate-limit independence, descriptor-driven body-limit 413 on
  oversized mutation payload, in-budget mutation reaches facade, and
  NoBody policy rejecting a non-empty body on a read route.
- `src/webui_serve.rs::tests` — unit tests for `is_v2_sse_event_request`
  matcher and query-token extraction.
- `src/webui_route_match.rs::tests` — unit tests for the pattern
  parser and segment matcher shared by both descriptor-driven
  middlewares.
- `src/webui_rate_limit.rs::tests` — unit tests for the sliding-window
  policy resolver, a regression test that `build_rate_limit_state`
  accepts every descriptor returned by
  `brassclaw_webui_v2::webui_v2_routes()`, and
  `unsupported_scope_is_rejected_at_composition` locking the
  fail-closed branch for non-`PerCaller` scopes.
- `src/webui_body_limit.rs::tests` — composition-time tests that
  `build_body_limit_state` accepts every v2 descriptor and preserves
  the per-route caps (regression guard against silently widening the
  `send_message` cap or relaxing a `NoBody` policy).

### Extension manual setup ownership

The Extension manual adapter uses the existing high original-input owner and
typed Product facade prepare/raw/reference/cancel methods. Protected transport
passes through `RebornServicesApi`; generic lifecycle payloads reject secrets.
Keep the projected canonical Web invocation, per-requirement label, independent
original pair, exact first expiry and explicitly selected target. Metadata
recovery never chooses a current account or creates a replacement original;
filesystem projection repair requires the retained original interaction. Expired
metadata is not raw acceptance. Preserve native/FS publication and scope/CAS
checks, raw proof and reference-only continuation. This implementation's focused
checks do not establish full Extension/browser/K3 completion; use the status index.
