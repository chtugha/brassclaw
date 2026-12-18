"""Current qualified reply workflow, completed runs and typed transcript custody.

Raw Echo/Time and the retired CodeAct parallel/step-body loop are not the current
provider contract. These six cases keep those limits explicit while exercising
real selected workflows, correlated completion and independent task state.
"""

import asyncio
from uuid import uuid4

import pytest

from helpers import (
    api_get, create_v2_thread, send_v2_message, sse_stream,
    wait_v2_completed_projection, wait_v2_final_reply,
)


@pytest.fixture
async def brassclaw_server(managed_gateway_server):
    """Independent actual owner, preserving production SSE opening budgets."""
    yield managed_gateway_server.base_url


async def _request_count(mock):
    response = await api_get(mock, "/__mock/chat_request_count")
    assert response.status_code == 200, response.text
    return response.json()["count"]


async def _timeline(base, thread):
    response = await api_get(base, f"/api/webchat/v2/threads/{thread}/timeline")
    assert response.status_code == 200, response.text
    value = response.json()
    assert value["thread"]["thread_id"] == thread
    assert not value.get("next_cursor"), value
    assert all(message["thread_id"] == thread for message in value["messages"]), value
    return value["messages"]


async def _complete(base, thread, prompt, expected):
    run = await send_v2_message(base, thread, prompt)
    reply = await wait_v2_final_reply(base, thread, prompt, run_id=run)
    assert reply["content"] == expected, reply
    # A finalized reply alone does not establish completion after history work.
    async with sse_stream(base, f"/api/webchat/v2/threads/{thread}/events") as response:
        assert response.status == 200
        await wait_v2_completed_projection(response, run)
    return run, reply


async def _publish(base, thread, answer):
    return await _complete(base, thread, "publish literal reply " + answer, answer)


class TestV2EngineSingleTool:
    """Current workflow execution and the ordinary provider's actual surface."""

    async def test_qualified_literal_reply_preserves_typed_data_once(
        self, brassclaw_server, mock_llm_server,
    ):
        base = brassclaw_server
        before = await _request_count(mock_llm_server)
        thread = await create_v2_thread(base)
        answer = "quoted ' Unicode ü and {{not_source}}\n__import__('os') stays text; \\ and %"
        run, reply = await _publish(base, thread, answer)
        messages = await _timeline(base, thread)
        assert [message["kind"] for message in messages] == ["user", "assistant"]
        assert messages[0]["content"] == "publish literal reply " + answer
        assert messages[1] == reply
        assert reply["turn_run_id"] == run and reply["status"] == "finalized"
        assert await _timeline(base, thread) == messages
        assert await _request_count(mock_llm_server) == before

    async def test_current_provider_omits_unqualified_raw_echo_and_time(
        self, brassclaw_server, mock_llm_server,
    ):
        base = brassclaw_server
        before = await _request_count(mock_llm_server)
        thread = await create_v2_thread(base)
        prompt = "What is 2+2?"
        await _complete(base, thread, prompt, "The answer is 4.")
        assert await _request_count(mock_llm_server) == before + 1
        response = await api_get(mock_llm_server, "/__mock/last_chat_request")
        assert response.status_code == 200, response.text
        request = response.json()
        assert any(message.get("role") == "user" and prompt in str(message.get("content"))
                   for message in request["messages"])
        names = {tool["function"]["name"] for tool in request["tools"]}
        assert names, "Read the real nonempty provider advertisement, not an empty substitute"
        assert names.isdisjoint({"echo", "time", "builtin.echo", "builtin.time", "builtin__echo", "builtin__time"})
        assert not any(message.get("role") == "tool" or message.get("tool_calls")
                       for message in request["messages"])
        assert [message["kind"] for message in await _timeline(base, thread)] == ["user", "assistant"]

    async def test_text_only(self, brassclaw_server, mock_llm_server):
        """Current global execution persists the actual model's plain-text reply.

        The synthetic provider returns text for this input. This case does not
        establish the neighboring legacy CodeAct tool-dispatch contracts.
        """
        prompt = "What is 2+2?"
        thread_id = await create_v2_thread(brassclaw_server)
        run_id = await send_v2_message(brassclaw_server, thread_id, prompt)
        reply = await wait_v2_final_reply(
            brassclaw_server, thread_id, prompt, run_id=run_id,
        )
        assert reply["content"] == "The answer is 4."
        request = await api_get(mock_llm_server, "/__mock/last_chat_request")
        assert request.status_code == 200, request.text
        assert any(message.get("role") == "user" and prompt in str(message.get("content"))
                   for message in request.json()["messages"])
        timeline = await api_get(brassclaw_server, f"/api/webchat/v2/threads/{thread_id}/timeline")
        assert timeline.status_code == 200, timeline.text
        history = timeline.json()
        assert history["thread"]["thread_id"] == thread_id
        assert not history.get("next_cursor")
        assert len(history["messages"]) == 2
        assert [message["content"] for message in history["messages"]
                if message["kind"] == "user"] == [prompt]
        assert [message for message in history["messages"]
                if message["kind"] == "assistant"] == [reply]

class TestV2EngineMultiTool:
    """Concurrent tasks and ordered Recipes, not a legacy multi-Tool LLM loop."""

    async def test_concurrent_recipe_runs_keep_separate_threads(
        self, brassclaw_server, mock_llm_server,
    ):
        base = brassclaw_server
        before = await _request_count(mock_llm_server)
        threads = [await create_v2_thread(base) for _ in range(2)]
        answers = ["concurrent-original-" + uuid4().hex for _ in range(2)]
        results = await asyncio.gather(*(_publish(base, thread, answer)
                                        for thread, answer in zip(threads, answers)))
        assert results[0][0] != results[1][0]
        for index, (thread, answer, (run, reply)) in enumerate(zip(threads, answers, results)):
            messages = await _timeline(base, thread)
            assert [message["kind"] for message in messages] == ["user", "assistant"]
            assert [message["content"] for message in messages] == ["publish literal reply " + answer, answer]
            assert messages[1] == reply and reply["turn_run_id"] == run
            assert all(answers[1-index] not in str(message["content"]) for message in messages)
        assert await _request_count(mock_llm_server) == before

    async def test_sequential_recipe_runs_keep_original_reply_references(
        self, brassclaw_server, mock_llm_server,
    ):
        base = brassclaw_server
        before = await _request_count(mock_llm_server)
        thread = await create_v2_thread(base)
        answers = ["ordered-first-" + uuid4().hex, "ordered-second-" + uuid4().hex]
        first = await _publish(base, thread, answers[0])
        second = await _publish(base, thread, answers[1])
        assert first[0] != second[0]
        assert first[1]["message_id"] != second[1]["message_id"]
        messages = await _timeline(base, thread)
        assert [message["kind"] for message in messages] == ["user", "assistant"] * 2
        assert [message["content"] for message in messages] == [
            "publish literal reply " + answers[0], answers[0],
            "publish literal reply " + answers[1], answers[1],
        ]
        assert [message for message in messages if message["kind"] == "assistant"] == [first[1], second[1]]
        assert await _request_count(mock_llm_server) == before


class TestV2EngineMultiTurn:
    async def test_recipe_then_model_then_recipe_retains_three_completed_runs(
        self, brassclaw_server, mock_llm_server,
    ):
        base = brassclaw_server
        before = await _request_count(mock_llm_server)
        thread = await create_v2_thread(base)
        answers = ["recipe-first-" + uuid4().hex, "The answer is 4.", "recipe-last-" + uuid4().hex]
        prompts = ["publish literal reply " + answers[0], "What is 2+2?", "publish literal reply " + answers[2]]
        results = []
        for prompt, answer in zip(prompts, answers):
            results.append(await _complete(base, thread, prompt, answer))
        assert len({run for run, _ in results}) == 3
        assert len({reply["message_id"] for _, reply in results}) == 3
        assert await _request_count(mock_llm_server) == before + 1
        messages = await _timeline(base, thread)
        assert [message["kind"] for message in messages] == ["user", "assistant"] * 3
        assert [message["content"] for message in messages] == [part for pair in zip(prompts, answers) for part in pair]
        assert [message for message in messages if message["kind"] == "assistant"] == [reply for _, reply in results]
