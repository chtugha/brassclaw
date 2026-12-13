# PR #3: current standalone OAuth setup route

The existing Notion-labelled route case formerly started the retired engine
fixture and accepted HTTP 400/422 as success, or skipped on 404. It now uses the
ordinary current gateway and requires HTTP 200 from the protected standalone
`/api/reborn/product-auth/oauth/start` owner, with a policy-valid short expiry
and an authorization endpoint without a prefilled query.

The case checks a real non-nil flow and invocation ID, `awaiting_user` state,
`SetupOnly` continuation, the original exact expiry/session and callback URL
metadata matching the authenticated returned scope. Neither raw opaque state
nor the PKCE verifier may appear in the response. It changes one existing case;
neighboring mock, guided and browser cases and the required Auth matrix remain.

This establishes standalone setup flow creation and its returned original scope.
It does not establish DCR discovery/registration, provider token exchange, MCP
dispatch, chat continuation, external Notion access or browser acceptance.

R847 selected exactly
`tests/e2e/scenarios/test_v2_notion_mcp_oauth_flow.py::TestNotionMcpOAuthRoutes::test_oauth_start_route_accepts_notion_provider`:
**one passed, zero failed or skipped**, in 35.11 seconds with the unchanged
120-second CI-equivalent timeout. It used the real dedicated PostgreSQL and
accepted standalone R821 product/worker; no HTTP response or store was fabricated.

- Product job: `1e2a4d92-4ef6-4a25-b5d5-3814c4df1c0b`.
- Product manifest:
  `e28f3e8b49819daf1de178e8f5a66ff51a742ba4c5ea6c888b5b05ec7a63415c`.
- CLI SHA-256:
  `dbd8cc6a55bed9a361302e3de6294d53cfea452e5cb449bb6c6b2c9713ec711f`.
- Worker SHA-256:
  `3f49b5d53584ef4ef88f3d0363f8b42aa0e7ad72e320a5164c8e1c6c7a4c33e6`.
- Test log SHA-256:
  `4d4c18e7e778805a15fa5cd4e650bd596cc3205697e1021e76094c914bcf5f19`.

The runner records the older product capture and reviewed head `40a724ab2`
separately. Seven intentional source differences are explicit: four observation
Rust files and the current SSE, Manual-token and OAuth fixtures. Artifact and
complete test-source checks pass before/after; it does not claim the observation
correction was compiled into the reused product. R844 supplies that separate
native libtest acceptance.

No invocation-group process or postmaster remained after orderly cleanup; a
separate query found no process associated with this temporary root. The helper
returned zero, its final message was accepted and received, and its Screen
socket ended. Exact result, source and logs remain under
`target/validation/pr3-current-notion-route-r847/`.
