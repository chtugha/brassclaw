# Retained validator recursive output contracts — 2026-11-30

Accepted scope: B1-03's recursive collector/aggregate/receipt contracts in the
existing `RetainedValidatorCoverage::from_inputs` preparation boundary. No new
wire format, selection, component version, migration, qualification or approval.

The actual retained compiler and typed input preparation previously accepted
an aggregate with incorrectly typed or nullable diagnostic items, a collector
without the complete nonnullable rule-result list, and a nullable receipt.
The coverage owner now rejects those shapes recursively. Existing exact rule
results retain their three fields; aggregate diagnostics retain closed
`rule_id`/`errors` objects with nonnullable strings. Runtime result/subject/
settlement custody and the authored approval guard are unchanged.

Four real Engine regression cases pass (29.38 seconds):

- All eight current canonical class graphs and all eight actual historical
  constructor-fixture graphs prepare successfully, without rewriting bytes.
- Nine aggregate mutations remain well-typed general retained Recipes but are
  rejected specifically by validator coverage, including wrong item types,
  optional/nullable diagnostic fields and open diagnostic objects.
- Three analogous collector mutations are rejected at the coverage boundary.
- A nullable receipt is rejected before execution.

These tests exercise genuine immutable snapshots, Recipe compilation, recursive
typed edges and coverage preparation. They do not execute a candidate, contact a
database or model, simulate task settlement, or produce a trusted review verdict.
The existing constructor supplies the graphs; test revisions grant no approval.

Command: `python3 scripts/local_build.py --jobs 4 -- cargo test --locked -p
brassclaw_engine --lib memory::retained_validator::contract_tests:: --
--test-threads=1 --nocapture`.
Default-feature tests: **4 passed, 0 failed, 0 ignored**. Actual toolchain is
recorded in the source manifest, not inferred from an older receipt.

Production-feature all-target strict lint also passes (6.50 seconds):
`python3 scripts/local_build.py --jobs 4 -- cargo clippy --locked -p
brassclaw_engine --features skills-db --all-targets -- -D warnings`.
No warning suppression was added.

Retained local evidence:

- `target/validation/b1-validator-contract-checks-20261130-r1/source.json`, SHA-256
  `4c1fb4c79ff89d1a853e5522d1f9a4b6f65e08a100e40472c5de1b11a643b739`.
- Test log SHA-256
  `ce769de82b4bda986d3afc9573835938a5c7323755fb1bee8551198da815abcb`.
- `target/validation/b1-validator-contract-strict-20261130-r1/result.json` and
  production log SHA-256
  `4b2fd38404fffc41e3e264c30aae963195adb70c7123db71d45456617e6fc6a5`.

Source manifests matched before/after both commands. Both Screen sessions ended;
their successful completion messages were actually received. Completed stale
incremental caches were removed under the canonical Cargo lock for the disk
gate, retaining all executable evidence and costly current Composition caches.
Two cache audits refused unlisted intermediate-file names before any deletion;
the complete reviewed audit succeeded afterward. No disk guard was weakened.

Complete required class rules, independently qualified full Q1, later phase Work,
behavior/human Q2 and authored approval remain open in their existing B1 owners.
This scoped preparation repair does not close any Bob plan.
