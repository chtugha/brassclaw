---
paths:
  - "crates/**/*.rs"
  - "tests/**"
---
# Review & Fix Discipline

Follow [Development reasoning and validation policy](../../docs/development-policy.md)
when fixing bugs or addressing review feedback. Diagnose and review from source
before running executable checks; reuse passing evidence for unchanged paths.

**Fix the pattern, not just the instance:** When a reviewer flags a bug, search the entire codebase for all instances of that same pattern. A fix in one store that doesn't also fix the same pattern in a sibling store is half a fix.

**Propagate architectural fixes to related types:** If a core type changes its concurrency model or interface, every type that interacts with it must also be updated. Grep for the old type across the codebase.

**No introduced warnings:** Fix warnings introduced by the change, including
those in unchanged consumers. Report unrelated pre-existing warnings separately;
do not suppress them or expand the task into workspace cleanup. Strict acceptance
checks remain binding; report baseline blockers honestly.

**Meaningful regression coverage:** Behavioral fixes need a test at the layer
that catches the failure. Reuse existing coverage when it already establishes
the regression and explain that evidence. Do not add duplicate or
implementation-mirroring tests. Use `[skip-regression-check]` with an explanation
when the commit hook cannot recognize existing coverage or a test is not feasible.

**Transaction safety:** Multi-step database operations (INSERT+INSERT, UPDATE+DELETE, read-then-write) MUST be wrapped in a transaction. Never assume sequential calls are atomic.

**UTF-8 string safety:** Never use byte-index slicing (`&s[..n]`) on user-supplied or external strings — it panics on multi-byte characters. Use `is_char_boundary()` or `char_indices()`.

**Case-insensitive comparisons:** Normalize only values whose actual contract is ASCII-case-insensitive. File paths follow the platform/filesystem contract and may distinguish case; do not lowercase them generally. Media types or extension names also need their own explicit comparison contract.

**Sensitive data in logs & events:** Tool parameters and outputs MUST be redacted before logging or broadcasting via SSE/WebSocket. Use `redact_params()` or the `brassclaw_safety` redaction pipeline before any `tracing::info!` or event emission that includes tool call data. Note: `info!` and `warn!` output appears in the Reborn REPL and corrupts the terminal UI — use `debug!` for internal diagnostics.

**Decorator/wrapper trait delegation:** When adding a new method to a trait with decorator wrappers (e.g., `LlmProvider`), update ALL wrapper types to delegate. Grep for `impl <Trait> for` to find all implementations.

**Mechanical verification before committing:**
- Reuse relevant passing lint/tests; otherwise lint affected packages with the
  relevant features. Full all-feature lint belongs to CI/release or broad acceptance.
- `grep -rnE '\.unwrap\(|\.expect\(' <files>` — no panics in production
- `grep -rn 'super::' <files>` — prefer `crate::` for cross-module imports (`super::` OK in tests/intra-module)
- If you fixed a pattern bug, `grep` for other instances across `crates/`

## PR Scope Discipline

A PR's title and body must match its diff.

- If the title describes one change but the diff spans multiple layers, retitle, split, or explicitly call out the scope expansion in the body.
- **Move-only refactors** must state "no behavior change" in the body and file a follow-up issue for every pre-existing correctness/perf concern surfaced during the move. Don't silently fix things mid-move — it's unreviewable.
- After a refactor that relocates or renames code, grep for `.md` and `AGENTS.md`/`CLAUDE.md` references to the moved paths and update them in the same PR.

## Guardrail Scripts Are Code

Lint/boundary/safety scripts under `scripts/` are enforcement infrastructure. They must:

- **Have regression tests** exercising every documented exemption.
- **Be included in CI** that gates required checks — a guardrail that isn't run on changes to itself can be weakened without anyone noticing.
- **Actually enforce their documented skips** — if the exemption says "skips `#[cfg(test)]` blocks", the scanner must track brace nesting, not match a regex on the first line.

## Stale Comments After Refactors

Doc strings and inline comments are part of the contract. When you change behavior in a function, re-read its docstring and adjacent comments — update or delete them in the same change.
