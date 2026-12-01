# Direct turn/steer transport investigation — 2026-11-27

Status: responsible server identified; direct canary cannot be submitted through
an available attachable transport. No delivery or Screen migration is claimed.

Chat: `01a21c63-4845-76e1-8957-155519909cf9`, verified against the current
`CODEX_THREAD_ID` and `CODEX_SESSION_ID`.

## Actual owning server

`lsof -n -p 31964` showed both the chat's writer lock and its open rollout:

- `~/.codex/thread-writer-locks/01a21c63-4845-76e1-8957-155519909cf9.lock`
- `~/.codex/sessions/2026/11/27/rollout-2026-11-27T10-43-18-01a21c63-4845-76e1-8957-155519909cf9.jsonl`

Process arguments, read outside the sandbox, identified PID 31964 as the bundled
Codex app-server, parent PID 31959 (the Desktop Node utility process). It was
started with no `--listen` override. Bundled CLI help gives `stdio://` as the
default. The bundled runtime is `0.171.0-alpha.13.2`; the separately installed
CLI used for the earlier queue canary is `0.160.0`.

Unix socket inventory showed PID 31964's stdin/stdout connected directly to
PID 31959. No pathname listener was present. Its TCP connections were outbound
HTTPS connections, with no TCP listener. PID 32022 is a separate remote
exec-server, not this chat's owning app-server.

`codex app-server daemon version` failed because
`~/.codex/app-server-control/app-server-control.sock` does not exist. A proxy
cannot attach to that missing socket. Starting another app-server would not
establish ownership of the currently running turn.

## Desktop access and possible transition

Read-only inspection of the installed app bundle found:

- App-tools native pipe requests provide named tools, task reads and workspace
  operations, not a generic raw app-server `turn/steer` endpoint.
- `app-server-host.js` supports connecting local Desktop execution to the shared
  daemon when `CODEX_APP_SERVER_USE_LOCAL_DAEMON=1`, subject to its existing
  version and runtime-override guards. Otherwise it spawns the private server.

This suggests a managed daemon transition as a candidate, not a verified fix.
It requires changing how the Desktop app establishes its server connection and
then resuming this chat on that server before a genuine steer canary. Restarting
or reconnecting Desktop can interrupt other running chats. No app restart,
server replacement, descriptor injection, authorization bypass, configuration
change or Screen transport change was performed.
