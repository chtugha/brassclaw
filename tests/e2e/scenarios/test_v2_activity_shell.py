"""Current React shell and actual scoped Automations navigation.

Missions/Routines pages still lack current backend contracts and remain hidden.
These shell cases do not establish mission execution or legacy approval flows.
"""

from urllib.parse import urlparse

from playwright.async_api import expect

from helpers import api_get


async def test_current_shell_hides_unimplemented_routines_and_missions(page):
    """Advertise the implemented Automations page, keeping stub routes hidden."""
    await expect(page.locator('a[href="/chat"]').first).to_be_visible()
    await expect(page.locator('a[href="/routines"]')).to_have_count(0)
    await expect(page.locator('a[href="/missions"]')).to_have_count(0)
    await expect(page.locator('a[href="/automations"]')).to_be_visible()


async def test_current_automations_use_scoped_backend_without_legacy_activity_strip(
    brassclaw_server, page,
):
    """The real page reads the protected bounded API; no DOM/API substitution."""
    baseline = await api_get(brassclaw_server, "/api/webchat/v2/automations?limit=50")
    assert baseline.status_code == 200, baseline.text
    original = baseline.json()
    assert isinstance(original["automations"], list)
    assert original["automations"] == []  # This dedicated test instance has no schedules.

    async with page.expect_response(
        lambda response: response.request.method == "GET"
        and urlparse(response.url).path == "/api/webchat/v2/automations"
    ) as listing:
        await page.locator('a[href="/automations"]').click()
    response = await listing.value
    assert response.status == 200, f"{response.status} {response.url}"
    assert await response.json() == original
    await expect(page).to_have_url(brassclaw_server + "/automations")
    await expect(page.get_by_role("heading", name="Automations", exact=True).first).to_be_visible()
    await expect(page.get_by_text("No scheduled automations yet.", exact=True)).to_be_visible()
    await expect(page.locator("#active-work-strip")).to_have_count(0)


