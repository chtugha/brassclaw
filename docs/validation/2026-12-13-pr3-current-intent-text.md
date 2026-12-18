# PR #3: current typed assistant text and invocation count

The current global Monty root's `_non_match` branch returns a typed
`assistant_reply` as content for the selected reply Recipe. It does not infer a
Tool invocation from prose or delegate another nudge workflow to Rust. The
former Engine-group test expected the retired Rust loop to interpret intent
text, append a synthetic nudge and make another model call.

The replacement uses the ordinary current gateway. A small transport counter
records actual received chat-completion requests without changing responses or
the existing last-request endpoint. The case creates a real thread, submits
the original question and requires exactly one model request, the actual
provider input and the exact typed reply. The bounded, correlated timeline must
contain only its user and finalized assistant messages, with no Tool-result
reference; the provider replay must contain no executable calls or Tool results.
It does not claim that the prose's proposed search was executed.

R862 selected exactly
`tests/e2e/scenarios/test_v2_engine_error_handling.py::TestCurrentToolIntentText::test_plain_intent_text_finishes_without_implicit_tool_dispatch`:
**one passed, zero failed or skipped**, in 35.17 seconds, using the unchanged
120-second CI timeout. Log SHA-256:
`98e22df4695df453569f6c8934c76da9c0f5a127b59cf179f8c96acb82d152be`.

Reviewed source was `838886455` plus the two Python edits. The accepted R821
standalone CLI/worker and dedicated temporary PostgreSQL were reused, with full
source membership/bytes/modes and artifact identities verified before/after.
The fifteen intentional source differences from that capture are recorded
explicitly. Later Rust invocation-observation/activation corrections and
Timestamp contract tests are not claimed compiled into that product; their
separate R844/R855/R861 acceptance remains scoped. Native artifact identities
are recorded in the [Google setup receipt](2026-12-13-pr3-current-google-setup-original.md).

No invocation-group children, postmasters or associated temporary-root processes
remained after orderly shutdown. The helper returned zero, its final message was
accepted and received, and its Screen socket ended. Exact runner, source and
results remain under `target/validation/pr3-current-intent-text-r862/`.
This does not certify iteration-limit safety, neighboring legacy dispatch/auth
scenarios, external provider effects, browser behavior or a completed v3 cutover.
