---
paths:
  - "**/*.md"
  - "**/*.py"
  - "docs/**"
---
# Doc Hygiene

## Absolute Paths

Committed `.md` and `.py` files (outside `tests/` and `scripts/`)
should use portable paths for general product instructions. Explicitly machine-scoped
operator instructions may name the configured Screen/target/lock paths required
by root AGENTS.md and the development policy. Dated evidence may retain its
original paths. These narrow scopes do not justify secrets or arbitrary local
paths in general product documentation (`/home/<user>/`, `/Users/<user>/`, `/tmp/`). This is a review convention, not
pre-commit-enforced — grep before merging a docs-touching PR.
Reference: PR #2689.
