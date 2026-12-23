# Complete original CI at be6efcaec

Published head: `be6efcaec9c5b1031f0547c5fda0aca525c5fdb7`.
All six original pull-request workflows and all 78 checks are terminal:
64 success, ten failure and four skipped. This records that published head;
it does not certify subsequent local changes or turn red checks into success.

The original [Tests run](https://github.com/chtugha/brassclaw/actions/runs/49718930982)
is attempt 1. Its eight Composition partitions schedule 1,869 unique cases,
with no overlap, omission or extra execution: 1,859 pass, three fail and the
same seven existing cases remain ignored. The inventory includes exactly four
new native installed-Google cases over the preceding 1,865-case inventory.
Original execution names, summaries, failure lists and all eight archived raw
logs are independently checked against the scheduler output and SHA-256 values.

## Actual remaining Composition failures

- [Partition 0](https://github.com/chtugha/brassclaw/actions/runs/49718930982/job/153157747925):
  `reduction_rules_store::tests::native_webui_rulesets_are_wired_and_survive_runtime_rebuild`
  fails while building the runtime, with
  `original observation I/O deadline elapsed; outcome unresolved`.
  The original error has no operation context; its source is the bounded
  original Source-close read. No successful rebuild is inferred from this run.
- [Partition 5](https://github.com/chtugha/brassclaw/actions/runs/49718930982/job/153157747584):
  `runtime::auth_interaction_tests::gmail_oauth_setup::webui_v2_gmail_oauth_setup_complete_allows_activation`
  receives 503 from the dedicated Gmail OAuth setup start. The fixture overrides
  Runtime identity to `gmail-oauth-tenant` while its build input leaves the
  installation store in the default `reborn-cli` tenant. The native installation
  admission fence remains effective.
- The same partition fails
  `runtime::tests::private_work_admission_tests::delivery_snapshot::actual_delivery_commit_ack_loss_reads_original_in_read_only_snapshot_without_replay`
  at its 30-second pre-settlement harness timer. Four real `builtin.json`
  invocations start; actual Tool work completes in the last second before the
  timer expires. The injected COMMIT cut and READ ONLY authentication assertions
  have not yet been reached. This does not establish a delivery-custody failure
  or prove that a later timer change fixes the underlying intermittent behavior.

The preceding head's Manual-lifetime, large-snapshot and Pure-upgrade failures
pass on this published head. The existing ignored set is unchanged. A passing
Pure retry does not establish the earlier intermittent failure's root cause.
Scheduler self-tests deliberately fail a toy `gamma` case before the actual
partition marker; that expected self-test is excluded from crate results.

Native Linux and Intel Monty Composition gates succeed. This is gate-result
evidence; no current Intel case count is asserted without its own job log.

## Style and E2E

[Code Style](https://github.com/chtugha/brassclaw/actions/runs/49718930920)
passes formatting and strict Clippy. Its
[Panic check](https://github.com/chtugha/brassclaw/actions/runs/49718930920/job/153157581335)
reports 27 helper calls in the Google test module, whose parent is already
test-only. The separate explicit-inner-guard correction has its own
[receipt](2026-12-16-pr3-google-test-module-boundary.md); this published head
does not contain that correction. The scanner is unchanged.

[cargo-deny](https://github.com/chtugha/brassclaw/actions/runs/49718930920/job/153157581383)
reports only Chrono/RUSTSEC-2026-0543. The private integer-duration change keeps
Chrono for calendar and other consumers and does not remediate that advisory.
No advisory is ignored and no normal dependency is disguised.

All three [E2E groups](https://github.com/chtugha/brassclaw/actions/runs/49718930921)
are complete. Features has 11 passed and six failed; Auth has 26 passed,
22 failed and seven existing skipped; Engine has 21 passed and 29 failed.
The complete 57 failed node IDs, including full parameter strings, equal the
preceding `28254db7` set. That earlier set was independently compared to the two
preceding complete heads. Equal node sets do not prove equal root causes.
No required scenario or assertion is removed or suppressed.

Scope Labels, Classify and Regression succeed. Both CI Screen helpers have
ended; completion notifications were actually received and independently checked
separately from the failed CI outcome. Closed logs are fetched once and reused.
The three current Composition failures, remaining E2E scenarios and Chrono
migration remain work; later focused checks retain their own source attribution.
