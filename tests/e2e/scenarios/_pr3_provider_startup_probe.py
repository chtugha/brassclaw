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


async def test_original_fixture_provider_ready(brassclaw_binary, mock_llm_server, mock_api):
    # Exercise the actual module fixture twice against its own retained home,
    # fully closing the first process before asking it to restore that home.
    for round_index in range(2):
        fixture = v2_server.__wrapped__(brassclaw_binary, mock_llm_server, mock_api)
        base_url = await anext(fixture)
        try:
            response = await api_get(base_url, "/api/webchat/v2/llm/providers", timeout=15)
            assert response.status_code == 200
            assert response.json()["active"] == {
                "provider_id": "gateway-smoke-mock", "model": "mock-model"
            }
            print("FIXTURE_READY_ROUND=" + str(round_index), flush=True)
        finally:
            try:
                await anext(fixture)
            except StopAsyncIteration:
                pass
            else:
                raise AssertionError("Original fixture yielded twice")
