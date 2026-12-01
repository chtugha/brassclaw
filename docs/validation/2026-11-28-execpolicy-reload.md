# Global Screen prefix: disk policy versus loaded execution policy

2026-11-28, Europe/Berlin. Result: cause isolated and shared daemon restarted;
the canonical starter then reached the protected daemon socket and ran a real
maintenance check without `sandbox_permissions` or a new approval request.

## Cause and scope

The affected chats were `01a10ef5-b61b-7513-8adb-854a1fc06319` and
`01a2201c-5737-71a3-b9ac-2a535ec59123`. The latter was created at 04:04 local time;
the global prefix was written at approximately 04:10, after both chats were
already loaded. Their later tool calls continued to generate exact-command
approvals although a fresh `execpolicy check` against the file returned `allow`.

The shared daemon's effective configuration used the expected user config layer,
`approval_policy = on-request`, `sandbox_mode = workspace-write`, no selected
profile, and no additional managed requirements (`requirements: null`). The
affected models were ordinary `gpt-6.1-sol`, not a special model policy that
ignores allow-prefix rules. No broader approval mode or sandbox setting was
introduced.

`config/batchWrite` with `edits: []` and `reloadUserConfig: true` returned `ok`.
The config file remained byte-for-byte identical. However, a subsequent real
starter preflight still failed at the protected daemon socket with EPERM. Thus
configuration hot reload did not refresh the existing execution-policy snapshots
in this installed daemon version (0.171.0-alpha.13.2).

The user authorized fixing and reloading the daemon. The original daemon PID
49123 was replaced by PID 62007. Its normal restart initially entered draining
and waited for active turns; the first supervisor timed out at 45 seconds.
After checking that state and confirming the helper/session ended, maintenance
used supported `turn/interrupt` control requests to end the two still-active
turns: this maintenance chat and the B1 chat. No input or command was replayed.
The restart then completed. Existing config and rule-file hashes were unchanged.
An intermediate preflight failed on ephemeral-thread history access before
additional restart/interrupt effects; that was corrected to inspect live metadata.

## Verification

All times below are local Europe/Berlin:

- At 05:12, a plain starter invocation without any escalation arguments reached
  the daemon successfully and was rejected only by the deliberately invalid
  name `rule-reload-probe/invalid`. Name validation occurs after daemon readiness
  and before Screen creation, so this probe launched no task or Screen session.
- Daemon logs recorded fresh policy loads containing the actual global rule:
  first token `/Volumes/SSDE/brassclaw/screen-startscript.sh`, empty remaining
  prefix, decision `Allow`. This checks runtime loading rather than only disk.
- A real canonical starter call with unique name
  `execpolicy-verify-20261128-03` and no `sandbox_permissions`, `prefix_rule`,
  leading assignment or shell wrapper ran a metadata-only verification script.
  It confirmed both affected chats loaded on the new daemon and fresh global
  starter-rule log entries. It started no foreign turns or test commands.
- Its final status records exit 0, null signal/error, notification accepted via
  `turn/steer`, and `notification_finished_at`. The actual completion message
  reached the agent in the active maintenance turn.
- Screen was queried with its recorded
  `SCREENDIR=/private/tmp/screen-sockets-501`; no sessions remained.

The first metadata verification tried full history hydration of the very large
B1 chat and exceeded the client's frame limit. A second resume attempt encountered
a server-side request the notifier correctly refused to handle. Final validation
therefore only read already-loaded thread metadata. These earlier checks are not
passing evidence; their logs remain preserved. No approval request was answered
through the diagnostic RPC client.

Evidence under `/Users/ollama/.codex/screen-daemon-migration-20261128/`:

- `rule-reload-status.json`: restart, preserved file hashes and interrupted turns.
- `rule-reload-verification.json`: affected-chat metadata and fresh policy loads.
- `screen-build-execpolicy-reload-20261128-03-gbqv7sps/`: successful restart run.
- `screen-build-execpolicy-verify-20261128-03-6seokz7r/`: successful runtime check.

The [official rules guide](https://learn.chatgpt.com/docs/agent-configuration/rules)
describes startup loading and separate command-token matching. Its disk checker
does not inspect a running chat's policy snapshot. Future file changes must be
validated against the actual running environment before claiming activation;
restarting active chats requires appropriate authorization and effect custody.
