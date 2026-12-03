#!/usr/bin/env bash
# commit-msg hook: require regression tests for fix commits.
#
# Installed by scripts/dev-setup.sh as .git/hooks/commit-msg.
# Bypass with [skip-regression-check] in the commit message.

set -euo pipefail

MSG_FILE="$1"
FIRST_LINE=$(head -1 "$MSG_FILE")

# --- 1. Is this a fix commit? ---
if ! grep -qiE '^(fix(\(.*\))?|hotfix|bugfix):' <<< "$FIRST_LINE"; then
  exit 0
fi

# --- 2. Skip marker ---
if grep -qF '[skip-regression-check]' "$MSG_FILE"; then
  exit 0
fi

# --- 3. Exempt static-only / docs-only changes ---
# Get staged files (commit-msg runs after staging is finalized).
STAGED_FILES=$(git diff --cached --name-only --diff-filter=ACMR)

if [ -z "$STAGED_FILES" ]; then
  exit 0
fi

ALL_EXEMPT=true
while IFS= read -r file; do
  case "$file" in
    src/channels/web/static/*) ;;
    *.md) ;;
    *) ALL_EXEMPT=false; break ;;
  esac
done <<< "$STAGED_FILES"

if [ "$ALL_EXEMPT" = true ]; then
  exit 0
fi

# --- 4. Read actual test scopes from the index, using the same owner as CI ---
REPO_ROOT=$(git rev-parse --show-toplevel)
if python3 "$REPO_ROOT/scripts/check_regression_tests.py" --staged; then
  exit 0
fi

# --- 5. No test found — block the commit ---
echo ""
echo "╔══════════════════════════════════════════════════════════════╗"
echo "║  REGRESSION TEST REQUIRED                                   ║"
echo "║                                                             ║"
echo "║  This commit looks like a bug fix but has no test changes.  ║"
echo "║  Every fix should include a test that reproduces the bug.   ║"
echo "║                                                             ║"
echo "║  Options:                                                   ║"
echo "║    • Add a #[test] or #[tokio::test] that catches the bug  ║"
echo "║    • Add [skip-regression-check] to your commit message    ║"
echo "╚══════════════════════════════════════════════════════════════╝"
echo ""
exit 1
