# PR #3: protected credential input and actual nonempty chat history

The existing PAT/history case now uses the current ordinary gateway and real
WebChat v2 timeline. It creates an actual thread and completes a correlated
ordinary chat turn before protected credential setup. The current Manual-token
setup, secret-submit and reference continuation use that thread's scope and
must all return HTTP 200 with a real opaque credential reference.

A second ordinary chat turn then completes. The final timeline must identify
the correct thread, contain both exact user messages and a finalized assistant
message for each original run. The raw synthetic token and PAT pattern must be
absent from that nonempty timeline and from the secret/continuation responses.
The synthetic token explicitly matches the real regex; the old shared fixture's
internal underscore did not match its classic PAT branch. No shared token value
or neighboring legacy guided/browser test was changed.

This establishes protected input isolation and safe Auth/history projections.
It does not establish GitHub Recipe execution, auth-gate resumption, provider
dispatch, model-side redaction, SSE-frame or browser acceptance. The ordinary
chat uses the actual gateway and its operator-configured synthetic model/Prefix
pair; the token is supplied only through the dedicated protected secret body.

R850 selected exactly
`tests/e2e/scenarios/test_v2_github_pat_flow.py::TestGitHubPatFlow::test_pat_never_in_history`:
**one passed, zero failed or skipped**, in 35.74 seconds with the unchanged
120-second CI-equivalent timeout. Log SHA-256:
`57e638f2ca82e6de3f644430c66d1de2fba2d2fd8b5800a5a4c7ebc9b85d4554`.

It reuses the accepted standalone R821 CLI/worker and dedicated PostgreSQL whose
identities are recorded in the [Google setup receipt](2026-12-13-pr3-current-google-setup-original.md).
The runner records reviewed head `d228548da` and the older product capture
separately, with the same eight intentional source differences and complete
test-source/artifact checks before/after. The unchanged R845 wire-shape case
retains its own earlier scope. Observation Rust acceptance remains R844; those
changes are not claimed compiled into this reused standalone product.

No invocation-group process or postmaster remained after orderly cleanup; a
separate query found no associated temporary-root process. The helper returned
zero, its final message was accepted and received, and its Screen socket ended.
Exact result, source and logs remain under
`target/validation/pr3-current-history-secret-r850/`.
