"""Ordinary current UI submission and live, correlated transcript delivery."""

from playwright.async_api import expect

from helpers import submit_v2_ui_message




async def test_live_tool_reply_and_followup(page, brassclaw_server):
    first = await submit_v2_ui_message(
        page, brassclaw_server, "publish literal reply first live reply", "first live reply",
    )
    second = await submit_v2_ui_message(
        page, brassclaw_server, "publish literal reply second live reply", "second live reply",
    )
    assert first["thread_id"] == second["thread_id"]
    assert first["run_id"] != second["run_id"]
    await expect(page.locator("main .markdown-body")).to_have_count(2)


async def test_live_model_reply(page, brassclaw_server):
    await submit_v2_ui_message(page, brassclaw_server, "What is 2+2?", "4")
