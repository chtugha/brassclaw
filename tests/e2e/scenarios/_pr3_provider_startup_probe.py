"""Temporary R1109 fixture diagnostic, not replacement scenario acceptance."""
import json

import pytest
import gateway_model_fixture
from scenarios.test_v2_engine_auth_flow import mock_api, v2_server
from helpers import api_get


@pytest.fixture(scope="session", autouse=True)
def capture_provider_failure():
    original = gateway_model_fixture.api_post

    async def observed(*args, **kwargs):
        response = await original(*args, **kwargs)
        if response.status_code == 409 and args[1] == "/api/webchat/v2/llm/providers":
            body = response.json()
            # Only the public error envelope, never request credentials or
            # successful provider/settings responses.
            print("PROVIDER_CONFLICT=" + json.dumps(body, sort_keys=True), flush=True)
        return response

    gateway_model_fixture.api_post = observed
    yield
    gateway_model_fixture.api_post = original


async def test_original_fixture_provider_ready(v2_server):
    response = await api_get(v2_server, "/api/webchat/v2/llm/providers", timeout=15)
    assert response.status_code == 200
    assert response.json()["active"] == {
        "provider_id": "gateway-smoke-mock", "model": "mock-model"
    }
