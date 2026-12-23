"""Current instance Tool policy and ordinary chat-word acceptance.

The v3 kernel uses global allow/block and result limits, replacing historical
per-operation approval cards and browser-injected pending operations. This file
never fabricates a gate or treats chat words as permission grants.
"""

import httpx
import pytest
from playwright.async_api import expect

from helpers import (
    AUTH_TOKEN, api_get, create_v2_thread, send_v2_message,
    submit_v2_ui_message, wait_v2_final_reply,
)


async def policies(base):
    response = await api_get(base, "/api/settings/tool-policies")
    response.raise_for_status()
    values = response.json()
    assert isinstance(values, list) and values
    assert len({value["tool_id"] for value in values}) == len(values)
    return values


async def policy(base, tool_id):
    return next(value for value in await policies(base) if value["tool_id"] == tool_id)


async def put_policy(base, current, *, enabled=None, limits=None, expected=None):
    async with httpx.AsyncClient(headers={"Authorization": f"Bearer {AUTH_TOKEN}"}, timeout=15) as client:
        return await client.put(f"{base}/api/settings/tool-policies/{current['tool_id']}", json={
            "expected_revision": current["revision"] if expected is None else expected,
            "enabled": current["enabled"] if enabled is None else enabled,
            "limits": current["limits"] if limits is None else limits,
        })


@pytest.fixture
async def owned_policy(brassclaw_server):
    original = next(value for value in await policies(brassclaw_server)
                    if "host.post_reply" in value["capability_ids"])
    assert original["enabled"]
    try:
        yield original
    finally:
        current = await policy(brassclaw_server, original["tool_id"])
        if (current["enabled"], current["limits"]) != (original["enabled"], original["limits"]):
            response = await put_policy(brassclaw_server, current, enabled=original["enabled"], limits=original["limits"])
            response.raise_for_status()
            restored = await policy(brassclaw_server, original["tool_id"])
            assert (restored["enabled"], restored["limits"]) == (original["enabled"], original["limits"])


async def open_policy(page, base, original):
    await page.goto(f"{base}/settings/tool-permissions")
    select = page.get_by_label(f"Policy for Tool {original['tool_id']}", exact=True)
    await expect(select).to_be_enabled(timeout=15000)
    return select


async def ui_write(page, base, tool_id, action):
    async with page.expect_response(lambda response: response.request.method == "PUT"
                                    and response.url == f"{base}/api/settings/tool-policies/{tool_id}") as received:
        await action()
    response = await received.value
    assert response.status == 200, await response.text()
    return await response.json()


async def test_global_allow_block_persists_without_per_operation_approval(page, brassclaw_server, owned_policy):
    original = owned_policy
    select = await open_policy(page, brassclaw_server, original)
    assert await select.locator("option").evaluate_all("options => options.map(option => option.value)") == ["allow", "deny"]
    blocked = await ui_write(page, brassclaw_server, original["tool_id"], lambda: select.select_option("deny"))
    assert not blocked["enabled"] and int(blocked["revision"]) == int(original["revision"]) + 1
    assert blocked["limits"] == original["limits"]
    assert await policy(brassclaw_server, original["tool_id"]) == blocked
    await page.reload()
    await expect(select).to_have_value("deny")
    await expect(select).to_be_enabled()
    allowed = await ui_write(page, brassclaw_server, original["tool_id"], lambda: select.select_option("allow"))
    assert allowed["enabled"] and int(allowed["revision"]) == int(blocked["revision"]) + 1
    await page.goto(f"{brassclaw_server}/chat")
    await expect(page.locator("textarea")).to_be_visible(timeout=15000)
    await submit_v2_ui_message(page, brassclaw_server, "publish literal reply policy restored", "policy restored")


async def test_stale_policy_revision_and_invalid_limits_cannot_overwrite_saved_state(brassclaw_server, owned_policy):
    original = owned_policy
    response = await put_policy(brassclaw_server, original, enabled=False)
    response.raise_for_status()
    saved = response.json()
    response = await put_policy(brassclaw_server, saved, enabled=True, expected=original["revision"])
    assert response.status_code == 409, response.text
    for invalid in ["0", "-1", "1.5", "18446744073709551616"]:
        response = await put_policy(brassclaw_server, saved, limits={"max_output_bytes": invalid})
        assert response.status_code == 422, response.text
        assert await policy(brassclaw_server, original["tool_id"]) == saved


async def test_browser_result_limit_preserves_exact_u64_and_allow_block(page, brassclaw_server, owned_policy):
    original = owned_policy
    select = await open_policy(page, brassclaw_server, original)
    field = page.get_by_label(f"Result limit for Tool {original['tool_id']}", exact=True)
    save = page.get_by_role("button", name=f"Save result limit for Tool {original['tool_id']}", exact=True)
    writes = []
    page.on("request", lambda request: writes.append(request.url) if request.method == "PUT" else None)
    for invalid in ["0", "-1", "1.5", "18446744073709551616"]:
        await field.fill(invalid)
        await expect(field).to_have_attribute("aria-invalid", "true")
        await expect(save).to_be_disabled()
    assert writes == []
    exact = "9007199254740993"
    await field.fill(exact)
    await expect(save).to_be_enabled()
    limited = await ui_write(page, brassclaw_server, original["tool_id"], save.click)
    assert limited["limits"] == {"max_output_bytes": exact}
    await expect(select).to_be_enabled()
    blocked = await ui_write(page, brassclaw_server, original["tool_id"], lambda: select.select_option("deny"))
    assert blocked["limits"] == limited["limits"] and not blocked["enabled"]
    await page.reload()
    await expect(field).to_have_value(exact)
    await field.fill("")
    await expect(save).to_be_enabled()
    cleared = await ui_write(page, brassclaw_server, original["tool_id"], save.click)
    assert cleared["limits"] == {"max_output_bytes": None} and not cleared["enabled"]


@pytest.mark.parametrize("word", ["yes", "no", "always"])
async def test_bare_approval_words_are_ordinary_model_input(brassclaw_server, mock_llm_server, word):
    thread = await create_v2_thread(brassclaw_server)
    run = await send_v2_message(brassclaw_server, thread, word)
    message = await wait_v2_final_reply(brassclaw_server, thread, word, run_id=run)
    assert message["content"]
    response = await api_get(mock_llm_server, "/__mock/last_chat_request")
    response.raise_for_status()
    assert any(value.get("role") == "user" and word in str(value.get("content"))
               for value in response.json()["messages"]), response.json()
