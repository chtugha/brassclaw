"""Current thread/run separation and correct-thread deep-link readback.

The retired v1 engine-thread synthesis APIs are not the current contract.
Ordinary v2 runs stay attached to their explicit persisted chat thread.
"""

from uuid import uuid4

from playwright.async_api import expect

from helpers import api_get, create_v2_thread, send_v2_message, wait_v2_final_reply, wait_v2_run_completed


async def _chat_thread_ids(base_url):
    ids = set()
    cursors = set()
    params = {"limit": 50}
    for _ in range(20):
        response = await api_get(base_url, "/api/webchat/v2/threads", params=params)
        assert response.status_code == 200, response.text
        listing = response.json()
        for thread in listing["threads"]:
            assert thread["thread_id"] not in ids, listing
            ids.add(thread["thread_id"])
        cursor = listing.get("next_cursor")
        if cursor is None:
            return ids
        assert cursor not in cursors, listing
        cursors.add(cursor)
        params["cursor"] = cursor
    raise AssertionError("Owned test threads exceeded the bounded listing")


async def _publish(base_url, thread_id, marker):
    prompt = "publish literal reply " + marker
    run = await send_v2_message(base_url, thread_id, prompt)
    reply = await wait_v2_final_reply(base_url, thread_id, prompt, run_id=run)
    assert reply["content"] == marker, reply
    # Reply publication precedes the final Run acknowledgement. Await the same
    # run before the next submission; a deferred-busy response is not a new run.
    await wait_v2_run_completed(base_url, thread_id, run)
    return run


class TestV2ThreadVisibility:
    async def test_current_runs_do_not_create_extra_sidebar_threads(self, brassclaw_server):
        """Two completed runs add exactly one explicit conversation to the list."""
        base = brassclaw_server
        baseline = await _chat_thread_ids(base)
        thread = await create_v2_thread(base)
        first = await _publish(base, thread, "visibility-first-" + uuid4().hex)
        second = await _publish(base, thread, "visibility-second-" + uuid4().hex)
        assert first != second
        assert thread not in (first, second)
        listed = await _chat_thread_ids(base)
        assert listed == baseline | {thread}
        assert first not in listed and second not in listed

    async def test_current_deep_links_keep_the_original_thread_transcript(
        self, brassclaw_server, page,
    ):
        """Real Chromium switches completed original timelines without mixing."""
        base = brassclaw_server
        originals = []
        for _ in range(2):
            thread = await create_v2_thread(base)
            marker = "deep-link-original-" + uuid4().hex
            run = await _publish(base, thread, marker)
            originals.append((thread, marker, run))
        assert originals[0][0] != originals[1][0]
        assert originals[0][2] != originals[1][2]
        for index, (thread, marker, run) in enumerate(originals):
            response = await api_get(base, f"/api/webchat/v2/threads/{thread}/timeline")
            assert response.status_code == 200, response.text
            timeline = response.json()
            assert timeline["thread"]["thread_id"] == thread
            assistant = [message for message in timeline["messages"]
                         if message["kind"] == "assistant"]
            assert len(assistant) == 1, assistant
            assert assistant[0]["turn_run_id"] == run
            assert assistant[0]["status"] == "finalized"
            assert assistant[0]["content"] == marker
            await page.goto(f"{base}/chat/{thread}")
            await expect(page).to_have_url(f"{base}/chat/{thread}")
            await expect(page.locator("textarea")).to_be_visible()
            rendered = page.locator("main .markdown-body")
            await expect(rendered).to_have_count(1)
            await expect(rendered).to_have_text(marker)
            await expect(page.locator("main")).not_to_contain_text(originals[1-index][1])
