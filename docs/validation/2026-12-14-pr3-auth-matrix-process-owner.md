# PR #3: current process/model ownership for the retained Auth matrix

The Auth matrix's custom gateway starter used the retired `/api/health`, old
model settings, pipe drainers and a force-stop helper. It now reuses the existing
`start_gateway`, authenticated JSON/process-exit readiness, complete per-process
logs, acknowledged `stop_gateway` and `GatewayTestDirectory` owners. The three
gateway fixtures share their actual mock/server lifetime and clean up their mock
when startup fails. Unsettled product/PG resources remain protected by the
existing owner. The separate historical PTY REPL starter is unchanged.

First startup explicitly configures and qualifies the controlled synthetic model
through current operator APIs. Restart preserves that original provider definition,
active selection and exact role-selection reference; readback must match instead
of rewriting configuration or ignoring a conflict. The historical opt-out flag
is retained across restart. It does not grant permission or certify old operation
approval gates; current global Tool policy remains independent.

The new actual caller case uses the no-auto-approve matrix fixture. It creates a
standalone OAuth original, acknowledges a complete process restart and verifies
the different PID, same home and unique retained logs. A public legitimate denial
still finds and closes the original PostgreSQL flow; replay is rejected. This
does not require or establish cold PKCE recovery. A new ordinary No-Match message
then receives the expected finalized reply and correlated completed SSE event,
with exactly one actual mock-model request. Metadata readback alone is not used
as evidence that the restored provider/Prefix can serve.

R888 failed in 69.44 seconds because the newly changed harness attempted to create
the already persisted provider again; the actual API correctly returned 409.
Its log SHA-256 is
`3fb97029cf4d39c34b2404d95d8c270afe5cb77744b28953332ab591506df981`.
The correction retains/read-checks the original instead of retrying a mutation.
R889 failed in 67.36 seconds after the actual model reply had succeeded because
the new witness accidentally used the helper's retired default event path. Its
log SHA-256 is
`a9ae44dce5ab7d9f5ef93aa60100292041cb41ddcbabb179d40f270f0c90ffd0`.
The corrected witness uses the current thread event route and explicitly checks
HTTP status and `text/event-stream` before requiring the terminal frame.

R890 executed the corrected case: **1 passed in 68.45 seconds**, with the unchanged
120-second CI case deadline. Reviewed head:
`388ec874331c59f14698afaa45f58db70ef8f34b` plus the matrix edit. Module SHA-256:
`997dddaec90ddb2652e137bbec8dc50441ca62eb78b0a26b3922d9f3a9364972`.
Log SHA-256:
`7efbb565e22dbaf9e5652105fe75eaa2aa6eedeb466b74807c4801797c20562d`.
All 20 earlier test function ASTs and decorators match the original exactly.
No required group, scenario assertion or production limit is removed.

The runs reused verified R873 Modal product/worker job
`b713a9c4-e83b-447f-801d-ddd8b94ffe8b`, product SHA-256
`fd08a6c5275a517c1f4518aecfce25a8270818d4dbf3698816bbb33d0f01f84a`.
All compiled inputs match that capture; nine exact noncompiled differences were
retained and checked before/after. All three invocations left no invocation-group
process or postmaster after orderly shutdown. Their Screen exits were 1, 1 and 0,
without signal/error; all notifications were accepted and received and all sockets
ended. Evidence remains under `target/validation/pr3-auth-matrix-owner-r888`,
`pr3-auth-matrix-owner-r889` and `pr3-auth-matrix-owner-r890`.

This establishes the changed matrix fixture and a current consumer. It does not
turn the remaining legacy WASM/MCP/Skill-directory/REPL/proxy scenarios green,
establish external token exchange or authorize a runtime fallback. Their existing
test bodies remain for the required connected migration.

## Linux readback of the same current case

R891 executes the unchanged restart/model/SSE case on the designated Linux test
host: **1 passed in 40.75 seconds**, with the unchanged 120-second deadline.
The immutable source archive is commit
`e8c086a9fa744f9268f2c5efd2e8130b6931965d`, archive SHA-256
`78f3463e29f5a2b46d9f9708a877d6c7bd134a3e9fad2907ca5da6a957de389a`.
It reuses the actual R879 CI program/worker and the unchanged R880 Python
environment described in [the Linux receipt](2026-12-13-pr3-current-linux-e2e.md).
No compilation or package installation ran on the test host.

The test ran as the existing unprivileged test user with its own HOME, temporary
PostgreSQL and source export. Source and artifact hashes matched before/after;
the Python package freeze was unchanged. No owned process or postmaster remained.
Test log SHA-256:
`8fbf1907191297f5ea956d31f43eb0c249accac41762f437e6304236f972875f`.
Evidence is retained under `target/validation/pr3-linux-auth-matrix-r891` and
the dedicated remote export `/var/tmp/brassclaw-pr3-linux-auth-matrix-r891`.
SSH and Screen both exited 0 without signal/error; the notification was accepted
and received and the Screen socket ended. The preceding scope limits still apply.
