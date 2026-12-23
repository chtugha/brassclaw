# PR 3: migrate Common timezone validation away from Chrono-TZ

Status: accepted in the bounded Common scope below. Whole-product dependency
migration and cargo-deny acceptance remain open.

`brassclaw_common::ValidTimezone` now retains the exact IANA name and an
immutable parsed TZif definition from `jiff-tzdb 0.1.8` / `tz-rs 0.7.3`.
The raw data version already exists in the Root lockfile; its manifest and the
parser manifest have no build scripts. A finite, immutable map is initialized
once from packaged definitions, without host-zoneinfo/configuration reads,
runtime mutation, task values, network access or another service.

`Copy`, equality by exact name, whitespace trimming at this existing boundary,
case-sensitive validation, display, string serde and lenient optional loading
remain. All 597 previously accepted names retain their exact JSON identity.
TZDB's additional `Factory` unknown-location placeholder remains rejected.
Debug output includes the name rather than dumping binary TZif data.

The Rust `tz()` return type changes from `chrono_tz::Tz` to
`tz::TimeZoneRef<'static>`. The workspace has no existing caller of that method;
external Rust consumers must adapt and recompile. This is not a claim of a
drop-in Chrono-TZ API. Existing serialized fields remain strings. The old-name
fixture is extracted from the exact previous 0.10.4 `Tz::name` match arms,
with source and output digests retained in
`/private/tmp/pr3-common-timezone-legacy-names.json`; no old runtime algorithm is
copied or hidden under another package name.

R1130 passes all 94 native Common library tests, strict all-target Clippy,
formatting and the actual architecture target. The final review then identifies
the additional `Factory` placeholder. R1132 adds its explicit refusal and passes
the same complete 94-case inventory, strict Clippy and formatting. R1130's
architecture evidence is reused for unchanged dependency/ownership boundaries.
R1132's actual executable SHA-256 is
`d43818d90b8b365bbef36c61875634249be12fb382295ba2bc3c87815a7c15a3`.
The default test profile retains optimization level 1, assertions and overflow
checks. Prior Common executables are retained in verified gzip archives before
the mutable Cargo slots are replaced. Existing Composition/worker executable
digests remain unchanged, and the admitted inputs remain frozen through checks.

[Linux R1133](https://github.com/chtugha/brassclaw/actions/runs/49388168268)
independently builds the corrected source, passes all 94 cases with zero skips,
strict Common Clippy and the actual architecture target. Its executable SHA-256
is `0a4895274f71a0b22bc34743b8bbbf216b93e66e06a058e88d8f1673bfa25a56`.
All admitted inputs and actual program bytes remain unchanged. Both final
Screen messages are received and their sockets end. Exact commands/results are
retained under `/Users/ollama/brassclaw-target/pr3-common-timezone-native-r1132/`
and `target/validation/pr3-common-timezone-linux-r1133/`.

Only Common's dependency edges and the reviewed `tz-rs` package are added to
the lockfile. Unrelated Windows/getrandom resolution changes proposed by Cargo
are inspected and kept at their previous values; locked native and Linux builds
accept the resulting minimal lock. The actual normal Common dependency graph
contains neither Chrono nor Chrono-TZ.

The Time Tool, resource-calendar, daily-log offset consumers, PostgreSQL/cron,
UTC timestamp and worker/checkpoint migration remain separate work. The
[comparison probes](2026-12-13-pr3-timezone-migration-probe.md) retain actual
historical/future offset differences; this name/serde migration does not certify
all temporal conversions or reinterpret retained UTC bounds. No new Tool,
Recipe, approval path, global VM or runtime fallback is added.
