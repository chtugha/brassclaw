"""Current protected Extension Manual-token cancellation and blank-token custody.

These cases use the actual retained setup owner, not the removed CodeAct
NeedAuthentication chat gate or pending-gates.json. Guided chat-auth retry
remains a separate, unaccepted workflow.
"""

from uuid import UUID, uuid4

from helpers import api_get, api_post


async def _prepare(base):
    registry = await api_get(base, "/api/webchat/v2/extensions/registry")
    registry.raise_for_status()
    package = next(entry["package_ref"] for entry in registry.json()["entries"]
                   if entry["package_ref"]["id"] == "nearai")
    installed = await api_post(base, "/api/webchat/v2/extensions/install",
                               json={"package_ref": package})
    installed.raise_for_status()
    assert installed.json()["success"], installed.json()
    path = "/api/webchat/v2/extensions/nearai/setup"
    setup = await api_get(base, path)
    setup.raise_for_status()
    requirement = next(value for value in setup.json()["secrets"]
                       if value["setup"]["kind"] == "manual_token")
    assert not requirement["provided"]
    original = {"requirement": requirement["name"],
                "identity": {"interaction_id": str(uuid4()), "flow_id": str(uuid4())},
                "invocation_id": requirement["setup"]["invocation_id"]}
    response = await api_post(base, path + "/manual-token/setup",
                              json={**original, "target": {"kind": "new"}})
    response.raise_for_status()
    receipt = response.json()
    assert receipt["identity"] == original["identity"]
    assert receipt["invocation_id"] == original["invocation_id"]
    assert receipt["status"] == "awaiting_user"
    return path, original, receipt


async def _requirement(base, path, original):
    response = await api_get(base, path)
    response.raise_for_status()
    return next(value for value in response.json()["secrets"]
                if value["name"] == original["requirement"])


async def test_current_auth_cancel_survives_restart_and_rejects_late_token(
    managed_gateway_server, mock_llm_server,
):
    server = managed_gateway_server
    base = server.base_url
    path, original, awaiting = await _prepare(base)
    canceled = await api_post(base, path + "/manual-token/cancel", json=original)
    canceled.raise_for_status()
    receipt = canceled.json()
    assert receipt == {**awaiting, "status": "canceled"}
    assert not (await _requirement(base, path, original))["provided"]
    process = server.proc
    await server.restart()
    assert process.returncode == 0 and server.proc.pid != process.pid
    count = await api_get(mock_llm_server, "/__mock/chat_request_count")
    count.raise_for_status()
    repeated = await api_post(base, path + "/manual-token/cancel", json=original)
    repeated.raise_for_status()
    assert repeated.json() == receipt
    token = "late-canceled-fixture-" + uuid4().hex
    late = await api_post(base, path + "/manual-token/secret-submit",
                         json={**original, "token": token})
    assert late.status_code == 409, late.text
    assert token not in late.text
    continued = await api_post(base, path + "/manual-token/continue", json=original)
    assert continued.status_code == 409, continued.text
    selected = await _requirement(base, path, original)
    assert not selected["provided"] and not selected.get("credential_ref")
    accounts = await api_post(base, "/api/reborn/product-auth/accounts/list", json={
        "provider": awaiting["provider"], "invocation_id": original["invocation_id"], "limit": 50,
    })
    accounts.raise_for_status()
    assert accounts.json()["accounts"] == [] and not accounts.json().get("next_cursor")
    observed = await api_get(mock_llm_server, "/__mock/chat_request_count")
    observed.raise_for_status()
    assert observed.json()["count"] == count.json()["count"]


async def test_current_auth_after_cancel_rejects_blank_values_then_completes_new_original(
    managed_gateway_server, mock_llm_server,
):
    base = managed_gateway_server.base_url
    path, canceled_original, first = await _prepare(base)
    canceled = await api_post(base, path + "/manual-token/cancel", json=canceled_original)
    canceled.raise_for_status()
    assert canceled.json() == {**first, "status": "canceled"}
    original = {**canceled_original,
                "identity": {"interaction_id": str(uuid4()), "flow_id": str(uuid4())}}
    payload = {**original, "target": {"kind": "new"}}
    response = await api_post(base, path + "/manual-token/setup", json=payload)
    response.raise_for_status()
    pending = response.json()
    assert pending["identity"] == original["identity"] and pending["status"] == "awaiting_user"
    count = await api_get(mock_llm_server, "/__mock/chat_request_count")
    count.raise_for_status()
    for value in ("", " \t ", None):
        invalid = await api_post(base, path + "/manual-token/secret-submit",
                                json={**original, "token": value})
        assert invalid.status_code == 400, invalid.text
        assert invalid.json()["error"] == "invalid_request" and not invalid.json()["retryable"]
    repeated = await api_post(base, path + "/manual-token/setup", json=payload)
    repeated.raise_for_status()
    assert repeated.json() == pending, "Invalid values must not retire or replace the original"
    assert not (await _requirement(base, path, original))["provided"]
    token = "current-valid-fixture-" + uuid4().hex
    submitted = await api_post(base, path + "/manual-token/secret-submit",
                              json={**original, "token": token})
    submitted.raise_for_status()
    completion = submitted.json()
    assert completion["identity"] == original["identity"]
    assert completion["invocation_id"] == original["invocation_id"]
    assert UUID(completion["credential_ref"]).int != 0
    assert token not in submitted.text
    selected = await _requirement(base, path, original)
    assert selected["provided"] and selected["credential_ref"] == completion["credential_ref"]
    continued = await api_post(base, path + "/manual-token/continue", json=original)
    continued.raise_for_status()
    assert continued.json() == completion
    old = await api_post(base, path + "/manual-token/cancel", json=canceled_original)
    old.raise_for_status()
    assert old.json() == canceled.json(), "Completing a new original must not revive the canceled one"
    observed = await api_get(mock_llm_server, "/__mock/chat_request_count")
    observed.raise_for_status()
    assert observed.json()["count"] == count.json()["count"]
