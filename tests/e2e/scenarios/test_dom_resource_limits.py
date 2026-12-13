"""Current history-window and browser subscription ownership acceptance.

Real v2 submissions replace legacy DOM injection/jobEventsMap globals. Automatic
history refresh selects the latest 50 rows; explicit older paging preserves
access to the complete durable transcript. This does not claim a hard cap on
user-requested older pages or historical job-map behavior.
"""

from playwright.async_api import expect

from helpers import (
    api_get, create_v2_thread, send_v2_message, submit_v2_ui_message,
    wait_v2_final_reply,
)


async def publish(base, thread, text):
    prompt = f"publish literal reply {text}"
    run = await send_v2_message(base, thread, prompt)
    record = await wait_v2_final_reply(base, thread, prompt, run_id=run)
    assert record["content"] == text, record


async def timeline(base, thread, cursor=None):
    params = {"limit": 50}
    if cursor:
        params["cursor"] = cursor
    response = await api_get(base, f"/api/webchat/v2/threads/{thread}/timeline", params=params)
    response.raise_for_status()
    return response.json()


async def all_messages(base, thread):
    messages = []
    cursor = None
    seen = set()
    while True:
        page = await timeline(base, thread, cursor)
        messages = page["messages"] + messages
        cursor = page.get("next_cursor")
        if cursor is None:
            break
        assert cursor not in seen, "Timeline pagination repeated an opaque cursor"
        seen.add(cursor)
    assert len({message["message_id"] for message in messages}) == len(messages)
    return messages


async def open_thread(page, base, thread):
    await page.goto(f"{base}/chat/{thread}")
    await expect(page.locator("textarea")).to_be_visible(timeout=15000)


async def test_history_window_bounds_live_refresh_without_losing_older_messages(page, brassclaw_server):
    thread = await create_v2_thread(brassclaw_server)
    replies = [f"resource original {index:03d}" for index in range(31)]
    for text in replies:
        await publish(brassclaw_server, thread, text)
    records = await all_messages(brassclaw_server, thread)
    assert len(records) == 62
    initial = await timeline(brassclaw_server, thread)
    assert len(initial["messages"]) == 50 and initial["next_cursor"]
    await open_thread(page, brassclaw_server, thread)
    copies = page.get_by_role("button", name="Copy message", exact=True)
    await expect(copies).to_have_count(50)
    await expect(page.locator("main .markdown-body").last).to_have_text(replies[-1])
    await expect(page.get_by_text(replies[0], exact=True)).to_have_count(0)

    await page.get_by_role("button", name="Load older messages", exact=True).click()
    await expect(copies).to_have_count(62)
    await expect(page.get_by_text(replies[0], exact=True)).to_be_visible()
    await expect(page.get_by_role("button", name="Load older messages", exact=True)).to_have_count(0)
    # Markdown paragraph nodes include a layout newline; compare the actual
    # rendered text using Playwright's whitespace normalization. Persisted
    # message bytes are checked separately below.
    await expect(page.locator("main .markdown-body")).to_have_text(replies)

    # A full real reply replaces the automatic window, without truncating its
    # content or deleting older persisted rows. No fabricated streaming flags.
    latest = ("resource latest " + "safe text " * 200).rstrip()
    await submit_v2_ui_message(page, brassclaw_server, f"publish literal reply {latest}", latest.rstrip())
    await expect(copies).to_have_count(50)
    await expect(page.locator("main .markdown-body").last).to_have_text(latest.rstrip())
    records = await all_messages(brassclaw_server, thread)
    assert len(records) == 64
    assert [record["content"] for record in records if record["kind"] == "assistant"] == replies + [latest.rstrip()]
    await page.reload()
    await expect(copies).to_have_count(50)
    await expect(page.locator("main .markdown-body").last).to_have_text(latest.rstrip())
    await page.get_by_role("button", name="Load older messages", exact=True).click()
    await expect(copies).to_have_count(64)
    await expect(page.get_by_text(replies[0], exact=True)).to_be_visible()


OBSERVE_BROWSER_RESOURCES = """(() => {
    const intervals = new Set();
    const sources = new Set();
    const set = window.setInterval;
    const clear = window.clearInterval;
    const NativeEventSource = window.EventSource;
    window.setInterval = function(...args) {
        const id = set.apply(this, args); intervals.add(id); return id;
    };
    window.clearInterval = function(id) {
        intervals.delete(id); return clear.call(this, id);
    };
    window.EventSource = class extends NativeEventSource {
        constructor(...args) { super(...args); sources.add(this); }
        close() { super.close(); sources.delete(this); }
    };
    window.__ownedResourceObservation = {intervals, sources};
})();"""


async def observe_resources(page, base, thread):
    # Instrument standard browser APIs before loading the actual app. Calls,
    # responses, events and product state pass through unchanged.
    await page.add_init_script(OBSERVE_BROWSER_RESOURCES)
    await open_thread(page, base, thread)
    await one_open_stream(page)
    return await page.evaluate("window.__ownedResourceObservation.intervals.size")


async def one_open_stream(page):
    await page.wait_for_function("""() => {
        const sources = window.__ownedResourceObservation.sources;
        return sources.size === 1 && [...sources][0].readyState === EventSource.OPEN;
    }""", timeout=15000)


async def test_thread_switches_release_old_subscriptions_and_isolate_rendered_history(page, brassclaw_server):
    threads = [await create_v2_thread(brassclaw_server) for _ in range(2)]
    texts = ["resource first thread", "resource second thread"]
    for thread, text in zip(threads, texts):
        await publish(brassclaw_server, thread, text)
    response = await api_get(brassclaw_server, "/api/webchat/v2/threads")
    response.raise_for_status()
    labels = {row["thread_id"]: row.get("title") or f"Thread {row['thread_id'][:8]}"
              for row in response.json()["threads"]}
    baseline = await observe_resources(page, brassclaw_server, threads[0])
    for _ in range(5):
        for thread, text in zip(reversed(threads), reversed(texts)):
            async with page.expect_response(lambda response: f"/threads/{thread}/events" in response.url and response.status == 200):
                await page.get_by_role("button", name=labels[thread], exact=True).click()
            await one_open_stream(page)
            await expect(page.locator("main .markdown-body")).to_have_text(text)
            assert await page.evaluate("window.__ownedResourceObservation.intervals.size") <= baseline
    await page.get_by_role("button", name="New", exact=True).click()
    await page.wait_for_function("window.__ownedResourceObservation.sources.size === 0")
    await expect(page.locator("main .markdown-body")).to_have_count(0)


async def test_visibility_cycles_release_streams_without_interval_leaks(page, brassclaw_server):
    thread = await create_v2_thread(brassclaw_server)
    await publish(brassclaw_server, thread, "resource visibility original")
    baseline = await observe_resources(page, brassclaw_server, thread)
    for _ in range(5):
        await page.evaluate("""() => {
            Object.defineProperty(document, 'visibilityState', {configurable:true, get:()=>'hidden'});
            document.dispatchEvent(new Event('visibilitychange'));
        }""")
        await expect(page.get_by_text("Paused while tab is hidden", exact=True)).to_be_visible()
        assert await page.evaluate("window.__ownedResourceObservation.sources.size") == 0
        async with page.expect_response(lambda response: f"/threads/{thread}/events" in response.url and response.status == 200):
            await page.evaluate("""() => {
                Object.defineProperty(document, 'visibilityState', {configurable:true, get:()=>'visible'});
                document.dispatchEvent(new Event('visibilitychange'));
            }""")
        await one_open_stream(page)
        assert await page.evaluate("window.__ownedResourceObservation.intervals.size") <= baseline
        await expect(page.locator("main .markdown-body")).to_have_text("resource visibility original")
