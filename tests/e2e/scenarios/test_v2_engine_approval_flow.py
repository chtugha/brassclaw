"""Current global Tool policy at actual dispatch and across gateway restart.

Per-operation approval cards and chat-word permission grants are retired. These
cases reuse the current policy API owner and actual managed gateway, preserving
failed-run custody when a later policy revision allows a distinct new run.
"""

from contextlib import AsyncExitStack
from uuid import uuid4

import pytest

from helpers import (
    api_get, create_v2_thread, send_v2_message, sse_stream,
    wait_v2_completed_projection, wait_v2_final_reply, wait_v2_run_projection,
)
from scenarios.test_tool_approval import owned_policy, policy, put_policy


@pytest.fixture
async def brassclaw_server(managed_gateway_server):
    """Independent actual owner, preserving production SSE opening budgets."""
    yield managed_gateway_server.base_url


async def _count(mock):
    response = await api_get(mock, "/__mock/chat_request_count")
    response.raise_for_status()
    return response.json()["count"]


async def _messages(base, thread):
    response = await api_get(base, f"/api/webchat/v2/threads/{thread}/timeline")
    response.raise_for_status()
    value = response.json()
    assert value["thread"]["thread_id"] == thread and not value.get("next_cursor"), value
    assert all(message["thread_id"] == thread for message in value["messages"]), value
    return value["messages"]


async def _write(base, current, **changes):
    response = await put_policy(base, current, **changes)
    response.raise_for_status()
    saved = response.json()
    assert int(saved["revision"]) == int(current["revision"]) + 1
    assert await policy(base, current["tool_id"]) == saved
    return saved


async def _failed(base, thread, stream, mock, prompt="What is 2+2?"):
    before = await _count(mock)
    run = await send_v2_message(base, thread, prompt)
    await wait_v2_run_projection(stream, run, status="failed")
    assert await _count(mock) == before + 1
    request = await api_get(mock, "/__mock/last_chat_request")
    request.raise_for_status()
    assert any(message.get("role") == "user" and prompt in str(message.get("content"))
               for message in request.json()["messages"]), request.json()
    messages = await _messages(base, thread)
    assert [message["kind"] for message in messages] == ["user"], messages
    assert messages[0]["content"] == prompt and messages[0]["turn_run_id"] == run
    return run, messages[0]


async def _allowed(base, thread, stream, mock, failed_run, original_message):
    before = await _count(mock)
    answer = "policy-restored-" + uuid4().hex
    prompt = "publish literal reply " + answer
    run = await send_v2_message(base, thread, prompt)
    assert run != failed_run
    reply = await wait_v2_final_reply(base, thread, prompt, run_id=run)
    assert reply["content"] == answer
    await wait_v2_completed_projection(stream, run)
    assert await _count(mock) == before
    messages = await _messages(base, thread)
    assert [message["kind"] for message in messages] == ["user", "user", "assistant"]
    assert messages[0] == original_message
    assert [message for message in messages if message["kind"] == "assistant"] == [reply]


async def test_global_reply_deny_applies_to_two_threads_without_failed_run_replay(
    brassclaw_server, mock_llm_server, owned_policy,
):
    base = brassclaw_server
    blocked = await _write(base, owned_policy, enabled=False)
    assert not blocked["enabled"]
    threads = [await create_v2_thread(base) for _ in range(2)]
    assert threads[0] != threads[1]
    async with AsyncExitStack() as stack:
        streams = [await stack.enter_async_context(sse_stream(base, f"/api/webchat/v2/threads/{thread}/events"))
                   for thread in threads]
        assert all(stream.status == 200 for stream in streams)
        originals = [await _failed(base, thread, stream, mock_llm_server)
                     for thread, stream in zip(threads, streams)]
        assert originals[0][0] != originals[1][0]
        assert await policy(base, owned_policy["tool_id"]) == blocked
        allowed = await _write(base, blocked, enabled=True)
        assert allowed["enabled"]
        for thread, stream, original in zip(threads, streams, originals):
            await _allowed(base, thread, stream, mock_llm_server, *original)


@pytest.mark.parametrize("word", ["yes", "no", "always"])
async def test_bare_approval_words_cannot_grant_a_blocked_tool(
    brassclaw_server, mock_llm_server, owned_policy, word,
):
    base = brassclaw_server
    blocked = await _write(base, owned_policy, enabled=False)
    thread = await create_v2_thread(base)
    async with sse_stream(base, f"/api/webchat/v2/threads/{thread}/events") as stream:
        assert stream.status == 200
        await _failed(base, thread, stream, mock_llm_server, word)
    assert await policy(base, owned_policy["tool_id"]) == blocked


async def test_stale_allow_cannot_override_deny_at_actual_dispatch(
    brassclaw_server, mock_llm_server, owned_policy,
):
    base = brassclaw_server
    blocked = await _write(base, owned_policy, enabled=False)
    response = await put_policy(base, blocked, enabled=True, expected=owned_policy["revision"])
    assert response.status_code == 409, response.text
    assert await policy(base, owned_policy["tool_id"]) == blocked
    thread = await create_v2_thread(base)
    async with sse_stream(base, f"/api/webchat/v2/threads/{thread}/events") as stream:
        assert stream.status == 200
        original = await _failed(base, thread, stream, mock_llm_server)
        await _write(base, blocked, enabled=True)
        await _allowed(base, thread, stream, mock_llm_server, *original)


async def test_invalid_result_limits_cannot_clear_deny_at_actual_dispatch(
    brassclaw_server, mock_llm_server, owned_policy,
):
    base = brassclaw_server
    blocked = await _write(base, owned_policy, enabled=False)
    for invalid in ["0", "-1", "1.5", "18446744073709551616"]:
        response = await put_policy(base, blocked, enabled=True, limits={"max_output_bytes": invalid})
        assert response.status_code == 422, response.text
        assert await policy(base, owned_policy["tool_id"]) == blocked
    thread = await create_v2_thread(base)
    async with sse_stream(base, f"/api/webchat/v2/threads/{thread}/events") as stream:
        assert stream.status == 200
        await _failed(base, thread, stream, mock_llm_server)


async def test_gateway_restart_retains_deny_revision_and_exact_result_limit(
    brassclaw_server, managed_gateway_server, mock_llm_server, owned_policy,
):
    base = brassclaw_server
    blocked = await _write(base, owned_policy, enabled=False,
                           limits={"max_output_bytes": "9007199254740993"})
    assert not blocked["enabled"] and blocked["limits"] == {"max_output_bytes": "9007199254740993"}
    previous = managed_gateway_server.proc
    await managed_gateway_server.restart()
    assert previous.returncode == 0
    assert managed_gateway_server.proc.pid != previous.pid
    assert await policy(base, owned_policy["tool_id"]) == blocked
    thread = await create_v2_thread(base)
    async with sse_stream(base, f"/api/webchat/v2/threads/{thread}/events") as stream:
        assert stream.status == 200
        original = await _failed(base, thread, stream, mock_llm_server)
        await _write(base, blocked, enabled=True, limits=owned_policy["limits"])
        await _allowed(base, thread, stream, mock_llm_server, *original)
