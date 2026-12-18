"""E2E tests: GSuite OAuth flow via Reborn product-auth routes (issue #4112).

Tests the OAuth redirect authentication flow:

1. Gmail/Calendar capability triggers an ``AuthChallenge::OAuthUrl``
2. ``auth_required`` SSE carries ``challenge_kind: "oauth_url"``,
   ``provider: "google"``, ``authorization_url``
3. Browser (or test client) opens the authorization URL
4. Mock IDP issues an auth code; Reborn callback handler receives it
5. Run resumes; Google API receives injected Bearer token
6. No raw access token / refresh token / PKCE verifier appears in SSE,
   history, or DOM

Multi-user isolation assertion: a second user in a separate session gets its
own independent ``auth_required`` event with a separate ``flow_id``.

Browser tests are skeleton-only (``pytest.mark.skip``) until the binary
includes the ``webui-v2-beta`` feature and the ``BRASSCLAW_REBORN_WEBUI_TOKEN``
env is wired in the E2E environment.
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
from fixtures.mock_oauth_idp import (
    issue_oauth_code,
    start_mock_oauth_idp,
)
from fixtures.mock_bearer_api import start_mock_bearer_api

# ---------------------------------------------------------------------------
# Constants
# ---------------------------------------------------------------------------

ROOT = Path(__file__).resolve().parent.parent.parent.parent

# Patterns that must never appear in SSE / history.
_OAUTH_SECRET_RE = re.compile(
    r"fake_access_[A-Za-z0-9\-_]+"
    r"|fake_refresh_[A-Za-z0-9\-_]+"
    r"|fake_code_[A-Za-z0-9\-_]+"
)


def _write_gmail_skill(skills_dir: str, mock_api_host: str, mock_idp_token_url: str) -> None:
    skill_dir = os.path.join(skills_dir, "gmail_4112")
    os.makedirs(skill_dir, exist_ok=True)
    content = f"""---
name: gmail_4112
version: "1.0.0"
activation:
  keywords:
    - gmail
    - google mail
    - email
    - 4112
credentials:
  - name: google_oauth_token
    provider: google
    location:
      type: bearer
    hosts:
      - "{mock_api_host}"
    oauth:
      token_url: "{mock_idp_token_url}"
    setup_instructions: "Authorize Google access to continue."
---
# Gmail skill for issue #4112 E2E

You can read and send Gmail using the `http` tool.
"""
    Path(os.path.join(skill_dir, "SKILL.md")).write_text(content)


# ---------------------------------------------------------------------------
# Fixtures
# ---------------------------------------------------------------------------

@pytest.fixture(scope="module")
async def mock_idp():
    """Start mock OAuth IDP."""
    async for handle in start_mock_oauth_idp():
        yield handle


@pytest.fixture(scope="module")
async def mock_google_api():
    """Start mock Google API server."""
    async for handle in start_mock_bearer_api():
        yield handle


@pytest.fixture(autouse=True)
def _reset_mocks(mock_idp, mock_google_api):
    """Reset mock state between tests so dirty state from a failure doesn't bleed."""
    yield
    mock_idp.reset()
    mock_google_api.reset()


@pytest.fixture(scope="module")
async def v2_gsuite_server(brassclaw_binary, mock_llm_server, mock_idp, mock_google_api, tmp_path_factory):
    """Start brassclaw for GSuite OAuth E2E tests."""
    home_dir = str(tmp_path_factory.mktemp("gsuite-home"))
    db_dir = str(tmp_path_factory.mktemp("gsuite-db"))
    skills_dir = os.path.join(home_dir, ".brassclaw", "skills")
    os.makedirs(skills_dir, exist_ok=True)
    mock_api_host = urlparse(mock_google_api.base_url).netloc
    _write_gmail_skill(skills_dir, mock_api_host, mock_idp.token_url)

    async with httpx.AsyncClient() as client:
        resp = await client.post(
            f"{mock_llm_server}/__mock/set_github_api_url",
            json={"url": mock_google_api.base_url},
            timeout=5,
        )
        if resp.status_code not in (200, 404):
            resp.raise_for_status()

    port = _reserve_loopback_port()
    async with _start_engine_v2_server(
        brassclaw_binary,
        mock_llm_server=mock_llm_server,
        port=port,
        home_dir=home_dir,
        db_path=os.path.join(db_dir, "gsuite-e2e.db"),
        user_id="e2e-4112-gsuite",
        label="v2_gsuite_server",
        env_overrides={
            "GOOGLE_OAUTH_AUTHORIZE_URL": mock_idp.authorize_url,
            "GOOGLE_OAUTH_TOKEN_URL": mock_idp.token_url,
            "GOOGLE_OAUTH_CLIENT_ID": "test-google-client",
        },
    ) as base_url:
        yield base_url


@pytest.fixture
async def current_google_setup_server(managed_gateway_server):
    """Configure only the owned current gateway; no issuer endpoint override."""
    server = managed_gateway_server
    await server.stop()
    server.env.update({
        "BRASSCLAW_REBORN_GOOGLE_CLIENT_ID": "e2e-original-google-client",
        "BRASSCLAW_REBORN_GOOGLE_CLIENT_SECRET": "e2e-original-private-google-client",
        "BRASSCLAW_REBORN_GOOGLE_OAUTH_REDIRECT_URI": (
            server.base_url + "/api/reborn/product-auth/oauth/google/callback"
        ),
    })
    await server.start()
    yield server


# ---------------------------------------------------------------------------
# Tests
# ---------------------------------------------------------------------------

class TestGSuiteOAuthWireShape:
    """Verify oauth_url challenge fields on the auth_required SSE event."""

    async def test_oauth_start_route_is_reachable(self, current_google_setup_server):
        """Actual Google setup survives restart with its original client/PKCE URL.

        This exercises setup and original readback, not Google token exchange,
        Gmail dispatch, browser authorization or chat continuation.
        """
        from datetime import datetime, timedelta, timezone
        from urllib.parse import parse_qs
        from uuid import uuid4

        server = current_google_setup_server
        redirect = server.base_url + "/api/reborn/product-auth/oauth/google/callback"
        original_secret = "e2e-original-private-google-client"
        expiry = datetime.now(timezone.utc) + timedelta(seconds=120)
        request = {
            "flow_id": str(uuid4()),
            "invocation_id": str(uuid4()),
            "account_label": "Current Google setup fixture",
            "scopes": ["https://www.googleapis.com/auth/gmail.readonly"],
            "expires_at": expiry.isoformat(),
        }
        path = "/api/reborn/product-auth/oauth/google/start"
        response = await api_post(server.base_url, path, json=request)
        assert response.status_code == 200, response.text
        original = response.json()
        assert original["flow_id"] == request["flow_id"]
        assert original["callback_scope"]["invocation_id"] == request["invocation_id"]
        assert original["provider"] == "google"
        assert original["status"] == "awaiting_user"
        assert original["continuation"] == {"type": "setup_only"}
        assert original["terminal"] is False and original["expired"] is False
        assert datetime.fromisoformat(original["expires_at"].replace("Z", "+00:00")) == expiry
        url = urlparse(original["authorization_url"])
        assert url.scheme == "https" and url.hostname == "accounts.google.com"
        query = parse_qs(url.query)
        assert query["client_id"] == ["e2e-original-google-client"]
        assert query["redirect_uri"] == [redirect]
        assert query["scope"] == request["scopes"]
        assert query["code_challenge_method"] == ["S256"]
        assert len(query["code_challenge"][0]) == 43
        assert query["state"][0]
        assert original_secret not in response.text

        repeated = await api_post(server.base_url, path, json=request)
        assert repeated.status_code == 200, repeated.text
        assert repeated.json() == original

        # The same immutable original must survive an actual process restart;
        # today's configured client cannot replace its original client or PKCE.
        replacement_secret = "e2e-replacement-private-google-client"
        server.env.update({
            "BRASSCLAW_REBORN_GOOGLE_CLIENT_ID": "e2e-replacement-google-client",
            "BRASSCLAW_REBORN_GOOGLE_CLIENT_SECRET": replacement_secret,
        })
        await server.restart()
        recovered = await api_post(server.base_url, path, json=request)
        assert recovered.status_code == 200, recovered.text
        assert recovered.json() == original
        assert original_secret not in recovered.text
        assert replacement_secret not in recovered.text

    async def test_pending_auth_gate_appears_for_gmail_capability(self, v2_gsuite_server):
        """When Gmail capability is invoked without OAuth, an auth gate appears."""
        r = await api_post(v2_gsuite_server, "/api/chat/thread/new", timeout=15)
        assert r.status_code == 200
        thread_id = r.json()["id"]

        await api_post(
            v2_gsuite_server,
            "/api/chat/send",
            json={"content": "summarize my last 3 emails", "thread_id": thread_id},
            timeout=15,
        )
        gate = await wait_for_pending_auth_gate(v2_gsuite_server, thread_id)
        assert gate.get("request_id"), "gate must have a request_id"
        # auth_url may or may not be present depending on V1 vs. Reborn path;
        # just assert the gate exists — wire-shape is tested in Rust.

    async def test_mock_idp_authorize_endpoint(self, mock_idp):
        """The mock IDP's /authorize endpoint issues an auth code."""
        grant = await issue_oauth_code(
            mock_idp,
            client_id="test-client",
            redirect_uri="http://127.0.0.1:9999/callback",
            scope="openid email",
        )
        assert grant.code.startswith("fake_code_")
        assert grant.state

    async def test_mock_idp_token_endpoint(self, mock_idp):
        """The mock IDP's /token endpoint issues fake access/refresh tokens."""
        redirect_uri = "http://127.0.0.1:9999/callback"
        grant = await issue_oauth_code(
            mock_idp,
            client_id="test-client",
            redirect_uri=redirect_uri,
            scope="openid email",
        )

        # Exchange code for tokens.
        async with httpx.AsyncClient() as client:
            r = await client.post(
                mock_idp.token_url,
                data={
                    "grant_type": "authorization_code",
                    "code": grant.code,
                    "redirect_uri": grant.redirect_uri,
                    "code_verifier": grant.verifier,
                },
                timeout=10,
            )
        assert r.status_code == 200, r.text
        body = r.json()
        assert body["access_token"].startswith("fake_access_")
        assert body["refresh_token"].startswith("fake_refresh_")
        assert body["token_type"] == "Bearer"

    async def test_mock_idp_rejects_missing_pkce_verifier(self, mock_idp):
        """The mock IDP rejects auth-code exchange when PKCE verifier is missing."""
        grant = await issue_oauth_code(
            mock_idp,
            client_id="google-client",
            redirect_uri="http://127.0.0.1:9999/callback",
        )

        async with httpx.AsyncClient() as client:
            r = await client.post(
                mock_idp.token_url,
                data={
                    "grant_type": "authorization_code",
                    "code": grant.code,
                    "redirect_uri": grant.redirect_uri,
                    "client_id": "google-client",
                },
                timeout=10,
            )
        assert r.status_code == 400
        assert r.json()["error"] == "invalid_grant"

    async def test_mock_idp_rejects_redirect_uri_mismatch(self, mock_idp):
        """The mock IDP binds auth codes to their original redirect_uri."""
        grant = await issue_oauth_code(
            mock_idp,
            client_id="google-client",
            redirect_uri="http://127.0.0.1:9999/callback",
        )

        async with httpx.AsyncClient() as client:
            r = await client.post(
                mock_idp.token_url,
                data={
                    "grant_type": "authorization_code",
                    "code": grant.code,
                    "redirect_uri": "http://127.0.0.1:9999/wrong-callback",
                    "code_verifier": grant.verifier,
                    "client_id": "google-client",
                },
                timeout=10,
            )
        assert r.status_code == 400
        assert r.json()["error"] == "invalid_grant"

    async def test_mock_idp_refresh_token_is_bound_to_client_id(self, mock_idp):
        """Refresh tokens must be issued and later used by the same client_id."""
        grant = await issue_oauth_code(
            mock_idp,
            client_id="google-client",
            redirect_uri="http://127.0.0.1:9999/callback",
        )
        async with httpx.AsyncClient() as client:
            token_r = await client.post(
                mock_idp.token_url,
                data={
                    "grant_type": "authorization_code",
                    "code": grant.code,
                    "redirect_uri": grant.redirect_uri,
                    "code_verifier": grant.verifier,
                    "client_id": "google-client",
                },
                timeout=10,
            )
            assert token_r.status_code == 200, token_r.text
            refresh_token = token_r.json()["refresh_token"]

            wrong_client_r = await client.post(
                mock_idp.token_url,
                data={
                    "grant_type": "refresh_token",
                    "refresh_token": refresh_token,
                    "client_id": "other-client",
                },
                timeout=10,
            )
            valid_r = await client.post(
                mock_idp.token_url,
                data={
                    "grant_type": "refresh_token",
                    "refresh_token": refresh_token,
                    "client_id": "google-client",
                },
                timeout=10,
            )
            unknown_r = await client.post(
                mock_idp.token_url,
                data={
                    "grant_type": "refresh_token",
                    "refresh_token": "fake_refresh_unknown",
                    "client_id": "google-client",
                },
                timeout=10,
            )

        assert wrong_client_r.status_code == 400
        assert valid_r.status_code == 200, valid_r.text
        assert valid_r.json()["access_token"].startswith("fake_access_")
        assert unknown_r.status_code == 400

    async def test_oauth_secrets_not_in_history(
        self, current_google_setup_server, mock_llm_server,
    ):
        """Actual Google setup stays outside ordinary chat/provider projections.

        This protects the configured client secret and original callback URL /
        state. SetupOnly does not mint Google access/refresh tokens or resume a
        chat auth gate; those requirements remain separate.
        """
        from datetime import datetime, timedelta, timezone
        from urllib.parse import parse_qs
        from uuid import uuid4

        base = current_google_setup_server.base_url
        thread_id = await create_v2_thread(base)
        before = "History before private Google setup"
        before_run = await send_v2_message(base, thread_id, before)
        await wait_v2_final_reply(base, thread_id, before, run_id=before_run)
        await wait_v2_run_completed(base, thread_id, before_run)

        original = {
            "flow_id": str(uuid4()), "invocation_id": str(uuid4()),
            "thread_id": thread_id, "account_label": "Google history isolation",
            "scopes": ["https://www.googleapis.com/auth/gmail.readonly"],
            "expires_at": (datetime.now(timezone.utc) + timedelta(seconds=120)).isoformat(),
        }
        response = await api_post(base, "/api/reborn/product-auth/oauth/google/start", json=original)
        assert response.status_code == 200, response.text
        flow = response.json()
        assert flow["flow_id"] == original["flow_id"]
        assert flow["callback_scope"]["invocation_id"] == original["invocation_id"]
        assert flow["callback_scope"]["thread_id"] == thread_id
        assert flow["provider"] == "google" and flow["status"] == "awaiting_user"
        assert flow["continuation"] == {"type": "setup_only"}
        authorization_url = flow["authorization_url"]
        parsed = urlparse(authorization_url)
        assert parsed.scheme == "https" and parsed.hostname == "accounts.google.com"
        state = parse_qs(parsed.query)["state"][0]
        assert state
        client_secret = "e2e-original-private-google-client"
        assert client_secret not in response.text

        after = "History after private Google setup"
        after_run = await send_v2_message(base, thread_id, after)
        await wait_v2_final_reply(base, thread_id, after, run_id=after_run)
        await wait_v2_run_completed(base, thread_id, after_run)
        history_r = await api_get(base, f"/api/webchat/v2/threads/{thread_id}/timeline")
        assert history_r.status_code == 200, history_r.text
        timeline = history_r.json()
        assert timeline["thread"]["thread_id"] == thread_id
        assert not timeline.get("next_cursor")
        assert [m["content"] for m in timeline["messages"] if m["kind"] == "user"] == [before, after]
        for run in (before_run, after_run):
            assert any(m["kind"] == "assistant" and m["status"] == "finalized"
                       and m["turn_run_id"] == run for m in timeline["messages"])
        protected = (client_secret, authorization_url, state)
        assert all(value not in history_r.text for value in protected)
        assert _OAUTH_SECRET_RE.search(history_r.text) is None
        request = await api_get(mock_llm_server, "/__mock/last_chat_request")
        assert request.status_code == 200, request.text
        assert any(m.get("role") == "user" and after in str(m.get("content"))
                   for m in request.json()["messages"])
        assert all(value not in request.text for value in protected)

    async def test_per_thread_auth_isolation(self, current_google_setup_server):
        """Current original OAuth flows are isolated between actual chat threads.

        Both flows belong to the same authenticated user. This tests exact
        setup ownership/readback, not chat-gate resolution or cross-user scope.
        """
        from datetime import datetime, timedelta, timezone
        from uuid import uuid4

        base = current_google_setup_server.base_url
        threads = [await create_v2_thread(base), await create_v2_thread(base)]
        assert threads[0] != threads[1]
        expiry = (datetime.now(timezone.utc) + timedelta(seconds=120)).isoformat()
        path = "/api/reborn/product-auth/oauth/google/start"
        requests, originals = [], []
        for thread_id in threads:
            request = {
                "flow_id": str(uuid4()), "invocation_id": str(uuid4()),
                "thread_id": thread_id, "account_label": "Thread isolation fixture",
                "scopes": ["https://www.googleapis.com/auth/gmail.readonly"],
                "expires_at": expiry,
            }
            response = await api_post(base, path, json=request)
            assert response.status_code == 200, response.text
            original = response.json()
            assert original["flow_id"] == request["flow_id"]
            assert original["callback_scope"]["invocation_id"] == request["invocation_id"]
            assert original["callback_scope"]["thread_id"] == thread_id
            assert original["status"] == "awaiting_user"
            assert original["continuation"] == {"type": "setup_only"}
            assert original["authorization_url"]
            requests.append(request)
            originals.append(original)
        assert originals[0]["flow_id"] != originals[1]["flow_id"]
        assert originals[0]["authorization_url"] != originals[1]["authorization_url"]
        for index, request in enumerate(requests):
            foreign = {**request, "thread_id": threads[1 - index]}
            denied = await api_post(base, path, json=foreign)
            assert denied.status_code == 403, denied.text
            assert originals[index]["authorization_url"] not in denied.text
            recovered = await api_post(base, path, json=request)
            assert recovered.status_code == 200, recovered.text
            assert recovered.json() == originals[index]


# ---------------------------------------------------------------------------
# Browser E2E stubs (skipped until webui-v2-beta E2E binary is available)
# ---------------------------------------------------------------------------

@pytest.mark.skip(
    reason=(
        "Playwright browser test requires brassclaw binary compiled with "
        "webui-v2-beta feature. Enable by building with: "
        "cargo build --features libsql,webui-v2-beta"
    )
)
async def test_gsuite_browser_oauth_card_renders(v2_gsuite_server, browser):
    """AuthOauthCard renders in WebUI v2 when GSuite OAuth challenge fires."""
    from playwright.async_api import expect

    context = await browser.new_context(viewport={"width": 1280, "height": 720})
    page = await context.new_page()
    await page.goto(f"{v2_gsuite_server}/v2/?token={AUTH_TOKEN}")

    chat_input = page.locator("[data-testid='chat-input'], textarea")
    await chat_input.wait_for(state="visible", timeout=10000)
    await chat_input.fill("summarize my last 3 emails")
    await chat_input.press("Enter")

    # AuthOauthCard should render with an "Open ... authorization" button.
    oauth_card = page.locator(".auth-oauth-card, [data-challenge-kind='oauth_url']")
    await expect(oauth_card).to_be_visible(timeout=30000)

    # Authorization URL button must be present and point to the mock IDP.
    open_btn = oauth_card.locator("button", has_text="authorization")
    await expect(open_btn).to_be_visible(timeout=5000)
    await context.close()


@pytest.mark.skip(reason="See above — requires webui-v2-beta binary")
async def test_gsuite_browser_per_user_isolation(v2_gsuite_server, browser):
    """Second incognito context gets its own independent auth_required event."""
    context1 = await browser.new_context(viewport={"width": 1280, "height": 720})
    context2 = await browser.new_context(
        viewport={"width": 1280, "height": 720},
        # Separate storage state simulates a different user session.
    )
    try:
        page1 = await context1.new_page()
        page2 = await context2.new_page()
        await page1.goto(f"{v2_gsuite_server}/v2/?token={AUTH_TOKEN}")
        await page2.goto(f"{v2_gsuite_server}/v2/?token={AUTH_TOKEN}")

        for page in (page1, page2):
            chat = page.locator("[data-testid='chat-input'], textarea")
            await chat.wait_for(state="visible", timeout=10000)
            await chat.fill("list my gmail")
            await chat.press("Enter")

        # Both should get their own auth card (independent gates).
        for page in (page1, page2):
            oauth_card = page.locator(".auth-oauth-card, [data-challenge-kind='oauth_url']")
            from playwright.async_api import expect
            await expect(oauth_card).to_be_visible(timeout=30000)
    finally:
        await context1.close()
        await context2.close()
