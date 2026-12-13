"""Current thread-scoped SSE, reconnect, restart and capacity contracts.

Real EventSource/network behavior and actual v2 frames replace removed globals.
Current navigation selects a thread by URL, including after a refresh.
"""

import asyncio
from contextlib import AsyncExitStack
import json

import pytest
from playwright.async_api import expect
from gateway_stream_relay import gateway_stream_relay

from helpers import (
    AUTH_TOKEN, api_get, create_v2_thread, send_v2_message, sse_stream,
    submit_v2_ui_message, wait_for_sse_comment, wait_v2_final_reply,
)


def events_path(thread):
    return f"/api/webchat/v2/threads/{thread}/events"


async def published(base, text):
    thread = await create_v2_thread(base)
    prompt = f"publish literal reply {text}"
    run = await send_v2_message(base, thread, prompt)
    message = await wait_v2_final_reply(base, thread, prompt, run_id=run)
    assert message["content"] == text, message
    return thread, run


async def completed_frame(response, run):
    """Retain the actual cursor of a correlated completed run projection.

    Ordinary serve publishes metadata run status; transcript text is read from
    timeline. A schema variant alone does not mean this caller emits it.
    """
    cursor = None
    data = []
    async with asyncio.timeout(30):
        while True:
            line = await response.content.readline()
            assert line, "SSE closed before the correlated completed run"
            line = line.decode().rstrip("\r\n")
            if line.startswith("id:"):
                cursor = line[3:].strip()
            elif line.startswith("data:"):
                data.append(line[5:].lstrip(" "))
            elif line == "" and data:
                # Field order is unspecified: Axum can write data before id.
                # Dispatch only after the blank line terminating the event.
                frame = json.loads("\n".join(data))
                data = []
                assert "error" not in frame, frame
                if frame.get("type") in ("projection_snapshot", "projection_update"):
                    for item in frame["state"]["items"]:
                        status = item.get("run_status", {})
                        if status.get("run_id") == run and status.get("status") == "completed":
                            assert cursor, frame
                            return cursor, frame


async def open_thread(browser, base, thread):
    context = await browser.new_context()
    try:
        page = await context.new_page()
        await page.goto(f"{base}/chat/{thread}?token={AUTH_TOKEN}")
        await expect(page.locator("textarea")).to_be_visible(timeout=15000)
        return context, page
    except BaseException:
        await context.close()
        raise


@pytest.fixture
async def stream_fault_page(browser, brassclaw_server):
    async with gateway_stream_relay(brassclaw_server) as relay:
        context = await browser.new_context()
        try:
            page = await context.new_page()
            await page.goto(f"{relay.base_url}/?token={AUTH_TOKEN}")
            await expect(page.locator("textarea")).to_be_visible(timeout=15000)
            yield page, relay
        finally:
            await context.close()


async def reconnect(page, relay):
    await relay.disconnect_streams()
    try:
        await expect(page.get_by_text("Disconnected", exact=True)).to_be_visible(timeout=10000)
    finally:
        async with page.expect_response(
            lambda response: "/events" in response.url and response.status == 200,
            timeout=15000,
        ):
            relay.blocked = False


async def test_sse_status_shows_connected(brassclaw_server):
    thread, run = await published(brassclaw_server, "typed SSE delivery")
    async with sse_stream(brassclaw_server, events_path(thread)) as response:
        assert response.status == 200
        assert response.headers["Content-Type"].startswith("text/event-stream")
        _, frame = await completed_frame(response, run)
        assert frame["state"]["thread_id"] == thread


async def test_sse_reconnect_after_disconnect(stream_fault_page):
    page, relay = stream_fault_page
    await submit_v2_ui_message(page, relay.base_url, "publish literal reply before reconnect", "before reconnect")
    await reconnect(page, relay)
    await submit_v2_ui_message(page, relay.base_url, "publish literal reply after reconnect", "after reconnect")
    await expect(page.locator("main .markdown-body")).to_have_count(2)


async def test_sse_reconnect_preserves_chat_history(stream_fault_page):
    page, relay = stream_fault_page
    result = await submit_v2_ui_message(page, relay.base_url, "publish literal reply retained through reconnect", "retained through reconnect")
    await reconnect(page, relay)
    await expect(page.locator("main .markdown-body")).to_have_count(1)
    await expect(page.locator("main .markdown-body")).to_have_text("retained through reconnect")
    response = await api_get(relay.base_url, f"/api/webchat/v2/threads/{result['thread_id']}/timeline")
    response.raise_for_status()
    assert len([message for message in response.json()["messages"] if message["kind"] == "assistant"]) == 1


async def test_tab_switch_does_not_reload_chat_history(page, brassclaw_server):
    await submit_v2_ui_message(page, brassclaw_server, "publish literal reply visibility sentinel", "visibility sentinel")
    reply = page.locator("main .markdown-body")
    await reply.evaluate("element => element.setAttribute('data-e2e-preserved', 'yes')")
    history = []
    def observe(request):
        if "/timeline" in request.url:
            history.append(request.url)
    page.on("request", observe)
    try:
        await page.evaluate("""() => {
            Object.defineProperty(document, 'visibilityState', {configurable:true, get:()=>'hidden'});
            document.dispatchEvent(new Event('visibilitychange'));
        }""")
        await expect(page.get_by_text("Paused while tab is hidden", exact=True)).to_be_visible()
        async with page.expect_response(lambda response: "/events" in response.url and response.status == 200):
            await page.evaluate("""() => {
                Object.defineProperty(document, 'visibilityState', {configurable:true, get:()=>'visible'});
                document.dispatchEvent(new Event('visibilitychange'));
            }""")
        await expect(reply).to_have_attribute("data-e2e-preserved", "yes")
        assert history == [], history
    finally:
        page.remove_listener("request", observe)


async def test_refresh_reopens_explicit_thread_history(page, brassclaw_server):
    result = await submit_v2_ui_message(page, brassclaw_server, "publish literal reply refresh original", "refresh original")
    assert page.url.endswith(f"/chat/{result['thread_id']}")
    await page.reload()
    await expect(page.locator("main .markdown-body")).to_have_text("refresh original", timeout=15000)
    await expect(page.locator("textarea")).to_be_enabled()


async def test_root_does_not_implicitly_select_existing_conversation(page, brassclaw_server):
    existing, _ = await published(brassclaw_server, "unselected conversation")
    await page.reload()
    await expect(page.locator("textarea")).to_be_enabled()
    await expect(page.locator("main .markdown-body")).to_have_count(0)
    result = await submit_v2_ui_message(page, brassclaw_server, "publish literal reply explicitly new", "explicitly new")
    assert result["thread_id"] != existing


async def test_sse_keepalive_comments_arrive(brassclaw_server):
    thread = await create_v2_thread(brassclaw_server)
    async with sse_stream(brassclaw_server, events_path(thread), timeout=50) as response:
        assert response.status == 200
        assert (await wait_for_sse_comment(response, timeout=40)).startswith(":")


async def test_multiple_tabs_receive_same_response(browser, brassclaw_server):
    thread, _ = await published(brassclaw_server, "fanout baseline")
    contexts = []
    try:
        for _ in range(2):
            contexts.append(await open_thread(browser, brassclaw_server, thread))
        for _, page in contexts:
            await expect(page.locator("main .markdown-body")).to_have_text("fanout baseline")
        await submit_v2_ui_message(contexts[0][1], brassclaw_server, "What is 2+2?", "4")
        await expect(contexts[1][1].locator("main .markdown-body").last).to_contain_text("4", timeout=15000)
        for _, page in contexts:
            await expect(page.locator("main .markdown-body")).to_have_count(2)
    finally:
        for context, _ in contexts:
            await context.close()


async def test_restart_restores_timeline_and_live_delivery(browser, managed_gateway_server):
    base = managed_gateway_server.base_url
    thread, _ = await published(base, "restart original")
    context, page = await open_thread(browser, base, thread)
    try:
        await expect(page.locator("main .markdown-body")).to_have_text("restart original")
        await managed_gateway_server.restart()
        await page.reload()
        await expect(page.locator("main .markdown-body")).to_have_text("restart original", timeout=15000)
        await submit_v2_ui_message(page, base, "What is 2+2?", "4")
        await expect(page.locator("main .markdown-body")).to_have_count(2)
    finally:
        await context.close()


async def test_reconnect_with_stale_last_event_id_does_not_duplicate_messages(brassclaw_server):
    thread, first = await published(brassclaw_server, "cursor original")
    async with sse_stream(brassclaw_server, events_path(thread)) as response:
        cursor, _ = await completed_frame(response, first)
    prompt = "publish literal reply cursor successor"
    second = await send_v2_message(brassclaw_server, thread, prompt)
    await wait_v2_final_reply(brassclaw_server, thread, prompt, run_id=second)
    async with sse_stream(brassclaw_server, events_path(thread), headers={"Last-Event-ID": cursor}) as response:
        assert response.status == 200
        _, frame = await completed_frame(response, second)
        assert frame["state"]["thread_id"] == thread
    response = await api_get(brassclaw_server, f"/api/webchat/v2/threads/{thread}/timeline")
    response.raise_for_status()
    replies = [message for message in response.json()["messages"] if message["kind"] == "assistant"]
    assert [message["content"] for message in replies] == ["cursor original", "cursor successor"]


async def test_connection_limit_returns_429_and_recovers_on_close(brassclaw_server):
    # Current v2 per-caller limit is three streams, independent of the old
    # GATEWAY_MAX_CONNECTIONS env-driven v1 503 contract.
    thread = await create_v2_thread(brassclaw_server)
    async with AsyncExitStack() as stack:
        streams = [await stack.enter_async_context(sse_stream(brassclaw_server, events_path(thread))) for _ in range(3)]
        assert all(response.status == 200 for response in streams)
        async with sse_stream(brassclaw_server, events_path(thread)) as denied:
            assert denied.status == 429
        streams[0].close()
        for _ in range(20):
            async with sse_stream(brassclaw_server, events_path(thread)) as recovered:
                if recovered.status == 200:
                    break
                assert recovered.status == 429
            await asyncio.sleep(.2)
        else:
            raise AssertionError("Closed stream did not release its per-caller slot")
