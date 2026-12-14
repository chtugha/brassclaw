"""Dedicated Reborn gateway smoke E2E.

This is intentionally small. The Rust Reborn gate proves the host/runtime
architecture. This Playwright/API smoke test proves the reborn-main branch still
boots an isolated current gateway, serves the browser shell, persists a normal
chat turn, and completes a simple tool-capable turn without duplicate terminal
assistant responses.
"""

import os
import socket
from pathlib import Path

import pytest
from playwright.async_api import expect

from gateway_process import (
    GatewayTestDirectory, gateway_diagnostics, start_gateway, stop_gateway, wait_gateway_ready,
)
from helpers import (
    AUTH_TOKEN, api_get, create_v2_thread, send_v2_message, sse_stream,
    wait_v2_completed_projection, wait_v2_final_reply,
)
from gateway_model_fixture import configure_mock_model

def _find_free_port() -> int:
    """Ask the OS for an available loopback port.

    The returned port is only a startup hint; the gateway fixture retries with a
    fresh port pair if another process wins the bind race before brassclaw starts.
    """
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def _forward_coverage_env(env: dict[str, str]) -> None:
    for key, value in os.environ.items():
        if key.startswith(("CARGO_LLVM_COV", "LLVM_")) or key in {
            "CARGO_ENCODED_RUSTFLAGS",
            "CARGO_INCREMENTAL",
        }:
            env[key] = value


@pytest.fixture(scope="module")
async def reborn_gateway_server(brassclaw_binary, mock_llm_server):
    """Start an isolated gateway configured through the current provider API."""
    home_resources = GatewayTestDirectory(prefix="brassclaw-reborn-gateway-home-")
    home_dir = Path(home_resources.name)
    base_dir = home_dir / ".brassclaw"
    base_dir.mkdir(parents=True, exist_ok=True)

    proc = None
    base_url = None
    last_stderr = ""
    last_gateway_port = None

    for attempt in range(1, 4):
        gateway_port = _find_free_port()
        last_gateway_port = gateway_port

        # Provider/model/prefix settings are persisted through the real API below.
        # The owned helper initializes its dedicated PostgreSQL cluster.
        env = {
            "PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": str(home_dir),
            "BRASSCLAW_BASE_DIR": str(base_dir), "RUST_LOG": "brassclaw=info",
            "RUST_BACKTRACE": "1", "GATEWAY_HOST": "127.0.0.1", "GATEWAY_PORT": str(gateway_port),
            "BRASSCLAW_REBORN_WEBUI_TOKEN": AUTH_TOKEN,
            "BRASSCLAW_REBORN_WEBUI_USER_ID": "reborn-gateway-e2e-user",
            "BRASSCLAW_EMBEDDED_PG_LISTEN_ADDRESSES": "127.0.0.1",
        }
        _forward_coverage_env(env)

        proc = await start_gateway(brassclaw_binary, env, gateway_port)
        base_url = f"http://127.0.0.1:{gateway_port}"

        try:
            await wait_gateway_ready(proc, f"{base_url}", timeout=60)
            break
        except TimeoutError:
            if proc.returncode is None:
                await stop_gateway(proc)
            last_stderr = gateway_diagnostics(proc)
            proc = None
    else:
        pytest.fail(
            "Reborn gateway smoke server failed to start after 3 attempts.\n"
            f"Last attempted port: {last_gateway_port}\n"
            f"stderr:\n{last_stderr}"
        )

    try:
        await configure_mock_model(base_url, mock_llm_server)
        yield base_url
    finally:
        if proc is not None and proc.returncode is None:
            await stop_gateway(proc)
        home_resources.cleanup()


@pytest.fixture
async def reborn_gateway_page(reborn_gateway_server, browser):
    context = await browser.new_context(viewport={"width": 1280, "height": 720})
    page = await context.new_page()
    await page.goto(f"{reborn_gateway_server}/?token={AUTH_TOKEN}")
    try:
        await expect(page.locator('a[href="/chat"]')).to_be_visible(timeout=15000)
        await expect(page.locator("textarea")).to_be_visible()
        yield page
    finally:
        await context.close()


async def test_reborn_gateway_loads_current_shell(reborn_gateway_page):
    """The real product serves the current React shell and supported navigation."""
    for route in ("chat", "automations", "extensions/installed", "settings/inference"):
        await expect(reborn_gateway_page.locator(f'a[href="/{route}"]')).to_be_visible()
    for route in ("missions", "routines"):
        await expect(reborn_gateway_page.locator(f'a[href="/{route}"]')).to_have_count(0)


async def test_reborn_gateway_persists_text_and_tool_turns_without_duplicate_response(
    reborn_gateway_server, mock_llm_server,
):
    """A model turn and a selected Tool Recipe each produce one terminal response."""
    thread_id = await create_v2_thread(reborn_gateway_server)

    async def completed(run_id):
        # A finalized reply can precede the run's completion acknowledgement.
        # Wait on the original run; never retry the next message after busy.
        async with sse_stream(
            reborn_gateway_server, path=f"/api/webchat/v2/threads/{thread_id}/events",
        ) as stream:
            assert stream.status == 200
            assert "text/event-stream" in stream.headers.get("Content-Type", "")
            await wait_v2_completed_projection(stream, run_id)

    text_prompt = "reborn gateway smoke: what is 2+2?"
    text_run = await send_v2_message(reborn_gateway_server, thread_id, text_prompt)
    text_turn = await wait_v2_final_reply(
        reborn_gateway_server, thread_id, text_prompt, run_id=text_run,
    )
    assert "4" in (text_turn["content"] or "")
    await completed(text_run)

    # The current approved ordinary Recipe calls the real host.post_reply Tool.
    # The legacy model-side echo/tool_calls DTO is not the current public API.
    before_tool = await api_get(mock_llm_server, "/__mock/last_chat_request", timeout=10)
    before_tool.raise_for_status()
    model_request = before_tool.json()
    assert model_request, "The unmatched text turn must reach the actual mock transport"
    literal = "reborn gateway smoke tool result ü {{data}}"
    tool_prompt = f"publish literal reply {literal}"
    tool_run = await send_v2_message(reborn_gateway_server, thread_id, tool_prompt)
    tool_turn = await wait_v2_final_reply(
        reborn_gateway_server, thread_id, tool_prompt, run_id=tool_run,
    )
    assert tool_turn["content"] == literal
    await completed(tool_run)
    after_tool = await api_get(mock_llm_server, "/__mock/last_chat_request", timeout=10)
    after_tool.raise_for_status()
    assert after_tool.json() == model_request, "Matched Tool Recipe must execute without a new model call"

    history_response = await api_get(
        reborn_gateway_server,
        f"/api/webchat/v2/threads/{thread_id}/timeline",
        timeout=15,
    )
    history_response.raise_for_status()
    matching_tool_turns = [
        turn
        for turn in history_response.json()["messages"]
        if turn["turn_run_id"] == tool_run and turn["kind"] == "assistant"
        and turn["status"] == "finalized"
    ]
    assert len(matching_tool_turns) == 1, (
        "Expected one terminal assistant response for the tool prompt, got "
        f"{len(matching_tool_turns)} turns: {matching_tool_turns}"
    )
