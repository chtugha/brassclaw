# PR #3: current Engine-group text reply

The existing text-only case now uses the current ordinary gateway fixture and
WebChat v2 submission/timeline APIs. Its former private fixture invoked the
removed `--no-onboard` startup path and polled retired health/history endpoints.
The neighboring legacy tool cases remain unchanged and unaccepted.

The case creates a real thread and submits the actual question. It waits for
the unique finalized assistant message for that run, requires the exact text
returned by the configured synthetic model, and independently observes that
the provider received the question as user content. The persisted timeline
must identify that thread, contain exactly the original user message and the
correlated finalized assistant record, and have no further page.

This establishes actual model transport and persisted plain-text reply through
the ordinary global execution path. It does not certify external-model quality,
neighboring CodeAct tool dispatch, provider effects, browser or SSE behavior.
It neither restores the old loop nor substitutes an invented tool-history DTO.

R859 selected exactly
`tests/e2e/scenarios/test_v2_engine_tool_lifecycle.py::TestV2EngineSingleTool::test_text_only`:
**one passed, zero failed or skipped**, in 34.14 seconds, with the unchanged
120-second CI timeout. Log SHA-256:
`6f9bcffc4273df2dd3bc1c97f21c5fbd19ff0a4ee5c4d3676ec8be944d58a4a8`.

The runner retained reviewed head `16b09268d` plus the actual scenario edit and
reused the accepted R821 CLI/worker with dedicated temporary PostgreSQL. Its
capture and native artifact identities are recorded in the
[Google setup receipt](2026-12-13-pr3-current-google-setup-original.md).
Complete source membership/bytes/modes, test hashes and artifact identities
matched before/after. Eleven intentional source differences from that capture
are explicitly recorded, including the later invocation-observation and
Extension activation edits, which are not claimed compiled into this product.
Those corrections retain separate R844/R855 native acceptance.

No invocation-group children, postmasters or associated temporary-root processes
remained after orderly shutdown. The helper returned zero, its final message was
accepted and received, and its Screen socket ended. Exact runner, source and
result records remain under `target/validation/pr3-current-text-reply-r859/`.
