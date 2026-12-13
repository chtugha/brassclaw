"""Current text-only chat, clipboard and explicit attachment refusal.

The current v2 request carries content only. Historical extraction/autocomplete
assertions must not advertise unsupported uploads or direct Skill activation.
"""

from contextlib import asynccontextmanager
import json

from playwright.async_api import expect
from helpers import api_get, submit_v2_ui_message


async def test_send_message_and_receive_response(page, brassclaw_server):
    """The real model reply is delivered into the active current React view."""
    await submit_v2_ui_message(page, brassclaw_server, "What is 2+2?", "4")


async def test_first_gateway_conversation_appears_in_conversation_list(page, brassclaw_server):
    """A real submitted thread appears once in the actual conversation sidebar."""
    from playwright.async_api import expect
    result = await submit_v2_ui_message(
        page, brassclaw_server, "publish literal reply sidebar regression", "sidebar regression",
    )
    response = await api_get(brassclaw_server, "/api/webchat/v2/threads")
    response.raise_for_status()
    matches = [thread for thread in response.json()["threads"]
               if thread["thread_id"] == result["thread_id"]]
    assert len(matches) == 1, response.json()
    label = matches[0].get("title") or f"Thread {result['thread_id'][:8]}"
    await expect(page.get_by_role("button", name=label, exact=True)).to_have_count(1)
    await expect(page.get_by_role("button", name=label, exact=True)).to_be_visible()


async def test_multiple_messages(page, brassclaw_server):
    """Two ordinary model submissions retain one thread and distinct actual runs."""
    from playwright.async_api import expect
    first = await submit_v2_ui_message(page, brassclaw_server, "Hello", "Hello! How can I help you today?")
    second = await submit_v2_ui_message(page, brassclaw_server, "What is 2+2?", "4")
    assert first["thread_id"] == second["thread_id"]
    assert first["run_id"] != second["run_id"]
    await expect(page.locator("main .markdown-body")).to_have_count(2)


async def test_empty_message_not_sent(page):
    """Empty Enter creates neither a thread nor a submission nor a bubble."""
    from playwright.async_api import expect
    submissions = []
    def observe(request):
        if request.method == "POST" and "/api/webchat/v2/threads" in request.url:
            submissions.append(request.url)
    page.on("request", observe)
    try:
        await expect(page.get_by_role("button", name="Send message", exact=True)).to_be_disabled()
        await page.locator("textarea").press("Enter")
        await page.wait_for_timeout(500)
        assert submissions == [], submissions
        await expect(page.locator("main .markdown-body")).to_have_count(0)
        await expect(page.locator("textarea")).to_have_value("")
    finally:
        page.remove_listener("request", observe)


async def test_slash_text_uses_ordinary_chat_instead_of_direct_skill_activation(page, brassclaw_server, mock_llm_server):
    command = "/e2e_literal_command"
    # This fixture's model deliberately answers unknown slash names this way.
    # Prove the text reached that transport; it is not a gateway Skill lookup.
    await submit_v2_ui_message(page, brassclaw_server, command,
                              "Skill '/e2e_literal_command' is not installed or was not found.")
    response = await api_get(mock_llm_server, "/__mock/last_chat_request")
    response.raise_for_status()
    assert any(message.get("role") == "user" and command in str(message.get("content"))
               for message in response.json()["messages"]), response.json()
    await expect(page.locator("#slash-autocomplete")).to_have_count(0)


async def test_message_copy_button_writes_raw_text(page, brassclaw_server):
    # Isolate only the browser clipboard API; the submitted/persisted/rendered
    # user and assistant messages come from the actual product and Recipe.
    await page.evaluate("""() => {
        window.__copiedText = null;
        navigator.clipboard.writeText = async text => { window.__copiedText = text; };
    }""")
    raw = "**bold** answer"
    prompt = f"publish literal reply {raw}"
    await submit_v2_ui_message(page, brassclaw_server, prompt, "bold")
    buttons = page.get_by_role("button", name="Copy message", exact=True)
    await expect(buttons).to_have_count(2)
    for button, expected in ((buttons.first, prompt), (buttons.last, raw)):
        await button.click(force=True)
        await page.wait_for_function("text => window.__copiedText === text", arg=expected)
        await expect(button).to_contain_text("Copied")
        await expect(button).to_have_text("Copy", timeout=3000)


async def test_copy_from_chat_forces_plain_text(page, brassclaw_server):
    await submit_v2_ui_message(page, brassclaw_server, "publish literal reply **Copy me into Sheets**", "Copy me into Sheets")
    copied = await page.locator("main .markdown-body").evaluate("""element => {
        const range = document.createRange(); range.selectNodeContents(element);
        const selection = window.getSelection(); selection.removeAllRanges(); selection.addRange(range);
        const clipboardData = new DataTransfer();
        clipboardData.setData('text/html', '<b>stale clipboard html</b>');
        const event = new ClipboardEvent('copy', {bubbles:true, cancelable:true, clipboardData});
        element.dispatchEvent(event);
        return {prevented:event.defaultPrevented, text:clipboardData.getData('text/plain'),
                html:clipboardData.getData('text/html'), types:Array.from(clipboardData.types)};
    }""")
    assert copied == {"prevented": True, "text": "Copy me into Sheets", "html": "", "types": ["text/plain"]}
    # A selection crossing from the transcript into the composer remains a
    # browser-owned copy. Do not silently drop text outside the chat list.
    crossed = await page.locator("main .markdown-body").evaluate("""element => {
        const selection = document.getSelection();
        selection.setBaseAndExtent(element.firstChild, 0, document.querySelector('textarea'), 0);
        const clipboardData = new DataTransfer();
        clipboardData.setData('text/html', '<b>browser selection</b>');
        const event = new ClipboardEvent('copy', {bubbles:true, cancelable:true, clipboardData});
        element.dispatchEvent(event);
        selection.removeAllRanges();
        return {prevented:event.defaultPrevented, html:clipboardData.getData('text/html')};
    }""")
    assert crossed == {"prevented": False, "html": "<b>browser selection</b>"}


async def test_current_model_turn_does_not_render_cost_footer(page, brassclaw_server):
    await submit_v2_ui_message(page, brassclaw_server, "What is 2+2?", "4")
    await expect(page.locator("main .turn-cost-badge")).to_have_count(0)
    await expect(page.locator("main .markdown-body")).to_have_text("The answer is 4.")


@asynccontextmanager
async def no_mutation_requests(page):
    requests = []
    def observe(request):
        if request.method == "POST":
            requests.append(request.url)
    page.on("request", observe)
    try:
        yield
        assert requests == [], requests
    finally:
        page.remove_listener("request", observe)


UNSUPPORTED = "WebChat v2 does not support image or file attachments yet."


async def test_file_selection_is_explicitly_refused_before_text_submission(page, brassclaw_server):
    async with no_mutation_requests(page):
        await page.locator('input[type="file"]').set_input_files([
            {"name": name, "mimeType": mime, "buffer": b"owned synthetic attachment"}
            for name, mime in (("tiny.png", "image/png"), ("hello.pdf", "application/pdf"),
                               ("notes.txt", "text/plain"), ("slides.pptx", "application/vnd.openxmlformats-officedocument.presentationml.presentation"))
        ])
        await expect(page.get_by_text(UNSUPPORTED, exact=False)).to_be_visible()
        assert await page.locator('input[type="file"]').evaluate("element => element.files.length") == 0
    # A subsequent explicit text submission is ordinary typed content, with
    # no fabricated attachment field or silent model extraction claim.
    async with page.expect_response(lambda response: response.request.method == "POST" and response.url.endswith("/messages")) as sent:
        await submit_v2_ui_message(page, brassclaw_server, "publish literal reply text only", "text only")
    body = json.loads((await sent.value).request.post_data)
    assert body["content"] == "publish literal reply text only"
    assert "attachments" not in body and "images" not in body


async def test_files_only_cannot_submit_an_empty_turn(page):
    async with no_mutation_requests(page):
        await page.locator('input[type="file"]').set_input_files({"name":"only.txt", "mimeType":"text/plain", "buffer":b"file only"})
        await expect(page.get_by_text(UNSUPPORTED, exact=False)).to_be_visible()
        await page.locator("textarea").press("Enter")
        await expect(page.get_by_role("button", name="Send message", exact=True)).to_be_disabled()
        await expect(page.locator("main .markdown-body")).to_have_count(0)


async def test_unsupported_file_drop_preserves_text_without_upload(page):
    await page.locator("textarea").fill("preserved unsent text")
    async with no_mutation_requests(page):
        await page.locator("textarea").evaluate("""element => {
            const dataTransfer = new DataTransfer();
            dataTransfer.items.add(new File(['owned fixture'], 'archive.bin', {type:'application/octet-stream'}));
            element.dispatchEvent(new DragEvent('drop', {bubbles:true, cancelable:true, dataTransfer}));
        }""")
        await expect(page.get_by_text(UNSUPPORTED, exact=False)).to_be_visible()
        await expect(page.locator("textarea")).to_have_value("preserved unsent text")


async def test_batched_files_are_refused_without_any_upload_request(page):
    async with no_mutation_requests(page):
        await page.locator('input[type="file"]').set_input_files([
            {"name":f"batch-{index}.txt", "mimeType":"text/plain", "buffer":b"fixture"}
            for index in range(20)
        ])
        await expect(page.get_by_text(UNSUPPORTED, exact=False)).to_be_visible()
        assert await page.locator('input[type="file"]').evaluate("element => element.files.length") == 0
        await expect(page.locator("textarea")).to_have_value("")
