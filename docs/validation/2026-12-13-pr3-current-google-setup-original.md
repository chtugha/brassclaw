# PR #3: current Google setup and original readback after restart

One existing GSuite route case now requires successful current Google setup
instead of counting HTTP 400/422 as success or skipping on 404 through the
retired engine fixture. It uses the existing function-owned managed gateway,
normal host-only Google client configuration and the dedicated protected
`/api/reborn/product-auth/oauth/google/start` route.

The caller supplies independent original flow/invocation IDs, label, scopes and
a short expiry. The test requires HTTP 200, those same original IDs/expiry,
`awaiting_user`, `SetupOnly`, nonterminal/unexpired metadata and an actual Google
authorization URL containing the original client/redirect/scope, S256 challenge
and nonempty state. Repeating the exact request returns the same complete DTO.

The actual product process then restarts on its own retained database/home with
a different current client ID/secret. Reading the same original still returns
the exact original DTO and PKCE URL. Neither private client secret is exposed.
Only synthetic client configuration is used. No authorization URL is followed,
no request is sent to Google, and no callback, token exchange, Gmail dispatch,
browser authorization or chat continuation is claimed. Neighboring legacy
guided/browser cases and the required Auth matrix remain unchanged.

R849 selected exactly
`tests/e2e/scenarios/test_v2_gsuite_oauth_flow.py::TestGSuiteOAuthWireShape::test_oauth_start_route_is_reachable`:
**one passed, zero failed or skipped**, in 95.97 seconds with the unchanged
120-second CI-equivalent timeout. It executed the real current product, worker,
protected routes and dedicated PostgreSQL without fabricated API/store results.

- Product job: `1e2a4d92-4ef6-4a25-b5d5-3814c4df1c0b`.
- Product manifest:
  `e28f3e8b49819daf1de178e8f5a66ff51a742ba4c5ea6c888b5b05ec7a63415c`.
- CLI SHA-256:
  `dbd8cc6a55bed9a361302e3de6294d53cfea452e5cb449bb6c6b2c9713ec711f`.
- Worker SHA-256:
  `3f49b5d53584ef4ef88f3d0363f8b42aa0e7ad72e320a5164c8e1c6c7a4c33e6`.
- Log SHA-256:
  `4486df3b2408f6a0b861d142054e105b6a29c59992ec9c3880a508f754e3a036`.

R849 records reviewed head `03b7a04bb` and the older product capture separately,
with eight explicit intentional source differences: four observation Rust files
and the SSE/three Auth fixtures. Artifact and complete current test-source checks
pass before/after. It does not claim the observation correction was compiled
into this reused product; R844 supplies the separate native libtest acceptance.

No invocation-group process or postmaster remained after orderly cleanup; a
separate query found no process associated with its temporary root. The helper
returned zero, its final message was accepted and received, and its Screen
socket ended. Exact result, source and logs remain under
`target/validation/pr3-current-google-setup-r849/`.
