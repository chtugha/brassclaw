# Historical inbound upgrade CI fixture repair

Accepted scope: the two actual native PostgreSQL historical inbound upgrade
cases. Production migrations, migration guards and product persistence remain
unchanged. This does not close the remaining full-suite or Bob gates.

The former helper deleted only V176 from history while retaining later applied
versions. Refinery correctly rejected that inconsistent history before executing
the intended backfill. The corrected helper preserves full actual adapter-made
thread rows, rebuilds only its idle dedicated temporary schema through the real
compiled runner to V175, checks exact column agreement, restores full rows and
requires exact roundtrip and actual history version. The ordinary migration
runner then exercises identity refusal, ambiguous-event refusal, corrected retry
and original idempotent replay. No missing/divergent history check is disabled.

Source: `crates/brassclaw_reborn_composition/src/pg_inbound_atomic_tests.rs`,
SHA-256 `0fbe177809c7734ec827cdc902c30a056edee0f3ec33c654ad7e866f7bd72f5a`. Original source HEAD was
`1341d0aba2fa860b4dff8a7dd035f9b4aa96e1de`.

## Actual evidence

- R146 failed compilation on an unqualified `json!` macro; corrected to the
  existing explicit `serde_json::json!` path. No database was started.
- R147 actual-feature all-target strict Clippy and test compilation passed. The
  identity/system-owner upgrade case passed in 3.452s
  (log SHA-256 `cfe32483a9c2c1eee06fd5af7d907cd0fcf837953572637c6356270934bd2f88`). The ambiguity case
  correctly reached V176's duplicate-key index but failed the test's mistaken
  check-violation expectation. Its actual SQLSTATE was 23505, as required by
  `_brassclaw_legacy_inbound_receipts_key`; the distinct identity guard is 23514.
- R149 changes only that ambiguity expectation, preserving the existing
  no-table/no-winner/unchanged-row and corrected retry/replay assertions.
  Strict Clippy passed in 14.550s; test compilation
  passed in 87.206s. The failed native ambiguity case
  alone was rerun and passed in 2.545s, one passed,
  zero failed/ignored (log SHA-256 `b6044e0a991830efd9f17d167b7d4b5e3ada5241eff3b174b23cd2e4c63f9298`).
  The unchanged R147 identity case was not needlessly repeated.
- Both native runners used the local macOS target, actual embedded temporary
  PostgreSQL and ordinary production migration/thread adapters. No fixture
  source became an installed original or approval. No foreign database URL was
  used. Owned postmaster files/processes were absent after each run; orderly
  cleanup was confirmed, including manual confirmation after R147's failed
  assertion. R149 executable SHA-256:
  `d456f185230e89aee7cb75e6f6da7d6256234852fbddba8f6b7f4e5620ba5278`.
- R146/R147/R149 Screen results and notification delivery remain separate:
  failures were reported as failures; R149 exited zero, its actual final message
  arrived, and its session ended in `/private/tmp/screen-sockets-501`.

Evidence directories:
`target/validation/ci-inbound-historical-native-20261202-r147/` and
`target/validation/ci-inbound-historical-native-20261202-r149/`.

The evidence applies to this test-only historical fixture correction. No Windows,
Linux, hosted full-suite, complete Q1 or complete Bob implementation claim follows.
