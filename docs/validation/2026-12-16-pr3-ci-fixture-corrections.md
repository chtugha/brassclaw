# Native setup and startup CI fixtures

Source parent: `b63919c638b26ae8e188b065fe939e806b905a00`, with exactly
three reviewed test-file changes. R1316 captures all 10,345 admitted source
entries and checks the exact differences from accepted R1314. Production code,
defaults, manifests, schema and feature/profile settings are unchanged.

The [complete preceding CI](2026-12-16-pr3-be6-complete-ci.md) identifies the
three failures addressed here:

- Gmail setup now gives the actual factory build input the same tenant as its
  Runtime identity and installation store. The previous parent runtime policy,
  identity, runner settings and model override are retained. The test still
  exercises all three usage-specific callbacks and activation assertions.
- The delivery case uses the existing Fixture's finite 60-second task watchdog
  for its first pre-settlement wait. A timeout adds only a bounded, three-second
  read-only status/count observation on its own database. The actual COMMIT cut,
  subsequent 30-second wait, three-second READ ONLY original-authentication proof,
  attempt counts and no-replay assertions are unchanged.
- The Ruleset fixture persists a finite 30-second technical storage-I/O budget
  through the existing revisioned Settings owner before startup acknowledgement.
  Both Runtime startup/rebuild passes, original persistence assertions and the
  zero-model-call assertion remain. Production's storage deadline is unchanged.

## Accepted execution

R1316 runs all three exact failing cases through real PostgreSQL and actual
current Composition/worker owners: **three passed, zero failed or ignored**.
Strict Composition Clippy passes for all targets and all features. Its fresh
test executable has SHA-256
`87663d6f03290004ba9731c674d4ed5b722f06f0df4d3f402f838a3cf5d3b7bd`:
Rust 1.98.0, opt-level 1, debug information level 1, debug assertions, overflow
checks and unwind support. Controlled issuer transport and the existing offline
oracle retain their actual scope; no live provider acceptance is claimed.

The prior [DCR package](2026-12-16-pr3-installed-dcr-originals.md) retains its
59 distinct covered cases and original program/log attribution. Only the three
test bodies above changed. All 270 embedded reference documents and their
separate inventory are unchanged, so both accepted reference workflows retain
their R1314 attribution. These are **62 distinct covered cases**, not 62 new
executions. R1317 separately executes 33 native macOS Architecture cases;
129 Core Auth cases and strict Auth lint retain their R1311 attribution after
checking the actual 102 unchanged local dependency-build inputs.

The complete compiled library inventory remains exactly the same 1,602 names as
R1314. The full expected CI inventory additionally includes 272 separate
integration-target cases: all 1,869 preceding CI names plus five new installed
DCR cases, for 1,874 total. Listing a name is not execution evidence.

Separate acceptance checks actual source maps, programs/profile/unwind, each
case's output, lint, retained prerequisites and orderly PostgreSQL/process end
before temporary-resource removal. Its reference parser accounts for multiline
`include_str!` calls and distinguishes library from full CI inventories. Those
reader corrections rerun no builds or tests. Final notifications were received
and both owned Screen sessions ended. Evidence is retained under
`/Users/ollama/brassclaw-target/validation/pr3-ci-fixture-linux-r1316/accepted.json`
and `pr3-ci-fixture-architecture-r1317/accepted.json`.

The actual 24 outgoing Rust paths pass targeted Rustfmt; the unchanged Panic
scanner passes on the full staged Rust changes. Its eleven previously accepted
self-tests retain their original attribution. Ordinary receipt additions change
neither check's Rust inputs. No case, assertion, ignored-test set or advisory is
suppressed. Hosted combined-head CI remains a separate required gate, including
remaining E2E behavior and Chrono migration.
