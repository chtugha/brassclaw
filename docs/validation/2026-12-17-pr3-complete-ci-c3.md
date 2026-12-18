# Complete original CI at c3bd62274

The six original pull-request workflows at
`c3bd622741144424dd1089df705f87651eaad083` are complete. All 78 checks are
terminal: 68 successful, six failed and four skipped. No run was cancelled or
rerun to produce this record. Overall CI remains red.

[Tests](https://github.com/chtugha/brassclaw/actions/runs/50003424504)
passes all eight original Composition partitions. Their actual schedules,
individual test starts and Rust harness totals establish 1,912 distinct cases:
**1,905 passed, zero failed, seven existing ignored**. The full preceding e733
inventory of 1,905 names is preserved, with exactly four previously qualified
historical Manual and three OAuth callback boundary regressions added. The
ignored-name set is unchanged. Every original partition log is retained with
its byte SHA-256, including logs collected before the final matrix ended.

The original Reborn package job passes 536 distinct actual tests in ten
harnesses, including all three resource-governor PostgreSQL regressions. The
concurrent CAS case retains its actual internal concurrency. The earlier failed
startup's exact PostgreSQL cause remains unknown; this result establishes the
published correction's outcome rather than retroactively diagnosing that error.

The [Intel native job](https://github.com/chtugha/brassclaw/actions/runs/50003424504/job/154135159152)
passes 47 actual cases in groups of 10, 5, 8 and 24, without failures or ignores.
Its individual name set matches the preceding e733 job. Original log SHA-256:
`dbdba16168f700a10c6861d2f4d56cd25936ed10d89f208562d8ffa8242686ff`.
The Ubuntu native job also succeeds; its success is not a new Intel case count.

[Reborn E2E](https://github.com/chtugha/brassclaw/actions/runs/50003424618)
remains failed:

- Auth: 22 failed, 26 passed and seven existing skipped; the failed-node set is
  unchanged from e733.
- Features: six failed and 11 passed; the failed-node set is unchanged from e733.
- Engine: 29 failed and 21 passed, without setup errors. The repeated-thread
  terminal-acknowledgement case now passes in the full suite. Three preceding
  gateway setup errors instead reach actual test assertions in this run; that
  distinction explains the changed totals and does not erase their failures.

The Auth failures include retired 405 routes, old JSON/libSQL expectations and
a legacy inline REPL fixture that supplies no current WebChat v2 bearer token.
A token-only change would leave its obsolete secret-table lookup and potential
skip. Required workflow migration must exercise current authenticated ingress,
retained components and actual credential/effect custody; no new skip, fake
compatibility route or old-loop fallback is accepted here.

[Code Style](https://github.com/chtugha/brassclaw/actions/runs/50003424414)
remains failed solely through the original cargo-deny Chrono unmaintained
advisory `RUSTSEC-2026-0543`; bans, licenses and sources pass. Its aggregate
failure and the E2E aggregate account for the two other failed checks.
Temporal representation/SQL/scheduler and retained-worker/calendar migration
remain required; this record introduces no advisory waiver.

The other original workflows succeed:
[Scope](https://github.com/chtugha/brassclaw/actions/runs/50003424423),
[Classify](https://github.com/chtugha/brassclaw/actions/runs/50003424482), and
[Regression](https://github.com/chtugha/brassclaw/actions/runs/50003424426).

Independent full-matrix receipt under the canonical target:
`validation/pr3-ci-watch-r1625/checked-summary-current.json`.
Auth/Features/Engine/audit, Reborn and Intel retain their separate original
job-log reviews beside it. Both final notifications actually arrived, local
notification acceptance was checked and both CI Screen sockets ended.

This is the published c3 source outcome. Later local Google/DCR preparation and
native secret owner-inventory packets retain their own scoped receipts; these
original CI results do not certify those later source changes or complete
public all-tenant uninstall, private Auth-original settlement or full v3.
