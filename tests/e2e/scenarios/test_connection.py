"""Current product connection, navigation and bearer rejection."""

import httpx
import re
from playwright.async_api import expect

ROUTES = ("/chat", "/automations", "/extensions/installed", "/settings/inference")


async def test_page_loads_and_connects(page):
    """Opening a real thread establishes its authenticated event stream."""
    for route in ROUTES:
        await expect(page.locator(f'a[href="{route}"]')).to_be_visible()
    async with page.expect_response(
        lambda response: "/api/webchat/v2/threads/" in response.url
        and "/events" in response.url and response.status == 200,
        timeout=15000,
    ) as connection:
        await page.get_by_role("button", name="New", exact=True).click()
        await page.locator("textarea").fill("publish literal reply connection check")
        await page.locator("textarea").press("Enter")
    assert (await connection.value).headers["content-type"].startswith("text/event-stream")
    await expect(page.get_by_text("connection check", exact=True)).to_be_visible()


async def test_tab_navigation(page):
    """Supported navigation changes the actual React route and page."""
    for route in ROUTES[1:] + ROUTES[:1]:
        await page.locator(f'a[href="{route}"]').click()
        await expect(page).to_have_url(re.compile(re.escape(route) + r"$"))
        await expect(page.locator("main")).to_be_visible()
    await expect(page.locator("textarea")).to_be_visible()


async def test_auth_rejection(browser, brassclaw_server):
    """A fresh unauthenticated tab sees login; missing/invalid bearer cannot read threads."""
    context = await browser.new_context()
    try:
        page = await context.new_page()
        await page.goto(brassclaw_server)
        await expect(page.locator("#v2-token")).to_be_visible()
        async with httpx.AsyncClient() as client:
            for headers in ({}, {"Authorization": "Bearer invalid-e2e-token"}):
                response = await client.get(
                    f"{brassclaw_server}/api/webchat/v2/threads", headers=headers,
                )
                assert response.status_code == 401, response.text
    finally:
        await context.close()
