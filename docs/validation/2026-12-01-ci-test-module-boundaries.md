# Explicit test-only source boundaries

Base: `86ee91b341ae1f735510bc73bd4f12c0cd0313c8`.
Working branch: `codex/b1-catalogue-qualified-phase`.

The actual [Code Style run](https://github.com/chtugha/brassclaw/actions/runs/46623828342)
reported 109 production-panic findings in ten fixture/helper modules. Every
module is already reached only through a `cfg(test)` parent, including nested
capacity/workflow fixtures. The filesystem architecture check in the
[Reborn run](https://github.com/chtugha/brassclaw/actions/runs/46623828850)
also classified a fixture's deliberate native-worker artifact read as production.
The scanners inspect individual files conservatively rather than inferring the
entire Rust module graph. Each affected file now declares `#![cfg(test)]`
explicitly. No production function, parent feature gate, assertion, native
fixture or scanner exemption was changed. No safety-comment suppression or
filename allowlist was added.

Validation on the corrected working files:

- `python3 -B scripts/check_no_panics.py --self-test`: 11 passed.
- The actual failed push comparison, `--base 66cc40fff51b3e00c8def54086666a402ded5251
  --head HEAD --comparison endpoints`: zero production panic findings. The
  script reads current files for the changed lines; the base/HEAD comparison
  therefore covers the original CI findings, not just the new attributes.
- `cargo fmt --all -- --check`: exit 0 under the existing native Cargo lock.
- Screen `b1-ci-architecture-20261201-r33`, using the native serialized launcher:
  `cargo test --locked -p brassclaw_architecture --all-targets -- --nocapture`:
  33 passed, 0 failed, in 6.368 seconds including Cargo. The source manifest,
  actual command, full output and result are retained in
  `target/validation/b1-ci-architecture-20261201-r33/`. No other native Cargo
  execution overlapped. Completion RPC acceptance and actual chat receipt were
  both observed, and the recorded Screen socket directory was empty afterward.

These gates neither change which tests Rust includes nor change product behavior;
previous native B1 execution evidence retains its original scope. No duplicate
product/Composition build is claimed or required for this source-classification
repair. The independent `cargo-deny` failure still reports unmaintained Chrono
and Chrono-TZ. Its connected migration and original-worker prerequisite remain
open in [the dependency plan](../plans/subplan_step_b1_ci_dependency_health_of_bob1.md).
No advisory was ignored, protection rule changed or failing CI result relabelled.
