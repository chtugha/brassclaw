#!/usr/bin/env bash
# Classify a PR by size, risk, and contributor tier.
# Called by the pr-label-classify workflow.
#
# Inputs (env vars):
#   PR_NUMBER  — pull request number
#   REPO       — owner/repo (e.g. "user/ironclaw")
#
# Requires: gh CLI, jq

set -euo pipefail

PR_NUMBER="${PR_NUMBER:?PR_NUMBER is required}"
REPO="${REPO:?REPO is required}"
[[ "$REPO" =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ && "$PR_NUMBER" =~ ^[1-9][0-9]*$ ]] || {
  echo "A valid OWNER/REPO and positive PR number are required" >&2
  exit 2
}

# ─── helpers ────────────────────────────────────────────────────────────────

# Set a dimension, confirming the new label before removing its old values.
# Usage: set_exclusive_label "size" "size: M"
set_exclusive_label() {
  local prefix="$1" desired="$2"

  # Fetch current labels on the PR
  local current
  current=$(gh pr view "$PR_NUMBER" --repo "$REPO" --json labels --jq '.labels[].name')

  # Confirm the desired label before removing old values. An API failure must
  # remain visible and cannot leave the dimension empty after a failed add.
  if [[ "$prefix" == risk ]] && grep -qx 'risk: manual' <<< "$current"; then
    echo "Risk: skipped (manual override)"
    return
  fi
  if ! grep -Fxq "$desired" <<< "$current"; then
    gh pr edit "$PR_NUMBER" --repo "$REPO" --add-label "$desired"
  fi

  # Remove only this dimension; preserve all scope and unrelated labels.
  while IFS= read -r label; do
    [[ -z "$label" ]] && continue
    if [[ "$label" == "${prefix}:"* && "$label" != "$desired" ]]; then
      gh pr edit "$PR_NUMBER" --repo "$REPO" --remove-label "$label"
    fi
  done <<< "$current"

}

# ─── size ───────────────────────────────────────────────────────────────────

classify_size() {
  # Sum changed lines across non-doc files
  local total
  total=$(jq '
      [.[][]
        | select(.filename | test("\\.(md|txt|rst|adoc)$") | not)
        | select(.filename | test("^tests/|_test\\.rs$|_tests\\.rs$|/tests/|\\.test\\.[jt]sx?$|\\.spec\\.[jt]sx?$") | not)
        | .changes]
      | add // 0
    ' <<< "$pr_files")

  local label
  if   (( total < 10 ));  then label="size: XS"
  elif (( total < 50 ));  then label="size: S"
  elif (( total < 200 )); then label="size: M"
  elif (( total < 500 )); then label="size: L"
  else                         label="size: XL"
  fi

  echo "Size: ${total} changed lines -> ${label}"
  set_exclusive_label "size" "$label"
}

# ─── risk ───────────────────────────────────────────────────────────────────

classify_risk() {
  # If "risk: manual" is present, skip — it's a sticky override
  local current
  current=$(gh pr view "$PR_NUMBER" --repo "$REPO" --json labels --jq '.labels[].name')
  if echo "$current" | grep -qx "risk: manual"; then
    echo "Risk: skipped (manual override)"
    return
  fi

  # Fetch changed file paths
  local files
  files=$(jq -r '.[][].filename' <<< "$pr_files")

  local risk="low"

  while IFS= read -r file; do
    [[ -z "$file" ]] && continue

    case "$file" in
      # High risk: safety, secrets, auth, crypto, trust, authorization
      crates/brassclaw_safety/src/*|crates/brassclaw_secrets/src/*|\
      crates/brassclaw_auth/src/*|crates/brassclaw_trust/src/*|\
      crates/brassclaw_authorization/src/*|crates/brassclaw_runtime_policy/src/*)
        risk="high"
        break  # can't go higher
        ;;

      # Medium risk: agent core, config, database, dispatcher, host runtime,
      # hooks, sandbox, extensions, MCP, build config, workflows
      crates/brassclaw_agent_loop/src/*|crates/brassclaw_reborn_config/src/*|\
      crates/brassclaw_pg/src/*|crates/brassclaw_dispatcher/src/*|\
      crates/brassclaw_host_runtime/src/*|crates/brassclaw_hooks/src/*|\
      crates/brassclaw_process_sandbox/src/*|crates/brassclaw_extensions/src/*|\
      crates/brassclaw_mcp/src/*|Cargo.toml|.github/workflows/*)
        # Only upgrade, never downgrade
        [[ "$risk" != "high" ]] && risk="medium"
        ;;

      # Low risk: docs, tests, estimation, evaluation, history, etc.
      *)
        ;;
    esac
  done <<< "$files"

  echo "Risk: ${risk}"
  set_exclusive_label "risk" "risk: ${risk}"
}

# ─── contributor tier ───────────────────────────────────────────────────────

classify_contributor() {
  local label
  if   (( count == 0 )); then label="contributor: new"
  elif (( count < 6 ));  then label="contributor: regular"
  elif (( count < 20 )); then label="contributor: experienced"
  else                        label="contributor: core"
  fi

  echo "Contributor: ${author} has ${count} merged PRs -> ${label}"
  set_exclusive_label "contributor" "$label"
}

# ─── main ───────────────────────────────────────────────────────────────────

echo "Classifying PR #${PR_NUMBER} in ${REPO}..."
# Resolve complete inputs before changing labels. Missing/failed metadata is
# not evidence that an author has no merged PRs or that a partial file page is
# the complete change. No token, PR text or path becomes shell source.
pr_details=$(gh api "repos/${REPO}/pulls/${PR_NUMBER}")
author=$(jq -er '.user.login | select(type == "string" and length > 0)' <<< "$pr_details")
pr_files=$(gh api "repos/${REPO}/pulls/${PR_NUMBER}/files?per_page=100" --paginate --slurp)
jq -e --argjson details "$pr_details" \
  'type == "array" and all(.[]; type == "array" and all(.[];
    (.filename | type) == "string" and (.changes | type) == "number"
    and .changes >= 0 and (.changes | floor) == .changes))
    and ([.[][]] | length) == $details.changed_files' \
  <<< "$pr_files" >/dev/null
contributions=$(gh api --method GET "search/issues" \
  -f q="repo:${REPO} type:pr is:merged author:${author}")
count=$(jq -er 'if .incomplete_results == false and (.total_count | type) == "number"
  and .total_count >= 0 and (.total_count | floor) == .total_count then .total_count
  else error("Complete numeric contributor metadata required") end' <<< "$contributions")

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bash "${script_dir}/create-labels.sh" --missing-only --classification-only --repo "$REPO"
classify_size
classify_risk
classify_contributor
echo "Done."
