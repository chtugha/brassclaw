# PR #3: current Manual-token original custody

The former route-presence test used a retired gateway fixture, omitted the
required original identity/invocation and accepted HTTP 400/404 as success.
Its replacement exercises the existing protected current Auth routes against
the actual gateway and its own temporary PostgreSQL instance.

It first creates a real SetupOnly original and reads the authenticated account
baseline. A combined submit then supplies the same identity, invocation,
provider and label but contradicts the retained continuation with synthetic
turn/gate references. The route must return HTTP 409 with a nonretryable
original conflict. No account projection may change, and repeating the original
setup must return the entire unchanged receipt, including its initial expiry
and awaiting-user status.

Correct protected secret submission and reference-only continuation must then
return HTTP 200, the original identity, SetupOnly continuation and one real
opaque account UUID. The account list must add exactly that configured account
with one secret handle while preserving all previous projections. The raw
synthetic token must be absent from every checked response. The bounded fixture
requires its account baseline to fit one page; it does not silently ignore
pagination.

This verifies original-continuation conflict handling before account publication
and successful standalone completion. The synthetic gate references are a
deliberate negative input, not evidence of successful chat-gate resumption.
No GitHub Recipe, provider dispatch, browser or SSE acceptance is claimed.

R858 selected exactly
`tests/e2e/scenarios/test_v2_github_pat_flow.py::TestGitHubPatFlow::test_combined_submit_cannot_rebind_setup_only_original`:
**one passed, zero failed or skipped**, in 35.17 seconds, using the unchanged
120-second CI timeout. Log SHA-256:
`28a8d50477b98f16b06ca28a7f4717357b01657fd095a4b01bccb3b081300fba`.

The runner retained reviewed head `1c84c9976` plus the actual scenario edit and
reused the accepted R821 standalone CLI/worker. The product capture and artifact
identities are recorded separately in the [Google setup receipt](2026-12-13-pr3-current-google-setup-original.md).
Complete source membership, bytes/modes, test hashes and executable identities
matched before/after. Ten intentional source differences from that capture are
explicitly recorded: the four later Rust invocation-observation paths, two
Extension activation paths and four Python scenario files. Neither later Rust
correction is claimed compiled into this product. This cold fixture exercises
unchanged Auth handlers with no installed Extension rows; actual PostgreSQL
activation restoration has its separate R855 acceptance.

No invocation-group children, postmasters or associated temporary-root processes
remained after orderly shutdown. The helper returned zero, its final message was
accepted and received, and its Screen socket ended. Exact runner, source and
result records remain under `target/validation/pr3-current-manual-original-r858/`.
