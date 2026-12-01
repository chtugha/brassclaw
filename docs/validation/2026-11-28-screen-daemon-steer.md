# Shared daemon and native Screen completion — 2026-11-28

Result: real `turn/steer` receipt in the active chat confirmed, followed by a real
completion notification through the changed Screen starter. Build and delivery
succeeded separately; both owned live Screen sessions ended.

## App transition

Desktop 26.1120.50957 / bundled CLI 0.171.0-alpha.13.2. The operator explicitly
authorized the daemon transition and app restart. Started the bundled CLI's
managed daemon, PID 49123, using the supported `app-server daemon start` command.
The first sandboxed attempt failed its `ps` identity check; its process had ended
before retrying outside the sandbox. The successful daemon version response
confirmed matching CLI/server versions and the shared Unix socket.

The first restart used `CODEX_APP_SERVER_USE_LOCAL_DAEMON=1`, but Desktop retained
a private server (PID 49392), which held this chat's writer lock. Daemon resume
correctly rejected a second writer. Source inspection established the app's
`!configOverrides.length` guard: automatic app-tools overrides prevent this path.

The second authorized restart additionally supplied the supported explicit
WebSocket URL:

```text
CODEX_APP_SERVER_WS_URL=ws+unix://localhost/Users/ollama/.codex/app-server-control/app-server-control.sock:/rpc
```

The installed WebSocket implementation supports `ws+unix:`. No app bundle,
ownership checks or authorization checks were modified. The original app quit
normally, without a force kill. Restart evidence is at
`/Users/ollama/.codex/screen-daemon-migration-20261128/restart.log` and
`restart-status.json`. Restart session `daemon-restart-01a21c63` used
`SCREENDIR=/private/tmp/steer-restart-01a21c63`; its end was confirmed there.

`turn/steer` acknowledged turn `01a2200b-89bf-7ca1-96ed-23f8b73d3436` at
03:46:04 Europe/Berlin. The agent then actually received the incoming message
with marker `DIPC-20261128-01` in that still-running turn. This is receipt
evidence beyond the RPC acknowledgement.

Future app launches after fully quitting Desktop can use
`/Users/ollama/.codex/start-shared-desktop.sh`. It starts/checks the managed daemon,
rejects a version mismatch and launches Desktop with the explicit endpoint.
Launching an already running app does not replace its environment. A normal
Finder launch is not claimed to preserve these per-launch environment settings.
`config.toml` was not changed by this migration; it has no equivalent setting for
this app transport choice. The operator's existing plugin/approval settings were
left intact.

## Script change

- Local `status.json` updates about once per second; `alive_at` and
  `heartbeat_count` record local heartbeat activity (default interval 180s).
- No heartbeat is sent to chat. Exactly one final mutation attempt is permitted.
- Read-only preflight requires this chat to be loaded on the selected daemon;
  no server startup or thread resume can manufacture readiness.
- The final sender observes full newest-turn items and current runtime, waits
  for observed tools plus a quiet interval, then steers the exact expected turn.
  An initially idle loaded thread gets one ordinary `turn/start`.
- Possible dispatch followed by error, disconnection, invalid acknowledgement or
  timeout remains unknown and is never retried or converted to another start.
- WebSocket client uses Python stdlib, validates socket ownership/private
  directories and supports the daemon manager's owned socket symlink. No queue,
  Node runtime or hidden transport fallback is used.
- Launcher returns/persists the actual private Screen socket directory. Build
  exit/signal/error, notification acceptance and session end remain separate.

## Validation

`python3 -B tests/screen/test_deferred_notifications.py`: 13 tests passed in
5.086s. Includes actual private Screen subprocesses for success, build failure
and signal forwarding; each test confirms its session ended. Protocol responses
are fixtures, supplementing the real daemon checks below. Coverage includes
masked/fragmented WebSocket frames with ping/pong, loaded-thread isolation,
unknown outcomes without replay, tool gating, local heartbeats, timeout budgets,
socket symlinks and unsafe evidence logs. Earlier first run exposed a fixture
assertion comparing `/tmp` with its resolved `/private/tmp` alias; fixed the
assertion and installed session cleanup before rerunning. That run is not passing
evidence.

Real canary used the modified `screen-startscript.sh`, this exact chat ID and
session `native-screen-live-01a21c63-01`. Its deliberately short test used a 0.25s
local heartbeat interval and 30s final deadline; production defaults are unchanged.
The initial sandboxed preflight failed socket access and created no session;
that was verified before the permitted outside-sandbox launch.

Evidence directory:
`/Users/ollama/.codex/screen-daemon-migration-20261128/screen-build-native-screen-live-01a21c63-01-d7c51uib`.

- Command printed `NATIVE_SCREEN_CANARY_OK`, exit 0, no signal/error, 2.079s.
- Six local heartbeat updates, zero heartbeat messages.
- One final `turn/steer` mutation, acknowledged at 03:53:16 Europe/Berlin.
- Actual incoming `[Screen native-screen-live-01a21c63-01] Build erfolgreich`
  was received in the same active turn.
- Final status: `notification_accepted: true`, `notification_finished_at` set.
- Screen checked using the recorded `/private/tmp/steer-restart-01a21c63`
  directory: no sessions remained.

`git diff --check` and shell syntax checks passed. No Rust/component changes or
Cargo validation were required. Observation/send is best effort, not atomic;
successful current delivery is not a promise of delivery during app downtime.
