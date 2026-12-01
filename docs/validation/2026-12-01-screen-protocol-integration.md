# Screen protocol integration checkpoint — 2026-12-01

Reviewed the prepared shared-daemon transport and its current pagination
successor. This retains the operator's 180-second local heartbeat, per-second
status, safe observation deferral and single final mutation. An active turn is
steered with its exact observed ID; an already idle loaded chat receives one
ordinary start. Unknown/rejected outcomes are never replayed or replaced by a
second start. No queue, server startup, thread resume or permission override is
introduced.

The protocol requires the target to be loaded on the selected owned daemon.
Read-only observation checks thread/turn identity, complete paginated lifecycle
data and a quiet interval. Socket ownership/private directories and the managed
owned socket symlink are checked. Build result, RPC acceptance, actual message
receipt and Screen closure remain separate facts.

The helper's stale relative help example now derives and shell-quotes the
absolute starter next to its resolved helper path. No execution or transport
behavior changes for that correction. The actual `--help` output was inspected.

`python3 -B tests/screen/test_deferred_notifications.py` completed with exit 0:
19 tests, 6.311 seconds. This includes owned real Screen subprocesses and private
fake daemon protocol fixtures, not sends to other chats. Coverage includes
success/failure/signals, long temporary paths, no heartbeat messages, unloaded
chat refusal, complete item pagination, stale/invalid tool metadata, socket and
log checks, deadline accounting and no replay after uncertain dispatch.
An earlier short-yield invocation's final process result was not retained;
its processes were confirmed ended before the recorded complete execution.

The review also found that Python's numeric equality could accept a boolean or
floating-point reply ID as the first integer request ID. The client now requires
the exact integer identity for its one outstanding request. Real protocol
fixtures reject boolean, floating and foreign IDs before readiness; a wrong ID
after a mutation stays unknown with exactly one send and no replacement start.
The preceding 18-case baseline passed before this correction; the recorded
19-case gate covers the final source. Trailing blank EOF whitespace was removed.

Actual current-daemon delivery is also observed independently: all B1 r32 build,
native and cleanup completion messages were accepted and received in this chat;
their sessions ended in the recorded `/private/tmp/screen-sockets-501` directory.
Their individual build results retain their own scopes, including the failed
r31 test compile and failed pre-deletion r4 cleanup guard. These are not passing
builds merely because notification delivery worked.

Historical transition details remain in
[the November transition receipt](2026-11-28-screen-daemon-steer.md). This
checkpoint requires no Cargo build and claims no daemon/app installation change.
