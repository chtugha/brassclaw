"""Injection defense through actual transcript publication and React rendering."""

from playwright.async_api import expect
from helpers import create_v2_thread, send_v2_message, wait_v2_final_reply

XSS_PAYLOAD = (
    'Here is some content: <script>alert("xss")</script> and '
    '<img src=x onerror="alert(1)"> and '
    '<iframe src="javascript:alert(2)"></iframe> end of content.'
)


async def _render_host_reply(page, base_url, content):
    # Publish through the canonical matched Recipe and actual transcript owner,
    # then load its real history in React. No fabricated DOM/message or SQL row.
    thread_id = await create_v2_thread(base_url)
    prompt = f"publish literal reply {content}"
    run_id = await send_v2_message(base_url, thread_id, prompt)
    message = await wait_v2_final_reply(base_url, thread_id, prompt, run_id=run_id)
    assert message["content"] == content, message
    await page.goto(f"{base_url}/chat/{thread_id}")
    reply = page.locator("main .markdown-body").last
    await expect(reply).to_contain_text("Here is some content:")
    return reply


async def test_html_injection_sanitized(page, brassclaw_server):
    """The real assistant message keeps safe text and strips executable markup."""
    reply = await _render_host_reply(page, brassclaw_server, XSS_PAYLOAD)
    inner = (await reply.inner_html()).lower()
    for dangerous in ("<script", "<iframe", "onerror=", "javascript:"):
        assert dangerous not in inner, inner
    await expect(reply).to_contain_text("end of content.")


async def test_user_message_not_html_rendered(page):
    """Submitted user content remains literal text in the actual chat view."""
    dangerous_input = '<img src=x onerror="alert(1)">'
    await page.locator("textarea").fill(dangerous_input)
    await page.locator("textarea").press("Enter")
    user_message = page.get_by_text(dangerous_input, exact=True)
    await expect(user_message).to_be_visible()
    inner = await user_message.inner_html()
    assert "&lt;img" in inner and "<img" not in inner, inner


async def test_no_script_elements_after_injection(page, brassclaw_server):
    """A normally published hostile reply creates neither scripts nor dialogs."""
    dialogs = []

    async def dismiss(dialog):
        dialogs.append(dialog.message)
        await dialog.dismiss()

    page.on("dialog", dismiss)
    reply = await _render_host_reply(page, brassclaw_server, XSS_PAYLOAD)
    await expect(reply.locator("script, iframe, [onerror]")).to_have_count(0)
    assert dialogs == [], dialogs
