# BrassClaw E2E Tests

Browser-level end-to-end tests for the BrassClaw web gateway using Python + Playwright.

## Current gateway acceptance (2026-12-13)

The connection, chat, current-chat delivery, SSE, HTML-injection, CSP and gateway
smoke scenarios use the actual React application and `/api/webchat/v2/threads`
submission/timeline/event routes. They create real messages through the product;
they do not restore removed `addMessage`, `connectSSE` or approval globals.
`gateway_model_fixture.py` configures the synthetic provider and qualifies its
synthetic Prefix pair through the supported operator APIs. This establishes
deterministic test transport, not real-model quality or general pair qualification.
The current standalone product owns its temporary PostgreSQL instance; the build
feature named `libsql` does not select a legacy test database for this path.

Chat requests currently carry text only. Attachment cases verify explicit refusal
without an upload or empty turn; they do not claim file extraction. Clipboard
cases distinguish raw per-message Markdown from selected rendered plain text.
Reconnect cases cut actual loopback TCP connections using the owned transparent
relay, and restart keeps the browser subscription open while stopping the server.
Raw SSE cases parse complete frames, including their opaque cursor, and correlate
completed projections with the actual run and durable timeline.

Current Auth coverage also exercises protected Manual-token references and
original-conflict rejection, standalone OAuth setup, Google setup originals
across restart, same-user thread isolation and nonempty chat/provider-request
secrecy. The retained Auth starter now uses the current gateway process owner;
an actual invalid-host CLI invocation verifies immediate failure diagnostics.
See the [startup receipt](../../docs/validation/2026-12-13-pr3-auth-startup-owner.md)
and the [OAuth history scope](../../docs/validation/2026-12-13-pr3-current-oauth-history.md).
These cases do not establish the old guided chat-auth retry or external-provider
token exchange workflows.
The retained OAuth matrix gateway starter also reuses current process/model
owners. Its restart preserves the original provider selection and PostgreSQL
setup flow; a real reply and thread SSE completion verify post-restart serving.
See the [matrix fixture receipt](../../docs/validation/2026-12-14-pr3-auth-matrix-process-owner.md).
The remaining matrix scenario assertions and separate legacy PTY starter remain
unchanged; successful startup does not certify their old APIs or workflows.

The Engine group's shell and visibility modules now use current contracts:
actual Chromium Automations navigation/readback with Missions/Routines hidden,
one persisted conversation for distinct completed run IDs, and real deep links
that render each original thread's own correlated transcript. See the
[shell](../../docs/validation/2026-12-13-pr3-current-activity-shell.md) and
[thread visibility](../../docs/validation/2026-12-13-pr3-current-thread-visibility.md)
receipts. Retired v1 engine-thread synthesis is not restored.
The lifecycle, approval and error modules also use current contracts: qualified
typed reply workflows and independent task history; global Tool Deny enforced
at actual dispatch and after gateway restart; and failed-run custody when a
model proposes an unadvertised Tool. See the
[Recipe lifecycle](../../docs/validation/2026-12-13-pr3-current-recipe-lifecycle.md),
[policy dispatch](../../docs/validation/2026-12-13-pr3-current-policy-dispatch.md)
and [model-output rejection](../../docs/validation/2026-12-13-pr3-current-model-output-rejection.md)
receipts. Raw Echo/Time exposure, operation-approval cards and the retired
CodeAct iteration loop are outside this acceptance scope.
The Auth-cancel module now checks actual per-extension Manual-token originals:
cancellation survives a whole gateway restart, late submission/continuation
cannot revive it, and blank/null rejection preserves a distinct pending original
that later completes. See the [cancellation receipt](../../docs/validation/2026-12-13-pr3-current-auth-cancellation.md).
This does not establish the old guided chat-auth gate or HTTP token injection.
The current Extension lifecycle module also verifies an actual gateway/PG
restart: Gmail retains its enabled intent and never-enabled Calendar remains
Installed/inactive with original package metadata; see the
[restart receipt](../../docs/validation/2026-12-13-pr3-current-activation-product-restart.md).
This readback test does not execute a provider capability or credential cleanup.

Other scenario groups below still include historical UI, engine and database
assumptions. Their presence in the required CI matrix is not evidence that they
have been migrated or passed. No required matrix group is removed by this repair.

## Prerequisites

- Python 3.11+
- Rust toolchain (for building brassclaw)
- Chromium (installed via Playwright)

## Setup

```bash
cd tests/e2e
python -m pip install .
playwright install chromium
```

## Build brassclaw

The tests need the brassclaw binary built with libsql support:

```bash
cargo build --locked -p brassclaw -p brassclaw_monty_host --bins --features brassclaw/libsql
```

Run the build separately through the applicable Screen/build-lock workflow.
Select its actual executable explicitly with `--brassclaw-binary /absolute/path/to/brassclaw`
or `BRASSCLAW_E2E_BINARY`. Pytest never invokes Cargo or guesses a target directory
from file timestamps. It records the executable's SHA-256 and rejects changes
during the test session; `--brassclaw-binary-sha256` can require a known build digest.
The companion `monty_worker` must be available through the supported worker lookup.

## Run tests

```bash
# From repo root
pytest tests/e2e/ -v

# Run a single scenario
pytest tests/e2e/scenarios/test_chat.py -v

# With visible browser (not headless)
HEADED=1 pytest tests/e2e/scenarios/test_connection.py -v
```

## Architecture

Tests start two subprocesses:
1. **Mock LLM** (`mock_llm.py`) -- fake OpenAI-compat server with canned responses
2. **BrassClaw** -- the real binary with gateway enabled, pointing to the mock LLM

Then Playwright drives a headless Chromium browser against the gateway, making DOM assertions.

## Scenarios

| File | What it tests |
|------|--------------|
| `test_connection.py` | Auth, tab navigation, connection status |
| `test_chat.py` | Send message, SSE streaming, response rendering |
| `test_skills.py` | Actual read-only installed Skill catalogue, original details and keyboard navigation |
| `test_tool_approval.py` | Global Tool allow/block and exact result limits, current policy revisions and ordinary chat words |
| `test_sse_reconnect.py` | SSE reconnection handling, keepalive comments, restart recovery, stale reconnect IDs, and connection-limit coverage |
| `test_html_injection.py` | HTML injection security |
| `test_extensions.py` | Isolated Extension UI states using route fixtures and historical API shapes |

## Adding new scenarios

1. Create `tests/e2e/scenarios/test_<name>.py`
2. Use the `page` fixture for a fresh browser page
3. Use selectors from `helpers.py` (update `SEL` dict if new elements are needed)
4. Keep tests deterministic -- use the mock LLM, not real providers

## Live Persona Failure Notes

For the live 20+ turn persona workflows and recurring tool-misuse patterns seen
there, see [`LIVE_TOOL_FAILURES.md`](./LIVE_TOOL_FAILURES.md).

## Skip/xfail debt

For the current inventory of E2E skips/xfails and the policy for keeping browser
lifecycle tests deterministic, see [`E2E_DEBT.md`](./E2E_DEBT.md).

## Mocking API responses with `page.route()`

The examples below describe isolated historical UI tests. Intercepted responses
or injected state do not establish a working backend, authorization, persistence
or end-to-end acceptance. Current gateway acceptance above uses the real product
routes, database and rendered UI without these substitutions.

For tabs that depend on external data (extensions, jobs, memory, routines), use
Playwright's `page.route()` to intercept the browser's HTTP requests to the
brassclaw gateway and return deterministic fixture JSON. This avoids needing
real installed binaries, live external services, or complex database setup.

### Basic pattern

```python
import json

async def test_something(page):
    # 1. Set up route intercepts BEFORE navigation triggers the fetch
    # Always use async def handlers — route.fulfill() is a coroutine and must be awaited.
    async def handle_tools(route):
        await route.fulfill(
            status=200,
            content_type="application/json",
            body=json.dumps({"tools": [{"name": "echo", "description": "Echo"}]}),
        )

    await page.route("**/api/extensions/tools", handle_tools)

    # 2. Navigate / interact to trigger the fetch
    await page.locator('.tab-bar button[data-tab="extensions"]').click()

    # 3. Assert on the rendered DOM
    rows = page.locator("#tools-tbody tr")
    assert await rows.count() == 1
```

### Matching only the exact path

`**/api/extensions` matches `http://host/api/extensions` but NOT sub-paths
like `http://host/api/extensions/install`. For the bare list endpoint, add
a check inside the handler:

```python
async def handle_ext_list(route):
    path = route.request.url.split("?")[0]
    if path.endswith("/api/extensions"):
        await route.fulfill(json={"extensions": []})
    else:
        await route.continue_()   # Let sub-paths through to the real server

await page.route("**/api/extensions*", handle_ext_list)
```

### Mocking method-specific behaviour (GET vs POST)

```python
async def handle_setup(route):
    if route.request.method == "GET":
        await route.fulfill(json={"secrets": [...]})
    else:  # POST
        await route.fulfill(json={"success": True})

await page.route("**/api/extensions/my-ext/setup", handle_setup)
```

### Counting calls (for reload tests)

```python
calls = []

async def counting_handler(route):
    calls.append(1)
    await route.fulfill(json={"extensions": []})

await page.route("**/api/extensions", counting_handler)
# ... interact ...
assert len(calls) == 2   # called twice (initial + after some action)
```

### Applying the pattern to other tabs

| Tab | Key API endpoints to mock |
|-----|--------------------------|
| **Jobs** | `/api/jobs`, `/api/jobs/{id}`, `/api/jobs/{id}/events` |
| **Memory** | `/api/memory/search`, `/api/memory/tree`, `/api/memory/read` |
| **Routines** | `/api/routines`, `/api/routines/{id}/runs` |

### Injecting state directly via `page.evaluate()`

For purely client-side UI (components rendered entirely in JS without API calls),
call the JavaScript function directly to skip the network layer entirely:

```python
# Show an approval card without needing a real tool execution
await page.evaluate("""
    showApproval({
        request_id: 'test-001',
        thread_id: currentThreadId,
        tool_name: 'shell',
        description: 'Run something',
    })
""")
```

This is the pattern used in most of `test_tool_approval.py` and parts of
`test_extensions.py` (auth card, configure modal). The waiting-approval
regression in `test_tool_approval.py` uses a real tool call instead so it can
exercise backend approval state.
