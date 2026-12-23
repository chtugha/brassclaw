# Independent initialization of subagent test directions

2026-12-01. Accepted test-fixture repair, without a product initialization or
workflow change.

GitHub job `142966181610` at `29d4e1fb9` failed
`coder_gets_exactly_read_write_shell_surface_without_spawn`: `direction_prompt`
was read before another test initialized the process-wide direction strings.
The other 261 library tests passed. Matrix fail-fast then cancelled sibling
package jobs; those cancellations were not successful crate-test receipts.

One test-only initializer in the existing directions module now loads the same
four canonical Markdown fixtures. Every affected direction/material test and
the caller-level flavor setup explicitly invokes it before reading directions.
All calls initialize all four `OnceLock` values before returning; the test suite
no longer depends on another test's execution order. Production retains its
existing database/integrity initialization. No production prompt fallback,
capability change or alternative task loop was introduced.

## Actual acceptance

R125 compiled the real library with the CI feature `root-llm-provider` in
86 seconds. Each of six affected tests then passed alone in a fresh process,
including the originally failing Coder case. The complete subagent group passed
106 tests, zero failed/ignored. Existing capability-denial assertions remained
in place. No database or provider was used by these cases.

The subsequent Clippy invocation was refused by the disk guard before Cargo
started. After the recorded cold-cache cleanup, R129 passed all-target strict
Clippy for Reborn, Composition and Skills with their actual combined features
and `-D warnings`. Passing test executions were not repeated to repair space.

Executable: `/Users/ollama/brassclaw-target/debug/deps/brassclaw_reborn-55283d0cd7090719`.
SHA256: `8919f4161f84f30068db807fa1b68373476b2a9cec8e9c4c819374925762313d`.
Exact commands, source digests, six isolated logs and the group log remain under
`target/validation/b1-direction-test-fixture-20261201-r125/`; strict completion
belongs to Screen `b1-direction-and-presence-strict-20261201-r129`.

This repairs the observed ordering defect. It does not claim that all hosted
jobs, all other Reborn tests or all Bob plans have passed. The independent
dependency-health and historical E2E migration gates remain open.
