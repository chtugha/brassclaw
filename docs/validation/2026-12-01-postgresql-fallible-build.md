# Fallible embedded PostgreSQL build and exact filesystem owners

2026-12-01; supporting B1 subplan 23. The native package builder now propagates
environment, command, metadata, hash, traversal, packaging and cleanup failures.
Missing inputs and checksum mismatches remain distinct from unexpected I/O
errors; an absent target checksum cannot validate bytes. A failed required
extension build cannot publish a valid archive receipt. Completed archives
require safe, unique, regular, nonempty members, required library/control/SQL
files and a valid compressed-stream trailer. Command output is retained on
success as well as failure. Runtime cluster-major parsing uses its existing
typed error instead of `expect`; incompatible data is preserved.

The existing architecture scanner permits three exact native-artifact owners:
`pgvector_cache.rs`, `extract/package.rs` and read-only `download.rs`. These
authenticate build artifacts/native installations before PostgreSQL can start;
they do not store application state. No crate-wide exemption was added.

Accepted evidence, all under `target/validation/`:

- `b1-pg-build-custody-20261201-r80`: actual affected integration-feature test
  compilation, strict all-target lint and formatting. Both commands pass.
- `b1-pg-build-faults-20261201-r82`: the actual compiled build-script executable
  rejects missing OUT_DIR, missing TARGET, a directory archive, a missing compiler
  and non-Unicode build configuration. All five terminate with useful errors,
  no panic and no extension/receipt publication. Two actual cache tests and three
  bundled-archive/file tests pass. Original archive/executable hashes remain
  unchanged. No fake compiler or PostgreSQL process supplies this evidence.
- `b1-pg-architecture-20261201-r83`: the actual repository-wide
  `no_direct_fs_reads_outside_migration_path` test passes (one selected, zero
  ignored), log SHA `9d9d5be30be479134eb9138256974cbf13d739cd9e29b5570ac9dcccd68d8cb7`.
- `b1-pg-native-custody-20261201-r87`: the actual rebuilt archive boots PostgreSQL
  with pgvector/migrations and correctly reuses a live nonowned instance. Both
  pass; servers stop normally, no owned PID/process remains, temporary resources
  are removed. Only the unrelated architecture test changed since R80; its
  exclusion from this package's source comparison is explicit in the runner.
- `b1-pg-linux-native-20261201-r81`: actual native Linux integration-feature
  compilation and strict all-target lint plus 41 distinct actual cases: two
  cache, 21 crate, ten integration (including real 16.4-to-16.16 data/extension/
  authentication/configuration upgrade), and eight lease cases; zero ignored.
  The frozen source manifest is
  `6927debe348aae273fd12fcff9e57aa2c6da3ece35b9ec8287da09dc2207a5b7`.
  Compile log SHA `75745c3a642dd80576a9edc85ba88c787d43bb37024e5e42dce8f1aa5c73254d`;
  strict log SHA `bcfd8b2768c9dd0c6464740339163c0ee768c483c24255d722a51a3885800e1a`.

R81 uses image `im-GqTzOEJZ7Sf9Xvml10ABJd`, sandbox
`sb-01M8SHTSQCN8ZBWJ50X83JXMA8`, job
`7312aa84-97b0-4ae2-8b49-a62c8a8093aa` in environment `brassclaw`.
Native clusters use container-local `/tmp`; only compiler cache/reports use the
Volume. Actual early observation found Cargo waiting on cache I/O before rustc;
the command subsequently progressed without an interrupted/restarted build.
Compile took 478.87 seconds, strict lint 166.56 seconds. This is measured
diagnostic data, not a new timeout estimate or evidence of useful parallel rustc
work during the cache wait.

Each owned Screen ended successfully, its final message was received and its
socket ended. The sandbox was terminated only after confirmed orderly native
cleanup; its idle terminal code 137 is not a PostgreSQL/test kill. Sources,
executable identities, commands and complete logs are retained with each run.
These scoped results do not certify later CLI/harness edits, every platform,
hosted CI, complete Q1 or the three Bob plans.
