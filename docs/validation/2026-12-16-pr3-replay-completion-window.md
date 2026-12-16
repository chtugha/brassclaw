# Bounded completion wait for the core Tool replay

The original `ea903fac9cc9f236f3480eaf5eaa9c7290109aab` Replay job
[`153778588697`](https://github.com/chtugha/brassclaw/actions/runs/49897391874/job/153778588697)
compiled successfully, then ran 14 cases: 13 passed and
`reborn_trace_core_builtin_tools_parity` failed while waiting for `Completed`.
Its last observed state was `Running` with no recorded failure. The original raw
log SHA-256 is
`c2ad3ffc00f7405aa8b93808c28d08ae3e265713def9813030efd4deba89879d`.

This caller performs five real Tool invocations and four scripted model steps,
with native PostgreSQL custody. It now supplies a bounded 20-second completion
window instead of the shared harness's three-second default. The shared default,
HTTP request timeout, production runner and workflow/nextest limits are unchanged.
Failure diagnostics add only model-request, Tool-invocation and result counts.

The test still requires actual completion, the exact final reply and patched
file, exactly five ordered invocations, exactly one live loopback HTTP request
and its header/body result, exactly four model requests with the original Tool
result counts, and the original milestone ordering. No assertion, scenario or
snapshot was removed or accepted automatically.

Validation for `a9349a6208cecefd1e90b659678de0662f688bf4`:

- Native `rustfmt --edition 2024 --check` and the relevant whitespace check passed.
- The unchanged original Replay workflow was explicitly invoked once on the
  frozen task validation branch, without superseding the ongoing PR matrix:
  [run `49902407560`](https://github.com/chtugha/brassclaw/actions/runs/49902407560),
  job `153792817073`.
- Its actual raw output records **14 unique passed tests across six binaries**,
  zero failed and zero skipped. The core case passed. Its 19.293-second total
  includes fixture startup and is not a measurement of the completion window.
- Trace coverage and rejection of committed `.snap.new` files both passed.
- The final successful Screen notification was received, RPC acceptance was
  checked separately, and the Screen socket ended.

The independent receipt and original compressed log are retained under
`/Users/ollama/brassclaw-target/validation/pr3-replay-window-r1454/`.
Raw log SHA-256:
`209825c54a67c8375a1e7fef68b448376276175c2630c0f100442278d1665946`.
The tested source SHA-256 is
`0a35e5a9938bb949e37daa5804af0be9fb92f11133d0e641e2277fd3760c70cc`.

This qualifies the historical planned-loop replay fixture. It does not certify
ordinary global Monty execution, complete PR acceptance, successful external
Google HTTP, tenant-wide public uninstall or the unresolved Chrono migration.
