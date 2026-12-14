#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
embedded_paths=$'\n'"$(python3 "$script_dir/embedded-input-paths.py")"$'\n'

is_embedded_path() {
  case "$embedded_paths" in
    *$'\n'"$1"$'\n'*) return 0 ;;
    *) return 1 ;;
  esac
}

has_core_code=false
docs_only=true
has_legacy_tests=false
has_reborn_tests=false

is_docs_only_path() {
  local path="$1"
  if is_embedded_path "$path"; then return 1; fi
  case "$path" in
    docs/*|.github/ISSUE_TEMPLATE/*|.github/pull_request_template.md)
      return 0
      ;;
    *.md)
      case "$path" in
        */*) return 1 ;;
        *) return 0 ;;
      esac
      ;;
    *)
      return 1
      ;;
  esac
}

is_shared_test_path() {
  local path="$1"
  case "$path" in
    Cargo.toml|Cargo.lock|build.rs|Dockerfile|migrations/*)
      return 0
      ;;
    scripts/ci/classify-test-scope.sh|scripts/ci/test-classify-test-scope.sh|scripts/ci/package-feature-flags.sh)
      return 0
      ;;
    .github/workflows/reborn-tests.yml|.github/workflows/reborn-integration.yml|.github/workflows/reborn-e2e.yml|.github/workflows/replay-gate.yml)
      return 0
      ;;
    crates/brassclaw_common/*|crates/brassclaw_host_api/*|crates/brassclaw_host_runtime/*|crates/brassclaw_loop_support/*)
      return 0
      ;;
    crates/brassclaw_filesystem/*|crates/brassclaw_memory/*|crates/brassclaw_events/*|crates/brassclaw_event_projections/*|crates/brassclaw_event_streams/*)
      return 0
      ;;
    crates/brassclaw_capabilities/*|crates/brassclaw_secrets/*|crates/brassclaw_network/*|crates/brassclaw_runtime_policy/*)
      return 0
      ;;
    crates/brassclaw_authorization/*|crates/brassclaw_run_state/*|crates/brassclaw_approvals/*|crates/brassclaw_resources/*)
      return 0
      ;;
    crates/brassclaw_auth/*|crates/brassclaw_trust/*|crates/brassclaw_turns/*|crates/brassclaw_agent_loop/*|crates/brassclaw_threads/*)
      return 0
      ;;
    crates/brassclaw_prompt_envelope/*|crates/brassclaw_hooks/*|crates/brassclaw_first_party_extensions/*|crates/brassclaw_llm/*)
      return 0
      ;;
    # These owners already require runtime/replay gates in reborn-tests.yml.
    # Keep their legacy scope too; adding Reborn must not remove existing checks.
    crates/brassclaw_process_sandbox/*|crates/brassclaw_processes/*|crates/brassclaw_dispatcher/*|crates/brassclaw_hooks_pg/*|crates/brassclaw_hooks_postgres/*)
      return 0
      ;;
    tests/fixtures/llm_traces/*|tests/snapshots/*|tests/e2e_trace_*.rs|tests/support/trace_llm.rs)
      return 0
      ;;
    crates/brassclaw_embeddings/*|crates/brassclaw_safety/*|crates/brassclaw_skills/*|crates/brassclaw_oauth/*)
      return 0
      ;;
    *)
      return 1
      ;;
  esac
}

is_reborn_test_path() {
  local path="$1"
  if is_embedded_path "$path"; then return 0; fi
  case "$path" in
    docs/reborn/*|scripts/reborn-e2e-rust.sh|scripts/ci/run-reborn-root-partition.sh|scripts/ci/run-composition-partition.py|scripts/ci/test_run_composition_partition.py|tests/reborn_*|tests/support/reborn/*|tests/browser/*|tests/e2e/scenarios/test_reborn_*)
      return 0
      ;;
    crates/brassclaw_architecture/*|crates/brassclaw_engine/*|tests/monty_v1_upgrade/*|tests/monty_legacy_baseline/*)
      return 0
      ;;
    crates/brassclaw_monty_host/*|vendor/monty-control/*|tests/monty_control/*|tests/monty_legacy_tracker/*)
      return 0
      ;;
    crates/brassclaw_reborn/*|crates/brassclaw_reborn_*/*)
      return 0
      ;;
    crates/brassclaw_product_*/*|crates/brassclaw_slack_v2_adapter/*|crates/brassclaw_telegram_v2_adapter/*)
      return 0
      ;;
    crates/brassclaw_webui_v2/*|crates/brassclaw_webui_v2_static/*)
      return 0
      ;;
    crates/brassclaw_conversations/*|crates/brassclaw_outbound/*|crates/brassclaw_triggers/*)
      return 0
      ;;
    *)
      return 1
      ;;
  esac
}

is_code_path() {
  local path="$1"
  case "$path" in
    src/*|crates/*|channels-src/*|tools-src/*|tests/*|migrations/*|vendor/monty-control/*)
      return 0
      ;;
    Cargo.toml|Cargo.lock|Dockerfile|build.rs)
      return 0
      ;;
    scripts/check_no_panics.py|scripts/check_gateway_boundaries.py|scripts/check-version-bumps.sh|scripts/reborn-e2e-rust.sh|scripts/ci/*)
      return 0
      ;;
    scripts/local_build.py|scripts/modal_build.py|scripts/modal_source_sync.py|scripts/modal_build_worker.py|scripts/modal_apple_toolchain.py|scripts/build_settings.py|scripts/build-environments.toml|scripts/testsystem.py|scripts/test_build_environments.py|scripts/test_modal_build_worker.py|scripts/test_modal_build_poll.py|scripts/test_modal_source_sync.py|scripts/test_sweepfix.py)
      return 0
      ;;
    .github/workflows/*.yml|.github/dependabot.yml|.github/labeler.yml)
      return 0
      ;;
    *)
      return 1
      ;;
  esac
}

while IFS= read -r path || [ -n "$path" ]; do
  [ -n "$path" ] || continue

  if ! is_docs_only_path "$path"; then
    docs_only=false
  fi

  if is_code_path "$path"; then
    has_core_code=true
  fi

  if is_shared_test_path "$path"; then
    has_legacy_tests=true
    has_reborn_tests=true
  elif is_reborn_test_path "$path"; then
    has_reborn_tests=true
  elif is_code_path "$path"; then
    has_legacy_tests=true
  fi
done

cat <<EOF
docs_only=${docs_only}
has_core_code=${has_core_code}
has_legacy_tests=${has_legacy_tests}
has_reborn_tests=${has_reborn_tests}
EOF
