# Screen IPC endpoint unavailable — 2026-11-27

Status: cause isolated; diagnostic handling improved; actual Desktop delivery
remains unavailable. This is not an end-to-end delivery acceptance record.

## Observed environment and failure

- Desktop bundle: `/Applications/ChatGPT.app`, identifier `com.openai.codex`,
  version `26.1120.50957`, build `30866`; running main process PID 31922.
- Endpoint: `/Users/ollama/.codex/ipc/ipc.sock`, a user-owned socket in a private
  directory, timestamp 2026-11-19. Presence does not establish a listener.
- `python3 -B screen_chat_notify.py --check --timeout 5` failed with
  `ConnectionRefusedError: [Errno 61] Connection refused` both inside and outside
  the sandbox. No notification was submitted.
- `lsof -n -U -a -p 31922` outside the sandbox showed the app's singleton,
  app-tools and browser-use sockets, but no listener at the configured endpoint.
- Read-only inspection of JavaScript entries in the installed `app.asar` found
  IPC path construction, but none of the notifier's `thread-owner-discovery`,
  `thread-stream-state-changed` or `thread-follower` methods. This supports an
  app/protocol compatibility problem; it does not establish an alternative
  supported direct transport. The existing app-tools transport is a distinct
  interface with peer authorization and is not a drop-in protocol replacement.

The socket was not deleted, the app was not restarted, and its bundle and access
controls were not modified. No queue or unmonitored background fallback was
introduced. A compatible app-side direct service is required before real delivery
can be accepted; changing the Screen socket directory cannot restore that service.

## Changes and checks

`screen_chat_notify.py` now distinguishes missing endpoints and refused
connections with actionable `EndpointUnavailable` errors. Check mode reports
structured `ready: false` JSON and exit status 1 for these cases. Existing
ownership checks, dispatch gating and ambiguous-delivery handling remain intact.

- `python3 -B tests/screen/test_deferred_notifications.py`: **57 tests passed**
  in 18.186 seconds, including actual private Screen subprocesses and new real
  stale-socket/missing-endpoint regressions. App protocol responses in the
  existing suite are simulated; they do not prove current app compatibility.
  Screen integration cases explicitly confirmed their sessions ended.
- `git diff --check`: passed.
- Live check after the change: exit 1, `ready: false`, explicit connection-refused
  diagnosis. No app acceptance or actual chat receipt occurred.

No Rust or component definitions changed. No Cargo build was needed.
