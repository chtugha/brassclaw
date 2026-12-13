# PR #3: current OAuth setup material stays out of chat history

The Notion history case used a retired server fixture and history endpoint, then
checked for token patterns without creating an OAuth flow. It now exercises the
current protected standalone OAuth setup between two completed ordinary chat
turns in a real thread. The response must contain the actual non-nil flow ID,
matching provider/thread/session, original expiry and SetupOnly continuation.

The submitted opaque state and PKCE verifier must be absent from the returned
flow, the complete correct-thread timeline and the actual subsequent provider
request. Both user messages and correlated finalized assistant replies must
exist; an empty history cannot pass. This case does not follow the Notion URL,
complete a callback, mint access/refresh tokens, execute an MCP tool or establish
browser/SSE acceptance.

R865 selected exactly
`TestNotionMcpOAuthRoutes::test_notion_oauth_secrets_not_in_history`:
**1 passed, zero failures or skips, 35.27 seconds**. Test log SHA-256:
`63622e974851539455e68f4e84a3c74d8f1f0ecc4d1817ddbd56c72d232b0f77`.
The changed Python source has SHA-256
`9d8ec4c6586f0ecdd3904f7a73eea18e5778438fd52ef920795852e2718c7190`.

The run retained reviewed head `aff502d5c6` plus this Python edit. It reused the
accepted R821 product from Modal job `1e2a4d92-4ef6-4a25-b5d5-3814c4df1c0b`:
executable SHA-256 `dbd8cc6a55bed9a361302e3de6294d53cfea452e5cb449bb6c6b2c9713ec711f`.
The current OAuth/chat handlers match that program. Sixteen exact source
differences were recorded; later observation/activation Rust corrections and
test/prose/CI changes are not claimed compiled into this reused executable.
Their separate accepted evidence retains its original scope.

Frozen source membership/bytes/modes and product/worker identities matched before
and after execution. AST parsing and whitespace checks passed. The runner found
no remaining postmasters or invocation-group processes after orderly fixture
cleanup. The final notification was accepted and received, and the Screen socket
ended. Actual runner, source attribution and acceptance remain under
`target/validation/pr3-current-oauth-history-r865`.
