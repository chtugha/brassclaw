# PR #3: current retained Manual-token cancellation and blank input

The two cases in `test_v2_engine_auth_cancel.py` now use the mounted per-extension
Manual-token owner and existing managed gateway fixture. The removed custom
starter relied on `/api/health`, a directory Skill and CodeAct chat gates,
discarded process custody and could skip after failing to reach authentication.
The second old case only sent an ordinary greeting after cancellation; it never
submitted an empty token. No required CI group or production deadline changes.

The current first case installs the canonical NearAI package, prepares a real
requirement-bound setup original, cancels it and restarts the entire gateway.
The original process exits zero and the replacement has a different PID. The
same cancellation receipt, identity and expiry survive PostgreSQL readback;
late token submission and reference-only continuation both fail with 409.
No account or requirement credential is published and no model request occurs
after restart.

The second case cancels an original and prepares a distinct one for the same
requirement/invocation. Empty, whitespace-only and null tokens produce redacted,
nonretryable 400 `invalid_request`; the original pending receipt remains exactly
unchanged. A valid synthetic token then publishes a non-nil opaque credential,
selects it for the actual requirement and supports reference-only continuation.
The earlier original remains canceled. No model request or secret echo occurs.

R885 retained **one pass and one failure in 102.36 seconds**. The first case
passed; the second stopped because its null expectation incorrectly used 422.
The actual WebUI `JsonRejection` adapter deliberately maps deserialization errors
to redacted 400 responses. This was a test expectation error, not a production
failure. Failed log SHA-256:
`d4fcb54e642d88dab2e525208abed46c9be21a33f9717acfc13f879640cc0df7`.
The failed module SHA-256 was
`3a6da0c4bb52fade8fc3218581c3c8a2d93c9f966749c7e6a60d50e6ca504f95`.

After correcting only the affected case, R886 executed it: **1 passed in 35.38
seconds**, unchanged 120-second deadline. The previously passed restart case
and its helpers remain unchanged and were not rerun. These are two distinct
accepted cases across two invocations, not a single all-green batch.
Corrected module SHA-256:
`c413cef7560e7fd18c1d50fd626cb3fe85bff29c71504045230bb29b5358d82a`.
R886 log SHA-256:
`9d38f460d34673644976d94a8b6445385f8e0209933c29d759ae7dd4a98f7dad`.

Both runs retained reviewed head `86e33ac03e37bad4d3a54504f3deeece5d526861`
plus the two reviewed test/comment edits. They reused the verified R873 Modal
program/worker pair (job `b713a9c4-e83b-447f-801d-ddd8b94ffe8b`, product
SHA-256 `fd08a6c5275a517c1f4518aecfce25a8270818d4dbf3698816bbb33d0f01f84a`).
All compiled inputs match that capture; nine exact noncompiled differences were
retained and checked before/after. Both orderly fixture shutdowns left no
invocation-group process or postmaster. Screen exits were 1 and 0 respectively,
without signal/error; both notifications were accepted and received and both
sockets ended. Complete evidence remains under
`target/validation/pr3-current-auth-cancel-r885` and
`target/validation/pr3-current-auth-cancel-r886`.

This establishes current protected setup cancellation and input custody. It
does not certify guided chat-auth retry, HTTP token injection, the legacy
pending-gate file, OAuth exchange, an approval card or the full historical Auth
matrix. The remaining Google legacy scenario's stale cross-reference was
corrected; its behavior and assertions remain unchanged.
