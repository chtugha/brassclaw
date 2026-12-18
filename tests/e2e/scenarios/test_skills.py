"""Current read-only v3 Skill catalogue, without the retired ClawHub workflow.

The real installed catalogue supplies all DTOs. These cases do not grant
component approval, execute prose or claim external registry install support.
"""

from playwright.async_api import expect

from helpers import api_get


async def catalogue(base):
    response = await api_get(base, "/api/settings/skills")
    response.raise_for_status()
    items = response.json()["items"]
    skills = [item for item in items if item["class_code"] in (1, 2, 3)]
    assert skills, "The installed canonical package must contain Skill usages"
    return items, skills


def row(page, item):
    return page.locator("main [role=button]").filter(has=page.get_by_text(item["name"], exact=True))


async def open_skills(page, base):
    await page.goto(f"{base}/settings/skills")
    await expect(page.get_by_role("heading", name="Skill library", exact=True)).to_be_visible(timeout=15000)


async def test_skill_catalogue_lists_installed_usages_and_excludes_other_classes(page, brassclaw_server):
    items, skills = await catalogue(brassclaw_server)
    await open_skills(page, brassclaw_server)
    for item in skills:
        await expect(row(page, item)).to_have_count(1)
        await expect(row(page, item)).to_contain_text(item["validation_status"])
    for item in items:
        if item["class_code"] not in (1, 2, 3):
            await expect(row(page, item)).to_have_count(0)


async def test_skill_catalogue_keyboard_details_and_navigation_use_original_rows(page, brassclaw_server):
    _, skills = await catalogue(brassclaw_server)
    selected = skills[0]
    await open_skills(page, brassclaw_server)
    selected_row = row(page, selected)
    await selected_row.focus()
    await selected_row.press("Enter")
    await expect(page.get_by_text(selected["id"], exact=True)).to_be_visible()
    await selected_row.press("Space")
    await expect(page.get_by_text(selected["id"], exact=True)).to_have_count(0)
    await page.get_by_role("link", name="Tool Skills", exact=True).click()
    await page.get_by_role("link", name="Skills", exact=True).click()
    for item in skills:
        await expect(row(page, item)).to_have_count(1)


async def test_skill_details_preserve_installed_identity_and_body_without_writes(page, brassclaw_server):
    before, skills = await catalogue(brassclaw_server)
    selected = skills[0]
    detail_response = await api_get(brassclaw_server, f"/api/settings/skills/{selected['id']}")
    detail_response.raise_for_status()
    detail = detail_response.json()
    assert detail["id"] == selected["id"] and detail["class_code"] == selected["class_code"]
    body = detail["component"]["body"]
    assert isinstance(body, str) and body
    writes = []
    page.on("request", lambda request: writes.append((request.method, request.url))
            if request.method not in ("GET", "HEAD", "OPTIONS") else None)
    await open_skills(page, brassclaw_server)
    await row(page, selected).click()
    await expect(page.get_by_text(selected["id"], exact=True)).to_be_visible()
    await expect(page.get_by_text(body, exact=True)).to_be_visible()
    await row(page, selected).click()
    await expect(page.get_by_text(selected["id"], exact=True)).to_have_count(0)
    await page.reload()
    await expect(row(page, selected)).to_have_count(1)
    after, _ = await catalogue(brassclaw_server)
    assert after == before, "Reading/navigation must not edit installed component rows"
    assert writes == []
