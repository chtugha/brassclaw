# Regression change detection — scoped acceptance

PR #3, run `46668434326`, job `142716672227`, failed to recognize actual
Catalogue qualification assertion changes. Added-attribute string checks and
Git's whole-function diff do not reliably recover Rust test scope. The old
line fallback could also classify production code after a test module as tests.
The local hook duplicated an incomplete version of this detection.

`scripts/check_regression_tests.py` now shares the existing Rust lexer/cfg/test
scope owner from `check_no_panics.py`. The workflow reads the actual PR commits
and merge base; the hook reads the actual index. Neither uses unstaged source.
Added lines must be in the actual test context; comments/source strings with
lookalike attributes and production tails do not qualify. Existing root `tests/`
fixture policy and fix/risk/explicit-exemption decisions remain at their callers.
Git/parser errors block success and report the underlying Git failure.

Executed locally without Cargo (each check well below 60 seconds):

- 18 new regressions pass. Scope tests include file-level/compound test cfg,
  existing assertions, parameterized tests, production-enabled cfg and fake
  attributes, pure deletion and mismatched input. Real temporary-Git cases cover
  committed/index source versus worktree, merge-base semantics, renamed paths
  with spaces, missing refs, modes and existing fixture policy. The actual hook
  accepts a changed test assertion and blocks a production-only fix without a
  skip marker.
- All 11 reused panic-scope regressions pass unchanged.
- The exact failed comparison, base `86ee91b34` to head `e23360770`, now identifies
  the changed Rust test modules, including `bootstrap_pure_checker_tests.rs`.
- Workflow YAML, every workflow shell body and the actual hook pass syntax checks.

CI now runs the same detector regressions before applying the gate. No label,
skip marker, ignored warning or filename-only Rust exception was added. This
detects changed tests; it does not assert their behavioral adequacy, execution
success, component qualification or green overall CI. Hosted results remain
separate from these local checks. No Rust or embedded component data changed in
this repair, so no additional Cargo/native build was necessary.
