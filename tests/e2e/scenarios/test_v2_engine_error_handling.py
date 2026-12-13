"""Current provider-output rejection and typed prose intent.

An unadvertised Tool proposal fails before dispatch; it does not enter the
retired raw Echo iteration loop. A canned sentence mentioning an iteration
limit is not evidence of resource enforcement. Current model/admission budgets
remain covered by their native owning tests, not by this historical prompt.
"""

import pytest

from helpers import (
    api_get, create_v2_thread, send_v2_message, sse_stream,
    wait_v2_completed_projection, wait_v2_final_reply, wait_v2_run_projection,
)


@pytest.fixture
async def brassclaw_server(managed_gateway_server):
    yield managed_gateway_server.base_url


async def test_unadvertised_tool_proposal_fails_without_loop_or_reply_replay(
    brassclaw_server, mock_llm_server,
):
    base = brassclaw_server
    before = await api_get(mock_llm_server, "/__mock/chat_request_count")
    before.raise_for_status()
    initial_count = before.json()["count"]
    thread = await create_v2_thread(base)
    prompt = "issue 1780 loop forever"
    # The existing exact mock trigger emits raw echo when real tools are
    # advertised. The current model gateway rejects it before registration.
    async with sse_stream(base, f"/api/webchat/v2/threads/{thread}/events") as stream:
        assert stream.status == 200
        failed = await send_v2_message(base, thread, prompt)
        await wait_v2_run_projection(stream, failed, status="failed")
        request = await api_get(mock_llm_server, "/__mock/last_chat_request")
        request.raise_for_status()
        body = request.json()
        names = {tool["function"]["name"] for tool in body["tools"]}
        assert names and names.isdisjoint({"echo", "builtin.echo", "builtin__echo"})
        assert any(message.get("role") == "user" and prompt in str(message.get("content"))
                   for message in body["messages"]), body
        assert not any(message.get("role") == "tool" or message.get("tool_calls")
                       for message in body["messages"]), body
        response = await api_get(base, f"/api/webchat/v2/threads/{thread}/timeline")
        response.raise_for_status()
        failed_history = response.json()
        assert failed_history["thread"]["thread_id"] == thread
        assert not failed_history.get("next_cursor")
        original = failed_history["messages"]
        assert len(original) == 1 and original[0]["kind"] == "user", original
        assert original[0]["content"] == prompt and original[0]["turn_run_id"] == failed
        count = await api_get(mock_llm_server, "/__mock/chat_request_count")
        count.raise_for_status()
        assert count.json()["count"] == initial_count + 1

        recovery_prompt = "publish literal reply distinct run after invalid proposal"
        run = await send_v2_message(base, thread, recovery_prompt)
        assert run != failed
        reply = await wait_v2_final_reply(base, thread, recovery_prompt, run_id=run)
        assert reply["content"] == "distinct run after invalid proposal"
        await wait_v2_completed_projection(stream, run)
    response = await api_get(base, f"/api/webchat/v2/threads/{thread}/timeline")
    response.raise_for_status()
    history = response.json()
    assert history["thread"]["thread_id"] == thread and not history.get("next_cursor")
    messages = history["messages"]
    assert [message["kind"] for message in messages] == ["user", "user", "assistant"]
    assert messages[0] == original[0]
    assert [message for message in messages if message["kind"] == "assistant"] == [reply]
    count = await api_get(mock_llm_server, "/__mock/chat_request_count")
    count.raise_for_status()
    assert count.json()["count"] == initial_count + 1


class TestCurrentToolIntentText:
    """The current Monty root returns typed assistant text without a Rust nudge loop."""

    async def test_plain_intent_text_finishes_without_implicit_tool_dispatch(
        self, brassclaw_server, mock_llm_server,
    ):
        """Prose intent is not an executable call or evidence that a search ran."""
        before = await api_get(mock_llm_server, "/__mock/chat_request_count")
        assert before.status_code == 200, before.text
        initial_count = before.json()["count"]
        thread_id = await create_v2_thread(brassclaw_server)
        prompt = "search intent"
        run_id = await send_v2_message(brassclaw_server, thread_id, prompt)
        reply = await wait_v2_final_reply(brassclaw_server, thread_id, prompt, run_id=run_id)
        assert reply["content"] == "Let me search for that information now."
        after = await api_get(mock_llm_server, "/__mock/chat_request_count")
        assert after.status_code == 200, after.text
        assert after.json()["count"] == initial_count + 1
        request = await api_get(mock_llm_server, "/__mock/last_chat_request")
        assert request.status_code == 200, request.text
        messages = request.json()["messages"]
        assert any(message.get("role") == "user" and prompt in str(message.get("content"))
                   for message in messages)
        assert not any(message.get("role") == "tool" or message.get("tool_calls")
                       for message in messages)
        history = await api_get(brassclaw_server, f"/api/webchat/v2/threads/{thread_id}/timeline")
        assert history.status_code == 200, history.text
        timeline = history.json()
        assert timeline["thread"]["thread_id"] == thread_id
        assert not timeline.get("next_cursor")
        assert [message["kind"] for message in timeline["messages"]] == ["user", "assistant"]
        assert timeline["messages"][-1] == reply
        assert all(not message.get("tool_result_ref") for message in timeline["messages"])
