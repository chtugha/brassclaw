#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
classifier="${script_dir}/classify-test-scope.sh"

assert_scope() {
  local name="$1"
  local files="$2"
  local expected="$3"
  local actual

  actual="$(printf '%s\n' "$files" | "$classifier" | sort)"

  if [ "$actual" != "$expected" ]; then
    printf 'FAIL %s\n' "$name" >&2
    printf 'Expected:\n%s\n' "$expected" >&2
    printf 'Actual:\n%s\n' "$actual" >&2
    exit 1
  fi

  printf 'PASS %s\n' "$name"
}

assert_scope_no_trailing_newline() {
  local name="$1"
  local files="$2"
  local expected="$3"
  local actual

  actual="$(printf '%s' "$files" | "$classifier" | sort)"

  if [ "$actual" != "$expected" ]; then
    printf 'FAIL %s\n' "$name" >&2
    printf 'Expected:\n%s\n' "$expected" >&2
    printf 'Actual:\n%s\n' "$actual" >&2
    exit 1
  fi

  printf 'PASS %s\n' "$name"
}

assert_empty_scope() {
  local expected="$1"
  local actual

  actual="$(printf '' | "$classifier" | sort)"

  if [ "$actual" != "$expected" ]; then
    printf 'FAIL empty input\n' >&2
    printf 'Expected:\n%s\n' "$expected" >&2
    printf 'Actual:\n%s\n' "$actual" >&2
    exit 1
  fi

  printf 'PASS empty input\n'
}

assert_scope \
  "reborn binary crate" \
  "crates/brassclaw_reborn_cli/src/main.rs" \
  "docs_only=false
has_core_code=true
has_legacy_tests=false
has_reborn_tests=true"

assert_scope \
  "reborn product storage crate" \
  "crates/brassclaw_product_workflow_storage/src/lib.rs" \
  "docs_only=false
has_core_code=true
has_legacy_tests=false
has_reborn_tests=true"

assert_scope \
  "reborn v2 adapter crate" \
  "crates/brassclaw_telegram_v2_adapter/src/lib.rs" \
  "docs_only=false
has_core_code=true
has_legacy_tests=false
has_reborn_tests=true"

assert_scope \
  "reborn support crate" \
  "crates/brassclaw_outbound/src/lib.rs" \
  "docs_only=false
has_core_code=true
has_legacy_tests=false
has_reborn_tests=true"

assert_scope \
  "reborn root test runner script" \
  "scripts/ci/run-reborn-root-partition.sh" \
  "docs_only=false
has_core_code=true
has_legacy_tests=false
has_reborn_tests=true"

assert_scope \
  "composition partition scheduling" \
  "scripts/ci/run-composition-partition.py
scripts/ci/test_run_composition_partition.py" \
  "docs_only=false
has_core_code=true
has_legacy_tests=false
has_reborn_tests=true"

assert_scope \
  "reborn root tests and support" \
  "tests/reborn_qa_smoke_scenarios_e2e.rs
tests/support/reborn/harness.rs
tests/e2e/scenarios/test_reborn_gateway_smoke.py" \
  "docs_only=false
has_core_code=true
has_legacy_tests=false
has_reborn_tests=true"

assert_scope \
  "reborn e2e scenario" \
  "tests/e2e/scenarios/test_reborn_scope_isolation.py" \
  "docs_only=false
has_core_code=true
has_legacy_tests=false
has_reborn_tests=true"

assert_scope \
  "native settings browser regression" \
  "tests/browser/monty-vm-resource-limits.mjs" \
  "docs_only=false
has_core_code=true
has_legacy_tests=false
has_reborn_tests=true"

assert_scope \
  "legacy e2e scenario" \
  "tests/e2e/scenarios/test_live_flow.py" \
  "docs_only=false
has_core_code=true
has_legacy_tests=true
has_reborn_tests=false"

assert_scope \
  "mixed legacy and reborn root tests" \
  "tests/e2e_live.rs
tests/reborn_trace_first_party_tool_coverage.rs" \
  "docs_only=false
has_core_code=true
has_legacy_tests=true
has_reborn_tests=true"

assert_scope \
  "legacy root runtime" \
  "src/agent/session.rs" \
  "docs_only=false
has_core_code=true
has_legacy_tests=true
has_reborn_tests=false"

assert_scope \
  "shared manifest" \
  "Cargo.toml" \
  "docs_only=false
has_core_code=true
has_legacy_tests=true
has_reborn_tests=true"

assert_scope \
  "shared substrate crate" \
  "crates/brassclaw_host_runtime/src/lib.rs" \
  "docs_only=false
has_core_code=true
has_legacy_tests=true
has_reborn_tests=true"

assert_scope \
  "shared classifier script" \
  "scripts/ci/classify-test-scope.sh" \
  "docs_only=false
has_core_code=true
has_legacy_tests=true
has_reborn_tests=true"

assert_scope \
  "shared package feature flags script" \
  "scripts/ci/package-feature-flags.sh" \
  "docs_only=false
has_core_code=true
has_legacy_tests=true
has_reborn_tests=true"

assert_scope \
  "shared reborn tests workflow" \
  ".github/workflows/reborn-tests.yml" \
  "docs_only=false
has_core_code=true
has_legacy_tests=true
has_reborn_tests=true"

assert_scope \
  "legacy code style workflow" \
  ".github/workflows/code_style.yml" \
  "docs_only=false
has_core_code=true
has_legacy_tests=true
has_reborn_tests=false"

assert_scope \
  "docs only" \
  "docs/overview.md" \
  "docs_only=true
has_core_code=false
has_legacy_tests=false
has_reborn_tests=false"

assert_empty_scope \
  "docs_only=true
has_core_code=false
has_legacy_tests=false
has_reborn_tests=false"

assert_scope \
  "nested markdown is not docs only" \
  "crates/brassclaw_reborn/CLAUDE.md" \
  "docs_only=false
has_core_code=true
has_legacy_tests=false
has_reborn_tests=true"

assert_scope \
  "embedded Reborn docs" \
  "docs/reborn/harness/e2e.md" \
  "docs_only=false
has_core_code=false
has_legacy_tests=false
has_reborn_tests=true"

assert_scope \
  "mixed legacy and reborn" \
  "src/agent/session.rs
crates/brassclaw_reborn_composition/src/lib.rs" \
  "docs_only=false
has_core_code=true
has_legacy_tests=true
has_reborn_tests=true"

assert_scope_no_trailing_newline \
  "final path without trailing newline" \
  "crates/brassclaw_reborn_cli/src/main.rs" \
  "docs_only=false
has_core_code=true
has_legacy_tests=false
has_reborn_tests=true"

assert_scope \
  "standalone legacy Monty baseline runs upgrade gate" \
  "tests/monty_legacy_baseline/tests/latency_baseline.rs" \
  "docs_only=false
has_core_code=true
has_legacy_tests=false
has_reborn_tests=true"

assert_scope \
  "engine changes run Reborn and the Monty upgrade gate" \
  "crates/brassclaw_engine/orchestrator/basic_mode.py" \
  "docs_only=false
has_core_code=true
has_legacy_tests=false
has_reborn_tests=true"

assert_scope \
  "standalone Monty upgrade tests run Reborn gate" \
  "tests/monty_v1_upgrade/Cargo.lock
tests/monty_v1_upgrade/tests/compatibility.rs" \
  "docs_only=false
has_core_code=true
has_legacy_tests=false
has_reborn_tests=true"

for path in \
  crates/brassclaw_monty_host/src/service.rs \
  vendor/monty-control/crates/monty-alloc/src/lib.rs \
  tests/monty_control/tests/model_host.rs \
  crates/brassclaw_reborn_composition/src/runtime/tests/model_host_compatibility.rs \
  tests/monty_legacy_tracker/tests/task_budget.rs; do
  assert_scope "contained Monty gate: $path" "$path" \
    "docs_only=false
has_core_code=true
has_legacy_tests=false
has_reborn_tests=true"
done

# SP-13: build scripts must be classified as code paths (not docs-only).
for path in \
  scripts/local_build.py \
  scripts/modal_build.py \
  scripts/modal_source_sync.py \
  scripts/modal_build_worker.py \
  scripts/testsystem.py \
  scripts/modal_apple_toolchain.py \
  scripts/build_settings.py \
  scripts/build-environments.toml \
  scripts/test_build_environments.py \
  scripts/test_modal_build_worker.py \
  scripts/test_modal_build_poll.py \
  scripts/test_modal_source_sync.py \
  scripts/test_sweepfix.py; do
  assert_scope "build script is code: $path" "$path" \
    "docs_only=false
has_core_code=true
has_legacy_tests=true
has_reborn_tests=false"
done

# SP-13: embedded root markdown files must NOT be docs-only; they require recompile.
for path in \
  AGENTS.md \
  CLAUDE.md \
  CHANGELOG.md \
  skills.md \
  recipe.md \
  tools.md \
  toolskills.md \
  README.md \
  README.ja.md \
  README.ko.md \
  README.ru.md \
  README.zh-CN.md \
  simplified_v3.md \
  path_to_v3.5.md \
  validator_v3.md \
  prefix_plan2.md \
  remove_boot_mode_scripts.md \
  CONTRIBUTING.md \
  SECURITY.md \
  mythbuster.md \
  Prefixless_redefine_at_K3.md; do
  assert_scope "embedded root markdown is not docs-only: $path" "$path" \
    "docs_only=false
has_core_code=false
has_legacy_tests=false
has_reborn_tests=true"
done

# Non-embedded local working files remain docs-only.
for path in \
  speedup2.md \
  speedup.md; do
  assert_scope "local working file stays docs-only: $path" "$path" \
    "docs_only=true
has_core_code=false
has_legacy_tests=false
has_reborn_tests=false"
done

# Exercise every actual embedded document/data input, including archived release
# documents, component guides and the inventory itself. No copied second list.
while IFS= read -r path; do
  result="$(printf '%s\n' "$path" | "$classifier")"
  if [[ "$result" != *"docs_only=false"* || "$result" != *"has_reborn_tests=true"* ]]; then
    printf 'FAIL embedded input coverage: %s\n%s\n' "$path" "$result" >&2
    exit 1
  fi
done < <(python3 "${script_dir}/embedded-input-paths.py")
printf 'PASS complete actual embedded-input coverage\n'

for path in docs/development-policy.md docs/build-environments.md docs/unembedded-example.md; do
  assert_scope "unembedded development doc: $path" "$path" \
    "docs_only=true
has_core_code=false
has_legacy_tests=false
has_reborn_tests=false"
done

# Runtime/replay-risk paths must reach the Reborn gates as well as their
# previously selected legacy checks. Include real owners and both rename sides.
for path in \
  migrations/V1__initial.sql \
  crates/brassclaw_process_sandbox/src/lib.rs \
  crates/brassclaw_processes/src/lib.rs \
  crates/brassclaw_dispatcher/src/lib.rs \
  crates/brassclaw_hooks_pg/src/lib.rs \
  crates/brassclaw_hooks_postgres/src/lib.rs \
  tests/fixtures/llm_traces/spot/smoke_math.json \
  tests/snapshots/replay__single_tool_echo_v2.snap \
  tests/e2e_trace_runtime_policy_org_ceiling_yolo.rs \
  tests/support/trace_llm.rs \
  .github/workflows/replay-gate.yml; do
  assert_scope "declared runtime/replay risk reaches Reborn: $path" "$path" \
    "docs_only=false
has_core_code=true
has_legacy_tests=true
has_reborn_tests=true"
done

assert_scope "code moved to prose retains deleted runtime scope" \
  $'crates/brassclaw_process_sandbox/src/deleted.rs\ndocs/deleted.md' \
  "docs_only=false
has_core_code=true
has_legacy_tests=true
has_reborn_tests=true"
