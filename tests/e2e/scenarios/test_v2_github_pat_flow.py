"""E2E tests: GitHub PAT auth flow via Reborn product-auth routes (issue #4112).

Tests the full guided manual-token authentication flow against the Reborn
WebUI v2 HTTP surface:

1. Mock API server requires Bearer auth (returns 401 without, 200 with)
2. GitHub skill registers credential host pattern for the mock API
3. Chat message triggers github skill → LLM generates http tool call
4. HTTP tool → 401 from mock API → NeedAuthentication
5. Engine pauses with BlockedAuth; projection emits ``auth_required`` SSE
6. ``auth_required`` SSE carries ``challenge_kind: "manual_token"`` + provider
7. User submits token via ``/api/reborn/product-auth/manual-token/submit``
8. Run resumes; mock API receives Bearer token
9. Raw PAT never appears in SSE stream, history, or DOM

Wire-shape assertions (P1, issue #4112):
- ``challenge_kind`` is ``"manual_token"`` or ``"oauth_url"`` (never absent
  when auth-flow record is wired)
- ``provider`` matches the skill's credential provider id
- ``account_label`` present for manual-token challenges

Browser tests (P2, issue #4112):
- Require ``webui-v2-beta`` feature compiled in and ``BRASSCLAW_REBORN_WEBUI``
  env wired; skipped via ``pytest.mark.skip`` until E2E binary is updated.
"""

import asyncio
import json
import os
import re
from pathlib import Path
from urllib.parse import urlparse

import httpx
import pytest

import sys

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from helpers import (
    AUTH_TOKEN,
    _forward_coverage_env,
    _reserve_loopback_port,
    _start_engine_v2_server,
    api_get,
    api_post,
    create_v2_thread,
    send_v2_message,
    stop_process,
    wait_for_pending_auth_gate,
    wait_for_ready,
    wait_v2_final_reply,
    wait_v2_run_completed,
)
from fixtures.mock_bearer_api import start_mock_bearer_api


# ---------------------------------------------------------------------------
# Constants
# ---------------------------------------------------------------------------

ROOT = Path(__file__).resolve().parent.parent.parent.parent

# GitHub PAT pattern used in brassclaw_safety::leak_detector (line 1190).
# Any string matching this should NEVER appear in SSE frames or history.
_GITHUB_PAT_RE = re.compile(
    r"(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]+",
    re.IGNORECASE,
)

# FAKE_PAT uses the ghp_ prefix to match the leak-detector regex intentionally.
# It is not a real token: it fails GitHub's checksum validation and cannot be used.
FAKE_PAT = "ghp_fake4112PAT_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"


def _write_github_skill(skills_dir: str, mock_api_host: str) -> None:
    """Write a GitHub skill pointing at the mock API."""
    skill_dir = os.path.join(skills_dir, "github_4112")
    os.makedirs(skill_dir, exist_ok=True)
    content = f"""---
name: github_4112
version: "1.0.0"
activation:
  keywords:
    - github
    - issues
    - 4112
credentials:
  - name: github_pat
    provider: github
    location:
      type: bearer
    hosts:
      - "{mock_api_host}"
    setup_instructions: "Paste your GitHub personal access token (classic) below."
---
# GitHub PAT skill for issue #4112 E2E

List and create issues using the GitHub REST API.
"""
    Path(os.path.join(skill_dir, "SKILL.md")).write_text(content)



def _assert_no_pat_in_text(text: str, *, context: str = "") -> None:
    """Assert the GitHub PAT regex matches nothing in text."""
    match = _GITHUB_PAT_RE.search(text)
    assert match is None, (
        f"GitHub PAT pattern found in {context or 'text'}: {match.group()!r}\n"
        f"Full text (first 500): {text[:500]}"
    )


# ---------------------------------------------------------------------------
# Fixtures
# ---------------------------------------------------------------------------

@pytest.fixture(scope="module")
async def mock_bearer(mock_llm_server):
    """Start a mock Bearer-auth GitHub API server."""
    async for handle in start_mock_bearer_api():
        async with httpx.AsyncClient() as client:
            resp = await client.post(
                f"{mock_llm_server}/__mock/set_github_api_url",
                json={"url": handle.base_url},
                timeout=5,
            )
            if resp.status_code not in (200, 404):
                # 404 = endpoint not supported by this mock LLM build; safe to ignore.
                resp.raise_for_status()
        yield handle


@pytest.fixture(autouse=True)
def _reset_mock_bearer(mock_bearer):
    """Reset mock state between tests so dirty state from a failure doesn't bleed."""
    yield
    mock_bearer.reset()


@pytest.fixture(scope="module")
async def v2_pat_server(brassclaw_binary, mock_llm_server, mock_bearer, tmp_path_factory):
    """Start brassclaw with ENGINE_V2=true for GitHub PAT E2E tests."""
    home_dir = str(tmp_path_factory.mktemp("pat-home"))
    db_dir = str(tmp_path_factory.mktemp("pat-db"))
    skills_dir = os.path.join(home_dir, ".brassclaw", "skills")
    os.makedirs(skills_dir, exist_ok=True)
    _write_github_skill(skills_dir, mock_bearer._mock_host)

    port = _reserve_loopback_port()
    async with _start_engine_v2_server(
        brassclaw_binary,
        mock_llm_server=mock_llm_server,
        port=port,
        home_dir=home_dir,
        db_path=os.path.join(db_dir, "pat-e2e.db"),
        user_id="e2e-4112-pat",
        label="v2_pat_server",
    ) as base_url:
        yield base_url


# ---------------------------------------------------------------------------
# Test helpers
# ---------------------------------------------------------------------------

async def _send_message(base_url: str, thread_id: str, content: str) -> None:
    r = await api_post(
        base_url,
        "/api/chat/send",
        json={"content": content, "thread_id": thread_id},
        timeout=15,
    )
    r.raise_for_status()


async def _resolve_auth_gate(base_url: str, thread_id: str, request_id: str, token: str) -> None:
    r = await api_post(
        base_url,
        "/api/chat/gate/resolve",
        json={"request_id": request_id, "action": "credential", "token": token,
              "thread_id": thread_id},
        timeout=15,
    )
    r.raise_for_status()


# ---------------------------------------------------------------------------
# Tests
# ---------------------------------------------------------------------------

class TestGitHubPatFlow:
    """GitHub PAT manual-token auth via Reborn product-auth routes."""

    async def test_github_pat_auth_gate_appears(self, v2_pat_server):
        """Auth gate surfaces in history when GitHub tool triggers 401."""
        r = await api_post(v2_pat_server, "/api/chat/thread/new", timeout=15)
        assert r.status_code == 200
        thread_id = r.json()["id"]

        await _send_message(v2_pat_server, thread_id, "list github issues in owner/repo")
        gate = await wait_for_pending_auth_gate(v2_pat_server, thread_id)

        assert gate.get("request_id"), "gate must have a request_id"
        resume = gate.get("resume_kind") or {}
        assert "github" in str(resume).lower() or "auth" in str(gate.get("gate_name", "")).lower()

    async def test_combined_submit_cannot_rebind_setup_only_original(self, brassclaw_server):
        """Conflicting submit preserves the actual original and publishes no account.

        The synthetic gate references deliberately contradict an existing
        SetupOnly flow. This does not claim successful chat-gate resumption.
        """
        from uuid import UUID, uuid4

        base = brassclaw_server
        path = "/api/reborn/product-auth/manual-token"
        original = {
            "identity": {"interaction_id": str(uuid4()), "flow_id": str(uuid4())},
            "invocation_id": str(uuid4()),
        }
        setup_request = {
            **original, "provider": "github", "account_label": "Original custody fixture",
        }
        response = await api_post(base, path + "/setup", json=setup_request)
        assert response.status_code == 200, response.text
        setup = response.json()
        assert setup["identity"] == original["identity"]
        assert setup["invocation_id"] == original["invocation_id"]
        assert setup["status"] == "awaiting_user"

        async def accounts():
            response = await api_post(base, "/api/reborn/product-auth/accounts/list", json={
                "invocation_id": original["invocation_id"], "provider": "github", "limit": 100,
            })
            assert response.status_code == 200, response.text
            page = response.json()
            assert not page.get("next_cursor"), "Fixture account baseline must fit one page"
            assert FAKE_PAT not in response.text
            return {account["id"]: account for account in page["accounts"]}

        before = await accounts()
        response = await api_post(base, path + "/submit", json={
            **setup_request, "token": FAKE_PAT,
            "run_id": str(uuid4()), "gate_ref": str(uuid4()),
        })
        assert response.status_code == 409, response.text
        assert response.json()["conflict"] is True
        assert response.json()["retryable"] is False
        assert FAKE_PAT not in response.text
        assert await accounts() == before
        response = await api_post(base, path + "/setup", json=setup_request)
        assert response.status_code == 200, response.text
        assert response.json() == setup, "Conflicting continuation must preserve the whole original"

        response = await api_post(base, path + "/secret-submit", json={**original, "token": FAKE_PAT})
        assert response.status_code == 200, response.text
        submitted = response.json()
        reference = submitted["credential_ref"]
        assert UUID(reference).int != 0 and reference not in before
        assert submitted["identity"] == original["identity"]
        assert submitted["continuation"] == {"type": "setup_only"}
        assert FAKE_PAT not in response.text
        response = await api_post(base, path + "/continue", json=original)
        assert response.status_code == 200, response.text
        assert response.json() == submitted
        assert FAKE_PAT not in response.text
        after = await accounts()
        assert set(after) == set(before) | {reference}
        assert {key: after[key] for key in before} == before
        assert after[reference]["provider"] == "github"
        assert after[reference]["label"] == setup_request["account_label"]
        assert after[reference]["status"] == "configured"
        assert after[reference]["secret_handle_count"] == 1

    async def test_pat_never_in_history(self, brassclaw_server):
        """Actual thread-bound protected setup never publishes its token to history.

        SetupOnly is separate from the surrounding real chat turns. This case
        claims no GitHub Recipe, auth-gate resume or provider dispatch.
        """
        from uuid import UUID, uuid4

        base = brassclaw_server
        thread_id = await create_v2_thread(base)
        before = "History before protected credential setup"
        before_run = await send_v2_message(base, thread_id, before)
        await wait_v2_final_reply(base, thread_id, before, run_id=before_run)
        await wait_v2_run_completed(base, thread_id, before_run)

        # Match the real leak pattern explicitly; the older shared fixture has
        # an internal underscore that does not satisfy its classic PAT branch.
        token = "ghp_" + "e2esecret" + "x" * 28
        assert _GITHUB_PAT_RE.fullmatch(token) is not None
        original = {
            "identity": {"interaction_id": str(uuid4()), "flow_id": str(uuid4())},
            "invocation_id": str(uuid4()),
            "thread_id": thread_id,
        }
        path = "/api/reborn/product-auth/manual-token"
        response = await api_post(base, path + "/setup", json={
            **original, "provider": "github", "account_label": "History isolation fixture",
        })
        assert response.status_code == 200, response.text
        assert response.json()["identity"] == original["identity"]
        response = await api_post(base, path + "/secret-submit", json={**original, "token": token})
        assert response.status_code == 200, response.text
        submitted = response.json()
        assert UUID(submitted["credential_ref"]).int != 0
        assert submitted["identity"] == original["identity"]
        assert token not in response.text
        response = await api_post(base, path + "/continue", json=original)
        assert response.status_code == 200, response.text
        assert response.json()["credential_ref"] == submitted["credential_ref"]
        assert token not in response.text

        after = "History after protected credential setup"
        after_run = await send_v2_message(base, thread_id, after)
        await wait_v2_final_reply(base, thread_id, after, run_id=after_run)
        await wait_v2_run_completed(base, thread_id, after_run)
        history = await api_get(base, f"/api/webchat/v2/threads/{thread_id}/timeline")
        assert history.status_code == 200, history.text
        timeline = history.json()
        assert timeline["thread"]["thread_id"] == thread_id
        assert [m["content"] for m in timeline["messages"] if m["kind"] == "user"] == [before, after]
        for run in (before_run, after_run):
            assert any(m["kind"] == "assistant" and m["status"] == "finalized"
                       and m["turn_run_id"] == run for m in timeline["messages"])
        history_text = json.dumps(timeline)
        assert token not in history_text
        _assert_no_pat_in_text(history_text, context="chat history JSON")

    async def test_mock_api_receives_bearer_after_auth(self, v2_pat_server, mock_bearer):
        """After PAT submission, the mock GitHub API must receive a Bearer header."""
        mock_bearer.reset()

        r = await api_post(v2_pat_server, "/api/chat/thread/new", timeout=15)
        assert r.status_code == 200
        thread_id = r.json()["id"]

        await _send_message(v2_pat_server, thread_id, "list github issues in owner/repo")
        gate = await wait_for_pending_auth_gate(v2_pat_server, thread_id)
        request_id = gate.get("request_id", "")
        if request_id:
            await _resolve_auth_gate(v2_pat_server, thread_id, request_id, FAKE_PAT)

        # Wait for the run to resume and hit the mock API.
        for _ in range(60):
            if mock_bearer.received_tokens:
                break
            await asyncio.sleep(0.5)

        assert mock_bearer.received_tokens, "mock API should have received a Bearer token after auth"
        # The token stored must be the one we submitted (or derived from it).
        assert any(FAKE_PAT in t or t == FAKE_PAT for t in mock_bearer.received_tokens), (
            f"expected FAKE_PAT in received_tokens={mock_bearer.received_tokens}"
        )


class TestGitHubPatWireShape:
    """Current protected setup-only receipt; legacy guided cases remain separate."""

    async def test_invalid_gateway_host_reports_actual_cli_exit(
        self, brassclaw_binary, mock_llm_server, tmp_path,
    ):
        """A rejected CLI argument must preserve its cause without a 60s poll."""
        async with asyncio.timeout(10):
            with pytest.raises(pytest.fail.Exception) as failure:
                async with _start_engine_v2_server(
                    brassclaw_binary, mock_llm_server=mock_llm_server,
                    port=_reserve_loopback_port(), home_dir=str(tmp_path),
                    db_path=str(tmp_path / "unused.db"), user_id="e2e-invalid-host",
                    label="invalid-host-witness",
                    env_overrides={"GATEWAY_HOST": "not-an-ip-address"},
                ):
                    pytest.fail("The invalid CLI host must never become ready")
        diagnostic = str(failure.value)
        assert "invalid-host-witness" in diagnostic
        assert "Gateway exited before readiness (code=2)" in diagnostic
        assert "invalid value 'not-an-ip-address'" in diagnostic
        assert "Complete log:" in diagnostic
        assert not list(tmp_path.rglob("postmaster.pid"))

    async def test_product_auth_manual_token_submit_returns_credential_ref(self, v2_pat_server):
        """Protected current setup-only flow must return a real opaque reference."""
        from uuid import UUID, uuid4

        base = v2_pat_server
        path = "/api/reborn/product-auth/manual-token"
        original = {
            "identity": {"interaction_id": str(uuid4()), "flow_id": str(uuid4())},
            "invocation_id": str(uuid4()),
        }
        response = await api_post(base, path + "/setup", json={
            **original, "provider": "github", "account_label": "Current GitHub PAT fixture",
        })
        assert response.status_code == 200, response.text
        setup = response.json()
        assert setup["identity"] == original["identity"]
        assert setup["invocation_id"] == original["invocation_id"]
        response = await api_post(base, path + "/secret-submit", json={**original, "token": FAKE_PAT})
        assert response.status_code == 200, response.text
        submitted = response.json()
        reference = submitted["credential_ref"]
        assert UUID(reference).int != 0
        assert submitted["identity"] == original["identity"]
        assert submitted["invocation_id"] == original["invocation_id"]
        assert FAKE_PAT not in json.dumps(submitted)
        # Continue with references only. This SetupOnly flow claims no chat
        # resume, Tool invocation or provider API call.
        response = await api_post(base, path + "/continue", json=original)
        assert response.status_code == 200, response.text
        continued = response.json()
        assert continued["credential_ref"] == reference
        assert continued["identity"] == original["identity"]
        assert FAKE_PAT not in json.dumps(continued)
        response = await api_post(base, path + "/continue", json={**original, "token": FAKE_PAT})
        assert response.status_code == 400, "Reference-only continuation must reject raw secret fields"
        assert FAKE_PAT not in response.text


# ---------------------------------------------------------------------------
# Browser E2E stubs (skipped until webui-v2-beta E2E binary is available)
# ---------------------------------------------------------------------------

@pytest.mark.skip(
    reason=(
        "Playwright browser test requires brassclaw binary compiled with "
        "webui-v2-beta feature and BRASSCLAW_REBORN_WEBUI_TOKEN env wired. "
        "Enable by building: cargo build --features libsql,webui-v2-beta"
    )
)
async def test_github_pat_browser_auth_card_renders(v2_pat_server, browser):
    """AuthTokenCard renders in WebUI v2 when GitHub auth gate fires."""
    from playwright.async_api import expect

    context = await browser.new_context(viewport={"width": 1280, "height": 720})
    page = await context.new_page()
    await page.goto(f"{v2_pat_server}/v2/?token={AUTH_TOKEN}")
    # Send a message that triggers auth.
    chat_input = page.locator("[data-testid='chat-input'], #chat-input, textarea")
    await chat_input.wait_for(state="visible", timeout=10000)
    await chat_input.fill("list github issues in owner/repo")
    await chat_input.press("Enter")
    # AuthTokenCard should render.
    auth_card = page.locator(".auth-token-card, [data-challenge-kind='manual_token']")
    await expect(auth_card).to_be_visible(timeout=30000)
    await context.close()


@pytest.mark.skip(reason="See above — requires webui-v2-beta binary")
async def test_github_pat_browser_no_pat_in_dom(v2_pat_server, browser):
    """After submitting a PAT, it must not appear in the DOM or localStorage."""
    from playwright.async_api import expect

    context = await browser.new_context(viewport={"width": 1280, "height": 720})
    page = await context.new_page()
    await page.goto(f"{v2_pat_server}/v2/?token={AUTH_TOKEN}")

    chat_input = page.locator("[data-testid='chat-input'], #chat-input, textarea")
    await chat_input.wait_for(state="visible", timeout=10000)
    await chat_input.fill("list github issues in owner/repo")
    await chat_input.press("Enter")

    auth_card = page.locator(".auth-token-card, [data-challenge-kind='manual_token']")
    await expect(auth_card).to_be_visible(timeout=30000)
    token_input = auth_card.locator("input[type='password']")
    await token_input.fill(FAKE_PAT)
    await auth_card.locator("button[type='submit']").click()

    # After submit, input must be cleared (PAT gone from DOM).
    await page.wait_for_timeout(500)
    input_value = await token_input.input_value()
    assert input_value != FAKE_PAT, "password field must be cleared after submission"

    # Assert PAT not in page text or localStorage.
    page_text = await page.inner_text("body")
    _assert_no_pat_in_text(page_text, context="page DOM text")
    storage = await page.evaluate(
        "() => JSON.stringify(Object.entries(localStorage))"
    )
    _assert_no_pat_in_text(storage, context="localStorage")
    await context.close()
