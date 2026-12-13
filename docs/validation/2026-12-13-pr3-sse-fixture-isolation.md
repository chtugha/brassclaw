# PR #3: isolate SSE caller budgets between scenarios

## Failure and repair

On reviewed head `66812145e`, the actual hosted Core job
[151149433504](https://github.com/chtugha/brassclaw/actions/runs/49135264000/job/151149433504)
reported 36 passes and three SSE failures: keepalive opened with HTTP 429,
stale-cursor delivery closed without its expected completed frame, and the
concurrency case could not open its initial three streams. The repaired history
request-order assertions did not fail in this run.

The SSE module had reused the session gateway and its authenticated caller's
opening budget across preceding Core scenarios. It now resolves its local
`brassclaw_server` fixture through the existing function-scoped managed gateway.
Each SSE scenario owns an ordinary product process and caller-budget state;
the normal browser page fixture resolves that same gateway. The explicit restart
case continues using the managed fixture directly.

No production rate, concurrent-stream cap, middleware, timeout or test assertion
was relaxed. All eleven cases remain in the normal Core matrix. The protected
concurrency test still requires three accepted streams, a rejected fourth and
successful recovery after closing a slot.

## Real product and browser acceptance

R834 ran the complete `tests/e2e/scenarios/test_sse_reconnect.py` module against
the exact previously accepted R821 standalone CLI and worker. Eleven tests
passed, none failed or skipped, in 443.08 seconds, with the CI-equivalent
120-second per-case timeout. These include actual SSE frames and keepalive,
network disconnect/reconnect, retained history, reload/navigation, multiple
Chromium tabs, product restart, stale Event-ID and concurrent-slot release.

CLI job: `1e2a4d92-4ef6-4a25-b5d5-3814c4df1c0b`;
manifest: `e28f3e8b49819daf1de178e8f5a66ff51a742ba4c5ea6c888b5b05ec7a63415c`;
CLI SHA-256: `dbd8cc6a55bed9a361302e3de6294d53cfea452e5cb449bb6c6b2c9713ec711f`;
worker SHA-256: `3f49b5d53584ef4ef88f3d0363f8b42aa0e7ad72e320a5164c8e1c6c7a4c33e6`.
Artifacts and frozen test inputs were checked before and after the invocation.
The product uses its existing controlled model gateway and actual dedicated
PostgreSQL instances; no browser module or API response was fabricated.

Native log SHA-256:
`0ee864aba16a3fe0632e33d3e8b84585ae1b70772e14e653db68eeceb1b72cf1`.
No process in the invocation group or postmaster marker remained after normal
fixture cleanup. The Screen helper returned zero, its final notification was
accepted and received, and its socket ended. Exact evidence remains in
`target/validation/pr3-sse-fixture-isolation-r834/result.json` and `test.log`.

## Scope

This is fixture-only acceptance on the identified earlier product artifact.
Its original capture baseline remains `5bd6f70ad` plus its captured working-tree
inputs. R834 separately records reviewed head `66812145e` and the intentional
five-path working-tree difference: this SSE fixture and four pending Rust
observation/test files. It does not claim those Rust changes were compiled into
R821 or certify their behavior. The separate native qualification packet owns
that claim. Full Core CI, legacy Auth/engine scenarios, dependency-health work
and the complete v3 cutover remain separate acceptance requirements.
