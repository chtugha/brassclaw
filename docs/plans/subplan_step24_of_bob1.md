# B1 supporting repair: hosted E2E startup and original diagnostics

2026-12-01. Continues subplan 22's hosted product gate before complete Catalogue
Q1. It is not a new product workflow or alternative Monty loop.

1. Reuse the successful hosted E2E product and companion from run 46701821787,
   commit `999afc7e5`. Verify the original artifact ZIP digest before extraction,
   retain both executable hashes and execute those exact bytes on current
   Ubuntu in a dedicated temporary test home. Do not compile the large product
   again merely to diagnose the existing failure.
2. Use the existing E2E mock-provider fixture and actual gateway environment;
   preserve complete stdout/stderr in files while checking health, child exit,
   actual migration/bootstrap errors and owned PostgreSQL state. Pipe backpressure
   and truncated diagnostics are hypotheses until checked against this product.
   Never assume a missing worker: this artifact contains the actual companion.
3. Repair the identified producer/consumer or harness boundary in its existing
   owner. Do not extend readiness timeouts to hide errors, remove scenarios,
   fabricate component approval, bypass shipped transfer or invoke a Rust loop.
   Retain useful logs after child exit without reading/discarding them during
   cleanup. A bounded display excerpt must point to retained complete logs.
4. Make ordinary test shutdown acknowledged and scoped. Signal the owned product
   normally, await its exit, and confirm the dedicated PostgreSQL process ended.
   On unconfirmed cleanup preserve the home and sandbox for diagnosis; no forced
   process kill or directory removal supplies test success. Keep arbitrary
   external/production databases outside the fixture.
5. Add only acceptance that proves the actual diagnosed failure and corrected
   behavior. Reuse exact already-built artifacts for unchanged paths, compile
   affected source together when necessary, and run the actual gateway scenario.
   Separate mock-provider behavior from native PostgreSQL/Monty execution claims.
6. Record original failure and verified remedy, update changelog/current plans,
   commit on the protected review path and continue B1. Standalone Monty's stale
   lockfile and Chrono maintenance remain separate explicit gates.

Status: the bounded startup/process/artifact-selection repair is implemented
and accepted in R93/R97/R99–R102. See
[the exact receipt](../validation/2026-12-01-serve-startup-and-e2e-custody.md).
This does not certify the old Python scenario assertions as current v3 coverage.

Follow-up accepted, R110: isolate PostgreSQL ports per owned E2E home, retaining
the original choice across restarts and rejecting invalid/conflicting explicit
choices before spawn. Forget this process-local bookkeeping only after successful
resource cleanup. Use the actual MCP listener's supported `--mcp-port 0` and
reported endpoint; keep the listener running. Remove the browser fixture's
unnecessary dependency on the general product fixture. Nine helper cases and two
actual concurrent macOS products, with same-home restart while the other remains
live, pass without rebuilding the accepted product/worker. R109's original MCP
9090 collision remains recorded. See the receipt's isolation follow-up below.

## Diagnosed boundary (R85)

The exact hosted binary fails on actual Ubuntu 26.04 after migrations to V222
with `local-dev-yolo host home access requires a confirmed host home root`.
It exits in 3.74 seconds and its PostgreSQL owner stops normally. Complete
stderr is 54,521 bytes; the old fixture's first-8192-byte excerpt hides the
terminal cause. This reproduction uses file-backed output, so pipe blocking is
not the cause of this particular failure.

`start_postgres_and_upgrade_input` rebuilds `RebornBuildInput`, retaining only
owner/policy/tenant and losing the original confirmed home, workspace and OAuth
setup. Use the already-tested `into_postgres_with_reborn_home` transition, as the
REPL path already does. Require the existing services/resolved policy before
starting PostgreSQL, preserve all original service/runtime fields, and apply the
explicit WebUI tenant as before. Do not select a weaker profile or re-confirm a
guessed home. Cover the actual serve startup and retain full diagnostic output.

## Connected fixture repair

The current CLI selects listener host/port from explicit `serve` arguments or
`[webui]` configuration. Old `GATEWAY_PORT` variables passed only to the legacy
`--no-onboard` shim do not choose that listener. Change the actual product
launches in conftest and the gateway smoke to explicit `serve --host --port`;
keep provider mocks on their separate existing port protocol.

Use one E2E-owned process helper for these callers: file-backed complete output
under the existing ignored artifacts directory, health/early-exit coordination,
normal SIGINT plus acknowledged exit, no kill on timeout. Preserve temporary
fixture resources when a registered process or PostgreSQL marker is unsettled.
Upload those complete logs through the existing CI failure-artifact steps.
Prove output backpressure, terminal diagnostic retention, acknowledged recovery
and refusal to delete unsettled resources with real test child processes; these
are harness cases, not fake PostgreSQL or component qualification.

On Windows, send CTRL_BREAK to the dedicated new process group rather than
using SIGTERM/TerminateProcess. Extend the existing CLI shutdown listener used
by serve and REPL to receive both ctrl-c and ctrl-break. Listener failures must
be reported and stop the runtime, not silently leave a server without a shutdown
path. Unix keeps its SIGINT path. The current child-script harness cases are
native POSIX evidence, not proof of Windows console behavior; require applicable
Windows product qualification alongside subplan 22's still-open native package
support. Do not treat paths stored in the database as a substitute for OS signal
semantics. The broader pre-readiness interruption/custody path remains part of
the existing CLI/B3 lifecycle acceptance, not proof supplied by these ready-state
shutdown cases.

## Accepted scope and remaining consumer migration

The actual current readiness route is the authenticated JSON projection
`/api/settings/monty-vm/status`. `/api/health` is absent from the current v3
descriptors and may return the static HTML fallback. The helper requires JSON;
an HTTP 200 alone cannot prove API readiness. R95 compiled the Linux product
successfully but its original probe used that absent health route. Preserve
that failed receipt; R101 reuses the same binary and companion without compiling
and passes the corrected current-route probe.

Pytest must consume a separately built/downloaded executable selected explicitly
by argument/environment. Record its digest, support requiring an expected digest
and detect replacement during tests. Never rebuild inside a fixture based on
file mtimes or a guessed target directory. CI supplies its downloaded product.

**Remaining existing B3-11 consumer work, not waived or completed:** several
active Python scenarios (including the remainder of the gateway smoke) still
use v1 `/api/chat/send`, `/api/chat/history`, `/api/engine/threads`, old browser
globals/selectors and libSQL-specific fixture expectations. Inventory their
requirements against the actual v3 descriptors, facade DTOs and UI owners;
migrate each requirement to real `/api/webchat/v2/threads` message/timeline/event
flows and current provider/review owners. Preserve real assertions, auth/security,
streaming/cancellation/effect identity and original test intent. Do not add old
endpoint aliases, mock backend success, fabricate approvals, remove/skip scenarios
or introduce another agent loop. Independent v3 startup is accepted here; model,
Tool and authored-review scenario acceptance must consume the actual connected
B1 approval and B2 selection/publication prerequisites through B3-11. The latter
is still open. Keep collection/inspection distinct from actual executed coverage.
