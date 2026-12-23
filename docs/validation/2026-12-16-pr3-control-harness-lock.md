# Standalone control-harness lock correction

Commit `6ca6441381192e98541b6fae57f7d3621baa4dd9` changed the normal
`monty-types` dependency from Chrono to the already pinned `time` package.
The independent `tests/monty_control/Cargo.lock` missed that edge update.
Both original hosted control jobs stopped at `--locked`, before worker
compilation or caller execution. No dependency version needs to change.

The corrected lock replaces only that dependency entry. R1355 successfully
resolves all 562 packages with full `cargo metadata --offline --locked
--format-version=1` in an isolated copy of the exact published tree. This
is dependency-closure validation, not a new build or behavioral test pass.
The initial R1354 attempt correctly refused an occupied native Cargo lock
before Cargo started; R1355 waited for that owner without interrupting it.

Exact runner, original/corrected lock hashes, complete metadata and diff:
`/Users/ollama/brassclaw-target/validation/pr3-control-lock-r1355/`.
The checked successor lock SHA-256 is
`f9c810f7da9e4c5e2fbecc780fed6b9bd25f26b277518f9172a46d0cfc0a6c8a`.
The original CI logs are retained once under `pr3-ci-watch-r1350`.
The next combined-head CI must execute the control jobs; this correction
neither certifies those callers nor completes the Chrono advisory work.
