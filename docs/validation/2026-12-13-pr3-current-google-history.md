# PR #3: current Google setup remains outside chat projections

The Google history case now uses the current owned gateway and dedicated
protected Google setup route. Two completed ordinary chat turns surround a real
thread-scoped SetupOnly flow. The configured private client secret and the
original Google authorization URL/state must stay out of the complete timeline
and actual subsequent provider request. Nonempty user messages and correlated
finalized assistant replies are required.

The fixture restarts its own actual gateway with synthetic client credentials;
it sets no Google issuer/token override. The case checks the actual original
flow/invocation/thread, Google provider, pending status and SetupOnly continuation.
It does not follow Google URLs, exchange tokens, call Gmail, resume an auth gate
or establish browser/SSE acceptance. The old case also did not mint access or
refresh tokens; checking their patterns was not evidence of token handling.
Those neighboring workflow requirements remain separate.

R866 ran exactly `TestGSuiteOAuthWireShape::test_oauth_secrets_not_in_history`:
**1 passed, zero failures or skips, 66.81 seconds**. Log SHA-256:
`b5e2d25ea39971f32d0d1d965525d2c489e45eb6ea73409bc0d61e9582dd5dd3`.
Changed Python source SHA-256:
`db4bfc6979502f04ba37451778f922cf093c50d670baf511b9fa2e8d4b45107b`.

Execution retained reviewed head `172cac4c202` plus this Python edit, reusing
accepted R821 Modal product job `1e2a4d92-4ef6-4a25-b5d5-3814c4df1c0b`:
program SHA-256 `dbd8cc6a55bed9a361302e3de6294d53cfea452e5cb449bb6c6b2c9713ec711f`.
Its current Google/chat handlers match. Sixteen exact source differences were
recorded; later observation/activation Rust, Timestamp tests, prose and CI changes
are not claimed compiled into this reused program. Their accepted evidence is
separate. Frozen source membership/bytes/modes and product/worker identities
matched before and after the run. AST parsing and whitespace checks passed.

No postmasters or invocation-group processes remained after orderly cleanup.
The final notification was accepted and received, and the Screen socket ended.
Actual runner, source attribution and acceptance remain under
`target/validation/pr3-current-google-history-r866`.
