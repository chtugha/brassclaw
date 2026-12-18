# PR #3: current protected Manual token reference case

## Current caller and assertions

The existing credential-reference case in `test_v2_github_pat_flow.py` previously
started the retired engine fixture, could skip on HTTP 404 and could return as a
success on HTTP 400/422 without observing a credential. It now uses the ordinary
current gateway fixture and actual protected Manual token owner:

1. `manual-token/setup` must return HTTP 200 and the original interaction,
   flow and invocation identities. Omitting run/gate references selects the
   documented `SetupOnly` continuation; no dummy gate is fabricated.
2. `manual-token/secret-submit` must return HTTP 200 and a real non-nil UUID
   credential reference, with those same original identities. The raw fixture
   token must not appear in the response.
3. Reference-only `manual-token/continue` must return HTTP 200 and preserve the
   original credential reference and interaction/flow identity without the raw token.
4. Adding a raw token field to reference-only continuation must return HTTP 400
   and must not echo the raw value.

This changes one existing case, without removing its matrix group or neighboring
legacy guided/browser cases. It establishes protected setup-only persistence and
reference continuation. It does not claim chat-gate resumption, a current GitHub
Skill, provider verification/API dispatch, or browser acceptance. Those broader
Auth/engine cases remain separate requirements.

## Exact accepted product and result

R845 selected exactly
`tests/e2e/scenarios/test_v2_github_pat_flow.py::TestGitHubPatWireShape::test_product_auth_manual_token_submit_returns_credential_ref`.
The real current standalone R821 CLI, worker and dedicated PostgreSQL executed
one case: **1 passed, zero failed or skipped**, in 34.10 seconds with the unchanged
CI-equivalent 120-second per-case timeout. No API response, secret store, database
or ordinary gateway process was fabricated.

Product job: `1e2a4d92-4ef6-4a25-b5d5-3814c4df1c0b`;
manifest: `e28f3e8b49819daf1de178e8f5a66ff51a742ba4c5ea6c888b5b05ec7a63415c`;
CLI SHA-256: `dbd8cc6a55bed9a361302e3de6294d53cfea452e5cb449bb6c6b2c9713ec711f`;
worker SHA-256: `3f49b5d53584ef4ef88f3d0363f8b42aa0e7ad72e320a5164c8e1c6c7a4c33e6`.
Native log SHA-256:
`f4bb90097b7529fb364bf7d28d5254cf771addc9776d88b011a1e6a32310e368`.

The original product capture baseline remains `5bd6f70ad` plus its captured
working-tree inputs. R845 separately records reviewed head `861454305`, exact
artifact/test-source checks and six intentional source differences: four pending
Rust observation/test files, the accepted SSE fixture and this Auth case. It does
not claim those pending Rust changes were compiled into the reused R821 product.

No invocation-group process or postmaster marker remained after orderly cleanup;
a separate process query found no match for this invocation's dedicated temporary
root. The Screen helper returned zero, its final message was accepted and received,
and its socket ended. Exact evidence is in
`target/validation/pr3-current-manual-token-r845/result.json` and `test.log`.

The initial R841 runner accidentally selected both whole test modules and was
stopped with one normal SIGINT to its verified owned pytest process. Its ordinary
fixture teardown completed with no owned process or postmaster remaining. That
failed/interrupted packet and its separate runner-error note are retained; they
supply no Auth acceptance. R845 uses an explicit checked argv with the exact node
above. The already accepted eleven-case SSE packet remains R834.
