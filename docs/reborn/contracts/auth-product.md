# Reborn Product Auth Contract

- **Status:** contract and composition seam
- **Issue:** #3289 / #3810 / #3811 / #3812 / #3881 / #3882 / #3883 / #3884
- **Crate:** `crates/brassclaw_auth`
- **Composition:** `brassclaw_reborn_composition::RebornProductAuthServices`

---

## Purpose

Product-facing auth is the user/operator workflow for setting up, recovering,
selecting, refreshing, and cleaning up credentials for integrations,
providers, extensions, MCP servers, WASM tools/channels, and future identity
login flows.

This slice is contract-first. `brassclaw_auth` defines Reborn-native vocabulary,
traits, validation helpers, and fake services. `brassclaw_reborn_composition`
owns the production filesystem-backed adapter and factory wiring. #3811 adds a
Reborn composition seam, #3812 adds callback completion handling, #3881 mounts
the first Reborn-native OAuth start/callback HTTP routes through
`brassclaw_reborn_composition`, #3882 adds the composition-facing manual-token
secure-submit entrypoint, #3883 adds recovery/selection facade coverage, and
#3884 adds refresh/cleanup lifecycle contracts. It does not migrate production
extension setup routes, CLI/setup flows, a production refresh scheduler/HTTP
provider implementation, or runtime credential injection.

Behavior may remain compatible with legacy UX. Code paths must not mingle V1
components with Reborn components: V1 route handlers, pending maps, extension
manager authority, and V1 secret stores are inventory evidence only.

---

## Ownership Boundaries

| Boundary | Owns | Must not own |
| --- | --- | --- |
| `AuthFlowManager` | scoped flow records, callback consumption, terminal state | provider HTTP, extension activation, turn replay |
| `AuthInteractionService` | redacted auth-required projections and secure manual-token submit | secret persistence internals or model-visible token transport |
| `CredentialSetupService` | create/update accounts and own original refresh intent/result/publication through the selected durable backend | raw token encryption, provider HTTP or runtime injection |
| `CredentialAccountService` | account metadata, ownership, grants, status, redacted projections | raw access/refresh token material |
| `AuthProviderClient` | one-shot OAuth provider exchange/refresh vocabulary over host egress | product workflow or route state |
| `SecretCleanupService` | ownership-aware uninstall/deactivate cleanup reports | deleting reusable/shared accounts by default |

Low-level encrypted storage, leases, host-mediated HTTP credential injection,
approval interaction UI, and no-exposure enforcement remain owned by their
respective Reborn substrate contracts.

`RebornProductAuthServices` is the single composition bundle for the product
auth ports above. WebUI/setup/extension surfaces should call this bundle once
routes are migrated instead of reconstructing auth-flow stores, credential
stores, provider clients, or cleanup services locally.

Host-owned OAuth callback routes should parse and validate their HTTP input,
derive hashes for opaque state/code/verifier values, then call
`RebornProductAuthServices` for flow preflight/callback handling. The handler
claims the flow through `AuthFlowManager`, performs provider exchange through
`AuthProviderClient`, completes the auth flow through `AuthFlowManager`, and
dispatches an `AuthContinuationEvent` to the injected continuation dispatcher.
If continuation dispatch fails, the handler returns a sanitized retryable error
instead of reporting callback success; retrying an already-completed callback
may re-dispatch the typed continuation without re-exchanging provider code until
that dispatch is durably marked. After the continuation marker is stored,
callback replay returns the completed flow without dispatching again.
Callback route code must not activate extensions, resume turns, replay prompts,
or dispatch runtime work directly.

The first WebUI-mounted OAuth start route accepts only a provider authorization
endpoint shape, not a precomposed browser-owned provider URL. Host composition
must create the flow first, then return a sanitized authorization URL carrying
flow/callback metadata; raw state and PKCE verifier material stay hashed or
process-local and must not be serialized. Callback query parsing is bounded and
malformed fields fail closed before provider exchange.
Provider-specific routes may own additional provider URL construction when they
need host-only client metadata; the Google setup route builds the Google
authorization URL from configured Reborn product-auth client metadata and keeps
the static redirect URI aligned with the provider exchange client.

`brassclaw_product_workflow::ProductAuthTurnGateResumeDispatcher` is the
product-workflow bridge for `AuthContinuationRef::TurnGateResume`. It converts
that specific typed auth continuation into a `TurnCoordinator::resume_turn` call
using the canonical turn scope, actor, run id, and gate ref carried by the auth
event. It does not define auth state, credential vocabulary, or generic
continuation dispatch. Setup-only, lifecycle-activation, and product-action
continuations remain explicit non-turn cases for their owning handlers and must
not be performed inline by the OAuth callback route.

`brassclaw_product_workflow::AuthInteractionService` owns the product/WebUI
blocked-auth interaction loop from #3094. It reads auth-required gates from
scoped blocked run-state plus auth-flow records, returns redacted
adapter/UI-safe DTOs, and routes credential/callback/cancel decisions back
through `AuthFlowManager` and `TurnCoordinator` with the `BlockedAuthGate`
precondition. It consumes the auth-flow boundary here for auth gates; it must
not create a second credential-account or OAuth-flow model.
Only non-terminal auth-flow states are listed as pending interactions. Terminal
states such as `failed`, `completed`, `expired`, and `canceled` must not be
rendered as actionable auth gates.

Legacy web/CLI/channel auth UX may remain behavior-compatible during
migration, but Reborn paths should enter through `ProductWorkflow` or the
WebUI-facing `RebornServicesApi` facade. They must not call V1 pending maps,
V1 OAuth routes, extension-manager authority, or route-local credential state.
Dedicated HTTP route mounting for manual-token and OAuth callback transports
remains a host-composition concern around `RebornProductAuthServices`.

---

## Source Of Truth

Reborn product auth records are scoped by `AuthProductScope` plus opaque ids:

```text
AuthProductScope + AuthFlowId -> AuthFlowRecord
AuthProductScope + AuthInteractionId -> secure manual-token interaction
AuthProductScope + CredentialAccountId -> CredentialAccount
```

In-memory maps are allowed only as fakes, tests, or non-authoritative
accelerators. Production product authority must be durable Reborn state, not
V1 pending maps.

## Durable Production Slice (#4175)

Filesystem-backed product-auth records use the `brassclaw_auth` contract types
under the normal Reborn scoped filesystem substrate, rooted at the caller's
`/secrets/product-auth/{surface}` tree. Persistent filesystem composition uses
PostgreSQL-backed `ScopedFilesystem` and the existing `SecretStore`; it does not
use a libSQL runtime backend. SQLite/libSQL support is legacy import only.
Ordinary skills-db startup instead constructs the native `PgAuthProductServices`
with the factory's concrete PostgreSQL secret owner, as described by the current
implementation status. Neither path needs an injected in-memory fake or V1 facade.

The storage-home decision is deliberately **not** to make
`brassclaw_secrets::CredentialAccountStore` own product-auth UX records. Runtime
credential broker accounts and product-auth account records have different
semantics. Product-auth durable records store provider id, label, ownership,
owner extension, grants, status, provider scopes, and access/refresh secret
handles directly in filesystem JSON records; raw manual-token values and
provider token values are stored only through `SecretStore` and referenced by
handles.

Indexing is path-first for this slice:

```text
/secrets/.../product-auth/{surface}/flows/{flow_id}.json
/secrets/.../product-auth/{surface}/interactions/{interaction_id}.json
/secrets/.../product-auth/{surface}/accounts/{account_id}.json
```

Account lookup by provider/scope/extension/status is implemented by scoped
account listing plus in-memory filtering over redacted metadata. This keeps raw
secret values, host paths, and backend details out of query indexes while the
record volume is still small. If product-auth account volume grows, add
filesystem record indexes for provider/status/owner/grants without indexing
secret handles or raw token material.

OAuth callback custody is scoped by the original flow and complete explicit
request proof; see the original-callback section below. Callback-created accounts
use a deterministic account id derived from the flow id. A collision with an
unrelated existing account is a conflict, never implicit update authorization.
Bound reauthorization retains the exact account snapshot captured at flow creation.
Only an acknowledged new Dispatch may submit the code; Submitted/unknown and
already completed originals never authorize another exchange.

Google OAuth production config is resolved by host composition before provider
client construction. Injected `OAuthClientConfig` is the canonical production
source for client id, optional client secret, and redirect URI in this slice.
Legacy Google tool environment variables remain bootstrap compatibility for
older v1/v2 tool paths only until a Reborn settings-config resolver explicitly
adopts and documents them. Production startup rejects malformed OAuth config at
construction time through the typed `OAuthClientConfig` validators.

Before the first owned exchange, the mounted WebUI OAuth route still needs
its raw verifier from the process-local bounded cache or existing provider gate
store. General restart/replica-safe setup before that point requires the planned
host-owned encrypted verifier integration. After original admission/result custody,
reference-only read/reconciliation selects neither a verifier nor a current
provider: an empty route cache or removed client cannot authorize re-exchange or
hide an already retained result. This distinction does not certify general HA,
durable task recovery or the complete dedicated-auth setup cutover.

---

## Auth Flows

`AuthFlowRecord` tracks integration credential setup and future identity-login
flows:

```text
AuthFlowKind::{integration_credential, identity_login}
AuthFlowStatus::{pending, awaiting_user, callback_received, completing,
                 completed, failed, expired, canceled}
AuthChallenge::{oauth_url, manual_token_required, account_selection_required,
                setup_required, reauthorize_required}
AuthContinuationRef::{setup_only, lifecycle_activation, turn_gate_resume,
                     product_action_resume}
```

Rules:

- OAuth redirect challenges carry a validated HTTPS `OAuthAuthorizationUrl`.
- Browser-facing OAuth start routes must derive scope from authenticated
  host context and trusted installation defaults. They must not accept
  caller-supplied `AuthFlowKind` or `AuthContinuationRef`; route-specific
  code chooses the allowed flow kind and continuation.
- Durable records may store state/verifier/code hashes, ids, handles, and
  redacted metadata only.
- Raw OAuth state, authorization code, PKCE verifier, access token, refresh
  token, and provider response bodies must not be serialized or projected.
- The first mounted WebUI OAuth route keeps the raw PKCE verifier in a bounded,
  expiring process-local cache keyed by `AuthFlowId`, while the durable flow
  record stores only the verifier hash. This is a single-instance first-slice
  constraint: multi-replica or restart-surviving deployments must introduce a
  host-owned encrypted verifier store or equivalent sticky callback mechanism
  before treating the route as HA-safe.
- Public callbacks must validate and claim the scoped flow/state/provider/PKCE
  hash before exchanging raw code/verifier through non-serializable one-shot
  provider inputs and completing the flow.
- Callback completion emits typed continuations; callback routes must not
  directly activate extensions, resume turns, replay messages, or dispatch work.
- Terminal flows cannot be completed or canceled again.

---

## Credential Accounts

Product surfaces refer to `CredentialAccountId` and redacted account metadata,
not loose secret names.

Credential accounts carry:

```text
provider
label
status
ownership
owner_extension?
granted_extensions[]
access_secret?
access_expires_at?
refresh_secret?
ProviderScope[]
```

Statuses are `configured`, `inactive`, `missing`, `expired`, `refresh_failed`,
`revoked`, and `pending_setup`.

Ownership classes are `extension_owned`, `user_reusable`,
`shared_admin_managed`, and `system`.

Rules:

- `extension_owned` accounts require `owner_extension`.
- Model/tool requests may express provider/capability intent, but cannot invent
  or bind arbitrary account ids.
- Recovery projections return stable UI-safe states:
  `configured`, `setup_required`, `reauthorize_required`, and
  `account_selection_required`.
- Account-selection challenges and recovery projections carry redacted account
  projections, not loose account-id lists.
- Recovery reasons are stable categories only: missing accounts, pending setup,
  expired credentials, refresh failures, revoked credentials, inactive accounts,
  and ambiguous account choices. Empty authorized choices use the same public
  missing-account reason whether no accounts exist or only unauthorized accounts
  exist, so recovery projections do not reveal hidden account existence.
  Backend errors, provider response bodies, host paths, state tokens, secret
  names, leases, and raw tokens must not appear in recovery projections.
- If policy cannot choose a unique configured account, return
  `account_selection_required` instead of guessing.
- Explicit account choice must go through `select_configured_account`, which
  revalidates scope, provider, configured status, ownership, and requester
  grants before returning a redacted projection. A raw `CredentialAccountId` is
  never authority by itself.
- Account lookup and listing requests carry requester extension identity and
  apply the same ownership/grant filter before returning records or redacted
  projections.
- Admin/shared credentials must be explicit accounts/grants, not implicit
  `default` fallback authority.
- Account updates must name the target `CredentialAccountId` and preserve the
  existing ownership/grant authority. Matching label/provider/scope is not
  enough to replace handles or ownership.
- OAuth callback account updates must be bound to a pre-authorized
  `CredentialAccountUpdateBinding` on the flow before provider exchange
  completion.
- Account listing uses explicit limit/cursor pagination and returns only
  authorized redacted projections.
- Credential refresh must go through `CredentialAccountService::refresh_account`
  or `RebornProductAuthServices::refresh_credential_account`. Refresh requests
  revalidate scope, provider, account status, ownership, and requester grants;
  a refreshable account id is never authority by itself.
- Refresh is allowed only for recoverable/configured accounts that still carry
  refresh authority. Revoked, inactive, pending-setup, missing, cross-scope, or
  unauthorized accounts fail closed even if a stale refresh handle still exists.
- Refresh results project only redacted account metadata and stable recovery
  state. They must not expose raw provider error text, response bodies, host
  paths, access-token handles, refresh-token handles, or secret values.

### Issuer access lifetime

`access_expires_at` belongs to the exact access credential, not its refresh
token, setup flow, VM compute account or staging cleanup budget. Preserve a
supplied OAuth `expires_in` using checked arithmetic from a conservative
pre-request timestamp. Zero is expired; omission remains unknown. A supplied
null, wrong type or unrepresentable lifetime fails before secret publication.
[OAuth 2.0 section 5.1](https://www.rfc-editor.org/rfc/rfc6749#section-5.1)
defines the lifetime in seconds and numerical response values as JSON numbers;
the earlier pre-request origin is BrassClaw's conservative policy.

Raw account equality/snapshot references retain the stored deadline and status.
Clock passage never writes a fake account revision. Projections, recovery,
account choice, runtime selection and GSuite derive effective expiry when read;
revoked/inactive states keep their precedence. A legitimate refresh can renew an
expired access credential while its separate refresh authority remains valid.
New access-token output with omitted lifetime clears the old access deadline;
an omitted refresh-token rotation preserves the original refresh token.

The encrypted Secret owner authenticates each finite deadline with its exact
generation and checks it on lease issuance and consumption, including awaited
storage acknowledgements. Runtime staging carries that selected deadline through
final use alongside its independent original monotonic cleanup deadline. Cache
reuse and failed-injection restoration cannot restart either lifetime or replace
a later staged selection. Unknown historical records stay readable; a copied
account field or raw JSON token never becomes authenticated expiry or authority.
Technical expiry remains effective independently of discretionary token budgets.

Account status/recovery projections, runtime account selection, its final source
resolver and captured-task source resolution use Host API's checked wall-clock
conversion. The Auth convenience status/projection methods return a Result;
callers with an existing valid observation can use the pure `_at` methods.
`CredentialAccountObservation` retains one lazy observation for a metadata list
or selection decision, including an unavailable observation. When a Configured
account has a finite access deadline and the observation is unavailable, these
callers return a technical backend failure before returning its secret source;
they do not reinterpret that failure as missing credentials or request another
Auth flow. One candidate-list decision retains one observation. Non-expiring
accounts need no clock for this predicate, and revoked/inactive status keeps
its precedence. Capture still retains original account/generation metadata
independently of current eligibility; clock recovery never selects a newer head.
The Secret owner retains its independent final lease/consume expiry checks.


Already-returned refresh, callback, DCR registration and DCR cleanup reply metadata
can be retained without
a new wall-clock observation. In that case the existing last genuine
`updated_at` remains unchanged; no new result date is claimed. Identical replies
remain read-only and contradictory replies remain conflicts. This narrow result
retention neither admits another issuer call nor publishes an account or a DCR
challenge. DCR result retention can precede its separate checked expiry/cleanup
transition. Publication and decisions that require current expiry still require
their real checked observation, while the exact returned result remains available
for reconciliation without repeating issuer effects.

### Runtime Credential Consumers

Product-auth accounts are the account-selection and recovery authority for
runtime credential consumers; runtime lanes still consume only host-staged
secret material. Composition resolves this boundary as follows:

- GSuite first-party capabilities continue to choose a Google account
  dynamically through `CredentialAccountService` because the selected access
  secret is account-specific. Reborn composition stages that selected access
  secret through the host-runtime `InjectSecretOnce` obligation handler before
  first-party HTTP egress consumes the `StagedObligation`. GSuite should not
  publish static `runtime_credentials` declarations until a manifest credential
  handle can name a stable product-auth account binding without bypassing
  account selection, refresh, or recovery.
- GitHub first-party WASM starts as a manual-token product-auth provider. The
  manifest handle `github_token` is the runtime credential declaration; host
  composition maps that handle to an authorized configured GitHub account and
  stages that account's access secret for the declared `api.github.com`
  audience only.
- GSuite first-party handlers receive an explicit credential stager backed by
  host-runtime product-auth ports. Composition does not synthesize an
  `ExecutionContext`; host runtime owns the scoped one-shot secret handoff into
  `RuntimeCredentialSource::StagedObligation`.
- MCP HTTP/SSE auth is modeled as server-scoped product-auth account
  selection. A host-owned MCP server entry supplies the provider/server auth
  requirement; composition selects the account before building a runtime egress
  plan. MCP protocol code must not choose accounts.
- When multiple authorized accounts match a GitHub extension or MCP server,
  account selection returns `account_selection_required`. Consumers must not
  pick the first account as a fallback.
- Missing, expired, revoked, refresh-failed, inactive, unauthorized, or
  ambiguous credentials project typed auth recovery (`setup_required`,
  `reauthorize_required`, or `account_selection_required`) so product workflow
  can surface `AuthRequired` and resume the blocked turn. Non-recoverable
  backend failures return stable fail-closed errors.
- Refresh-on-use is provider-specific behind
  `CredentialAccountService::refresh_account` and provider clients. Runtime
  egress and MCP/WASM/first-party consumers must not implement generic token
  refresh or inspect provider token material.
- Header and query-param credential targets are the preferred first production
  targets. Path-placeholder targets are supported by host egress for
  compatibility, but consumers should use them only when an upstream protocol
  explicitly requires URL path placement.

---

## Manual Token Setup

Manual token values are submitted through secure secret interactions:

```text
request_secret_input -> AuthChallenge::manual_token_required
submit_manual_token  -> SecretSubmitResult { account_id, status, continuation }
```

Host-owned manual routes call
`RebornProductAuthServices::request_original_manual_token_setup` with the explicit
caller-retained interaction/flow identity, `submit_original_manual_token` for
every supplied raw token, and `continue_original_manual_token` for a separate
confirmed-reference action. The raw request is a non-serializable
`RebornManualTokenSubmitRequest` constructed after reading the dedicated secret
body. Routes must not pass manual-token material through chat commands,
model-visible messages, product projections, generic product DTOs or logs.
The setup request is also not a route DTO: host routes must construct its
`AuthProductScope` from authenticated caller/session context, and may attach a
pre-authorized `CredentialAccountUpdateBinding` when the secret submit is
intended to update an existing scoped account.

Rules:

- Raw token values must not enter model transcript, tool arguments, durable
  chat history, projections, debug output, or errors.
- Manual-token account updates must be bound to a pre-authorized account update
  binding before the challenge is minted.
- Cross-scope submit attempts must not consume another user's pending
  interaction.
- Empty, expired, malformed, or cross-scope submissions fail closed with stable
  errors.

---

### Caller-retained original setup and confirmed continuation

The high-level manual-flow owner now exposes `request_original_manual_token_flow`,
`submit_original_manual_token_flow` and `continue_original_manual_token_flow`.
`ManualTokenSetupIdentity` carries independent interaction/flow IDs chosen before
the first transport or write. These IDs are correlation, not secret proof or
authority. The facade exposes the corresponding original setup/submit/continue
operations and a redacted receipt with the actual retained status.

Native PostgreSQL creates the interaction/flow pair atomically; filesystem storage
retains the original interaction and reconciles its CAS-protected flow projection.
Both retain the first accepted expiry and prechallenge bound account snapshot.
Repeated setup verifies the full original scope/provider/label/continuation/binding
and returns the original pending or terminal state; it never extends expiry,
reselects a current account or resurrects cancellation. A mismatched pair fails
before credential publication. Independent arbitrary lower ports cannot claim
shared custody: their original-operation defaults remain unavailable.

The opt-in native `request_original_installed_manual_token_flow` operation is
under qualification. It accepts a server-selected existing `ExtensionInstallation`
and retains its exact tenant, installation, extension and generation in both
original metadata records. Initial setup and fresh private/account publication
take the existing installation store's same-transaction lifecycle fence before
Auth locks. A missing or mismatched half is a conflict, not unmanaged provenance.
Already confirmed raw/reference originals retain their historical result after
removal; they never republish an account or replay an effect. Other backends
refuse this new managed operation and filesystem readers must not silently
rewrite its native metadata without a fence. Existing historical/unmanaged
operations are outside this opt-in claim. The native public Extension manual
adapter selects this operation for new setup only, using the composed installation
owner and exact canonical credential declaration. Initial admission additionally
checks the selected manifest under the same transaction; an upgrade cannot join
a new requirement to a different installed package. Original recovery precedes
current package/installation selection. Missing native selection or unsupported
managed backend refuses without falling back to unpinned setup. OAuth/DCR writers
and tenant-wide public uninstall remain unconnected and require their own
connected acceptance. This wiring does not certify those broader paths.

Raw submission still proves the supplied original input. Reference continuation
accepts no token and requires an actual confirmed original publication and matching
completed flow; intent or selected metadata alone is insufficient. It resumes the
existing continuation without changing current account state. The native reader
requires a whole-flow original; this does not upgrade a lower account-only result.

The manual HTTP routes require strict nested
`identity: {interaction_id, flow_id}` and `invocation_id` before any setup write.
Optional thread/session fields are re-derived with the authenticated caller's
host scope; the caller cannot supply a tenant/user. Setup returns the original
pair, invocation, first expiry and actual state. Combined submit retains its
dedicated raw body but requires these same original identifiers. Secret-submit
always proves supplied raw data; `/continue` has a distinct token-free schema.
Unknown fields/malformed JSON produce sanitized errors rather than raw serde
diagnostics. Unknown replies/timeouts never trigger abandonment or replacement.

Chat stores only redacted original identity, invocation, provider/label and the
first acknowledged expiry in sessionStorage before transport. It retains these
across reload and unknown replies, fails before transport when storage cannot
retain the original, and fences late completion on gate/thread/cancel/unmount.
Raw entry and Continue saved setup are separate actions; a changed supplied token
cannot be skipped in favour of a cached account. Known terminal setup states are
displayed distinctly and disable raw/reference submission while leaving Cancel
available. Token text is passed unchanged or rejected by the existing ingress
validator, never silently trimmed. This does not claim raw secret persistence in
browser storage, general restart recovery or extension migration.

The extension setup consumer still needs original per-requirement transport and
prechallenge account selection through this owner. Its legacy setup operation
described below retains the narrower acknowledgement contract until migrated.
Native/browser acceptance applies only to its exact recorded source and fixtures;
the optional native read-model test without its explicit browser invocation is
not browser evidence.

Runtime assembly rebinds this same Auth facade's continuation dispatcher to its
final TurnCoordinator before exposing ingress. The standalone factory's earlier
substrate coordinator is not the runtime's run store. All Auth stores, original
custody, provider ports and registry references are preserved; completion resumes
the existing runtime run rather than seeking it in the earlier factory store.

### Original setup-flow creation acknowledgement

After the existing interaction port returns its original challenge, the setup
owner chooses one independent Flow ID before creating that flow. A failed
creation acknowledgement reads that exact ID and full original scope, kind,
provider, challenge/expiry, continuation, binding and hash layout. It neither
creates a replacement nor abandons the interaction while the write/read remains
unconfirmed. A foreign definition conflicts. Canceled, terminal or expired
readback cannot be presented as a new awaiting challenge. Native PG and generic
filesystem/port-backed callers use the same bounded coordinator; successful
creation needs no additional database read. Existing flow/interaction IDs are
never rewritten.

This is original readback within that setup operation, not transport-idempotent
creation before the first interaction acknowledgement or complete shared manual
publication custody. HTTP/coordinator errors and timeouts already preserve the
original interaction; they are not automatic abandonment requests. Missing/failed
readback stays an error with the original records available for their existing
reconciliation and cleanup owners; a missing row does not authorize deletion
after an uncertain write.

### Secret-owner snapshot/CAS prerequisite

All selected scoped SecretStore adapters expose authenticated encrypted-generation
reference, owner-side boolean material comparison and exact-generation conditional
write. An expected `None` guards absence; mismatched references produce no secret write and
uncertain errors still require original readback. PG uses its existing native
transaction owner; FS atomically checks the captured version and encrypted body,
including delete/recreate, rather than relying on a process-local lock.
Reference/comparison reads do not migrate legacy secret bytes or grant runtime
use. Existing expiry, scope and kernel checks remain independent.

This prerequisite does not turn mutable names into protected original input,
complete manual publication/retention, or pin a lease's generation through a wait.
Those remain in existing K3 step2/step4 and cannot be inferred from a nonempty
reference or a successful material comparison.

### Auth-record snapshot fences

Filesystem AuthProduct captures the record version and exact entry-body checksum
in the same read for account, flow, interaction and refresh-action records. Every
conditional writer carries that original snapshot to the existing atomic
`VersionAndBody` precondition. Re-reading a current version does not replace the
captured body identity; a physical delete/recreate can reuse a version. New
records still use absence. `Any` and version-only writes are rejected, body/version
mismatch is a conflict and unsupported backends remain unavailable without a
weaker retry. No extra read or new store is needed for the final backend check.

CAS-only callback decisions additionally retain the selected account body identity.
Their final account write commits the existing receipt in the same entry. A
historical decision without that body identity can finish from an already present
matching account receipt, without rewriting the account. Without that receipt its
publication stays visibly unresolved/conflicting; do not infer an old snapshot
from the current account or silently downgrade to version-only CAS. The existing
controlled-upgrade owner must drain/reconcile such old pending decisions before
cutover, preserving unresolved evidence for its documented recovery procedure.
This compatibility boundary does not certify the complete upgrade/recovery plan.
See the current status index for actual qualification; source declarations alone
are not runtime acceptance or full manual-token/browser publication.

## OAuth Provider Exchange

Provider exchange uses `AuthProviderClient` and one-shot request types:

```text
OAuthProviderCallbackRequest {
  raw authorization_code,
  authorization_code_hash,
  raw pkce_verifier,
  pkce_verifier_hash,
  provider,
  account_label,
  ProviderScope[]
}

OAuthProviderRefreshRequest {
  refresh_id,
  scope,
  provider,
  account_id,
  refresh_secret,
  ProviderScope[]
}
```

The request types are intentionally not serializable. Exchange/refresh results
are safe to store because they contain only hashes, handles, ids, scopes, and
redacted metadata.

`AuthProviderClient::prepare_refresh` separately returns
`OAuthProviderRefreshPreparation`: deterministic token destinations plus
`OAuthRefreshSource { scope, handle, record_reference }`. The reference identifies
one authenticated encrypted source generation; preparation issues no lease and
contacts no issuer. It is neither a raw token nor an authorization grant.

The existing durable `CredentialRefreshAction` retains this exact source alongside
its original account/destinations, and source equality belongs to `same_intent`.
The winning admission reconstructs provider input and preparation from its stored
action, never today's handle value. Native PG/record-filesystem owners authenticate
the offered source before a new dispatch intent. That check does not make separate
CAS records atomic: the Host still uses `lease_once_if_record_reference` and the
store's consume-time generation/revocation/expiry validation before issuer HTTP.
A replacement, including equal plaintext written as a new encrypted generation,
cannot silently substitute for the selected input.

Legacy actions without the optional source stay readable and reconcilable. They
cannot acquire new dispatch input from current configuration or material. Original
readback after loss of an acknowledgement uses the same intent/result; unavailable
or deleted current material does not create another issuer request. Provider errors
remain unresolved unless the actual outcome has a separate valid classification;
a missing/stale-source error is not a general no-effect proof or retry permission.
Current kernel/technical checks remain independent of this retained metadata.

Production implementations route provider HTTP through Reborn network/egress
policy and return sanitized errors. One provider dispatch makes one submitted
request; the shared HTTP transport disables protocol-NACK resends. Any later
eligible retry belongs to the explicitly accounted caller under the failure
contract. A timeout, HTTP failure, parse error or cancellation does not prove no
issuer effect and cannot silently repeat a refresh. Existing route rate policy
is independent of original outcome custody. Refresh implementations must never log raw
refresh tokens, access tokens, provider response bodies, authorization codes,
PKCE verifiers, or backend secret handles; provider diagnostics must be mapped
to stable categories before they reach route responses, projections, traces, or
audit logs.

Refresh writes must be stale-safe. A production account store should use an
optimistic version, token generation, refresh-handle equality check, or an
equivalent compare-and-swap guard so a late refresh response cannot overwrite
newer credentials. Similarly, a failed refresh should mark an account
`refresh_failed` only if the account is still in the same pre-refresh
generation that initiated the provider call.

### Original callback intent, result and account publication

`AuthProviderClient::prepare_callback` purely selects the actual token destinations.
`OAuthCallbackOriginal` binds scope, flow/provider, state/code/PKCE hashes, label
and requested scopes. The facade and actual provider validate raw code/verifier
against those hashes before effects. A reference-only retry contains explicit
metadata and code/state hashes; it does not reload the automatically selected
raw verifier. Changed explicit payload conflicts before another dispatch.

The existing `AuthFlowManager` owns coherent original reads, the single admitted
Dispatch, retained outcome and original reconciliation. A private backward-readable
flow envelope keeps initial bound account metadata and callback custody; public
`AuthFlowRecord` stays hash-only. Bound account selection is never repaired by
reading latest after flow creation. Legacy missing proof remains missing, without
implicit success, account substitution or issuer replay; controlled compatibility
and upgrades retain their separate K6 ownership.

Returned metadata is durable before account publication. Validate exact provider,
hashes, label, destination handles, optional returned account ID and coverage of
requested scopes. Unusable/unknown returns retain accountable metadata but cannot
publish success. PG finalizes account/flow/receipt in one existing transaction.
The actual filesystem backends provide single-record CAS, not multi-key StorageTxn.
Their flow CAS selects an irreversible local publication decision; the account
CAS commits the matching final receipt alongside the account and existing refresh
journals. All account writers preserve both journals. Original reconciliation
finishes that same decision and flow; uncertain writes never cause a new issuer
call or blind token deletion. Reauthorization retains old outputs for their
existing retention/cleanup owners.

Cancellation wins before the filesystem publication decision. After that commit
point, cancellation first reconciles it and reports terminal or pending/error;
it cannot acknowledge Canceled while the selected account write may still occur.
Expiry is checked at that original decision, not restarted on recovery. Ordinary
status/failure/denial writers cannot overwrite the decision. A later account edit
fences the original account CAS; a matching retained receipt still proves a prior
publication without overwriting that edit.

Malformed, foreign-state or pre-effect callback errors preserve the verifier of
an otherwise pending flow. Error cleanup first reads the same durable flow,
checks full scope/ID, the constant-time state hash and OAuth challenge kind, and
removes the cached verifier only for a terminal status. A read failure stays a
visible error; it never grants cleanup authority. Verified success still releases
its cached verifier, and original success readback needs neither cache nor provider.

Only verified Completed callback state may dispatch a success continuation or
render completion HTML. Denied/failed/unknown outcomes cannot broadcast completion
or close the browser window as success. Actual continuation delivery retains its
existing flow-ID idempotency contract. Safe facade errors preserve a conflict
disposition (`conflict: true`, nonretryable, HTTP409), without exposing backend
reasons or the original payload. Old serialized errors default to no conflict;
ordinary error JSON remains unchanged. A technical unavailability stays distinct.

This describes the connected implementation boundary, not a release, real issuer,
cross-platform, full recovery or complete K3 acceptance. Use the current index and
its exact scoped validation records for observed support.

### Original refresh intent, result and account publication

A deliberate `CredentialRefreshRequest` has a typed UUID `id`; a transport retry
keeps that original. The public accounts/refresh DTO requires `refresh_id` in
addition to its existing explicit invocation/account/provider context. Reusing
one scoped original with a changed account, provider or requester conflicts.
`AuthProviderClient::prepare_refresh` computes actual action-specific token
storage destinations without issuer I/O; execute uses those same destinations.

The existing `CredentialSetupService` owns four refresh boundaries: read original,
begin once, complete the returned outcome and reconcile the original. Admission
persists original scope/request/account snapshot and prepared destinations before
any possible issuer submission. Independent coordinators cannot claim a second
dispatch; a new action id cannot bypass an unresolved effect on the same refresh
credential. A differently authorized credential remains a distinct grant.

Completion first durably retains the exact normalized returned metadata. Account
publication then checks the original snapshot and atomically retains the final
account plus its applied/superseded receipt. A failed final write leaves the
returned outcome available to original-only reconciliation after restart; it
never requires another issuer call. PG uses the existing AuthProduct owner with
normalized refresh records and final transactional account/receipt publication.
CAS filesystem storage uses original intent/result records plus a backward-readable
account envelope. The result record alone never certifies account publication;
the final account/receipt shares one record CAS, preserved by every account writer.
These extend existing owners, not the provider catalogue or a second auth runner.

`CredentialRefreshReport.original` exposes only safe original IDs, outcome and
publication categories, optional stable error and an exact published-account
metadata reference. It contains no secret handles or raw provider response. That
reference is not an auth grant. `refreshed` requires the confirmed original and
current account to match; a later edit remains visible without rewriting the old
receipt. Unknown submission, malformed returned handles and stale completion
cannot publish a foreign credential. Omitted refresh rotation preserves the old
refresh handle. Recovery lookup errors propagate without replaying the issuer.
GSuite binds refresh to its active operation, keeps the account's storage scope
and validates the exact confirmed receipt/snapshot before retrying resource egress.

The native PostgreSQL composition attaches its trusted original owner to that
same shared account service, including factory consumers. It captures the actual
refresh source/client/input, prepared request, acknowledged final host request
and complete issuer return under encrypted originals in the existing journal.
No database transaction spans issuer I/O. Issued access/rotated refresh/client
generations, account/action and encrypted publication receipt commit together;
uncertain commit recovery reads the original without another POST. Request
invocation scope and the account's retained credential scope remain distinct.
Only the transient invocation id may differ for that account comparison; tenant,
user, agent, project, thread, session and product surface remain exact. The saved
refresh original still verifies the complete request scope, while publication
retains the exact captured account scope and snapshot.
The attached backend owner authenticates the refresh-specific account lookup
against that rule plus the provider and extension grants. Recovery then uses the
authenticated account's retained location. Ordinary account lookup and recovery
ports retain their exact scope contract; an owner error never falls back to them.
Google client succession authenticates its original chain. A DCR ordinary client
copy requires the exact canonical encrypted callback or refresh publication for
that token/client generation pair; names and plaintext index entries are only
candidates. Original retries do not adopt current client configuration. Missing
HTTP returns remain unconfirmed, malformed returns retain an unknown outcome,
and removal fences new outputs while keeping already admitted replies attributable.
Legacy/custom/filesystem refresh keeps its own existing contract. These source
boundaries require scoped runtime acceptance and do not close private settlement
or implement the public tenant-wide uninstall hook.

Manual-token secret/account/interaction/flow custody, remaining owned partial-
artifact cleanup disposition, issuer expiry through final staged injection,
typed DB-owned dedicated setup/original grant and actual Codex rotating-session
migration remain separate remaining K3 steps. The callback boundary above and
scoped refresh acceptance do not establish full auth/deployment completion; use
[the implementation index](../../implementation-status.md).

The composition root may expose an in-memory product-auth bundle only for
local-dev/testing. Production profiles must receive durable Reborn-native auth
services explicitly; they must not fall back to V1 pending maps, V1 route
state, or V1 secret stores as product authority.

---

## Cleanup

Cleanup is ownership-aware:

| Event | Extension-owned account | User reusable/shared account |
| --- | --- | --- |
| `deactivate` | retain account metadata, remove active visibility/grants | remove extension grant/visibility only |
| `uninstall` | revoke/delete/tombstone owned account and grants | keep account, remove extension grant/visibility |

Reports contain account ids and stable quarantine categories only, never secret
handles or backend detail strings. If a revoke, grant removal, tombstone, or
backend cleanup step cannot be completed safely, the report must quarantine the
affected account id and leave account metadata/grants unchanged rather than
pretending cleanup succeeded.

---

## Product Facing HTTP Surfaces (#4201)

The Reborn composition mounts host-owned HTTP routes that enter
`RebornProductAuthServices` (see
`crates/brassclaw_reborn_composition/src/product_auth_serve/mod.rs`). All mutation
routes share the same `LocalGateway` + `BearerToken` + per-caller body and
rate-limit posture as the original `oauth/start` route and derive
`AuthProductScope` from the authenticated caller, never from caller-supplied
tenant/user fields.

| Method | Path | Purpose |
| --- | --- | --- |
| `POST` | `/api/reborn/product-auth/oauth/start` | Open an OAuth setup flow; returns redacted authorization URL + invocation scope. |
| `GET`  | `/api/reborn/product-auth/oauth/callback/{flow_id}` | Public OAuth callback; validates scope/state hash before any product effect. |
| `POST` | `/api/reborn/product-auth/oauth/google/start` | Create/read the original Google setup with explicit flow/invocation IDs; returns original metadata and an eligible PKCE/offline-consent URL, or a null URL for terminal/elapsed originals. |
| `GET`  | `/api/reborn/product-auth/oauth/google/callback` | Public static Google OAuth callback; resolves flow/scope from auth-owned encoded state, validates the durable state hash/PKCE claim, and completes through `RebornProductAuthServices`. |
| `POST` | `/api/reborn/product-auth/manual-token/submit` | Combined dedicated raw setup/submit; explicit original pair and invocation required. |
| `POST` | `/api/reborn/product-auth/manual-token/setup` | Create/read the original pair; returns identity, invocation, first expiry and actual status. |
| `POST` | `/api/reborn/product-auth/manual-token/secret-submit` | Prove supplied raw token against the exact original pair/invocation; return redacted completion. |
| `POST` | `/api/reborn/product-auth/manual-token/continue` | Confirm and resume the original completed publication by pair/invocation; accepts no token. |
| `POST` | `/api/reborn/product-auth/accounts/list` | List redacted credential account projections for a provider. |
| `POST` | `/api/reborn/product-auth/accounts/select` | Select a single configured account by id; returns its redacted projection. |
| `POST` | `/api/reborn/product-auth/accounts/recovery` | Project the stable recovery state for a provider (configured / setup_required / reauthorize_required / account_selection_required). |
| `POST` | `/api/reborn/product-auth/accounts/refresh` | Refresh / reauthorize an account; returns `CredentialRefreshReport` + projected recovery state. |
| `POST` | `/api/reborn/product-auth/lifecycle/cleanup` | Apply ownership-aware deactivate/uninstall cleanup for an extension; returns a redacted `SecretCleanupReport`. |

Rules:

- Raw manual-token material crosses only the dedicated `secret-submit` or
  combined `submit` body. Setup/reference continuation accepts none. The raw token
  never enters tool arguments, model transcript, durable chat history, projections,
  debug output or errors; only redacted completion/failure crosses the boundary.
- All manual operations retain the same independent interaction/flow pair and
  invocation chosen before the first request. Reference continuation is not an
  implicit fallback for changed/missing raw proof or an unavailable original.
- Google OAuth setup is configured in the Reborn host process from env-only
  values: `BRASSCLAW_REBORN_GOOGLE_CLIENT_ID`,
  `BRASSCLAW_REBORN_GOOGLE_OAUTH_REDIRECT_URI`, optional
  `BRASSCLAW_REBORN_GOOGLE_CLIENT_SECRET`, and optional
  `BRASSCLAW_REBORN_GOOGLE_HOSTED_DOMAIN_HINT`. For bootstrap compatibility, Reborn
  also accepts `GOOGLE_CLIENT_ID`, `GOOGLE_OAUTH_REDIRECT_URI`,
  `GOOGLE_CLIENT_SECRET`, and `GOOGLE_ALLOWED_HD` as a hosted-domain hint when
  the redirect URI opt-in is present. The hint only adds Google's `hd=`
  authorization parameter; product-auth setup does not treat it as a server-side
  domain allowlist. The redirect URI must match the static Google callback route
  exposed by the WebUI listener.
- The dedicated Google start requires the independent `flow_id` and
  `invocation_id` selected before the first request, plus the original explicit
  label, scopes and expiry. A transport repeat reads that same original;
  changed explicit input conflicts. The native original retains the first
  complete client configuration and PKCE in the encrypted host owner. Public
  route metadata alone is insufficient; recovery/callback never substitute a
  later client configuration or require the process-local verifier cache.
  Generic raw `oauth/start` rejects Google; its non-Google compatibility path
  still uses the bounded local cache and is not restart qualification.
- Google start projects `terminal` and `expired` separately from the actual
  persisted `status`. For a completed, canceled, failed or elapsed original,
  `authorization_url` is null. An elapsed projection does not rewrite the stored
  status to Expired. Return original IDs/expiry rather than inventing a challenge
  or silently creating a replacement flow. Deliberate new authorization uses new
  original IDs. Historical metadata lacking private client bytes remains readable
  but cannot dispatch with today's client.
- Native installed Extension Google setup selects the unique canonical usage
  and actual installation before first private preparation. Its
  `oauth-setup-original/2` context retains tenant, installation ID, generation,
  extension and manifest hash in the exact definition. The existing native
  Auth/Secret owner writes the encrypted client/PKCE original and complete flow
  in one transaction under that installation's generation/manifest fence.
  Original recovery precedes current selection. Historical `/1` contexts keep
  their exact absent field and original meaning; absence proves no unmanaged
  provenance. A browser cannot provide installation authority.
  Managed callback admission and final account/flow publication take the same
  generation fence before flow/account locks. Returned outcome metadata is
  recorded before final publication, so removal can block publication without
  discarding the original or granting a second issuer call. This connected
  candidate requires its native transaction and public-caller acceptance; it
  does not establish DCR/non-Google/refresh installation binding, closure of
  every late issuer material, public irreversible uninstall, browser-retained
  pre-admission selection or complete guided Auth retry.
- Native installed Extension DCR setup uses that same captured installation
  identity in `dcr-registration-preparation/3`. Historical `/1` and `/2`
  contexts retain their exact shape and meaning. The safe candidate contains
  no invented encrypted-generation reference. The existing native owner writes
  the first private preparation and complete flow together, fencing the selected
  generation and initial manifest. New registration admission takes the same
  generation fence before the sole durable dispatch claim; unknown claim
  acknowledgement never permits another registration POST.
  Returned registration material/outcomes remain retainable after removal.
  New private PKCE/client outputs, retained aliases and Ready challenge commit
  together under the installation/flow locks. Callback admission and final
  account publication use the same selected generation. Completed originals
  remain readable after removal; selection grants no ownership or permission.
  Filesystem owners refuse new installed DCR dispatch/publication rather than
  treating missing support as unmanaged authority. This candidate needs native
  transaction and caller acceptance. It does not close TurnGate/default setup,
  other providers/refresh/generic late writers, public irreversible uninstall,
  browser-retained pre-admission selection or natural guided Auth continuation.
- The native Google/DCR TurnGate candidate uses the same first-original owners.
  A new gate requires the complete captured runtime credential declaration;
  provider, requester and ordered scopes must agree with that declaration and
  a unique canonical installation usage. Capture the previous requirement
  selection before private preparation, then lock the selected generation and
  initial manifest in the existing atomic publication. The actual factory flow
  manager must match its sealed native owner. Gate expiry still comes from the
  acknowledged GateDefault policy and the continuation remains TurnGateResume.
  Recover original flows/private preparations before any current installation
  or account lookup, including after removal starts. Compare retained usage
  correlation without backfilling historical absent metadata. Missing usage on
  a fresh native gate fails closed. This candidate needs native blocked-run and
  transaction acceptance; it does not establish a natural VM Auth wait/resume,
  all historical writers, generic refresh, managed filesystem support or public
  irreversible uninstall. No transaction spans issuer I/O.
- All routes project only adapter-safe DTOs (`CredentialAccountProjection`,
  `CredentialAccountListPage`, `CredentialRecoveryProjection`,
  `CredentialRefreshReport`, `SecretCleanupReport`). Raw secret handles,
  backend error strings, and host paths must not be projected.
- These routes are an explicit exemption from the "everything goes through
  tools" `ToolDispatcher::dispatch()` invariant. Product-auth HTTP is a
  host-owned auth/secret-ingress boundary: credential setup, secure
  secret-submit, recovery, refresh, and lifecycle cleanup are not in-turn
  tool calls and must not surface raw secrets through the model-visible tool
  dispatch path. Routes still derive scope from authenticated caller context
  and enter `RebornProductAuthServices`.

---

### Extension manual originals — connected implementation under validation

Extension credential management uses the same high manual-input owner through
`RebornServicesApi`, not generic lifecycle JSON or a new credential registry.
The projection exposes the canonical Web invocation and a distinct label for
each manual requirement. Retain the independent interaction/flow pair before the
first transport. Dedicated protected routes under
`/api/webchat/v2/extensions/{package_id}/setup/manual-token/` provide `setup`,
`secret-submit`, `continue` and `cancel`. Only `secret-submit` accepts raw input;
its body and product handoff have no serializable/debug-visible raw field.
The generic setup payload accepts only typed nonsecret fields and rejects old
`secrets` payloads; unimplemented fields cannot report a successful write.

The first setup explicitly selects New or an existing account ID. Existing
accounts must pass current scope/provider/requester checks before creation.
Repeated setup recovers the exact original prechallenge binding and first expiry,
not today's selected account. Recovery creates no original; the filesystem owner
may repair a proven retained interaction's flow projection. Metadata can report
expiration without granting raw acceptance; existing dispatch/publication expiry
checks remain binding. Raw proof, confirmed-reference continuation and explicit
cancellation stay separate. A cancellation racing publication reports the actual
state rather than claiming a completed effect was canceled.

The Extension dialog stores only redacted correlation/target metadata in the same
browser persistence algorithm used by Chat. It keeps each requirement separate,
fences late/context-switched responses, does not cache raw mutation variables,
and permits replacing a terminal original pointer only through an explicit new
setup action. Closing the dialog does not cancel the original. Current source
and focused controller checks are not native HTTP/browser acceptance; consult
the implementation index for the remaining K3 acceptance scope.

## V1 Behavior Inventory

| Product behavior | V1 evidence path | Reborn owner | First-slice status |
| --- | --- | --- | --- |
| Extension/provider OAuth start | `src/extensions/manager.rs`, `src/auth/mod.rs` | `AuthFlowManager`, `CredentialSetupService`, `AuthProviderClient` | Reborn-native route mounted in composition; production provider wiring deferred |
| Hosted OAuth callback | `src/channels/web/features/oauth/mod.rs` | `RebornProductAuthServices::handle_oauth_callback`, `ProductAuthTurnGateResumeDispatcher` for turn-gate resume continuations | Reborn-native route mounted in composition; production provider wiring deferred |
| Local OAuth callback | `src/extensions/manager.rs`, `src/auth/oauth.rs` | `AuthFlowManager`, `AuthProviderClient` | Inventory only |
| Manual token entry from chat | `src/agent/agent_loop.rs`, `src/agent/thread_ops.rs` | `AuthInteractionService` secure submit via `RebornProductAuthServices::{request_manual_token_setup,submit_manual_token}` | Reborn facade ready; route migration deferred |
| Engine/gate auth credential submit | `src/bridge/router.rs` | `AuthInteractionService`, `CredentialSetupService`, typed continuation | Contracted; migration deferred |
| Extension/channel setup token storage | `src/extensions/manager.rs` | `CredentialSetupService`, `CredentialAccountService` | Contracted; migration deferred |
| MCP OAuth/DCR/discovery/refresh | `src/tools/mcp/auth.rs` | `AuthFlowManager`, `AuthProviderClient`, `CredentialAccountService` | Inventory only |
| HTTP credential injection | `src/tools/builtin/http.rs`, `brassclaw_network::http_egress::credential_injector` | Secret broker/session and host-mediated egress | Out of scope for first slice |
| Token refresh before use | `src/auth/mod.rs` | broker/session/pre-injection behavior with status projection | Status vocabulary contracted |
| Admin secrets UI | `src/channels/web/handlers/secrets.rs` | `CredentialAccountService` plus secret repository/broker | Inventory only |
| Model-facing secret tools | `src/tools/builtin/secrets_tools.rs` | redacted account projections and authorized management actions | Inventory only |
| Setup wizard credential entry | `src/setup/wizard.rs` | setup/admin surface over `CredentialSetupService` | Inventory only |
| Extension uninstall/deactivate cleanup | `src/extensions/manager.rs` | `SecretCleanupService` | Contracted with fake tests |

---

## First-Slice Tests

`brassclaw_auth` contract tests cover:

- OAuth start, provider exchange, callback success, callback replay, stale,
  canceled, malformed, denied, and cross-scope callback behavior;
- secure manual-token submit, bound account update, cross-scope denial, empty
  input, expiry, and debug redaction;
- composition-facade manual-token request/submit, stale/duplicate/malformed
  failures, bound account update, sanitized backend/canceled errors, and no
  raw-token exposure in debug output, serialized responses/errors, or account
  projections;
- missing, refresh-failed, single-account, and multi-account selection states;
- credential recovery states for configured, missing, pending setup, inactive,
  expired, refresh-failed, revoked, ambiguous, and hidden unauthorized accounts;
- explicit account-choice validation plus lookup, listing, extension-owned, and
  shared-admin grant filtering;
- refresh success/failure, terminal-status rejection, stale concurrent refresh
  guards, request redaction, and scope/provider/grant revalidation;
- extension-owned owner validation, deactivate/uninstall cleanup behavior, and
  cleanup quarantine reporting;
- serde validation for newtypes and snake_case wire enums;
- serialization checks proving raw code/verifier/token material is absent.

---

## AuthPromptView v2 enrichment (issue #4112)

`AuthPromptView` in `crates/brassclaw_product_adapters/src/outbound.rs` carries
five new optional fields added in #4112 for WebUI v2 OAuth/PAT rendering:

| Field | Type | Present when |
|---|---|---|
| `challenge_kind` | `"oauth_url" \| "manual_token" \| "other"` | Projection finds a matching auth-flow record, or a blocked turn carries exactly one runtime credential auth requirement |
| `provider` | `string` | Same as above |
| `account_label` | `string \| null` | `ManualToken` challenge only |
| `authorization_url` | `string \| null` | `OAuthUrl` challenge only |
| `expires_at` | RFC-3339 string or `null` | When the flow has a bounded TTL |

All fields are `#[serde(default, skip_serializing_if = "Option::is_none")]`.
**Existing serialised rows without these fields round-trip safely** — they
deserialise as `None` on both ends. V1 channels that persist or replay
`AuthPromptView` are unaffected.

When no auth-flow record exists, WebUI v2 projection may still render a
manual-token prompt from a single host-runtime credential auth requirement. That
fallback exposes only the provider id and account label needed to route secure
manual-token submit; raw token values still cross only the dedicated
secret-submit route.

### Redaction invariant

`authorization_url` is the opaque IDP authorization URL already surfaced in
the legacy `AppEvent::OnboardingState.auth_url` field. It is safe to render
in the browser. **None of the following ever appear in this view:**
PKCE verifier, opaque state, client secret, auth code, access token, refresh
token, `interaction_id`.

### WebUI v2 consumer contract

`gates.js::gateFromEvent` reads these fields into the gate object:
- `challengeKind` ← `prompt.challenge_kind || "manual_token"` (fallback)
- `authorizationUrl` ← `prompt.authorization_url || null`
- `expiresAt` ← `prompt.expires_at || null`

`chat.js` dispatches by `challengeKind`:
- `"oauth_url"` → `AuthOauthCard` (new in #4112; opens IDP URL in a new tab)
- `"manual_token"` → `AuthTokenCard` (existing manual-token form; also used for
  legacy prompts that omit `challenge_kind`)
- `"other"` or any explicit unknown value → `AuthGenericCard`

### Wire-shape tests

`crates/brassclaw_reborn_composition/tests/webui_v2_product_auth_4201.rs`
covers:
- Serialisation of the new optional fields when present.
- Omission of all new fields when absent (backward-compat check).
- Round-trip deserialisation of legacy rows without any new fields.
- `challenge_for_gate` returns an `AuthChallengeView` for a seeded OAuth flow.
- `challenge_for_gate` returns `None` for mismatched owner/scope/run/gate refs
  or terminal flows.
- `as_auth_challenge_provider` returns `None` when no flow record source.

### Manual submission: error and timeout custody

The HTTP combined/split submit routes preserve the existing interaction on invalid
input, backend error and timeout. An absent acknowledgement is not a cancellation
request. The legacy shared completion coordinator propagates an unconfirmed flow completion
without canceling the flow or revoking its acknowledged account. Explicit operator abandonment remains a separate action.
The ordinary PostgreSQL manual-flow implementation now uses the existing concrete
secret owner and one native transaction for encrypted original input, immutable
output, account, consumed interaction and completed flow. Same original/raw input
reads its stored result; changed or retired input conflicts. Complete originals
never substitute the current account or wait on its publication lock. The lower
interaction port preserves its distinct account/interaction operation; the native
flow port owns atomic workflow completion. Both use original input proof.

Existing bound setups keep their first account snapshot. Older supported
interactions may recover that snapshot only from their original retained flow;
unproven legacy state fails closed. Unbound native setup keeps its original
interaction-derived account, without implicit updates to another account. Failed
or unknown commits never authorize deleting new or preceding material. Native
validation of this source change is tracked separately in the implementation
index; this paragraph is not a complete product acceptance claim.

The ordinary filesystem manual owner now retains encrypted original input and
selection through the same secret ports. Its existing interaction row selects
one irreversible publication decision. Account CAS stores the exact manual receipt
beside the account and preserves every refresh/callback/manual journal; only then
is the interaction marked published and its correlated flow completed. An original
intent alone is not success. Rejected/uncertain writes never delete or replace
material; exact same-input readback resumes the selected decision, while changed
input and unproven legacy completed flows conflict before the legacy facade can
substitute a current account. Already published results do not reread current
account status or overwrite a later account edit.

The lower interaction operation publishes only its declared account/interaction;
the owning high-level flow service completes its workflow. Cancellation closes an
undecided interaction with a snapshot CAS, or settles its already chosen result
before replying; it cannot acknowledge cancellation while that decision can still
publish an account. A chosen whole-flow decision finishes its original flow; a
lower account-only result permits the separate flow completion/cancellation race.
All record writes retain their original body/version preconditions. This is CAS
coordination, not a filesystem multi-record transaction.

Both ordinary owners create a new interaction-derived account for an unbound
setup. Existing accounts may only be updated with the validated binding captured
before challenge creation; the historical FS latest-reusable-account lookup at
submit is removed. Legacy bound snapshots come only from the original flow.
Source and declared tests do not establish acceptance; use the current index.

The facade's raw-submit path now requires its selected original-input owner to
return the result. It does not recover success from completed-flow metadata or a
current account when raw proof is absent. The in-memory test adapter models
same-input result retention, changed-input conflict and prechallenge bound-account
snapshots in protected nonserializable SecretString memory, with no token digest
or claim of durable encrypted persistence. Its unbound setup creates a new account.
The generic coordinator preserves lower-port semantics and reports abandonment
only for an actually canceled flow; unrelated trait objects do not acquire atomic
multi-record publication by being composed.

The native abandon owner preserves consumed interactions and never reports a
completed/failed/expired flow as a newly successful cancellation. Pending inputs
retain a canceled timestamp through an exact-body/version native transaction;
matching committed disposition reconciles a lost commit acknowledgement. The raw
publication path rejects canceled inputs before effects. Repeated cancellation
cannot delete proof or recreate an input. This is cancellation disposition, not
transport-idempotent setup creation or the complete browser/reference workflow.

Caller-retained setup identity and explicit reference continuation now have
connected manual routes and Chat consumers as described above. Extension setup
still needs its same per-requirement migration and acceptance before this K3 step
closes. Ordinary lease-generation/final use fences, expiry and reconciled artifact
cleanup remain separate requirements; no full K3 or platform/release acceptance
follows from this manual browser slice.
