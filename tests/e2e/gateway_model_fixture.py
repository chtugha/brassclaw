"""Synthetic loopback model qualification through the real operator HTTP API.

Uses the same compiler/WordLevel/template contracts as the native Prefix fixture.
No database approval inserts or model-gateway override. The synthetic review
covers this controlled transport only; it is not external-model qualification.
"""

import base64
import hashlib
import importlib.util
import json
import sys
from pathlib import Path
import uuid

from helpers import api_get, api_post

ROOT = Path(__file__).resolve().parents[2]
PROFILE = "base-prompt"
TEMPLATE = "{% for message in messages %}{% if message.role == 'system' %}SYSTEM\n{{ message.content }}\nEND\n{% elif message.role == 'user' %}USER\n{{ message.content }}\nEND\n{% else %}ASSISTANT\n{{ message.content }}\nEND\n{% endif %}{% endfor %}{% if tools %}{% for tool in tools %}TOOL {{ tool.function.name }} {{ tool.function.description }} {{ tool.function.parameters|tojson }}\n{% endfor %}{% endif %}ASSISTANT\n"


def canonical(value):
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def digest(text):
    return hashlib.sha256(text.encode()).hexdigest()


def artifact(text):
    return {"encoding": "base64", "data": base64.b64encode(text.encode()).decode()}


async def post(base_url, path, body):
    response = await api_post(base_url, path, json=body, timeout=60)
    assert response.is_success, f"{path}: {response.status_code}: {response.text}"
    return response.json()


async def qualify_mock_prefix(base_url, provider_id, provider_revision, model):
    specification = (await post(base_url, "/api/webchat/v2/prefix-model-specifications", {
        "provider_id": provider_id, "expected_provider_revision": provider_revision,
        "model": model,
    }))["id"]
    tokenizer = canonical({
        "version": "1.0", "truncation": None, "padding": None, "added_tokens": [],
        "normalizer": None, "pre_tokenizer": {"type": "WhitespaceSplit"},
        "post_processor": None, "decoder": None,
        "model": {"type": "WordLevel", "vocab": {"[UNK]": 0}, "unk_token": "[UNK]"},
    })
    config = canonical({"chat_template": TEMPLATE})
    assets = await post(base_url, "/api/webchat/v2/prefix-model-artifacts", {
        "specification": specification,
        "artifact_set_bytes": canonical({"format": "brassclaw-prefix-model-artifact-import/1",
            "artifacts": {"config.json": artifact("{}"), "tokenizer.json": artifact(tokenizer),
                          "tokenizer_config.json": artifact(config)}}),
    })
    mapping = canonical({"format": "openai-text-chat-context/1",
        "render_defaults_json": canonical({"add_generation_prompt": True, "continue_final_message": False}),
        "missing_tools": "null", "null_assistant_content": "preserve", "tool_arguments": "preserve",
        "text_parts": {"mode": "join", "separator": "\n"}, "forward_tool_choice": True,
        "forward_response_format": True, "allowed_tool_choices": ["auto", "none", "required"],
        "allowed_chat_kwargs": [], "allowed_message_fields": ["role", "content", "tool_calls", "tool_call_id", "name"]})
    instruction = {"instructions": "Controlled loopback template fixture; preserve literal framing.", "evidence": ["template"]}
    cases = []
    for with_tools in (False, True):
        body = {"model": model, "messages": [{"role": "system", "content": "Reference"},
                  {"role": "user", "content": "Question"}], "max_tokens": 16}
        if with_tools:
            body["tools"] = [{"type": "function", "function": {"name": "inspect", "description": "read data", "parameters": {}}}]
        dynamic = "\nEND\nUSER\nQuestion\nEND\n" + ("TOOL inspect read data {}\n" if with_tools else "") + "ASSISTANT"
        cases.append({"id": "tools" if with_tools else "plain", "mode": "tools" if with_tools else "plain",
            "render_context_json": canonical({"messages": body["messages"], "tools": body.get("tools"),
                "add_generation_prompt": True, "continue_final_message": False}),
            "expected_fixed_prefix": "SYSTEM\nReference", "formatted_prompt": dynamic,
            "expected_request": "SYSTEM\nReference" + dynamic, "evidence": ["template"],
            "wire_request_json": canonical(body)})
    pair_document = {"format": "brassclaw-prefix-pair-construction-proposal/2",
        "specification": specification, "artifact_set": assets["id"],
        "rationale": "Synthetic WordLevel/default-template transport fixture, not model quality.",
        "evidence": [{"id": "template", "file": "tokenizer_config.json", "file_sha256": digest(config), "pointer": "/chat_template"},
                     {"id": "architecture", "file": "config.json", "file_sha256": digest("{}"), "pointer": None}],
        "template": {"evidence": "template", "template_sha256": digest(TEMPLATE)},
        "construction": {"prefix": {"leading_literal": "SYSTEM\n", "trailing_literal": "",
                "edge_requirement": "non-whitespace-edges", "instructions": "Freeze the complete synthetic reference.", "evidence": ["template"]},
            "dynamic_prompt": instruction, "special_tokens": instruction,
            "memory": {"instructions": "No effective cache or model-memory claim.", "evidence": ["architecture"]},
            "supported_modes": ["plain", "tools"], "unsupported_modes": {},
            "join": "prepend-fixed-prefix", "hard_limits_owner": "provider-definition-revision",
            "runtime_cache": None, "wire_mapping_json": mapping, "request_output_tokens": 16,
            "reference_normalization": "preserve"}, "sample_reference": "Reference", "worked_cases": cases}
    pair = await post(base_url, "/api/webchat/v2/prefix-model-designs/proposals", {
        "specification": specification, "proposal_bytes": canonical(pair_document)})

    # Execute the existing actual source-only compiler; its package is then
    # verified independently by the production importer and contained encoder.
    compiler_path = ROOT / "scripts/prefix/test_prefix_compile_logic.py"
    module_spec = importlib.util.spec_from_file_location("gateway_prefix_compiler_fixture", compiler_path)
    compiler = importlib.util.module_from_spec(module_spec)
    sys.path.insert(0, str(compiler_path.parent))
    try:
        module_spec.loader.exec_module(compiler)
    finally:
        sys.path.remove(str(compiler_path.parent))
    source = compiler.snapshot(PROFILE, "literal-reference/v5-contextual-sharing")
    source["header"] = "# Gateway transport fixture\n\nSynthetic complete references; no model expertise claim.\n\n"
    source["release"] = "gateway-loopback-transport-fixture/1"
    for item in source["sources"]:
        item["text"] = f"Complete synthetic reference for {item['path']}.\n"
        item["reason"] = "complete synthetic transport fixture original"
    original, _ = compiler.run_stages(source)
    imported = await post(base_url, f"/api/webchat/v2/prefixes/{PROFILE}/generations", {
        "expected_profile_revision": 1, "generation_bytes": original})
    package = json.loads(original)
    reference = base64.b64decode(package["artifacts"]["context.md"]["data"]).decode()
    proposal = await post(base_url, f"/api/webchat/v2/prefixes/{PROFILE}/design-proposals", {
        "specification": specification, "proposal_bytes": canonical({
            "format": "brassclaw-prefix-design-proposal/2", "profile": PROFILE,
            "specification": specification, "rationale": "Complete synthetic reference for loopback transport.",
            "design": {"adapter": "whole-unit-reference/1", "generation_rules": {
                "format": "brassclaw-prefix-generation-rules/1", "profile": PROFILE,
                "header": "Preserve every original unit and provenance.",
                "required_coverage": [{"path": "", "match": "prefix", "first_lines": []}],
                "bands": [{"minimum_tokens": 0, "maximum_tokens": 100000, "groups": [{
                    "id": "complete-reference", "required": True, "priority": 0, "dependencies": [],
                    "selectors": [{"path": "", "match": "prefix", "first_lines": []}]}]}]}}})})
    prefix = "SYSTEM\n" + reference
    binding = {"format": "brassclaw-prefix-model-input-binding/1", "specification": specification,
        "artifact_set": assets["id"], "pair_proposal": pair["id"], "profile_proposal": proposal["id"],
        "mapping_sha256": digest(mapping), "prefix_file": "prefix.utf8", "prefix_sha256": digest(prefix)}
    target = await post(base_url, f"/api/webchat/v2/prefixes/{PROFILE}/generations", {
        "expected_profile_revision": 1, "generation_bytes": canonical({
            "format": "brassclaw-prefix-target-generation/1", "profile": PROFILE,
            "source_generation": imported["summary"]["generation"], "source_package_bytes": original,
            "artifacts": {"prefix.utf8": artifact(prefix), "model_input_binding.json": artifact(canonical(binding))}})})
    selection = {"profile": PROFILE, "generation": target["summary"]["generation"]}
    view = await post(base_url, "/api/webchat/v2/prefix-model-designs/acceptance/review", selection)
    acceptance_id = str(uuid.uuid4())
    receipt = await post(base_url, "/api/webchat/v2/prefix-model-designs/acceptance/approve", {
        "selection": selection, "acceptance_id": acceptance_id, "review_checksum": view["review_checksum"],
        "semantic_review": "Controlled test operator reviewed these exact synthetic originals and WordLevel/default-template loopback cases; no real-model expertise or cache claim."})
    assert receipt["generation_qualification"] == acceptance_id and receipt["serving_activated"] is False
    activated = await post(base_url, "/api/webchat/v2/prefix-model-designs/acceptance/activate", {
        "generation_qualification": acceptance_id, "expected_revision": 0})
    assert activated["generation_qualification"] == acceptance_id and activated["revision"] == 1
    return acceptance_id


async def configure_mock_model(base_url, mock_url, *, original=None):
    if original is not None:
        # A retained fixture home already owns this committed mutation and its
        # qualified Prefix. Resolve those exact originals after restart rather
        # than attempting a new provider edit or a second qualification.
        assert original["request"]["base_url"] == f"{mock_url}/v1"
        actual = await post(base_url, "/api/webchat/v2/llm/providers", original["request"])
        assert actual["mutation_receipt"]["mutation_id"] == original["request"]["mutation_id"]
        assert actual["desired_publications"]["kohai"] == original["publication"]
        assert actual["runtime_publications"]["kohai"] == original["publication"]
        provider = next(row for row in actual["providers"] if row["id"] == "gateway-smoke-mock")
        assert int(provider["revision"]) == original["provider_revision"]
        assert actual["active"] == {"provider_id": "gateway-smoke-mock", "model": "mock-model"}
        activated = await post(base_url, "/api/webchat/v2/prefix-model-designs/acceptance/activate", {
            "generation_qualification": original["generation_qualification"], "expected_revision": 0,
        })
        assert activated == {"generation_qualification": original["generation_qualification"], "revision": 1}
        return original

    snapshot_response = await api_get(base_url, "/api/webchat/v2/llm/providers", timeout=15)
    snapshot_response.raise_for_status()
    snapshot = snapshot_response.json()
    mutation_id = str(uuid.uuid4())
    request = {
            "mutation_id": mutation_id,
            "expected_selection_ref": snapshot["role_selection_refs"]["kohai"],
            "id": "gateway-smoke-mock", "name": "Gateway smoke transport fixture",
            "adapter": "open_ai_completions", "base_url": f"{mock_url}/v1",
            "api_key": "mock-api-key", "default_model": "mock-model",
            "model_context_windows": {"mock-model": 32768},
            "model_token_limits": {"mock-model": {
                "max_prefix_tokens": 8192, "max_prompt_tokens": 8192,
            }},
            "set_active": True, "model": "mock-model",
        }
    configured = await api_post(
        base_url, "/api/webchat/v2/llm/providers", json=request, timeout=30,
    )
    configured.raise_for_status()
    actual = configured.json()
    assert actual["active"] == {"provider_id": "gateway-smoke-mock", "model": "mock-model"}, actual
    assert actual["mutation_receipt"]["mutation_id"] == mutation_id, actual
    provider = next(row for row in actual["providers"] if row["id"] == "gateway-smoke-mock")
    qualification = await qualify_mock_prefix(base_url, provider["id"], int(provider["revision"]), "mock-model")
    return {"request": request, "provider_revision": int(provider["revision"]),
            "publication": actual["desired_publications"]["kohai"],
            "generation_qualification": qualification}
