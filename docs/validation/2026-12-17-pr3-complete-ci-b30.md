# Complete original CI at b30daa19b

All six original pull-request workflows at
`b30daa19b899f0263383529aa2d9bcaee146c96d` are complete. Their 78 checks end
with **65 success, eight failure, four skipped and one cancelled**. This record
uses original attempt 1; no rerun or cancelled replacement supplies its results.
Overall CI remains red.

The eight original [Composition partitions](https://github.com/chtugha/brassclaw/actions/runs/50030387384)
cover **1,924 distinct scheduled names: 1,916 passed, one failed and seven
existing ignored**. Their exact schedules, actual test starts, harness totals and
original byte hashes were independently checked. The preceding c3 inventory of
1,912 names is preserved, with exactly four unselected Google and eight DCR
boundary cases added. The ignored-name set is unchanged.

Seven partitions succeed. The only Rust case failure is
`provider_mutation::tests::native_provider_original_mutations_survive_commit_ack_loss_and_later_writers`
in [partition 0](https://github.com/chtugha/brassclaw/actions/runs/50030387384/job/154226927632).
Its old assertion expects two physical encrypted rows; the owner index makes
four: two original targets and their two joint encrypted owner-index records.
The original raw log is retained once, SHA-256
`b5b86266afbef1ff8fe3b99aeaa1649a23857dcee9e571d60f1274c70b6e9633`.
The scheduler's earlier intentional failing toy programme is separate from the
actual partition and is not another source failure. The local fixture correction
checks authenticated target identities and exact ciphertext preservation;
its corrected execution has a separate receipt when accepted.

The [Intel native job](https://github.com/chtugha/brassclaw/actions/runs/50030387384/job/154226477447)
succeeds with **47 actual cases**, in groups of 10, 5, 8 and 24, with no failures
or ignores. Its exact name set matches c3. Original raw log SHA-256:
`1db22a567a4085a51f6551d8119f554d05bff91f7869c47a514fee253b221dd8`.
The Reborn package, Ubuntu native, CLI and Chromium jobs also succeed; these
job outcomes are not additional independently counted test totals here.

The [macOS ARM capacity job](https://github.com/chtugha/brassclaw/actions/runs/50030387384/job/154226477740)
is cancelled with runner ID zero and no steps. GitHub reports that no hosted
runner acquired it and identifies macOS arm64 capacity constraints. This is
unexecuted capacity validation, neither a passing test nor a diagnosed source
failure. The original annotation and job metadata are retained.

[Reborn E2E](https://github.com/chtugha/brassclaw/actions/runs/50030387317)
remains failed:

- Auth: 22 failed, 26 passed and seven existing skipped.
- Features: six failed and 11 passed.
- Engine: 29 failed and 21 passed, without setup errors.

The retained original reviews identify retired 405 routes, old extension-route
HTML/JSON assumptions and obsolete credential/libSQL fixtures. The repeated
thread terminal-acknowledgement regression passes. Required workflow migration
must exercise current authenticated ingress and actual retained Recipe/Skill,
credential and effect owners; this record adds no compatibility bypass, fallback
or skip.

[Code Style](https://github.com/chtugha/brassclaw/actions/runs/50030387297)
fails solely through cargo-deny's Chrono advisory `RUSTSEC-2026-0543`; bans,
licenses and sources pass. Its style matrix, formatting, Clippy, panic check,
gateway boundaries and CLI smoke checks pass. The original audit bytes are
retained with SHA-256
`57f90cc782917d10840f32928fa8b317de17d91eafefed4dd6de7f9d3d7bfaa6`.
The timestamp/SQL/scheduler and retained-worker/calendar migration remains open;
there is no advisory waiver or claimed patched release. The [RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0543.html) still lists no patched versions when checked on 2026-12-17. Tests, Style and E2E
aggregate failures are included in the eight failed checks, not new Rust case
failures.

[Scope](https://github.com/chtugha/brassclaw/actions/runs/50030387342),
[Classify](https://github.com/chtugha/brassclaw/actions/runs/50030387414), and
[Regression](https://github.com/chtugha/brassclaw/actions/runs/50030387221) succeed.

Independent full-matrix receipt under the canonical target:
`validation/pr3-ci-watch-r1670/checked-summary-current.json`.
Every original partition log is retained beside it, along with separate
Auth/Features/Engine/audit, Intel and capacity reviews. Both final notifications
actually arrived; local acceptance and both CI Screen endings were checked
separately. Later checkpoint/DCR and fixture changes retain their own source
manifests and receipts. This published b30 result does not certify those changes,
public all-tenant uninstall, private Auth-original settlement or full v3.
