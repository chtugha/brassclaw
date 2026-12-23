# PR 3: characterize the timezone dependency replacement

Status: investigation, not an accepted replacement. The `b9cd7be91`
[cargo-deny job](https://github.com/chtugha/brassclaw/actions/runs/49382810532/job/151985971930)
still rejects Chrono and Chrono-TZ under RUSTSEC-2026-0543/0555. Neither
advisory is ignored. The probe runs themselves leave Root manifests and the
lockfile unchanged; the subsequent bounded Common migration is recorded
[separately](2026-12-13-pr3-common-timezone-wire.md).

A closed native program compares the actual pinned `chrono 0.4.45` /
`chrono-tz 0.10.4` with `tz-rs 0.7.3` / `tzdb 0.7.4`. It uses the canonical
native Cargo target and lock, separate temporary manifests and normal profiles.
It performs no network, database, model or product operation at runtime.

The probe checks all 597 old timezone names at January/July noon UTC in twelve
selected years from -200,000 through 200,000: 14,328 lookups. No old alias is
missing and no lookup errors occur. There are 1,835 differing UTC offsets and
1,224 differing abbreviations. These totals describe the selected samples,
not an exhaustive temporal comparison. The old data identifies IANA 2025b;
the candidate identifies 2026f, so these results do not isolate library
semantics from timezone-data differences.

| Sample year | Offset differences | Abbreviation differences |
| --- | ---: | ---: |
| -200,000 | 198 | 16 |
| -10,000 | 198 | 16 |
| 1850 | 198 | 24 |
| 1900 | 164 | 82 |
| 1970 | 4 | 4 |
| 2026 | 0 | 0 |
| 2099 | 13 | 22 |
| 2100, 2200, 9999, 10,000, 200,000 (each) | 212 | 212 |

Eight selected local-time cases cover New York/Berlin gaps and folds, Lord
Howe's half-hour fold, Apia's skipped date and two extreme years. Seven produce
the same sets of UTC instants. New York in year 200,000 differs by one hour.
The candidate's skipped-time boundary values must be filtered out: treating
its `earliest()`/`latest()` values as successful gap resolution would change
the Time Tool's existing rejection behavior. Candidate lookup also accepts
lowercase names that the old parser rejects.

R1124 retains the original complete sample results. R1126's added per-year
instrumentation incorrectly also increments the offset counter in its
abbreviation branch; those per-year counts are invalid and remain recorded.
R1127 corrects that branch and asserts both per-year sums equal their independent
global totals. Its actual executable SHA-256 is
`002660f0ffd4f98fa385c4c88aa32a75c60461627a1ec2c7694b1b66f1077756`.
Those three Screens complete with exit 0, an accepted and received final message and
confirmed socket closure. Execution success does not establish compatibility.
Exact temporary manifests, locks, source, runners, stdout and result identities
are retained under `target/validation/pr3-timezone-contract-probes/`.

R1129 additionally feeds the raw TZif bytes from the already locked
`jiff-tzdb 0.1.8` into the same `tz-rs` parser. All 597 old names resolve without
lookup errors. Across the same 14,328 samples, 1,053 offsets and 1,058
abbreviations differ; the sampled years -200,000, -10,000, 1850, 1900 and 2026
have zero differences. The data identifies IANA 2026c, so this still does not
isolate parser behavior from data-version differences. The extreme New York
local case still differs by one hour.

R1129's compiler and comparison program return zero, but its collector exits
one because the first report prints the Rust `Option` version as `Some(...)`
instead of a JSON string. The original Screen failure, source and stdout remain
unchanged. A separate collector receipt decodes only that exact version scalar
and reconciles both per-year sums against the independent totals, without
rerunning the comparison. The actual program SHA-256 is
`41cbc53f719e48666796c6fd0fe30070ee6d41c771bc998c763d026ef89a2067`.
Its successful execution is distinct from the original collector failure and
from compatibility approval.

A connected migration beyond the bounded Common name/serde cut still needs
resource-calendar fold/gap behavior and retained UTC bounds, Time Tool parsing
and named formatting, and daily-log date selection. Replacing timezone lookup
alone does not remove Chrono's separate PostgreSQL, worker, cron, timestamp and
historical wire/checkpoint dependencies. No production backend is selected by
this probe, and no new dependency or compatibility approval is claimed.
