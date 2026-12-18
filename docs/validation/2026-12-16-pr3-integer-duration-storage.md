# Integer duration storage with original interpreter compatibility

The Monty `timedelta` heap value now stores normalized signed seconds and
nonnegative nanoseconds directly. This removes its Chrono-backed representation
while preserving the original positional tuple codec, complete stored range,
hash input order and signed microsecond truncation. Python constructor,
arithmetic and formatting semantics remain unchanged. The two existing calendar
arithmetic callers use an explicit checked bridge to Chrono.

The reviewed source parent is `28254db723f6aa389a12887b428cccb1299169bd`.
The candidate changes four Monty Rust inputs and adds three fixture inputs.
The `run_progress.rs` changes and existing tracker-method documentation in
`repl.rs` only describe their existing internal ownership panic conditions;
they do not change execution or suppress lint checks.

## Compatibility evidence

Before changing storage, R1290 linked a reviewed generator against the actual
unchanged Cargo-produced Monty and MontyTypes libraries from accepted immutable
R1284 source. The original interpreter created and restored an idle session
containing six boundary/signed durations used as dictionary and set keys,
plus a retained function that reconstructs those keys and checks arithmetic.
The adjacent [fixture provenance](../../vendor/monty-control/crates/monty/tests/fixtures/timedelta-original-bc05.md)
records the generator and original library identities.

The original fixture is 5,915 bytes, SHA-256
`0eb21b25eb6db61ffe92fbb1148a37bae00649c5ede78cdf619445913a27a722`.
Its regression loads these actual old bytes, invokes the retained function,
then writes and restores a successor dump and checks the same lookups again.
The fixture must not be regenerated with the successor writer.

Two differential tests compare the old Chrono-backed shape with the new shape:
14 seconds boundaries crossed with 13 nanosecond boundaries, 4,096 deterministic
samples, malformed tuple refusals, JSON/CBOR bytes, bidirectional decoding,
hashes, full legacy storage bounds and fractional truncation. The dump-format
version remains unchanged because these retained representations remain compatible.

## Actual validation

- **macOS:** R1293 executed all 52 Monty library cases successfully, including
  the three new compatibility regressions, with no failures or ignored cases.
  Its following strict lint failed on introduced import/style issues and
  existing missing panic documentation. After reviewing the exact style/doc
  correction, R1294 passed current nested-workspace all-target Clippy with
  `-D warnings`; the unchanged behavioral evidence retains its R1293 attribution.
- **Linux:** R1292 built the changed nested Monty library and the actual root
  `monty_worker`, then executed 52 library, 15 Actor and 38 Service cases:
  **105 passed, zero failed, zero ignored**. Both nested Monty and root MontyHost
  all-target Clippy passed with `-D warnings`. The retained Actor/Service test
  programs resolve their newly compiled sibling worker through the existing
  packaged-worker boundary; they do not use the historical worker.
- Linux used Rust 1.98.0, opt-level 1, debug information level 1, debug assertions,
  overflow checks and native unwind tables. The actual worker and three test
  artifacts were freshly compiled and retained. Existing pinned Linux
  dependencies were fetched from the unchanged lockfile before offline builds.
- Independent result review verified all 10,341 current source entries and the
  unchanged base map, exact changed inputs, retained executable hashes,
  actual test inventories/results, strict lint logs, ended child groups,
  absence of owned worker processes and removal of the owned temporary directory.
  Screen exit, accepted notification, actual chat receipt and session end were
  verified separately.

The new retained Linux worker SHA-256 is
`0b03226e931ca98920e5966789220d36b4e5dc9cb745f82e249e5f7daf52ae29`.
Original capture, native case/lint and Linux acceptance records remain under
`/Users/ollama/brassclaw-target/validation/` in the corresponding
`pr3-timedelta-*-r1290`, `r1293`, `r1294` and `r1292` directories, with the
actual commands, source maps, logs and retained programs. R1291's rejected root
workspace entry point ran no cases and is not counted as validation.

## Remaining scope

Chrono remains a normal dependency for existing calendar bridges and other
consumers. This prerequisite does **not** resolve `RUSTSEC-2026-0543`, replace
calendar/timestamp/SQL/scheduler contracts, authenticate arbitrary snapshots,
establish suspended-task recovery or replace a live worker. No PostgreSQL or
provider inference was needed for this package. The 53 actual-worker cases
establish their existing Actor/Service boundaries, not complete product or v3
cutover acceptance. macOS evidence covers the library, not a rebuilt macOS worker.
