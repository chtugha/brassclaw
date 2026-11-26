# Contributing

> **Current status — 2026-10-22:** use [the combined implementation and ownership
> index](docs/implementation-status.md) for implemented boundaries, applicable validation and remaining
> work. Earlier dated source observations below are historical where superseded;
> binding contracts remain in force. Implement each shared responsibility in its
> named owning plan, then reuse it here. A source-only/closed check is not public
> activation, deployed support or full-v3 completion.


## Getting Started

```bash
git clone https://github.com/chtugha/brassclaw.git
cd brassclaw
./scripts/dev-setup.sh
```

This checks for rustup, runs Cargo checks/tests and installs the repository hooks. It does not install Rust or WASM targets; inspect `scripts/dev-setup.sh` before execution.

## How to Contribute

- Bug fixes, docs improvements, and focused cleanup tied to a concrete problem are welcome.
- Search existing issues and PRs before opening a new one to avoid duplicates.
- Keep changes scoped. One bug, one feature, or one documentation improvement per PR.

### Creating Issues

Open an issue when you are reporting a bug, proposing a feature, or documenting a gap in behavior.

For bug reports, include:

- What you expected to happen
- What actually happened
- Clear reproduction steps
- Relevant logs, screenshots, or error output
- Environment details when they matter (OS, database backend, feature flags, commit/branch)

For feature requests:

- Open an issue first before writing code
- Explain the problem being solved, not just the implementation idea
- Wait for maintainer feedback before investing in a large PR

We require an issue for new features so maintainers can prioritize the work and confirm it fits the roadmap before anyone spends time implementing it.

### Fixing Bugs

- Small, targeted bug-fix PRs are welcome
- If there is already an issue, link it in your PR
- If the bug is non-trivial, security-sensitive, or changes behavior across subsystems, open or confirm an issue first so the approach can be aligned before implementation

### Refactor-Only PRs

Refactor-only PRs are not accepted from contributors outside the core team. If a refactor is necessary to land a bug fix or approved feature, keep it minimal and clearly tied to that change.

## Development Workflow

Read [Development reasoning and validation policy](docs/development-policy.md).
Diagnose from source, trace callers/contracts and complete a coherent change before
compiling. Select checks by the behavior being changed; command lists are not a
checklist to repeat after every edit. Follow the root target-directory and
disk-space rules for every Cargo build/check/test/lint.

```bash
cargo test -p <crate_name> <relevant_test>                 # affected behavior
cargo clippy -p <crate_name> --all-targets                 # relevant feature flags
```

Fix introduced warnings, including those in affected consumers. Report unrelated
baseline warnings without expanding the task or suppressing diagnostics. Ordinary
documentation needs diff/link checks, not Rust compilation. Use real implementations
and results for verification; do not introduce mocks, stubs or fake commands to
reduce compilation. Use real PostgreSQL when the changed path requires it.

## Before You Open a PR

Review the final diff and reuse relevant passing checks from iteration:

```bash
cargo fmt --all -- --check
git diff --check
```

Choose the actual package, supported features and relevant caller tests when database semantics change.
The following is a template; `integration` is not a universal feature:

```bash
cargo test -p <crate_name> --features integration <relevant_test>
```

Before asking for review:

- Exercise the changed path at the smallest layer that establishes the claim;
  document package/features/revision, evidence and any unverified acceptance.
- Keep the PR focused and avoid mixing unrelated concerns
- Fill out the PR template with a clear summary, validation notes, and impact assessment
- If your change affects tracked behavior, update [the implementation/ownership index](docs/implementation-status.md) in the same branch
- If onboarding or setup behavior changes, update the relevant setup docs in the same branch

Existing hooks and CI acceptance checks remain in place. Full all-feature lint,
workspace tests and release builds are acceptance work, not a checklist to repeat
after every intermediate edit:

```bash
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
# Only when a release/performance binary is required:
cargo build --release --bin brassclaw
```

## Review Follow-Through

Review conversations are author-owned.

- Address each review comment with a code change or a clear explanation
- Resolve conversations you have handled; leave them open only when reviewer judgment is still needed
- Do not leave review cleanup for maintainers when the follow-through belongs to the author

If a PR is stale for more than 48 hours after review feedback is posted, maintainers may take over the follow-up work and land the changes needed to accomplish the original PR or issue intent.

## Code Style

- No newly introduced clippy warnings; report unrelated baseline warnings separately
- No `.unwrap()` or `.expect()` in production code (tests are fine)
- Use `thiserror` for error types, map errors with context
- Prefer `crate::` for cross-module imports
- No `pub use` re-exports unless exposing to downstream consumers
- Use strong types and enums over stringly-typed control flow
- Comments for non-obvious logic only

See `CLAUDE.md` for full style guidelines.

## Architecture Boundaries

All production code lives in `crates/`. The `src/` directory contains only a thin `main.rs` shim that delegates to `brassclaw_reborn_cli`. Do not add code to `src/`.

The codebase follows a three-layer Reborn model — Products → Loops → Kernel — documented in `CLAUDE.md`. See `AGENTS.md` for the crate routing map.

## Database Changes

All persistence uses PostgreSQL (embedded or external). In-memory backends are acceptable in unit tests only.

- All new persistence must use Postgres. Do not add libSQL or SQLite paths.
- Do not collapse bootstrap config, DB-backed settings, and encrypted secrets into each other.
- Treat bootstrap config, DB-backed settings, and encrypted secrets as distinct layers.

## Adding Dependencies

Run `cargo deny check` before adding new dependencies to verify license compatibility and check for known advisories.

## Feature Parity Requirement

When your change affects a tracked capability, update [the implementation/ownership index](docs/implementation-status.md) in the same branch.

### Required before opening a PR

1. Review the relevant parity rows in [the implementation/ownership index](docs/implementation-status.md).
2. Update status/notes if behavior changed.
3. Include the [the implementation/ownership index](docs/implementation-status.md) diff in your commit when applicable.

## Review Tracks

All PRs follow a risk-based review process:

| Track | Scope | Requirements |
|-------|-------|-------------|
| **A** | Docs, tests, chore, dependency bumps | 1 approval + CI green |
| **B** | Features, maintainer-requested refactors, new tools/channels | 1 approval + CI green + test evidence |
| **C** | Security (`crates/brassclaw_safety/`, `crates/brassclaw_secrets/`), runtime (`crates/brassclaw_reborn/`, `crates/brassclaw_agent_loop/`), database schema, CI workflows | 2 approvals + rollback plan documented |

Select the appropriate track in the PR template based on what your changes touch.

## Skills Documentation

Component Skill authoring follows [skills.md](skills.md), [recipe.md](recipe.md)
and the Tool/ToolSkill guides linked by [AGENTS.md](AGENTS.md). The retired
filesystem Skill scoring/attenuation pipeline and fixed 2,048-token budget are
not current component contracts. Host-agent SKILL.md packages are a separate
instruction mechanism; follow their actual host metadata and invocation rules.

## Documenting Your Changes

- The `docs/` folder contains user-facing documentation built with Mintlify.
- For features, update the relevant capability doc in `docs/capabilities/`.
- For channels, update the relevant channel doc in `docs/channels/`.
- For extensions and tools, update `docs/extensions/`.
- Internal reference documentation goes in `docs/internal/`.
- Plans and design records go in `docs/plans/`.

### Testing Documentation

```bash
cd docs
mint dev           # preview
mint broken-links  # check internal links
```

Read `.claude/skills/mintlify-docs/SKILL.md` for Mintlify authoring guidelines.
