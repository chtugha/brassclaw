# PR #3: current public OAuth denial and original-flow custody

The legacy auth-matrix provider-error case required the old WASM extension and
readiness APIs. Its replacement drives the mounted product-auth owner: protected
standalone Notion setup creates an actual AwaitingUser flow with exact session
and invocation scope; a protected redacted account list establishes the empty
baseline. Public callback requests contain the scope returned by that original,
without a bearer header or a fabricated pending browser gate.

A wrong state returns 403 `cross_scope_denied`. The same original then accepts
its legitimate provider denial as 400 `provider_denied`, proving the earlier
foreign request did not retire the pending flow. Repeating that denial returns
409 `flow_already_terminal`. All errors remain nonretryable and exclude raw state,
PKCE verifier and the provider's raw `access_denied` string. The account list
stays exactly unchanged, and the actual model-request count does not increase.

R881 executed this caller-level case: **1 passed in 34.63 seconds**, under the
unchanged 120-second CI case deadline. Reviewed HEAD was
`57fb7ca17036233039944b7268081fe6a651905b` plus the auth-matrix edit;
the module SHA-256 is
`f34b524fca90cb96abd39b9de167fae4e8b6f983223a11b769912a1be75c7f33`.
Log SHA-256:
`c8a63d087a473df371aa35a062262395622ba2625673717bf1ec388c9952be91`.

The run reused fresh R873 product job
`b713a9c4-e83b-447f-801d-ddd8b94ffe8b`, executable SHA-256
`fd08a6c5275a517c1f4518aecfce25a8270818d4dbf3698816bbb33d0f01f84a`.
All compiled inputs match its capture; seven exact noncompiled test/prose
differences are recorded. Source and artifact identities matched before/after.
Orderly fixture shutdown left no invocation-group process or postmaster. Exit
code was zero without signal/error; the final notification was accepted and
received, and the Screen socket ended. Runner and receipt are retained under
`target/validation/pr3-current-oauth-denial-r881`.

The authorization URL remains data; no real Notion request or token exchange is
performed. This establishes callback state/terminal custody and account
nonpublication, not PKCE cache retention, successful OAuth exchange, WASM/MCP
dispatch, extension readiness, chat resumption or the full historical Auth matrix.
No production owner or required CI group changed.

## Unavailable provider boundary (R882)

The second migrated matrix case uses a unique unconfigured provider in a real
standalone flow. An authorized callback for an unknown original returns 404
`unknown_or_expired_flow`; the known original reaches provider preparation and
returns retryable 503 `backend_unavailable`. The same original still accepts
its legitimate terminal denial as 400 `provider_denied`. No account is published,
the model-request count stays unchanged, and raw state, verifier, authorization
code and provider error text remain absent from responses. This tests the
pre-dispatch missing-client boundary, not a token issuer's exchange failure.

R882: **1 passed in 33.60 seconds**, with the unchanged 120-second case deadline.
Reviewed HEAD: `89f7753f60a1c78208a74dd9f690dbe6ace5c900` plus the second
matrix edit; module SHA-256:
`b9e763f2126cf7d43742489baed8221ebb696d11a9245b6fb4945a4fb931a1cb`.
Log SHA-256:
`4050202228c7cc2fc2a39c549e2c85e2b3f45c434e1c2e8395995d71386b3084`.
The same verified R873 product and exact seven noncompiled differences were
checked before/after. Orderly shutdown left no invocation-group process or
postmaster; exit was zero without signal/error, notification was accepted and
received, and the Screen socket ended. Complete evidence remains under
`target/validation/pr3-current-oauth-unavailable-r882`. R881's earlier exact-byte
receipt above retains its original source identity and scope.
