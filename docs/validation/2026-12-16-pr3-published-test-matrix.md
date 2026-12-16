# Published PR #3 test matrix

Exact published head: `7f0c4a6c4d9dbff8b65e57c07c5fb750e2619221`.
All six original pull-request workflows and all 78 checks are terminal. No
workflow was cancelled or rerun to obtain these results. The actual Tests
workflow succeeds; overall CI remains red because Code Style and E2E fail.

- [Tests](https://github.com/chtugha/brassclaw/actions/runs/49656522898): success.
  All eight Composition partitions execute their exact disjoint schedules:
  1,863 distinct names, 1,856 passed, zero failed and seven existing ignored.
  Independent verification checks every selected name against actual output,
  every complete log checksum and every Rust result summary. The complete prior
  1,857-name inventory is preserved, with exactly six added managed-Auth cases.
- All native Monty gates succeed on Linux, ARM macOS and Intel macOS.
  The actual Intel log separately establishes 47 passed cases: ten PostgreSQL
  selection, five retained execution, eight native Q1 and 24 model-host cases.
  None failed or was ignored. This is actual hosted Intel execution, not a local
  architecture check or an emulation claim.
- [Code Style](https://github.com/chtugha/brassclaw/actions/runs/49656522332):
  formatting, strict all-feature Clippy and the panic gate succeed. cargo-deny
  fails on Chrono under RUSTSEC-2026-0543; the aggregate therefore fails.
- [E2E](https://github.com/chtugha/brassclaw/actions/runs/49656522424):
  Features has 11 passed and six failed; Auth has 26 passed, 22 failed and seven
  existing skipped; Engine has 21 passed and 29 failed. The 57 failed logical
  scenario names match the preceding fully collected head. No scenario,
  assertion or advisory is suppressed.
- Regression, Scope Labels and Classification succeed. Across all checks:
  68 success, six failure and four skipped.

The earlier maximum-original and cold-private-observer failures remain retained
under their original head and logs. They do not fail this current complete
Composition attempt. The further checked local storage-budget fixture and
initial-manifest guard commits are not included in this published-head result.
Their focused receipts retain their separate source and execution attribution.

Complete logs, schedules and the independently checked result are retained in
`/Users/ollama/brassclaw-target/validation/pr3-ci-watch-r1277/`, including
`checked-summary-7f0.json`, all eight partition archives and the separately
captured Intel log. Its decoded UTF-8 SHA-256 is
`c34d19e4913288cf051bd784605afdf5c5ea87d74d3a21f90d1503945c2ee9ba`.
Both CI Screen final notifications were accepted and actually received; both
sessions ended before independent acceptance. The watch's exit code 1 reports
the observed red CI result; collection and independent verification succeed.

This establishes the exact hosted test result above. It does not establish
passing E2E/dependency audit, complete public uninstall, guided Auth retry or
full v3 activation. Future commits require their own applicable CI result.
