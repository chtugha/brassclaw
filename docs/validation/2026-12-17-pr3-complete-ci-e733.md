# Complete original CI at e7336c706

The original pull-request runs for
`e7336c706e1cbf60211d862f09ea55147cec5cc6` completed without retries or cancellation.
All six workflows and 78 checks are terminal: 66 success, eight failure, four
skipped. Overall CI is red.

The complete original Composition matrix in
[Tests run 49986330120](https://github.com/chtugha/brassclaw/actions/runs/49986330120)
is green: eight successful partitions execute all 1,905 scheduled names,
with **1,898 passed, zero failed and seven existing ignored**. Independent parsing
checks every actual execution name against its retained partition schedule,
harness totals and original raw-log SHA-256. The complete preceding 1,898-name
inventory is preserved, plus exactly three unselected-refresh and four unselected
account boundary cases; the original seven ignored names are unchanged.
The receipt is `pr3-ci-watch-r1575/checked-summary-current.json` under the canonical
validation target. Both final notifications were actually received, accepted and
the observer/collector Screen sessions ended.

The [Intel native Composition job](https://github.com/chtugha/brassclaw/actions/runs/49986330120/job/154079295316)
passes 47 actual distinct cases in four harness groups (10, five, eight and 24),
without failures or ignores. Its retained original raw-log SHA-256 is
`7e75a2ea200d59bac43c6f5e4b5be6e2ac3cad2ff9b5dcd653bdffcae71e3b9c`.
The unchanged production panic scanner also passes.

The eight failed checks comprise three aggregate checks and five underlying jobs:

- Reborn's `resource_governor_pg` has one temporary PostgreSQL start failure before
  CAS behavior and two passing cases. The original log lacks the server detail,
  so its exact cause is unknown. The later scoped diagnostic/serial-fixture
  correction does not establish that old cause.
- Auth E2E: 22 failed, 26 passed, seven existing skipped. Features E2E: six failed,
  11 passed. Both preserve their parent's failed-node sets.
- Engine E2E: 27 failed, 20 passed, three setup errors. Three Auth-card fixtures
  fail gateway startup at the unchanged source-inspection metadata deadline;
  the additional thread-visibility failure submits again before terminal Run ACK.
  These differences from the parent are retained, not described as an unchanged
  failure set. The later thread-fixture regression fix is separate scoped evidence.
- The all-feature cargo-deny audit reports only Chrono/RUSTSEC-2026-0543 as its
  error. Bans, licenses and sources pass. No advisory waiver or migration pass
  is implied.

Closed partition, Intel and failing-job logs are retained once with raw/archive
hashes. These results belong to e733 and do not certify later unpublished source,
public tenant-wide uninstall, private Auth-original settlement or full v3 support.
