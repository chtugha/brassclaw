"""Actual current lifecycle and user-reusable credential identity; no legacy secret table."""

from uuid import uuid4

from helpers import api_get, api_post


async def test_current_gateway_restart_preserves_extension_activation_intent(managed_gateway_server):
    """Real process/PG restart retains activation intent without provider calls."""
    server = managed_gateway_server
    base = server.base_url
    response = await api_get(base, "/api/webchat/v2/extensions/registry")
    response.raise_for_status()
    packages = {entry["package_ref"]["id"]: entry["package_ref"]
                for entry in response.json()["entries"]}
    for package_id in ("gmail", "google-calendar"):
        response = await api_post(base, "/api/webchat/v2/extensions/install",
                                  json={"package_ref": packages[package_id]})
        response.raise_for_status()
        assert response.json()["success"], response.json()
    response = await api_get(base, "/api/webchat/v2/extensions")
    response.raise_for_status()
    installed = {entry["package_ref"]["id"]: entry for entry in response.json()["extensions"]}
    assert not installed["gmail"]["active"]
    assert not installed["google-calendar"]["active"]
    response = await api_post(base, "/api/webchat/v2/extensions/gmail/activate")
    response.raise_for_status()
    assert response.json()["success"] and response.json()["activated"], response.json()
    response = await api_get(base, "/api/webchat/v2/extensions")
    response.raise_for_status()
    active = {entry["package_ref"]["id"]: entry for entry in response.json()["extensions"]}
    assert active["gmail"]["active"] and active["gmail"]["activation_status"] == "active"
    assert not active["google-calendar"]["active"]
    assert active["google-calendar"]["activation_status"] == "installed"

    original_process = server.proc
    await server.restart()
    assert original_process.returncode == 0
    assert server.proc.pid != original_process.pid
    response = await api_get(base, "/api/webchat/v2/extensions")
    response.raise_for_status()
    restored = {entry["package_ref"]["id"]: entry for entry in response.json()["extensions"]}
    assert restored["gmail"]["active"] and restored["gmail"]["activation_status"] == "active"
    assert not restored["google-calendar"]["active"]
    assert restored["google-calendar"]["activation_status"] == active["google-calendar"]["activation_status"]
    for package_id in ("gmail", "google-calendar"):
        assert restored[package_id]["package_ref"] == active[package_id]["package_ref"]
        assert restored[package_id]["version"] == active[package_id]["version"]
        assert restored[package_id]["tools"] == active[package_id]["tools"]


async def test_current_extension_remove_preserves_user_reusable_credential(brassclaw_server):
    base = brassclaw_server
    registry = await api_get(base, "/api/webchat/v2/extensions/registry")
    registry.raise_for_status()
    package = next(entry["package_ref"] for entry in registry.json()["entries"]
                   if entry["package_ref"]["id"] == "nearai")
    response = await api_post(base, "/api/webchat/v2/extensions/install", json={"package_ref": package})
    response.raise_for_status()
    assert response.json()["success"], response.json()
    path = "/api/webchat/v2/extensions/nearai"
    response = await api_get(base, path + "/setup")
    response.raise_for_status()
    requirement = next(value for value in response.json()["secrets"] if value["setup"]["kind"] == "manual_token")
    assert not requirement["provided"]
    original = {"requirement": requirement["name"],
                "identity": {"interaction_id": str(uuid4()), "flow_id": str(uuid4())},
                "invocation_id": requirement["setup"]["invocation_id"]}
    response = await api_post(base, path + "/setup/manual-token/setup", json={**original, "target": {"kind": "new"}})
    response.raise_for_status()
    assert response.json()["identity"] == original["identity"]
    response = await api_post(base, path + "/setup/manual-token/secret-submit", json={**original, "token": "pr3-reusable-extension-fixture-token"})
    response.raise_for_status()
    receipt = response.json()
    assert receipt["identity"] == original["identity"]
    response = await api_get(base, path + "/setup")
    response.raise_for_status()
    selected = next(value for value in response.json()["secrets"] if value["name"] == original["requirement"])
    assert selected["provided"] and selected["credential_ref"] == receipt["credential_ref"]
    response = await api_post(base, path + "/remove")
    response.raise_for_status()
    assert response.json()["success"], response.json()
    response = await api_get(base, "/api/webchat/v2/extensions/registry")
    response.raise_for_status()
    removed = next(entry for entry in response.json()["entries"]
                   if entry["package_ref"]["id"] == package["id"])
    assert removed["installed"] is False, removed
    response = await api_post(base, "/api/webchat/v2/extensions/install", json={"package_ref": package})
    response.raise_for_status()
    assert response.json()["success"], response.json()
    response = await api_get(base, "/api/webchat/v2/extensions/registry")
    response.raise_for_status()
    installed = next(entry for entry in response.json()["entries"]
                     if entry["package_ref"]["id"] == package["id"])
    assert installed["installed"] is True, installed
    response = await api_get(base, path + "/setup")
    response.raise_for_status()
    selected = next(value for value in response.json()["secrets"] if value["name"] == original["requirement"])
    assert selected["provided"] and selected["credential_ref"] == receipt["credential_ref"], (
        "The current manual setup creates a user-reusable account; uninstall must not replace or revoke that original"
    )
