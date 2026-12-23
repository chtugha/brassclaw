# MCP startup corruption fixture

Scoped acceptance on `a701a508b3eaaac463f0bed3185d01f669a7a7f0` plus the
reviewed `runtime.rs` test and subplan-27 changes. Production SQL guards, MCP
readers, admission, live policy and deadlines are unchanged.

The old fixture replaced the entire snapshot with a scalar `runs` value. V207
correctly rejected that UPDATE before the intended startup reader ran. The
fixture now asserts the real `INVALID_PARAMETER_VALUE` SQLSTATE and verifies
that the complete original snapshot remains unchanged. It then clones that
original, locates exactly the existing failed run, decodes the unchanged record
as the actual `TurnRunRecord`, and corrupts only its mandatory status. Every
run/address and other field is preserved. The ordinary UPDATE succeeds through
unchanged SQL guards, the real bridge startup returns Storage, and the exact
original is restored before the assertion/retry.

The complete existing case also retains parent capability surface, correlated
commands, missing/corrupt/ambiguous transcript distinctions, failure custody,
listener restart, exact call count and no-replay assertions. No synthetic
success, replacement run or trigger bypass was introduced.

## Evidence

- R385: relevant five-package all-target strict Clippy, same feature/profile
  graph as R380, `-D warnings`, exit 0 in 25.2436 seconds. Receipt
  `target/validation/b1-mcp-corruption-strict-20261203-r385/result.json`, log
  `fe4fda6ce7cc10c4c3699db3c65d9b62e8898dcde791c6490ccccf443d94025d`.
- R386: Modal Apple libtest build, job
  `78f15b4c-a66d-4cef-9fac-4b88b9336591`, app
  `ap-PnfBXGdGyy6gBnlHHEBoV7`, exit 0 in 1028.6086 seconds; collection verified.
  Source manifest
  `d972e810c7376c8b08d3249c44491e39c4856ea1586e021c606725cf3d7e1705`,
  image `im-qm70mVr4NTtFZgxk748qWZ`, Rust 1.98.1,
  `aarch64-apple-darwin`, SDK 26.5, deployment 14.0. Test artifact SHA-256
  `b30b7b2697d9fcdbf232c4075950e72b38be570714714bdb123a582d1e2cfa2d`;
  normal worker
  `1d17b1e4eaf416b3e1a3c8aa115caab99d77129cb09a96ea6967ce4e7aea762e`;
  embedded pgvector
  `6ddd1e53b324ac961d63e930329e959ee99ea89ad1018f68f6b2fb43b4ad0280`.
- R387: exact `native_mcp_exchange_retains_exact_live_parent_surface`, one
  passed, zero failed/ignored, 66.5483 seconds. Actual retained worker and owned
  temporary PostgreSQL, full source/artifact verification before and after,
  no remaining postmasters/processes. Receipt
  `target/validation/b1-mcp-corruption-native-20261203-r387/result.json`, log
  `e70f379aba1bbca3020f04cd0d9f0068a2616f5fd1405a8c7fda5730fcddf7f2`.

R385/R386/R387 final notifications were actually received and accepted, with
sessions confirmed ended in the recorded Screen socket directory. Rustfmt and
whitespace checks passed. Necessary R388/R390 cache cleanup retained all binaries,
sources, current compiler graphs, permanent locks and receipts.

## Independent failures preserved

R389 ran two unchanged outstanding catalogue cases on the same exact artifact
as a second native group. Both failures reproduce, with clean own PostgreSQL
processes and confirmed final notification/session end:

- `native_catalogue_routing_choices_survive_restart_and_reactivation`: 102.6104
  seconds, runtime restart rejects the original resource/transport policy;
  log `ae5a417bfce6b5ead63bffb27b7e930922032af8188dc919971029c41071d528`.
- `native_catalogue_matching_retains_more_than_eight_thousand_templates`:
  31.1577 seconds, actual activation returns HTTP 503;
  log `908ea25325697733589866c37af5da03d1b22e6a5998775e0cf29d7227535af7`.

Their result is **failed**, not MCP acceptance or full CI success. Receipt:
`target/validation/b1-catalogue-current-diagnostic-20261203-r389/result.json`.
Diagnose and repair those actual causes in the existing catalogue owner.
Remaining subplan-27, B1/B2/B3 and Main/release gates stay open.
